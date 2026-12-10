import Foundation

/// `Klavko --self-test`: drives the Rust engine through the generated
/// bindings and checks the results. Used by `make check` and CI.
enum SelfTest {
    static func run() -> Bool {
        var failures: [String] = []
        func expect(_ name: String, _ ok: Bool) {
            print("\(ok ? "ok  " : "FAIL") \(name)")
            if !ok { failures.append(name) }
        }

        do {
            let layouts = ["us", "uk", "ru"].compactMap { builtinLayout(id: $0) }
            expect("built-in layouts", layouts.count == 3)

            var settings = defaultSettings()
            settings.pairs = [
                LayoutPair(first: "us", second: "uk"),
                LayoutPair(first: "us", second: "ru"),
            ]
            let engine = try KlavkoEngine(layouts: layouts, settings: settings)

            for ch in "ghbdsn" { _ = engine.typeChar(ch: String(ch)) }
            let action = engine.boundary(ch: " ")
            expect("auto-convert ghbdsn → привіт", action?.insert == "привіт " && action?.delete == 6)
            expect("switch to uk", action?.switchTo == "uk" && engine.currentLayout() == "uk")
            expect("undo with Backspace", engine.backspace()?.insert == "ghbdsn ")

            engine.reset()
            engine.layoutChanged(id: "us")
            for ch in "hello" { _ = engine.typeChar(ch: String(ch)) }
            expect("leave English alone", engine.boundary(ch: " ") == nil)

            expect("convert selection", engine.convertSelection(text: "Ghbdsn")?.text == "Привіт")
            expect("transliterate", ukToLatin(text: "Київ") == "Kyiv")
            expect("change case", changeCase(text: "пРИВІТ", mode: .invert) == "Привіт")
            expect("cycle case", cycleCase(text: "привіт світ") == "Привіт Світ")
            expect("auto transliterate", autoTransliterate(text: "Kyiv") == "Київ")

            settings.snippets = [Snippet(abbreviation: ";kl", text: "Klavko")]
            engine.setSettings(settings: settings)
            engine.reset()
            engine.layoutChanged(id: "us")
            for ch in ";kl" { _ = engine.typeChar(ch: String(ch)) }
            let snippet = engine.boundary(ch: " ")
            expect("expand snippet", snippet?.kind == .snippet && snippet?.insert == "Klavko ")

            settings.sensitivity = .cautious
            engine.setSettings(settings: settings)
            expect("sensitivity setting", engine.settings().sensitivity == .cautious)

            expect("hotkey display", HotkeyAction.clipboard.defaultHotkey.display == "⌃⌥V"
                && HotkeyAction.convertLastWord.defaultHotkey.display == "⇧ ⇧")
            var stored = StoredSettings()
            stored.setHotkey(.chord([.maskControl, .maskAlternate], 8), for: .transliterate)
            expect("hotkey moves from its old action",
                   stored.action(for: .chord([.maskControl, .maskAlternate], 8)) == .transliterate
                       && stored.hotkey(for: .cycleCase) == .none)
            let old = try JSONDecoder().decode(StoredSettings.self, from: Data(#"{"autoConvert": false}"#.utf8))
            expect("old config loads with defaults", !old.autoConvert && old.sensitivity == .normal
                && old.pairs == nil && old.hotkey(for: .clipboard) == HotkeyAction.clipboard.defaultHotkey)

            // `--self-test fixtures/config.json`: the config shared with Windows loads here too.
            let args = CommandLine.arguments
            if let i = args.firstIndex(of: "--self-test"), i + 1 < args.count {
                let shared = try JSONDecoder().decode(
                    StoredSettings.self, from: Data(contentsOf: URL(fileURLWithPath: args[i + 1])))
                expect("shared config fixture", !shared.autoConvert && shared.learnAfterUndos == 3
                    && shared.sensitivity == .eager && shared.snippets[";sig"] == "Klavko team"
                    && shared.pairs == [StoredPair(first: "en", second: "uk")]
                    && shared.hotkey(for: .transliterate) == .chord([.maskControl, .maskAlternate], 37))
            }

            do {
                _ = try KlavkoEngine(layouts: [], settings: settings)
                expect("reject empty layouts", false)
            } catch {
                expect("reject empty layouts", true)
            }
        } catch {
            expect("create engine: \(error)", false)
        }

        let releases = [
            ReleaseTag(tag: "v0.3.0", url: "draft", draft: true),
            ReleaseTag(tag: "v0.2.10", url: "page", draft: false),
            ReleaseTag(tag: "v0.2.9", url: "old", draft: false),
        ]
        expect("update check picks the newest release", newestRelease(releases: releases)?.url == "page")
        expect("update check compares versions",
               isNewerVersion(candidate: "0.2.10", current: "0.2.9") && !isNewerVersion(candidate: "0.2.1", current: "0.2.1"))

        print(failures.isEmpty ? "self-test passed" : "self-test FAILED: \(failures.count)")
        return failures.isEmpty
    }
}
