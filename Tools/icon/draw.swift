// Draws the app icon's layers:  swiftc Tools/icon/draw.swift -o build/draw-icon && build/draw-icon
// (Apps/MacLynx/Resources/AppIcon.icon/icon.json puts them together.)
import AppKit

let out = URL(fileURLWithPath: "Apps/MacLynx/Resources/AppIcon.icon/Assets")
let size = 1024.0
func layer(_ name: String, _ draw: (CGContext) -> Void) {
    let c = CGContext(data: nil, width: Int(size), height: Int(size), bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    draw(c)
    try! NSBitmapImageRep(cgImage: c.makeImage()!).representation(using: .png, properties: [:])!.write(to: out.appendingPathComponent(name + ".png"))
}
func colour(_ r: Double, _ g: Double, _ b: Double, _ a: Double = 1) -> CGColor { CGColor(srgbRed: r, green: g, blue: b, alpha: a) }
func circle(_ c: CGContext, _ p: CGPoint, _ r: Double) { c.addEllipse(in: CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2)) }
func rounded(_ c: CGContext, _ r: CGRect, _ k: Double) { c.addPath(CGPath(roundedRect: r, cornerWidth: k, cornerHeight: k, transform: nil)) }
func shade(_ c: CGContext, _ a: CGColor, _ b: CGColor, from: CGPoint, to: CGPoint) {
    c.drawLinearGradient(CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB)!, colors: [a, b] as CFArray, locations: [0, 1])!, start: from, end: to, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
}

func ring(_ c: CGContext, _ p: CGPoint, _ r: Double, _ thick: Double, _ a: CGColor, _ b: CGColor) {
    c.saveGState()
    circle(c, p, r); circle(c, p, r - thick); c.clip(using: .evenOdd)
    shade(c, a, b, from: CGPoint(x: p.x, y: p.y + r), to: CGPoint(x: p.x, y: p.y - r))
    c.restoreGState()
}

// Three rings going away, and a low sun in the last of them.
layer("far") { c in
    ring(c, CGPoint(x: 640, y: 655), 176, 30, colour(0.80, 0.50, 0.18), colour(0.52, 0.27, 0.12))
    ring(c, CGPoint(x: 668, y: 672), 96, 19, colour(0.62, 0.38, 0.17), colour(0.42, 0.23, 0.13))
    c.saveGState(); circle(c, CGPoint(x: 680, y: 678), 46); c.clip()
    shade(c, colour(1, 0.90, 0.62), colour(0.98, 0.62, 0.22), from: CGPoint(x: 0, y: 724), to: CGPoint(x: 0, y: 632))
    c.restoreGState()
}

// The nearest, that it's going through: a band of light, brighter along the inside.
layer("ring") { c in
    let p = CGPoint(x: 512, y: 512)
    ring(c, p, 392, 76, colour(1, 0.78, 0.30), colour(0.86, 0.42, 0.10))
    ring(c, p, 330, 14, colour(1, 0.95, 0.76), colour(1, 0.74, 0.34))
    // Its lamps
    for i in 0..<8 {
        let a = Double(i) * .pi / 4 + .pi / 8
        c.setFillColor(colour(1, 0.97, 0.86)); circle(c, CGPoint(x: p.x + cos(a) * 356, y: p.y + sin(a) * 356), 17); c.fillPath()
    }
}

// A glider, from behind, leaning into it.
layer("glider") { c in
    c.translateBy(x: 470, y: 420); c.rotate(by: 0.26)
    let wing = CGMutablePath()
    wing.move(to: CGPoint(x: -400, y: 66))
    wing.addCurve(to: CGPoint(x: 0, y: 34), control1: CGPoint(x: -260, y: 44), control2: CGPoint(x: -120, y: 38))
    wing.addCurve(to: CGPoint(x: 400, y: 66), control1: CGPoint(x: 120, y: 38), control2: CGPoint(x: 260, y: 44))
    wing.addCurve(to: CGPoint(x: 0, y: -26), control1: CGPoint(x: 262, y: 0), control2: CGPoint(x: 130, y: -24))
    wing.addCurve(to: CGPoint(x: -400, y: 66), control1: CGPoint(x: -130, y: -24), control2: CGPoint(x: -262, y: 0))
    c.saveGState(); c.addPath(wing); c.clip()
    shade(c, colour(1, 1, 1), colour(0.70, 0.74, 0.80), from: CGPoint(x: 0, y: 66), to: CGPoint(x: 0, y: -30))
    // (Its tips are painted.)
    c.setFillColor(colour(0.93, 0.36, 0.14)); c.fill([CGRect(x: -400, y: -40, width: 92, height: 120), CGRect(x: 308, y: -40, width: 92, height: 120)])
    c.restoreGState()
    // The fin, the tail across it, and the body in front
    c.setFillColor(colour(0.86, 0.89, 0.94)); c.addPath(CGPath(roundedRect: CGRect(x: -13, y: 20, width: 26, height: 172), cornerWidth: 13, cornerHeight: 13, transform: nil)); c.fillPath()
    c.setFillColor(colour(0.97, 0.98, 1)); c.addPath(CGPath(roundedRect: CGRect(x: -98, y: 172, width: 196, height: 26), cornerWidth: 13, cornerHeight: 13, transform: nil)); c.fillPath()
    let body = CGRect(x: -56, y: -74, width: 112, height: 130)
    c.saveGState(); c.addEllipse(in: body); c.clip()
    shade(c, colour(0.99, 0.99, 1), colour(0.55, 0.59, 0.66), from: CGPoint(x: 0, y: 56), to: CGPoint(x: 0, y: -74))
    c.restoreGState()
}
