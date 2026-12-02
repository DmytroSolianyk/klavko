import Carbon
import Foundation

/// A keyboard layout enabled in System Settings that Klavko understands.
struct SystemLayout {
    /// TIS input source id, e.g. "com.apple.keylayout.Ukrainian-PC". Also the engine's layout id.
    let id: String
    let name: String
    let lang: Lang
    let spec: LayoutSpec

    var shortName: String {
        switch lang {
        case .en: return "EN"
        case .uk: return "UA"
        case .ru: return "RU"
        }
    }
}

/// Text Input Sources (TIS): the system's keyboard layouts.
enum InputSources {
    private static func property<T>(_ source: TISInputSource, _ key: CFString) -> T? {
        guard let ptr = TISGetInputSourceProperty(source, key) else { return nil }
        return Unmanaged<AnyObject>.fromOpaque(ptr).takeUnretainedValue() as? T
    }

    private static func enabledSources() -> [TISInputSource] {
        let filter = [kTISPropertyInputSourceType as String: kTISTypeKeyboardLayout as String] as CFDictionary
        guard let list = TISCreateInputSourceList(filter, false)?.takeRetainedValue() as? [TISInputSource] else {
            return []
        }
        return list
    }

    private static func lang(of source: TISInputSource) -> Lang? {
        let languages: [String] = property(source, kTISPropertyInputSourceLanguages) ?? []
        switch languages.first {
        case "en": return .en
        case "uk": return .uk
        case "ru": return .ru
        default: return nil
        }
    }

    /// Enabled layouts in languages the engine supports (EN, UK, RU), with
    /// their character tables read from the system.
    static func enabledLayouts() -> [SystemLayout] {
        enabledSources().compactMap { source in
            guard let id: String = property(source, kTISPropertyInputSourceID),
                  let lang = lang(of: source),
                  let entries = keyTable(of: source), !entries.isEmpty
            else { return nil }
            let name: String = property(source, kTISPropertyLocalizedName) ?? id
            return SystemLayout(id: id, name: name, lang: lang,
                                spec: LayoutSpec(id: id, lang: lang, entries: entries))
        }
    }

    /// Characters each key types without and with Shift, via UCKeyTranslate.
    private static func keyTable(of source: TISInputSource) -> [KeyEntry]? {
        guard let data: Data = property(source, kTISPropertyUnicodeKeyLayoutData) else { return nil }
        return data.withUnsafeBytes { raw -> [KeyEntry] in
            guard let layout = raw.baseAddress?.assumingMemoryBound(to: UCKeyboardLayout.self) else { return [] }
            func char(_ keyCode: CGKeyCode, shift: Bool) -> String? {
                var deadKeys: UInt32 = 0
                var length = 0
                var chars = [UniChar](repeating: 0, count: 4)
                let modifiers: UInt32 = shift ? UInt32((shiftKey >> 8) & 0xFF) : 0
                let status = UCKeyTranslate(layout, keyCode, UInt16(kUCKeyActionDown), modifiers,
                                            UInt32(LMGetKbdType()), OptionBits(kUCKeyTranslateNoDeadKeysMask),
                                            &deadKeys, chars.count, &length, &chars)
                guard status == noErr, length > 0 else { return nil }
                let s = String(utf16CodeUnits: chars, count: length)
                return s.count == 1 && !(s.unicodeScalars.first?.properties.isWhitespace ?? true) ? s : nil
            }
            return characterKeyCodes.compactMap { keyCode, code in
                guard let normal = char(keyCode, shift: false), let shifted = char(keyCode, shift: true) else {
                    return nil
                }
                return KeyEntry(code: code, normal: normal, shifted: shifted)
            }
        }
    }

    /// Id of the active keyboard input source.
    static func currentID() -> String? {
        guard let source = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue() else { return nil }
        return property(source, kTISPropertyInputSourceID)
    }

    /// Activates the enabled layout with this id.
    static func select(id: String) {
        if let source = enabledSources().first(where: { property($0, kTISPropertyInputSourceID) == id }) {
            TISSelectInputSource(source)
        }
    }

    static let selectedChanged = Notification.Name(kTISNotifySelectedKeyboardInputSourceChanged as String)
    static let enabledChanged = Notification.Name(kTISNotifyEnabledKeyboardInputSourcesChanged as String)
}

/// Layout-change notifications, delivered immediately even though a menu bar
/// app is never active (AppKit suspends distributed notifications otherwise).
final class LayoutObserver: NSObject {
    var onSelectedChanged: (() -> Void)?
    var onEnabledChanged: (() -> Void)?

    func start() {
        let dnc = DistributedNotificationCenter.default()
        dnc.addObserver(self, selector: #selector(selectedChanged), name: InputSources.selectedChanged,
                        object: nil, suspensionBehavior: .deliverImmediately)
        dnc.addObserver(self, selector: #selector(enabledChanged), name: InputSources.enabledChanged,
                        object: nil, suspensionBehavior: .deliverImmediately)
    }

    @objc private func selectedChanged() {
        DispatchQueue.main.async { self.onSelectedChanged?() }
    }

    @objc private func enabledChanged() {
        DispatchQueue.main.async { self.onEnabledChanged?() }
    }
}
