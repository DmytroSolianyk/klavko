// Draws the Klavko app icon and writes macos/Resources/AppIcon.icns.
// Usage: swift scripts/make-icon.swift   (needs only Command Line Tools)
//
// The icon is a keycap showing the same physical key in two layouts:
// "A" (English) and "Ф" (Ukrainian) — the mix-up Klavko fixes.
import AppKit

func color(_ hex: UInt32, _ alpha: CGFloat = 1) -> NSColor {
    NSColor(
        srgbRed: CGFloat((hex >> 16) & 0xFF) / 255,
        green: CGFloat((hex >> 8) & 0xFF) / 255,
        blue: CGFloat(hex & 0xFF) / 255,
        alpha: alpha)
}

func drawIcon(size: Int) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size,
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    rep.size = NSSize(width: size, height: size)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let s = CGFloat(size) / 1024  // design grid is 1024×1024

    // Background tile (Apple's grid: 824×824 at (100,100), radius ≈ 185).
    let tile = NSRect(x: 100 * s, y: 100 * s, width: 824 * s, height: 824 * s)
    let tilePath = NSBezierPath(roundedRect: tile, xRadius: 185 * s, yRadius: 185 * s)
    NSGraphicsContext.saveGraphicsState()
    let shadow = NSShadow()
    shadow.shadowColor = color(0x000000, 0.30)
    shadow.shadowOffset = NSSize(width: 0, height: -10 * s)
    shadow.shadowBlurRadius = 24 * s
    shadow.set()
    color(0x2456D6).setFill()
    tilePath.fill()
    NSGraphicsContext.restoreGraphicsState()
    NSGradient(starting: color(0x3B7BFF), ending: color(0x1C3FA8))!
        .draw(in: tilePath, angle: -90)

    // Keycap: a darker base with a lighter top face.
    let cap = NSRect(x: 252 * s, y: 236 * s, width: 520 * s, height: 540 * s)
    let base = NSBezierPath(roundedRect: cap, xRadius: 96 * s, yRadius: 96 * s)
    NSGraphicsContext.saveGraphicsState()
    let capShadow = NSShadow()
    capShadow.shadowColor = color(0x0B1E5B, 0.45)
    capShadow.shadowOffset = NSSize(width: 0, height: -14 * s)
    capShadow.shadowBlurRadius = 30 * s
    capShadow.set()
    color(0xC9D6F2).setFill()
    base.fill()
    NSGraphicsContext.restoreGraphicsState()
    let face = NSRect(x: 286 * s, y: 300 * s, width: 452 * s, height: 446 * s)
    let facePath = NSBezierPath(roundedRect: face, xRadius: 72 * s, yRadius: 72 * s)
    NSGradient(starting: color(0xFFFFFF), ending: color(0xE8EEFB))!
        .draw(in: facePath, angle: -90)

    // Legends: "A" top-left, "Ф" bottom-right.
    func legend(_ text: String, _ point: NSPoint, _ fontSize: CGFloat, _ hex: UInt32) {
        let attrs: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: fontSize * s, weight: .bold),
            .foregroundColor: color(hex),
        ]
        let str = NSAttributedString(string: text, attributes: attrs)
        let b = str.size()
        str.draw(at: NSPoint(x: point.x * s - b.width / 2, y: point.y * s - b.height / 2))
    }
    legend("A", NSPoint(x: 420, y: 600), 230, 0x1C3FA8)
    legend("Ф", NSPoint(x: 606, y: 432), 230, 0xF2B705)

    NSGraphicsContext.restoreGraphicsState()
    return rep
}

let root = URL(fileURLWithPath: CommandLine.arguments[0])
    .deletingLastPathComponent().deletingLastPathComponent()
let iconset = FileManager.default.temporaryDirectory
    .appendingPathComponent("AppIcon-\(getpid()).iconset")
try? FileManager.default.removeItem(at: iconset)
try FileManager.default.createDirectory(at: iconset, withIntermediateDirectories: true)

for base in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let name = scale == 1 ? "icon_\(base)x\(base).png" : "icon_\(base)x\(base)@2x.png"
        let png = drawIcon(size: base * scale).representation(using: .png, properties: [:])!
        try png.write(to: iconset.appendingPathComponent(name))
    }
}

let out = root.appendingPathComponent("macos/Resources/AppIcon.icns")
let p = Process()
p.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
p.arguments = ["-c", "icns", iconset.path, "-o", out.path]
try p.run()
p.waitUntilExit()
try? FileManager.default.removeItem(at: iconset)
guard p.terminationStatus == 0 else { fatalError("iconutil failed") }
print("Wrote \(out.path)")
