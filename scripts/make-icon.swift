// Draws the Klavko app icon and writes macos/Resources/AppIcon.icns and
// windows/klavko.ico.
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

// zoom > 1 enlarges the drawing around the centre: Windows icons fill more of
// their square than macOS ones, which keep Apple's margin.
func drawIcon(size: Int, zoom: CGFloat = 1) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size,
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    rep.size = NSSize(width: size, height: size)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let s = CGFloat(size) / 1024  // design grid is 1024×1024
    if zoom != 1 {
        let t = NSAffineTransform()
        let c = CGFloat(size) / 2
        t.translateX(by: c, yBy: c)
        t.scale(by: zoom)
        t.translateX(by: -c, yBy: -c)
        t.concat()
    }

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

// Windows icon entry: a 32-bit DIB (XOR image twice the height, bottom-up BGRA
// with straight alpha, then a 1-bit AND mask) — the format every Windows API
// reads. 256×256 goes in as PNG, as Windows expects.
func dib(_ rep: NSBitmapImageRep) -> Data {
    let w = rep.pixelsWide, h = rep.pixelsHigh
    var d = Data()
    func u32(_ v: UInt32) { withUnsafeBytes(of: v.littleEndian) { d.append(contentsOf: $0) } }
    func u16(_ v: UInt16) { withUnsafeBytes(of: v.littleEndian) { d.append(contentsOf: $0) } }
    let maskRow = ((w + 31) / 32) * 4
    u32(40); u32(UInt32(w)); u32(UInt32(h * 2)); u16(1); u16(32); u32(0)
    u32(UInt32(w * h * 4 + maskRow * h)); u32(0); u32(0); u32(0); u32(0)
    let px = rep.bitmapData!, row = rep.bytesPerRow
    var mask = [UInt8](repeating: 0, count: maskRow * h)
    for y in (0..<h).reversed() {
        let out = h - 1 - y
        for x in 0..<w {
            let p = px + y * row + x * 4
            let a = Int(p[3])
            func straight(_ c: UInt8) -> UInt8 {
                a == 0 ? 0 : UInt8(min(255, (Int(c) * 255 + a / 2) / a))
            }
            d.append(contentsOf: [straight(p[2]), straight(p[1]), straight(p[0]), UInt8(a)])
            if a == 0 { mask[out * maskRow + x / 8] |= 0x80 >> UInt8(x % 8) }
        }
    }
    d.append(contentsOf: mask)
    return d
}

func writeIco(to url: URL) throws {
    let sizes = [16, 20, 24, 32, 40, 48, 64, 256]
    let images = sizes.map { size -> Data in
        let rep = drawIcon(size: size, zoom: 1.16)
        return size == 256 ? rep.representation(using: .png, properties: [:])! : dib(rep)
    }
    var d = Data()
    func u32(_ v: UInt32) { withUnsafeBytes(of: v.littleEndian) { d.append(contentsOf: $0) } }
    func u16(_ v: UInt16) { withUnsafeBytes(of: v.littleEndian) { d.append(contentsOf: $0) } }
    u16(0); u16(1); u16(UInt16(sizes.count))
    var offset = 6 + 16 * sizes.count
    for (size, image) in zip(sizes, images) {
        let side = UInt8(size == 256 ? 0 : size)
        d.append(contentsOf: [side, side, 0, 0])
        u16(1); u16(32); u32(UInt32(image.count)); u32(UInt32(offset))
        offset += image.count
    }
    images.forEach { d.append($0) }
    try d.write(to: url)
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

let ico = root.appendingPathComponent("windows/klavko.ico")
try writeIco(to: ico)
print("Wrote \(ico.path)")
