import AppKit
import ApplicationServices
import Carbon
import SwiftUI

/// Wires the event tap, the Rust engine, the system layouts and the menu.
@MainActor
final class AppState: ObservableObject {
    @Published private(set) var hasPermission = false
    @Published private(set) var currentLayout: SystemLayout?
    @Published private(set) var layouts: [SystemLayout] = []
    @Published private(set) var pausedUntil: Date?
    @Published private(set) var frontApp: NSRunningApplication?
    @Published var settings = SettingsStore.load() {
        didSet {
            guard settings != oldValue else { return }
            SettingsStore.save(settings)
            engine?.setSettings(settings: engineSettings())
            if settings.clipboardHistory != oldValue.clipboardHistory { updateClipboardHistory() }
        }
    }
    let clipboard = ClipboardHistory()
    private let clipboardMenu = ClipboardMenu()

    private var engine: KlavkoEngine? {
        didSet { engineLayoutID = nil }
    }
    /// Layout id last reported to the engine.
    private var engineLayoutID: String?
    private let layoutObserver = LayoutObserver()
    private var tap: KeyboardTap?
    private var permissionTimer: Timer?
    private var hotkeys = HotkeyMatcher()
    private let indicator = LayoutIndicator()
    private var busy = false

    init() {
        let args = CommandLine.arguments
        guard !["--self-test", "--version", "--diagnose"].contains(where: args.contains) else { return }
        DispatchQueue.main.async { self.start() }
    }

    // MARK: - Status for the menu

    var isPaused: Bool { pausedUntil.map { $0 > Date() } ?? false }

    var isFrontAppExcluded: Bool {
        frontApp?.bundleIdentifier.map { settings.excludedApps.contains($0) } ?? false
    }

    var menuBarTitle: String {
        if !hasPermission { return "⚠︎" }
        if isPaused { return "⏸" }
        return currentLayout?.shortName ?? "⌨︎"
    }

    // MARK: - Lifecycle

    private func start() {
        // Starts Sparkle (a scheduled check, if the user turned it on).
        _ = Updates.shared
        rebuildEngine()
        observeSystem()
        clipboard.shouldRecord = { [weak self] in
            guard let self else { return false }
            return !self.busy && !self.isPaused && !self.isFrontAppExcluded
        }
        updateClipboardHistory()
        if AXIsProcessTrustedWithOptions(["AXTrustedCheckOptionPrompt": true] as CFDictionary) {
            startTap()
        } else {
            waitForPermission()
        }
    }

    private func waitForPermission() {
        permissionTimer?.invalidate()
        permissionTimer = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self, AXIsProcessTrusted() else { return }
                self.permissionTimer?.invalidate()
                self.permissionTimer = nil
                self.startTap()
            }
        }
    }

    private func startTap() {
        let tap = KeyboardTap { [weak self] type, event in
            MainActor.assumeIsolated { self?.handle(type, event) ?? false }
        }
        hasPermission = tap.start()
        self.tap = tap
        if !hasPermission { waitForPermission() }
    }

    func openAccessibilitySettings() {
        AXIsProcessTrustedWithOptions(["AXTrustedCheckOptionPrompt": true] as CFDictionary)
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
            NSWorkspace.shared.open(url)
        }
    }

    /// Every English layout paired with every other layout.
    var possiblePairs: [StoredPair] {
        layouts.filter { $0.lang == .en }.flatMap { en in
            layouts.filter { $0.lang != .en }.map { StoredPair(first: en.id, second: $0.id) }
        }
    }

    /// The pairs in use: the user's choice, or the first English layout with every other one.
    var activePairs: [StoredPair] {
        if let pairs = settings.pairs { return pairs.filter(possiblePairs.contains) }
        guard let english = layouts.first(where: { $0.lang == .en }) else { return [] }
        return possiblePairs.filter { $0.first == english.id }
    }

    func setPair(_ pair: StoredPair, enabled: Bool) {
        var pairs = activePairs.filter { $0 != pair }
        if enabled { pairs.append(pair) }
        settings.pairs = pairs
    }

    func layoutName(_ id: String) -> String {
        layouts.first { $0.id == id }?.name ?? id
    }

    private func engineSettings() -> EngineSettings {
        let pairs = activePairs.map { LayoutPair(first: $0.first, second: $0.second) }
        return EngineSettings(pairs: pairs, autoConvert: settings.autoConvert,
                              fixInvertedCaps: settings.fixInvertedCaps,
                              fixTwoInitialCaps: settings.fixTwoInitialCaps,
                              learnAfterUndos: settings.learnAfterUndos,
                              sensitivity: settings.sensitivity.engineValue,
                              snippets: settings.snippets.sorted { $0.key < $1.key }
                                  .map { Snippet(abbreviation: $0.key, text: $0.value) })
    }

    private func rebuildEngine() {
        layouts = InputSources.enabledLayouts()
        guard !layouts.isEmpty else {
            engine = nil
            return
        }
        do {
            let engine = try KlavkoEngine(layouts: layouts.map(\.spec), settings: engineSettings())
            for word in settings.exceptions { engine.addException(word: word) }
            self.engine = engine
            syncCurrentLayout()
        } catch {
            NSLog("Klavko: cannot create engine: \(error)")
            engine = nil
        }
    }

    private func syncCurrentLayout() {
        let id = InputSources.currentID()
        if currentLayout?.id != id {
            let previous = currentLayout
            currentLayout = layouts.first { $0.id == id }
            if previous != nil, let layout = currentLayout, settings.showIndicator {
                indicator.show(layout.shortName)
            }
        }
        if let id, id != engineLayoutID {
            engine?.layoutChanged(id: id)
            engineLayoutID = id
        }
    }

    private func observeSystem() {
        // A menu bar app is never "active", and AppKit holds back distributed
        // notifications for inactive apps unless asked to deliver immediately.
        layoutObserver.onSelectedChanged = { [weak self] in self?.syncCurrentLayout() }
        layoutObserver.onEnabledChanged = { [weak self] in self?.rebuildEngine() }
        layoutObserver.start()
        let ws = NSWorkspace.shared.notificationCenter
        ws.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main) {
            [weak self] note in
            let app = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
            MainActor.assumeIsolated {
                self?.engine?.reset()
                if app?.bundleIdentifier != Bundle.main.bundleIdentifier { self?.frontApp = app }
            }
        }
        frontApp = NSWorkspace.shared.frontmostApplication
    }

    // MARK: - Menu actions

    func pause(minutes: Int?) {
        pausedUntil = minutes.map { Date().addingTimeInterval(TimeInterval($0 * 60)) } ?? .distantFuture
        engine?.reset()
        if let minutes {
            DispatchQueue.main.asyncAfter(deadline: .now() + .seconds(minutes * 60 + 1)) { [weak self] in
                self?.objectWillChange.send()
            }
        }
    }

    func resume() {
        pausedUntil = nil
    }

    func toggleFrontAppExclusion() {
        guard let id = frontApp?.bundleIdentifier else { return }
        if let i = settings.excludedApps.firstIndex(of: id) {
            settings.excludedApps.remove(at: i)
        } else {
            settings.excludedApps.append(id)
        }
    }

    // MARK: - Key events

    /// Whether Klavko should act on keys right now.
    /// Klavko's own windows (settings) are left alone too.
    private var isActive: Bool {
        engine != nil && !busy && !isPaused && !isFrontAppExcluded && !NSApp.isActive
            && !IsSecureEventInputEnabled()
    }

    /// Returns true to swallow the event.
    private func handle(_ type: CGEventType, _ event: CGEvent) -> Bool {
        guard let engine else { return false }
        switch type {
        case .leftMouseDown, .rightMouseDown, .otherMouseDown:
            engine.reset()
            return false
        case .flagsChanged:
            for hotkey in hotkeys.doubleTaps(event.flags, at: ProcessInfo.processInfo.systemUptime) {
                if let action = settings.action(for: hotkey), isActive { perform(action) }
            }
            return false
        case .keyDown:
            hotkeys.cancel()
            // Belt and braces: never trust a missed layout notification.
            syncCurrentLayout()
            let chord = HotkeyMatcher.chord(event)
            if !chord.flags.intersection([.maskControl, .maskAlternate, .maskCommand]).isEmpty,
               let action = settings.action(for: chord) {
                guard isActive else { return false }
                DispatchQueue.main.async { self.perform(action) }
                return true
            }
            return handleKey(event, engine)
        default:
            return false
        }
    }

    private func handleKey(_ event: CGEvent, _ engine: KlavkoEngine) -> Bool {
        guard isActive else {
            engine.reset()
            return false
        }
        let keyCode = event.getIntegerValueField(.keyboardEventKeycode)
        // Arrows, Home/End (also with Cmd or Option): the cursor moves.
        if VK.navigation.contains(keyCode) {
            engine.reset()
            return false
        }
        // Shortcuts and Option characters are not typing. Neither is converted,
        // and the word they interrupt is left alone: whole word or nothing.
        if !event.flags.intersection([.maskCommand, .maskControl]).isEmpty {
            engine.shortcut()
            return false
        }
        if event.flags.contains(.maskAlternate) {
            engine.unknownChar()
            return false
        }
        let action: EngineAction?
        switch keyCode {
        case VK.delete: action = engine.backspace()
        case VK.space: action = engine.boundary(ch: " ")
        case VK.returnKey, VK.keypadEnter: action = engine.boundary(ch: "\n")
        case VK.tab: action = engine.boundary(ch: "\t")
        default:
            var length = 0
            var chars = [UniChar](repeating: 0, count: 8)
            event.keyboardGetUnicodeString(maxStringLength: chars.count, actualStringLength: &length,
                                           unicodeString: &chars)
            let text = String(utf16CodeUnits: chars, count: length)
            guard !text.isEmpty, text.unicodeScalars.allSatisfy({ !CharacterSet.controlCharacters.contains($0) })
            else {
                engine.reset()
                return false
            }
            action = engine.typeChar(ch: text)
        }
        guard let action else { return false }
        // Run after the tap callback returns, so the swallowed key is gone first.
        DispatchQueue.main.async { self.execute(action) }
        return action.consumeKey
    }

    private func execute(_ action: EngineAction) {
        TextOutput.perform(action)
        if settings.playSounds {
            Sounds.play(action.kind == .undo ? .undone : .converted)
        }
        if let word = action.learnedException, !settings.exceptions.contains(word) {
            settings.exceptions.append(word)
        }
    }

    private func convertSelection() {
        guard let engine else { return }
        busy = true
        Selection.replace({ text in
            engine.convertSelection(text: text).map { .init(text: $0.text, layoutID: $0.layoutId) }
        }, done: finishSelectionTool)
    }

    private func perform(_ action: HotkeyAction) {
        switch action {
        case .convertLastWord:
            if let result = engine?.convertLastWord() { execute(result) }
        case .convertSelection:
            convertSelection()
        case .clipboard:
            showClipboardMenu()
        default:
            runSelectionTool(action)
        }
    }

    /// Runs a hotkey that works on the selected text.
    private func runSelectionTool(_ tool: HotkeyAction) {
        busy = true
        engine?.reset()
        switch tool {
        case .convertLastWord, .convertSelection, .clipboard:
            busy = false
        case .cycleCase:
            Selection.replace({ .init(text: cycleCase(text: $0)) }, done: finishSelectionTool)
        case .invertCase:
            Selection.replace({ .init(text: changeCase(text: $0, mode: .invert)) }, done: finishSelectionTool)
        case .transliterate:
            Selection.replace({ .init(text: autoTransliterate(text: $0)) }, done: finishSelectionTool)
        case .searchWeb, .translate:
            Selection.read { [weak self] text in
                if let text { WebSearch.open(tool == .searchWeb ? WebSearch.google(text) : WebSearch.translate(text)) }
                self?.finishSelectionTool(false)
            }
        }
    }

    private func finishSelectionTool(_ changed: Bool) {
        if changed, settings.playSounds { Sounds.play(.converted) }
        clipboard.skipCurrent()
        busy = false
        engine?.reset()
    }

    // MARK: - Clipboard

    private func updateClipboardHistory() {
        if settings.clipboardHistory { clipboard.start() } else { clipboard.stop() }
    }

    /// The ⌃⌥V popup: history items (1…0 to pick) and paste options.
    private func showClipboardMenu() {
        engine?.reset()
        typealias Entry = ClipboardMenu.Entry
        var entries: [Entry?] = []
        if !settings.clipboardHistory {
            entries.append(Entry(title: "Clipboard history is off", enabled: false))
        } else if clipboard.items.isEmpty {
            entries.append(Entry(title: "Nothing copied yet", enabled: false))
        }
        for (i, text) in clipboard.items.enumerated() {
            entries.append(Entry(title: ClipboardHistory.title(text), key: i < 10 ? String((i + 1) % 10) : "") {
                [weak self] in self?.paste(text, restore: false)
            })
        }
        entries.append(nil)
        let current = NSPasteboard.general.string(forType: .string)
        let fixed = current.flatMap { engine?.convertSelection(text: $0) }
        let translit = current.map { autoTransliterate(text: $0) }
        entries.append(Entry(title: "Paste as Plain Text", key: "p", enabled: current != nil) { [weak self] in
            if let current { self?.paste(current, restore: true) }
        })
        entries.append(Entry(title: "Paste with Fixed Layout", key: "l", enabled: fixed != nil) { [weak self] in
            if let fixed { self?.paste(fixed.text, restore: true, layoutID: fixed.layoutId) }
        })
        entries.append(Entry(title: "Paste Transliterated", key: "t", enabled: translit != nil) { [weak self] in
            if let translit { self?.paste(translit, restore: true) }
        })
        if !clipboard.items.isEmpty {
            entries.append(nil)
            entries.append(Entry(title: "Clear History") { [weak self] in self?.clipboard.clear() })
        }
        clipboardMenu.show(entries, at: Caret.menuPoint())
    }

    private func paste(_ text: String, restore: Bool, layoutID: String? = nil) {
        busy = true
        Selection.paste(text, restore: restore) { [weak self] in
            if let layoutID { InputSources.select(id: layoutID) }
            self?.finishSelectionTool(false)
        }
    }

    /// Menu bar: put a history item back on the clipboard.
    func copyToClipboard(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    /// Menu bar: fix the layout of the text on the clipboard (`Ghbdsn` → `Привіт`).
    func convertClipboard() {
        guard let text = NSPasteboard.general.string(forType: .string),
              let fixed = engine?.convertSelection(text: text) else { return }
        copyToClipboard(fixed.text)
    }

    /// Menu bar: transliterate the text on the clipboard.
    func transliterateClipboard() {
        guard let text = NSPasteboard.general.string(forType: .string) else { return }
        copyToClipboard(autoTransliterate(text: text))
    }

    // MARK: - Settings window

    func openSettings() {
        SettingsWindow.show(self)
    }

    /// Exceptions are kept in the engine too.
    func addException(_ word: String) {
        let word = word.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !word.isEmpty, !settings.exceptions.contains(word) else { return }
        settings.exceptions.append(word)
        engine?.addException(word: word)
    }

    func removeException(_ word: String) {
        settings.exceptions.removeAll { $0 == word }
        engine?.removeException(word: word)
    }
}
