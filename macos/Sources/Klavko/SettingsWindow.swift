import AppKit
import ServiceManagement
import SwiftUI

/// The settings window, created on first use and reused afterwards.
@MainActor
enum SettingsWindow {
    private static var window: NSWindow?

    static func show(_ state: AppState, tab: SettingsTab = .general) {
        if window == nil {
            let w = NSWindow(contentViewController: NSHostingController(rootView: SettingsView(state: state, tab: tab)))
            w.title = "Klavko Settings"
            w.styleMask = [.titled, .closable, .miniaturizable]
            w.isReleasedWhenClosed = false
            w.center()
            window = w
        }
        NSApplication.shared.activate()
        window?.makeKeyAndOrderFront(nil)
    }
}

enum SettingsTab: String, CaseIterable {
    case general, languages, hotkeys, snippets, exceptions
}

@MainActor
private final class TabSelection: ObservableObject {
    @Published var tab: SettingsTab
    init(_ tab: SettingsTab) { self.tab = tab }
}

struct SettingsView: View {
    @ObservedObject var state: AppState
    @StateObject private var selection: TabSelection

    init(state: AppState, tab: SettingsTab) {
        self.state = state
        _selection = StateObject(wrappedValue: TabSelection(tab))
    }

    var body: some View {
        TabView(selection: $selection.tab) {
            GeneralTab(state: state).tabItem { Label("General", systemImage: "gearshape") }
                .tag(SettingsTab.general)
            LanguagesTab(state: state).tabItem { Label("Languages", systemImage: "globe") }
                .tag(SettingsTab.languages)
            HotkeysTab(state: state).tabItem { Label("Hotkeys", systemImage: "keyboard") }
                .tag(SettingsTab.hotkeys)
            SnippetsTab(state: state).tabItem { Label("Snippets", systemImage: "text.badge.plus") }
                .tag(SettingsTab.snippets)
            ExceptionsTab(state: state).tabItem { Label("Exceptions", systemImage: "nosign") }
                .tag(SettingsTab.exceptions)
        }
        .frame(width: 580, height: 520)
        .padding()
    }
}

// MARK: - General

private struct GeneralTab: View {
    @ObservedObject var state: AppState
    @StateObject private var login = LoginItem()
    @ObservedObject private var updates = Updates.shared

    var body: some View {
        Form {
            Section {
                Toggle("Auto-correct layout while typing", isOn: $state.settings.autoConvert)
                Picker("Sensitivity", selection: $state.settings.sensitivity) {
                    ForEach(SensitivityLevel.allCases) { Text($0.title).tag($0) }
                }
                .pickerStyle(.segmented)
                Text(sensitivityHint).font(.caption).foregroundStyle(.secondary)
                Stepper(value: $state.settings.learnAfterUndos, in: 0...5) {
                    Text(state.settings.learnAfterUndos == 0
                        ? "Never learn exceptions from undo"
                        : "Add a word to exceptions after \(state.settings.learnAfterUndos) undo(s)")
                }
            }
            Section {
                Toggle("Fix Caps Lock mistakes (пРИВІТ → Привіт)", isOn: $state.settings.fixInvertedCaps)
                Toggle("Fix two initial capitals (ПРивіт → Привіт)", isOn: $state.settings.fixTwoInitialCaps)
            }
            Section {
                Toggle("Play sounds", isOn: $state.settings.playSounds)
                Toggle("Show layout next to the text cursor when it changes", isOn: $state.settings.showIndicator)
                Toggle("Keep clipboard history (in memory only)", isOn: $state.settings.clipboardHistory)
                Toggle("Launch at login", isOn: Binding(get: { login.enabled }, set: { login.set($0) }))
                if let error = login.error { Text(error).font(.caption).foregroundStyle(.red) }
            }
            Section {
                LabeledContent("Version") {
                    HStack {
                        Text(appVersion).textSelection(.enabled)
                        Button("Check for Updates…") { updates.check() }
                    }
                }
                Toggle("Check for updates automatically (once a day)", isOn: $updates.checksAutomatically)
            } footer: {
                Text("Klavko downloads, verifies and installs the update, then restarts itself.")
                    .font(.caption).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
    }

    private var sensitivityHint: String {
        switch state.settings.sensitivity {
        case .cautious: "Only words found in the dictionary. Fewest mistakes."
        case .normal: "Dictionary words and clear cases. Recommended."
        case .eager: "Fixes more unknown words, and errs a little more often."
        }
    }
}

// State lives in small observable objects: the `@State` macro needs full Xcode,
// and Klavko builds with the Command Line Tools alone.

/// Launch at login, through the system's login items.
@MainActor
private final class LoginItem: ObservableObject {
    @Published private(set) var enabled = SMAppService.mainApp.status == .enabled
    @Published private(set) var error: String?

    func set(_ on: Bool) {
        do {
            if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
            error = nil
        } catch {
            self.error = "Cannot change: \(error.localizedDescription)"
        }
        enabled = SMAppService.mainApp.status == .enabled
    }
}

// MARK: - Languages

private struct LanguagesTab: View {
    @ObservedObject var state: AppState

    var body: some View {
        Form {
            Section("Convert between") {
                if state.possiblePairs.isEmpty {
                    Text("Enable an English layout and a Ukrainian or Russian one in System Settings → Keyboard.")
                        .foregroundStyle(.secondary)
                }
                ForEach(state.possiblePairs, id: \.self) { pair in
                    Toggle("\(state.layoutName(pair.first)) ↔ \(state.layoutName(pair.second))", isOn: Binding(
                        get: { state.activePairs.contains(pair) },
                        set: { state.setPair(pair, enabled: $0) }
                    ))
                }
            }
            Section {
                Button("Use Default Pairs") { state.settings.pairs = nil }
                    .disabled(state.settings.pairs == nil)
                Text("Layouts come from System Settings → Keyboard → Input Sources.")
                    .font(.caption).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
    }
}

// MARK: - Hotkeys

private struct HotkeysTab: View {
    @ObservedObject var state: AppState

    var body: some View {
        Form {
            Section {
                ForEach(HotkeyAction.allCases) { action in
                    LabeledContent(action.title) {
                        HotkeyRecorder(hotkey: Binding(
                            get: { state.settings.hotkey(for: action) },
                            set: { state.settings.setHotkey($0, for: action) }
                        ))
                    }
                }
            } footer: {
                Text("Click a hotkey, then press a key with ⌃, ⌥ or ⌘, or tap a modifier twice. "
                    + "⌫ clears it, ⎋ cancels. Backspace right after a fix always undoes it.")
                    .font(.caption).foregroundStyle(.secondary)
            }
            Section {
                Button("Restore Defaults") { state.settings.hotkeys = [:] }
                    .disabled(state.settings.hotkeys.isEmpty)
            }
        }
        .formStyle(.grouped)
    }
}

/// Click, then press a chord or double-tap a modifier.
private struct HotkeyRecorder: View {
    @Binding var hotkey: Hotkey
    @StateObject private var recorder = Recorder()

    var body: some View {
        Button(recorder.isRecording ? "Press keys…" : (hotkey.display.isEmpty ? "None" : hotkey.display)) {
            if recorder.isRecording {
                recorder.stop()
            } else {
                recorder.start { hotkey = $0 }
            }
        }
        .frame(minWidth: 110)
        .onDisappear { recorder.stop() }
    }
}

@MainActor
private final class Recorder: ObservableObject {
    @Published private(set) var isRecording = false
    private var monitor: Any?
    private var matcher = HotkeyMatcher()
    private var onRecord: (Hotkey) -> Void = { _ in }

    func start(onRecord: @escaping (Hotkey) -> Void) {
        stop()
        self.onRecord = onRecord
        matcher = HotkeyMatcher()
        isRecording = true
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .flagsChanged]) { [weak self] event in
            guard let self else { return event }
            let isFlags = event.type == .flagsChanged
            let flags = CGEventFlags(rawValue: UInt64(event.modifierFlags.rawValue)).intersection(Hotkey.modifierMask)
            let keyCode = isFlags ? 0 : Int64(event.keyCode)
            let time = event.timestamp
            let swallow = MainActor.assumeIsolated {
                self.handle(isFlags: isFlags, flags: flags, keyCode: keyCode, time: time)
            }
            return swallow ? nil : event
        }
    }

    func stop() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
        isRecording = false
    }

    private func finish(_ hotkey: Hotkey?) {
        if let hotkey { onRecord(hotkey) }
        stop()
    }

    /// Returns true to swallow the event.
    private func handle(isFlags: Bool, flags: CGEventFlags, keyCode: Int64, time: TimeInterval) -> Bool {
        if isFlags {
            if let tapped = matcher.doubleTaps(flags, at: time).first { finish(tapped) }
            return false
        }
        matcher.cancel()
        if flags.isEmpty, keyCode == VK.escape {
            finish(nil)
        } else if flags.isEmpty, keyCode == VK.delete {
            finish(Hotkey.none)
        } else if !flags.intersection([.maskControl, .maskAlternate, .maskCommand]).isEmpty {
            finish(.chord(flags, keyCode))
        } else {
            NSSound.beep()
        }
        return true
    }
}

// MARK: - Snippets

private struct SnippetsTab: View {
    @ObservedObject var state: AppState
    @StateObject private var model = SnippetRows()

    var body: some View {
        VStack(alignment: .leading) {
            Text("Type an abbreviation and a space: Klavko replaces it with the text. "
                + "It works in any layout; Backspace right after undoes it.")
                .font(.caption).foregroundStyle(.secondary)
            List {
                ForEach($model.rows) { $row in
                    HStack(alignment: .top) {
                        TextField("Abbreviation", text: $row.abbreviation).frame(width: 110)
                        TextField("Text", text: $row.text, axis: .vertical).lineLimit(1...4)
                        Button { model.rows.removeAll { $0.id == row.id } } label: { Image(systemName: "minus.circle") }
                            .buttonStyle(.borderless)
                    }
                }
            }
            Button("Add Snippet") { model.rows.append(SnippetRows.Row(abbreviation: ";", text: "")) }
        }
        .onAppear {
            model.rows = state.settings.snippets.sorted { $0.key < $1.key }
                .map { SnippetRows.Row(abbreviation: $0.key, text: $0.value) }
        }
        .onChange(of: model.rows) { _, rows in
            var snippets: [String: String] = [:]
            for row in rows {
                let abbreviation = row.abbreviation.trimmingCharacters(in: .whitespaces)
                if !abbreviation.isEmpty, !row.text.isEmpty { snippets[abbreviation] = row.text }
            }
            state.settings.snippets = snippets
        }
    }
}

@MainActor
private final class SnippetRows: ObservableObject {
    struct Row: Identifiable, Equatable {
        let id = UUID()
        var abbreviation: String
        var text: String
    }

    @Published var rows: [Row] = []
}

@MainActor
private final class TextBox: ObservableObject {
    @Published var text = ""
}

// MARK: - Exceptions and apps

private struct ExceptionsTab: View {
    @ObservedObject var state: AppState
    @StateObject private var newWord = TextBox()

    var body: some View {
        HStack(alignment: .top, spacing: 16) {
            VStack(alignment: .leading) {
                Text("Words never converted").font(.headline)
                List {
                    ForEach(state.settings.exceptions.sorted(), id: \.self) { word in
                        HStack {
                            Text(word)
                            Spacer()
                            Button { state.removeException(word) } label: { Image(systemName: "minus.circle") }
                                .buttonStyle(.borderless)
                        }
                    }
                }
                HStack {
                    TextField("Word", text: $newWord.text).onSubmit(add)
                    Button("Add", action: add).disabled(newWord.text.isEmpty)
                }
            }
            VStack(alignment: .leading) {
                Text("Apps where Klavko is off").font(.headline)
                List {
                    ForEach(state.settings.excludedApps, id: \.self) { id in
                        HStack {
                            Text(appName(id))
                            Spacer()
                            Button { state.settings.excludedApps.removeAll { $0 == id } } label: {
                                Image(systemName: "minus.circle")
                            }
                            .buttonStyle(.borderless)
                        }
                    }
                }
                Button("Add App…", action: chooseApp)
            }
        }
    }

    private func add() {
        state.addException(newWord.text)
        newWord.text = ""
    }

    private func appName(_ bundleID: String) -> String {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleID) else { return bundleID }
        return FileManager.default.displayName(atPath: url.path)
    }

    private func chooseApp() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.application]
        panel.directoryURL = URL(fileURLWithPath: "/Applications")
        guard panel.runModal() == .OK, let url = panel.url,
              let id = Bundle(url: url)?.bundleIdentifier,
              !state.settings.excludedApps.contains(id)
        else { return }
        state.settings.excludedApps.append(id)
    }
}
