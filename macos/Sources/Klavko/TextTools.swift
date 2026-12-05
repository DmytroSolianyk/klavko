import AppKit

/// Control-Option hotkeys: the clipboard menu and tools for the selected text.
/// (A settings window with a key recorder comes in stage 7.)
enum TextTool: CaseIterable {
    case clipboard, cycleCase, invertCase, transliterate, searchWeb, translate

    /// Control-Option + this key (virtual key code).
    var keyCode: Int64 {
        switch self {
        case .clipboard: 9 // V
        case .cycleCase: 8 // C
        case .invertCase: 34 // I
        case .transliterate: 37 // L
        case .searchWeb: 5 // G
        case .translate: 17 // T
        }
    }

    var hint: String {
        switch self {
        case .clipboard: "⌃⌥V — clipboard history and paste options"
        case .cycleCase: "⌃⌥C — change case: lower → Title → UPPER"
        case .invertCase: "⌃⌥I — iNVERT case"
        case .transliterate: "⌃⌥L — transliterate (Київ ↔ Kyiv)"
        case .searchWeb: "⌃⌥G — search in Google"
        case .translate: "⌃⌥T — translate in Google Translate"
        }
    }

    /// The tool for a key press, if it is one of the hotkeys.
    static func matching(_ event: CGEvent) -> TextTool? {
        let mods = event.flags.intersection([.maskShift, .maskControl, .maskAlternate, .maskCommand])
        guard mods == [.maskControl, .maskAlternate] else { return nil }
        let code = event.getIntegerValueField(.keyboardEventKeycode)
        return allCases.first { $0.keyCode == code }
    }
}

/// Opens web searches for the selected text. Klavko itself sends nothing:
/// the default browser opens the page, and only on the user's hotkey.
enum WebSearch {
    static func google(_ text: String) -> URL? {
        url("https://www.google.com/search", ["q": text])
    }

    /// Cyrillic text is translated to English, anything else to Ukrainian.
    static func translate(_ text: String) -> URL? {
        let cyrillic = text.unicodeScalars.contains { (0x0400...0x04FF).contains($0.value) }
        return url("https://translate.google.com/",
                   ["sl": "auto", "tl": cyrillic ? "en" : "uk", "text": text, "op": "translate"])
    }

    static func open(_ url: URL?) {
        if let url { NSWorkspace.shared.open(url) }
    }

    private static func url(_ base: String, _ params: KeyValuePairs<String, String>) -> URL? {
        // `+` and `&` must be escaped too, or the query is read wrong.
        var allowed = CharacterSet.urlQueryAllowed
        allowed.remove(charactersIn: "+&=?#")
        let query = params.map { key, value in
            let text = String(value.trimmingCharacters(in: .whitespacesAndNewlines).prefix(1000))
            return "\(key)=\(text.addingPercentEncoding(withAllowedCharacters: allowed) ?? "")"
        }
        return URL(string: "\(base)?\(query.joined(separator: "&"))")
    }
}
