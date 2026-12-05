import AppKit
import ApplicationServices

/// Where the text cursor is, read through the Accessibility API.
/// Many apps (most native ones) report it; others (some Electron apps) do not.
@MainActor
enum Caret {
    /// The text cursor in AppKit screen coordinates (origin bottom-left), if the app reports it.
    static func rect() -> NSRect? {
        let system = AXUIElementCreateSystemWide()
        AXUIElementSetMessagingTimeout(system, 0.1)
        var focused: CFTypeRef?
        guard AXUIElementCopyAttributeValue(system, kAXFocusedUIElementAttribute as CFString, &focused) == .success,
              let focused, CFGetTypeID(focused) == AXUIElementGetTypeID()
        else { return nil }
        let element = focused as! AXUIElement // swiftlint:disable:this force_cast
        var range: CFTypeRef?
        guard AXUIElementCopyAttributeValue(element, kAXSelectedTextRangeAttribute as CFString, &range) == .success,
              let range
        else { return nil }
        var bounds: CFTypeRef?
        guard AXUIElementCopyParameterizedAttributeValue(element, kAXBoundsForRangeParameterizedAttribute as CFString,
                                                         range, &bounds) == .success,
              let bounds, CFGetTypeID(bounds) == AXValueGetTypeID()
        else { return nil }
        var rect = CGRect.zero
        guard AXValueGetValue(bounds as! AXValue, .cgRect, &rect), // swiftlint:disable:this force_cast
              rect.height > 0
        else { return nil }
        // Accessibility uses top-left origin on the primary screen; AppKit uses bottom-left.
        guard let primary = NSScreen.screens.first else { return nil }
        return NSRect(x: rect.minX, y: primary.frame.maxY - rect.maxY, width: rect.width, height: rect.height)
    }

    /// Top-left point for a menu: just below the text cursor, or at the mouse pointer.
    static func menuPoint() -> NSPoint {
        guard let r = rect() else { return NSEvent.mouseLocation }
        return NSPoint(x: r.minX, y: r.minY - 4)
    }
}

/// A small label with the layout name that appears under the text cursor
/// (or the mouse pointer) for a moment when the layout changes.
@MainActor
final class LayoutIndicator {
    private var panel: NSPanel?
    private var label: NSTextField?
    private var hideWork: DispatchWorkItem?

    func show(_ text: String) {
        let panel = self.panel ?? makePanel()
        label?.stringValue = text
        label?.sizeToFit()
        let size = NSSize(width: (label?.frame.width ?? 20) + 12, height: 20)
        let origin: NSPoint
        if let caret = Caret.rect() {
            origin = NSPoint(x: caret.minX, y: caret.minY - size.height - 4)
        } else {
            let mouse = NSEvent.mouseLocation
            origin = NSPoint(x: mouse.x + 12, y: mouse.y - size.height - 12)
        }
        panel.setFrame(NSRect(origin: origin, size: size), display: true)
        label?.frame = NSRect(x: 6, y: 2, width: size.width - 12, height: 16)
        panel.alphaValue = 1
        panel.orderFrontRegardless()
        hideWork?.cancel()
        let work = DispatchWorkItem { [weak panel] in
            NSAnimationContext.runAnimationGroup({ $0.duration = 0.25; panel?.animator().alphaValue = 0 }) {
                MainActor.assumeIsolated { panel?.orderOut(nil) }
            }
        }
        hideWork = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.8, execute: work)
    }

    private func makePanel() -> NSPanel {
        let panel = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel],
                            backing: .buffered, defer: true)
        panel.level = .popUpMenu
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.ignoresMouseEvents = true
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]
        let background = NSVisualEffectView()
        background.material = .hudWindow
        background.state = .active
        background.wantsLayer = true
        background.layer?.cornerRadius = 5
        let label = NSTextField(labelWithString: "")
        label.font = .systemFont(ofSize: 11, weight: .semibold)
        label.alignment = .center
        background.addSubview(label)
        panel.contentView = background
        self.panel = panel
        self.label = label
        return panel
    }
}
