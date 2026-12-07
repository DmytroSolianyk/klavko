import AppKit
import CoreGraphics
import IOKit
import IOKit.hidsystem

/// Types into the frontmost app by posting synthetic key events.
enum TextOutput {
    private static let source: CGEventSource? = {
        let s = CGEventSource(stateID: .privateState)
        s?.userData = klavkoEventMarker
        return s
    }()

    private static func post(key: CGKeyCode, down: Bool, flags: CGEventFlags = []) {
        guard let e = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down) else { return }
        e.flags = flags
        e.post(tap: .cghidEventTap)
    }

    static func press(_ key: CGKeyCode, flags: CGEventFlags = []) {
        post(key: key, down: true, flags: flags)
        post(key: key, down: false, flags: flags)
    }

    static func backspace(_ count: Int) {
        for _ in 0..<count { press(CGKeyCode(VK.delete)) }
    }

    /// Types arbitrary text, independent of the active layout.
    static func type(_ text: String) {
        let units = Array(text.utf16)
        // CGEvent carries at most 20 UTF-16 units per event.
        for start in stride(from: 0, to: units.count, by: 20) {
            var chunk = Array(units[start..<min(start + 20, units.count)])
            for down in [true, false] {
                guard let e = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: down) else { continue }
                e.flags = []
                e.keyboardSetUnicodeString(stringLength: chunk.count, unicodeString: &chunk)
                e.post(tap: .cghidEventTap)
            }
        }
    }

    /// Executes an engine action: delete, type, switch layout, Caps Lock.
    static func perform(_ action: EngineAction) {
        backspace(Int(action.delete))
        type(action.insert)
        if let id = action.switchTo { InputSources.select(id: id) }
        if action.capsLockOff { setCapsLock(false) }
    }

    static func setCapsLock(_ on: Bool) {
        let service = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching(kIOHIDSystemClass))
        guard service != 0 else { return }
        defer { IOObjectRelease(service) }
        var connect: io_connect_t = 0
        guard IOServiceOpen(service, mach_task_self_, UInt32(kIOHIDParamConnectType), &connect) == KERN_SUCCESS else {
            return
        }
        IOHIDSetModifierLockState(connect, Int32(kIOHIDCapsLockState), on)
        IOServiceClose(connect)
    }
}

/// Works on the selected text in the frontmost app via the clipboard:
/// copy → transform → paste, then restores the user's clipboard.
@MainActor
enum Selection {
    /// What to do with the selected text.
    struct Replacement {
        var text: String
        /// Switch to this layout after pasting.
        var layoutID: String?
    }

    /// Replaces the selection with `transform(selection)`. `done(true)` if it was replaced.
    static func replace(_ transform: @escaping (String) -> Replacement?, done: @escaping (Bool) -> Void) {
        let pasteboard = NSPasteboard.general
        copy(pasteboard) { saved, text in
            guard let text, let result = transform(text), result.text != text else {
                restore(saved, to: pasteboard)
                done(false)
                return
            }
            pasteboard.clearContents()
            pasteboard.setString(result.text, forType: .string)
            TextOutput.press(VK.v, flags: .maskCommand)
            if let id = result.layoutID { InputSources.select(id: id) }
            // Give the app time to read the clipboard before restoring it.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                restore(saved, to: pasteboard)
                done(true)
            }
        }
    }

    /// Pastes `text` as plain text. With `restore`, the clipboard gets its previous
    /// content back afterwards; otherwise `text` stays on it.
    static func paste(_ text: String, restore: Bool, done: @escaping () -> Void) {
        let pasteboard = NSPasteboard.general
        let saved = restore ? snapshot(pasteboard) : []
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
        TextOutput.press(VK.v, flags: .maskCommand)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
            if restore { Selection.restore(saved, to: pasteboard) }
            done()
        }
    }

    /// Reads the selection without changing it; `nil` if nothing is selected.
    static func read(_ done: @escaping (String?) -> Void) {
        let pasteboard = NSPasteboard.general
        copy(pasteboard) { saved, text in
            restore(saved, to: pasteboard)
            done(text)
        }
    }

    /// Presses Cmd+C and hands over the saved clipboard and the copied text.
    private static func copy(_ pasteboard: NSPasteboard,
                             then: @escaping ([[NSPasteboard.PasteboardType: Data]], String?) -> Void) {
        let saved = snapshot(pasteboard)
        let before = pasteboard.changeCount
        TextOutput.press(VK.c, flags: .maskCommand)
        waitForChange(pasteboard, from: before, attempts: 10) { changed in
            let text = changed ? pasteboard.string(forType: .string) : nil
            then(saved, text.flatMap { $0.isEmpty ? nil : $0 })
        }
    }

    private static func waitForChange(_ pb: NSPasteboard, from count: Int, attempts: Int,
                                      then: @escaping (Bool) -> Void) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.03) {
            if pb.changeCount != count { then(true) }
            else if attempts <= 0 { then(false) }
            else { waitForChange(pb, from: count, attempts: attempts - 1, then: then) }
        }
    }

    private static func snapshot(_ pb: NSPasteboard) -> [[NSPasteboard.PasteboardType: Data]] {
        (pb.pasteboardItems ?? []).map { item in
            Dictionary(uniqueKeysWithValues: item.types.compactMap { t in item.data(forType: t).map { (t, $0) } })
        }
    }

    private static func restore(_ items: [[NSPasteboard.PasteboardType: Data]], to pb: NSPasteboard) {
        pb.clearContents()
        let restored = items.map { entries -> NSPasteboardItem in
            let item = NSPasteboardItem()
            for (type, data) in entries { item.setData(data, forType: type) }
            return item
        }
        if !restored.isEmpty { pb.writeObjects(restored) }
    }
}
