#!/usr/bin/env swift
// Draws the Omap app icon as an .iconset directory of PNGs.
// Usage: swift tools/make-icon.swift build/Omap.iconset

import AppKit
import CoreGraphics
import Foundation

let args = CommandLine.arguments
guard args.count >= 2 else {
    fputs("usage: make-icon.swift <out.iconset>\n", stderr)
    exit(1)
}
let outDir = URL(fileURLWithPath: args[1], isDirectory: true)
try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

func color(_ r: CGFloat, _ g: CGFloat, _ b: CGFloat, _ a: CGFloat = 1) -> CGColor {
    return NSColor(calibratedRed: r, green: g, blue: b, alpha: a).cgColor
}

func tile(_ rect: CGRect, radius: CGFloat, white: CGFloat, alpha: CGFloat, in cg: CGContext) {
    let path = CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
    cg.addPath(path)
    cg.setFillColor(color(white, white, white, alpha))
    cg.fillPath()
}

func renderIcon(pixelSize px: Int) -> Data? {
    guard let rep = NSBitmapImageRep(bitmapDataPlanes: nil,
                                     pixelsWide: px,
                                     pixelsHigh: px,
                                     bitsPerSample: 8,
                                     samplesPerPixel: 4,
                                     hasAlpha: true,
                                     isPlanar: false,
                                     colorSpaceName: .deviceRGB,
                                     bytesPerRow: 0,
                                     bitsPerPixel: 0) else { return nil }
    rep.size = NSSize(width: px, height: px)
    guard let ctx = NSGraphicsContext(bitmapImageRep: rep) else { return nil }
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = ctx
    let cg = ctx.cgContext
    cg.scaleBy(x: CGFloat(px) / 1024.0, y: CGFloat(px) / 1024.0)
    cg.setAllowsAntialiasing(true)
    cg.setShouldAntialias(true)

    // macOS-style squircle-ish tile with breathing room around it.
    let base = CGRect(x: 100, y: 100, width: 824, height: 824)
    let radius: CGFloat = 186
    let shape = CGPath(roundedRect: base, cornerWidth: radius, cornerHeight: radius, transform: nil)

    // Soft shadow under the tile.
    cg.saveGState()
    cg.setShadow(offset: CGSize(width: 0, height: -20), blur: 44, color: color(0.0, 0.10, 0.32, 0.32))
    cg.beginTransparencyLayer(auxiliaryInfo: nil)
    cg.addPath(shape)
    cg.setFillColor(color(0.05, 0.32, 0.92))
    cg.fillPath()
    cg.endTransparencyLayer()
    cg.restoreGState()

    // Blue gradient body.
    cg.saveGState()
    cg.addPath(shape)
    cg.clip()
    let space = CGColorSpaceCreateDeviceRGB()
    let gradientColors = [color(0.36, 0.68, 1.0), color(0.03, 0.30, 0.93)] as CFArray
    if let gradient = CGGradient(colorsSpace: space, colors: gradientColors, locations: [0.0, 1.0]) {
        cg.drawLinearGradient(gradient,
                              start: CGPoint(x: 512, y: 924),
                              end: CGPoint(x: 512, y: 100),
                              options: [])
    }
    // Inner highlight line.
    let inner = base.insetBy(dx: 12, dy: 12)
    cg.addPath(CGPath(roundedRect: inner, cornerWidth: radius - 12, cornerHeight: radius - 12, transform: nil))
    cg.setStrokeColor(color(1, 1, 1, 0.20))
    cg.setLineWidth(10)
    cg.strokePath()
    cg.restoreGState()

    // Treemap glyph: a big block plus a column of smaller blocks.
    let gx: CGFloat = 250
    let gy: CGFloat = 250
    let gw: CGFloat = 524
    let gh: CGFloat = 524
    let gap: CGFloat = 24
    let tileRadius: CGFloat = 32
    let leftWidth = (gw - gap) * 0.60
    let rightX = gx + leftWidth + gap
    let rightWidth = gw - leftWidth - gap

    tile(CGRect(x: gx, y: gy, width: leftWidth, height: gh), radius: tileRadius, white: 1.0, alpha: 0.96, in: cg)

    let topHeight = (gh - gap) * 0.56
    let topRect = CGRect(x: rightX, y: gy + gh - topHeight, width: rightWidth, height: topHeight)
    tile(topRect, radius: tileRadius, white: 1.0, alpha: 0.70, in: cg)

    let bottomY = gy
    let bottomHeight = gh - topHeight - gap
    let halfWidth = (rightWidth - gap) / 2
    let small = CGRect(x: rightX, y: bottomY, width: halfWidth, height: bottomHeight)
    tile(small, radius: tileRadius, white: 1.0, alpha: 0.38, in: cg)
    let tall = CGRect(x: rightX + halfWidth + gap, y: bottomY, width: halfWidth, height: bottomHeight)
    tile(tall, radius: tileRadius, white: 1.0, alpha: 0.86, in: cg)

    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])
}

let specs: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]

for (name, size) in specs {
    guard let data = renderIcon(pixelSize: size) else {
        fputs("failed to render \(name)\n", stderr)
        exit(1)
    }
    try data.write(to: outDir.appendingPathComponent(name))
}
print("wrote \(specs.count) icons to \(outDir.path)")
