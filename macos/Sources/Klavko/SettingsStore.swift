import Foundation

/// How eagerly unknown words get converted (stored form of `Sensitivity`).
enum SensitivityLevel: String, Codable, CaseIterable, Identifiable {
    case cautious, normal, eager

    var id: String { rawValue }

    var title: String {
        switch self {
        case .cautious: "Cautious"
        case .normal: "Normal"
        case .eager: "Eager"
        }
    }

    var engineValue: Sensitivity {
        switch self {
        case .cautious: .cautious
        case .normal: .normal
        case .eager: .eager
        }
    }
}

/// Two layouts to convert between, by input source id.
struct StoredPair: Codable, Equatable, Hashable {
    var first: String
    var second: String
}

/// User settings, stored as JSON in ~/Library/Application Support/Klavko/config.json.
/// Never contains typed text (see PRIVACY.md): only preferences and the
/// user's exception words.
struct StoredSettings: Codable, Equatable {
    var autoConvert = true
    var fixInvertedCaps = true
    var fixTwoInitialCaps = true
    var learnAfterUndos: UInt32 = 2
    var sensitivity = SensitivityLevel.normal
    /// Layout pairs to convert between; `nil` pairs the first English layout with every other one.
    var pairs: [StoredPair]?
    /// Hotkeys by action; missing actions use their defaults.
    var hotkeys: [String: Hotkey] = [:]
    /// Show the layout next to the text cursor when it changes.
    var showIndicator = true
    /// Short sound on conversion and undo.
    var playSounds = true
    /// Remember recently copied texts (in memory only, never on disk).
    var clipboardHistory = true
    /// Bundle ids of apps where Klavko does nothing.
    var excludedApps: [String] = []
    /// Words never converted.
    var exceptions: [String] = []
    /// Snippets: abbreviation → text. Typing the abbreviation and a space expands it.
    var snippets: [String: String] = [:]

    init() {}

    func hotkey(for action: HotkeyAction) -> Hotkey {
        hotkeys[action.rawValue] ?? action.defaultHotkey
    }

    /// Assigns `hotkey` to `action` and takes it away from any other action.
    mutating func setHotkey(_ hotkey: Hotkey, for action: HotkeyAction) {
        if hotkey != .none {
            for other in HotkeyAction.allCases where other != action && self.hotkey(for: other) == hotkey {
                hotkeys[other.rawValue] = Hotkey.none
            }
        }
        hotkeys[action.rawValue] = hotkey == action.defaultHotkey ? nil : hotkey
    }

    /// The action bound to `hotkey`, if any.
    func action(for hotkey: Hotkey) -> HotkeyAction? {
        HotkeyAction.allCases.first { self.hotkey(for: $0) == hotkey }
    }

    // Tolerate missing keys so older config files keep loading.
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let d = StoredSettings()
        autoConvert = try c.decodeIfPresent(Bool.self, forKey: .autoConvert) ?? d.autoConvert
        fixInvertedCaps = try c.decodeIfPresent(Bool.self, forKey: .fixInvertedCaps) ?? d.fixInvertedCaps
        fixTwoInitialCaps = try c.decodeIfPresent(Bool.self, forKey: .fixTwoInitialCaps) ?? d.fixTwoInitialCaps
        learnAfterUndos = try c.decodeIfPresent(UInt32.self, forKey: .learnAfterUndos) ?? d.learnAfterUndos
        sensitivity = (try? c.decodeIfPresent(SensitivityLevel.self, forKey: .sensitivity)) ?? d.sensitivity
        pairs = try c.decodeIfPresent([StoredPair].self, forKey: .pairs)
        hotkeys = try c.decodeIfPresent([String: Hotkey].self, forKey: .hotkeys) ?? d.hotkeys
        showIndicator = try c.decodeIfPresent(Bool.self, forKey: .showIndicator) ?? d.showIndicator
        playSounds = try c.decodeIfPresent(Bool.self, forKey: .playSounds) ?? d.playSounds
        clipboardHistory = try c.decodeIfPresent(Bool.self, forKey: .clipboardHistory) ?? d.clipboardHistory
        excludedApps = try c.decodeIfPresent([String].self, forKey: .excludedApps) ?? d.excludedApps
        exceptions = try c.decodeIfPresent([String].self, forKey: .exceptions) ?? d.exceptions
        snippets = try c.decodeIfPresent([String: String].self, forKey: .snippets) ?? d.snippets
    }
}

enum SettingsStore {
    static var url: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return base.appendingPathComponent("Klavko", isDirectory: true).appendingPathComponent("config.json")
    }

    /// Loads the settings; defaults if there is no file. A file that cannot be
    /// read is moved aside to `config.broken.json`, so saving does not lose it.
    static func load() -> StoredSettings {
        guard FileManager.default.fileExists(atPath: url.path) else { return StoredSettings() }
        do {
            return try loadStrict()
        } catch {
            NSLog("Klavko: cannot read settings, using defaults: \(error.localizedDescription)")
            let broken = url.deletingLastPathComponent().appendingPathComponent("config.broken.json")
            try? FileManager.default.removeItem(at: broken)
            try? FileManager.default.moveItem(at: url, to: broken)
            return StoredSettings()
        }
    }

    /// Loads the settings or throws if the file is missing or invalid.
    static func loadStrict() throws -> StoredSettings {
        try JSONDecoder().decode(StoredSettings.self, from: Data(contentsOf: url))
    }

    static func save(_ settings: StoredSettings) {
        do {
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(),
                                                    withIntermediateDirectories: true)
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(settings).write(to: url, options: .atomic)
        } catch {
            NSLog("Klavko: cannot save settings: \(error.localizedDescription)")
        }
    }
}
