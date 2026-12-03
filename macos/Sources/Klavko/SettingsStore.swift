import Foundation

/// User settings, stored as JSON in ~/Library/Application Support/Klavko/config.json.
/// Never contains typed text (see PRIVACY.md): only preferences and the
/// user's exception words.
struct StoredSettings: Codable, Equatable {
    var autoConvert = true
    var fixInvertedCaps = true
    var fixTwoInitialCaps = true
    var learnAfterUndos: UInt32 = 2
    /// Short sound on conversion and undo.
    var playSounds = true
    /// Bundle ids of apps where Klavko does nothing.
    var excludedApps: [String] = []
    /// Words never converted.
    var exceptions: [String] = []

    init() {}

    // Tolerate missing keys so older config files keep loading.
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let d = StoredSettings()
        autoConvert = try c.decodeIfPresent(Bool.self, forKey: .autoConvert) ?? d.autoConvert
        fixInvertedCaps = try c.decodeIfPresent(Bool.self, forKey: .fixInvertedCaps) ?? d.fixInvertedCaps
        fixTwoInitialCaps = try c.decodeIfPresent(Bool.self, forKey: .fixTwoInitialCaps) ?? d.fixTwoInitialCaps
        learnAfterUndos = try c.decodeIfPresent(UInt32.self, forKey: .learnAfterUndos) ?? d.learnAfterUndos
        playSounds = try c.decodeIfPresent(Bool.self, forKey: .playSounds) ?? d.playSounds
        excludedApps = try c.decodeIfPresent([String].self, forKey: .excludedApps) ?? d.excludedApps
        exceptions = try c.decodeIfPresent([String].self, forKey: .exceptions) ?? d.exceptions
    }
}

enum SettingsStore {
    static var url: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return base.appendingPathComponent("Klavko", isDirectory: true).appendingPathComponent("config.json")
    }

    static func load() -> StoredSettings {
        guard let data = try? Data(contentsOf: url),
              let settings = try? JSONDecoder().decode(StoredSettings.self, from: data)
        else { return StoredSettings() }
        return settings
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
