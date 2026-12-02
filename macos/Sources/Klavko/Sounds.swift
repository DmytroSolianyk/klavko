import AppKit

/// Short feedback sounds, from the system sound set (no bundled audio).
enum Sounds {
    enum Kind {
        /// A word was converted (automatically, by hotkey or a selection).
        case converted
        /// A correction was undone with Backspace.
        case undone
    }

    private static let converted = sound("Tink", volume: 0.35)
    private static let undone = sound("Pop", volume: 0.3)

    private static func sound(_ name: String, volume: Float) -> NSSound? {
        let s = NSSound(named: NSSound.Name(name))
        s?.volume = volume
        return s
    }

    static func play(_ kind: Kind) {
        let s = kind == .converted ? converted : undone
        s?.stop()
        s?.play()
    }
}
