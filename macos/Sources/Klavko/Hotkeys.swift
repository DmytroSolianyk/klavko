import AppKit
import CoreGraphics

/// A hotkey: a modifier tapped twice (Shift Shift) or a key with modifiers (⌃⌥C).
struct Hotkey: Codable, Equatable, Hashable {
    enum Kind: String, Codable { case none, doubleTap, chord }

    var kind: Kind
    /// `CGEventFlags` raw value: the tapped modifier or the chord's modifiers.
    var modifiers: UInt64 = 0
    /// Virtual key code (chords only).
    var keyCode: Int64 = 0

    static let none = Hotkey(kind: .none)
    static let modifierMask: CGEventFlags = [.maskShift, .maskControl, .maskAlternate, .maskCommand]

    static func doubleTap(_ flag: CGEventFlags) -> Hotkey {
        Hotkey(kind: .doubleTap, modifiers: flag.rawValue)
    }

    static func chord(_ flags: CGEventFlags, _ keyCode: Int64) -> Hotkey {
        Hotkey(kind: .chord, modifiers: flags.intersection(modifierMask).rawValue, keyCode: keyCode)
    }

    var flags: CGEventFlags { CGEventFlags(rawValue: modifiers) }

    /// `⇧ ⇧`, `⌃⌥C`, or an empty string.
    var display: String {
        switch kind {
        case .none: return ""
        case .doubleTap: return "\(Self.symbols(flags)) \(Self.symbols(flags))"
        case .chord: return Self.symbols(flags) + Self.keyName(keyCode)
        }
    }

    private static func symbols(_ flags: CGEventFlags) -> String {
        var s = ""
        if flags.contains(.maskControl) { s += "⌃" }
        if flags.contains(.maskAlternate) { s += "⌥" }
        if flags.contains(.maskShift) { s += "⇧" }
        if flags.contains(.maskCommand) { s += "⌘" }
        return s
    }

    private static let specialKeys: [Int64: String] = [
        36: "↩", 48: "⇥", 49: "Space", 51: "⌫", 53: "⎋", 117: "⌦", 123: "←", 124: "→", 125: "↓", 126: "↑",
        122: "F1", 120: "F2", 99: "F3", 118: "F4", 96: "F5", 97: "F6", 98: "F7", 100: "F8",
        101: "F9", 109: "F10", 103: "F11", 111: "F12",
    ]

    private static let punctuation: [String: String] = [
        "Backquote": "`", "Minus": "-", "Equal": "=", "BracketLeft": "[", "BracketRight": "]",
        "Backslash": "\\", "Semicolon": ";", "Quote": "'", "Comma": ",", "Period": ".", "Slash": "/",
        "IntlBackslash": "§",
    ]

    /// Name of a key as printed on a US keyboard.
    static func keyName(_ keyCode: Int64) -> String {
        if let name = specialKeys[keyCode] { return name }
        guard let code = characterKeyCodes.first(where: { Int64($0.0) == keyCode })?.1 else { return "#\(keyCode)" }
        if code.hasPrefix("Key") || code.hasPrefix("Digit") {
            return String(code.suffix(1))
        }
        return punctuation[code] ?? code
    }
}

/// Everything a hotkey can do.
enum HotkeyAction: String, CaseIterable, Codable, Identifiable {
    case convertLastWord, convertSelection, clipboard, cycleCase, invertCase, transliterate, searchWeb, translate

    var id: String { rawValue }

    var title: String {
        switch self {
        case .convertLastWord: "Convert last word"
        case .convertSelection: "Convert selection"
        case .clipboard: "Clipboard history and paste options"
        case .cycleCase: "Change case: lower → Title → UPPER"
        case .invertCase: "iNVERT case"
        case .transliterate: "Transliterate (Київ ↔ Kyiv)"
        case .searchWeb: "Search in Google"
        case .translate: "Translate in Google Translate"
        }
    }

    var defaultHotkey: Hotkey {
        switch self {
        case .convertLastWord: .doubleTap(.maskShift)
        case .convertSelection: .doubleTap(.maskAlternate)
        case .clipboard: .chord([.maskControl, .maskAlternate], 9) // V
        case .cycleCase: .chord([.maskControl, .maskAlternate], 8) // C
        case .invertCase: .chord([.maskControl, .maskAlternate], 34) // I
        case .transliterate: .chord([.maskControl, .maskAlternate], 37) // L
        case .searchWeb: .chord([.maskControl, .maskAlternate], 5) // G
        case .translate: .chord([.maskControl, .maskAlternate], 17) // T
        }
    }

    /// Works on the selected text (shown under "On selected text" in the menu).
    var usesSelection: Bool {
        ![.convertLastWord, .clipboard].contains(self)
    }
}

/// Detects a modifier tapped twice quickly on its own (e.g. Shift, Shift).
struct DoubleTapDetector {
    let flag: CGEventFlags
    var window: TimeInterval = 0.35
    private var wasDown = false
    private var lastTap: TimeInterval = 0

    init(flag: CGEventFlags) {
        self.flag = flag
    }

    /// Any other key cancels a pending double tap.
    mutating func cancel() {
        lastTap = 0
    }

    /// Feed `flagsChanged` events; returns true on the second tap.
    mutating func feed(_ flags: CGEventFlags, at time: TimeInterval) -> Bool {
        let onlyThis = flags.intersection(Hotkey.modifierMask) == flag
        let isDown = flags.contains(flag)
        defer { wasDown = isDown }
        guard isDown, !wasDown else { return false }
        guard onlyThis else {
            lastTap = 0
            return false
        }
        if time - lastTap < window {
            lastTap = 0
            return true
        }
        lastTap = time
        return false
    }
}

/// Matches key events against the configured hotkeys.
struct HotkeyMatcher {
    private var detectors = [CGEventFlags.maskShift, .maskControl, .maskAlternate, .maskCommand]
        .map(DoubleTapDetector.init(flag:))

    /// `flagsChanged`: the modifiers tapped twice just now.
    mutating func doubleTaps(_ flags: CGEventFlags, at time: TimeInterval) -> [Hotkey] {
        detectors.indices.compactMap { i in
            detectors[i].feed(flags, at: time) ? .doubleTap(detectors[i].flag) : nil
        }
    }

    mutating func cancel() {
        for i in detectors.indices { detectors[i].cancel() }
    }

    /// `keyDown`: the chord this event forms (it may match no action).
    static func chord(_ event: CGEvent) -> Hotkey {
        .chord(event.flags, event.getIntegerValueField(.keyboardEventKeycode))
    }
}
