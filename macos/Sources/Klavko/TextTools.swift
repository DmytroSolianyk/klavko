import AppKit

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
