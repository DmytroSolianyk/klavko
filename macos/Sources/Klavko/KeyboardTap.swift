import CoreGraphics
import Foundation

/// Marks events Klavko posts itself, so the tap lets them through untouched.
let klavkoEventMarker: Int64 = 0x4B4C_4156 // "KLAV"

/// A global keyboard + mouse event tap on the main run loop.
/// `handler` returns `true` to swallow the event.
final class KeyboardTap {
    typealias Handler = (CGEventType, CGEvent) -> Bool

    private var port: CFMachPort?
    private var source: CFRunLoopSource?
    private let handler: Handler

    init(handler: @escaping Handler) {
        self.handler = handler
    }

    var isRunning: Bool { port.map { CGEvent.tapIsEnabled(tap: $0) } ?? false }

    /// Fails without the Accessibility permission.
    @discardableResult
    func start() -> Bool {
        if port != nil { return true }
        let types: [CGEventType] = [.keyDown, .flagsChanged, .leftMouseDown, .rightMouseDown, .otherMouseDown]
        let mask = types.reduce(CGEventMask(0)) { $0 | (1 << $1.rawValue) }
        guard let port = CGEvent.tapCreate(
            tap: .cgSessionEventTap,
            place: .headInsertEventTap,
            options: .defaultTap,
            eventsOfInterest: mask,
            callback: { _, type, event, info in
                guard let info else { return Unmanaged.passUnretained(event) }
                let tap = Unmanaged<KeyboardTap>.fromOpaque(info).takeUnretainedValue()
                return tap.handle(type, event)
            },
            userInfo: Unmanaged.passUnretained(self).toOpaque()
        ) else { return false }
        let source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, port, 0)
        CFRunLoopAddSource(CFRunLoopGetMain(), source, .commonModes)
        CGEvent.tapEnable(tap: port, enable: true)
        self.port = port
        self.source = source
        return true
    }

    func stop() {
        if let port { CGEvent.tapEnable(tap: port, enable: false) }
        if let source { CFRunLoopRemoveSource(CFRunLoopGetMain(), source, .commonModes) }
        port = nil
        source = nil
    }

    private func handle(_ type: CGEventType, _ event: CGEvent) -> Unmanaged<CGEvent>? {
        // macOS disables a tap that is too slow; turn it back on.
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            if let port { CGEvent.tapEnable(tap: port, enable: true) }
            return Unmanaged.passUnretained(event)
        }
        if event.getIntegerValueField(.eventSourceUserData) == klavkoEventMarker {
            return Unmanaged.passUnretained(event)
        }
        return handler(type, event) ? nil : Unmanaged.passUnretained(event)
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
        let others: CGEventFlags = [.maskShift, .maskControl, .maskAlternate, .maskCommand]
        let onlyThis = flags.intersection(others) == flag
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
