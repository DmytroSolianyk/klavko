import SwiftUI

@main
struct KlavkoApp: App {
    @StateObject private var state = AppState()

    init() {
        // `Klavko --version` prints versions and exits (used by `make check`).
        if CommandLine.arguments.contains("--version") {
            print("Klavko app \(appVersion), core \(coreVersion())")
            exit(0)
        }
        // `Klavko --self-test` checks the Rust engine through the bindings.
        if CommandLine.arguments.contains("--self-test") {
            exit(SelfTest.run() ? 0 : 1)
        }
        // `Klavko --diagnose` shows the system layouts and sample conversions.
        if CommandLine.arguments.contains("--diagnose") {
            Diagnose.run()
            exit(0)
        }
    }

    var body: some Scene {
        MenuBarExtra {
            MenuContent(state: state, clipboard: state.clipboard)
        } label: {
            Text(state.menuBarTitle)
        }
    }
}

struct MenuContent: View {
    @ObservedObject var state: AppState
    @ObservedObject var clipboard: ClipboardHistory

    var body: some View {
        if !state.hasPermission {
            Text("Klavko needs Accessibility permission")
            Button("Grant Permission…") { state.openAccessibilitySettings() }
            Divider()
        } else if state.layouts.isEmpty {
            Text("No English, Ukrainian or Russian layouts enabled")
            Divider()
        } else if let layout = state.currentLayout {
            Text("Layout: \(layout.name)")
            Divider()
        }

        Toggle("Auto-correct Layout", isOn: $state.settings.autoConvert)
        Toggle("Fix Caps Lock Mistakes", isOn: $state.settings.fixInvertedCaps)
        Toggle("Play Sounds", isOn: $state.settings.playSounds)

        if state.isPaused {
            Button("Resume") { state.resume() }
        } else {
            Menu("Pause") {
                Button("For 15 Minutes") { state.pause(minutes: 15) }
                Button("For 1 Hour") { state.pause(minutes: 60) }
                Button("Until Resumed") { state.pause(minutes: nil) }
            }
        }

        if let app = state.frontApp, let name = app.localizedName {
            Button(state.isFrontAppExcluded ? "Enable in \(name)" : "Disable in \(name)") {
                state.toggleFrontAppExclusion()
            }
        }

        Divider()
        Menu("Hotkeys") {
            ForEach(HotkeyAction.allCases) { action in
                let key = state.settings.hotkey(for: action).display
                Text("\(key.isEmpty ? "—" : key)   \(action.title)")
            }
            Text("⌫ right after a fix   Undo it")
        }
        Menu("Clipboard") {
            Toggle("Keep History", isOn: $state.settings.clipboardHistory)
            if state.settings.clipboardHistory {
                if clipboard.items.isEmpty { Text("Nothing copied yet") }
                ForEach(Array(clipboard.items.enumerated()), id: \.offset) { _, text in
                    Button(ClipboardHistory.title(text)) { state.copyToClipboard(text) }
                }
                if !clipboard.items.isEmpty { Button("Clear History") { clipboard.clear() } }
            }
            Divider()
            Button("Fix Layout in Clipboard") { state.convertClipboard() }
            Button("Transliterate Clipboard") { state.transliterateClipboard() }
        }
        Button("Settings…") { state.openSettings() }
            .keyboardShortcut(",")
        Divider()
        Button("About Klavko") { showAbout() }
        Button("Check for Updates…") { Updates.shared.check() }
        Text("Version \(appVersion)")
        Button("Klavko on GitHub") { NSWorkspace.shared.open(projectURL) }
        Divider()
        Button("Quit Klavko") { NSApplication.shared.terminate(nil) }
            .keyboardShortcut("q")
    }
}

/// Marketing version from Info.plist ("dev" when run outside the .app bundle).
let appVersion = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "dev"

let projectURL = URL(string: "https://github.com/DmytroSolianyk/klavko")!

/// Standard macOS About panel; name, version and copyright come from Info.plist.
@MainActor
func showAbout() {
    let credits = NSMutableAttributedString(
        string: "Fixes text typed in the wrong keyboard layout.\nOpen source, works offline, collects no data.\nChecks for updates only when you ask or turn on automatic checks.\n\n",
        attributes: [.font: NSFont.systemFont(ofSize: 11)]
    )
    credits.append(NSAttributedString(
        string: "github.com/DmytroSolianyk/klavko",
        attributes: [.link: projectURL, .font: NSFont.systemFont(ofSize: 11)]
    ))
    NSApplication.shared.activate()
    NSApplication.shared.orderFrontStandardAboutPanel(options: [
        .credits: credits,
        .version: "core \(coreVersion())",
    ])
}
