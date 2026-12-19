#!/usr/bin/env swift
// Draws the 1200x630 Open Graph / social preview image for the landing page.
// Usage: swift tools/make-og.swift build/Omap.iconset/icon_512x512.png site/public/og.jpg

import AppKit
import CoreGraphics
import Foundation

let args = CommandLine.arguments
guard args.count >= 3 else {
    fputs("usage: make-og.swift <icon.png> <out.png>\n", stderr)
    exit(1)
}
let iconURL = URL(fileURLWithPath: args[1])
let outURL = URL(fileURLWithPath: args[2])
guard let icon = NSImage(contentsOf: iconURL) else {
    fputs("could not load icon at \(iconURL.path)\n", stderr)
    exit(1)
}

let width = 1200
let height = 630
guard let rep = NSBitmapImageRep(bitmapDataPlanes: nil,
                                 pixelsWide: width,
                                 pixelsHigh: height,
                                 bitsPerSample: 8,
                                 samplesPerPixel: 4,
                                 hasAlpha: true,
                                 isPlanar: false,
                                 colorSpaceName: .deviceRGB,
                                 bytesPerRow: 0,
                                 bitsPerPixel: 0) else { exit(1) }
rep.size = NSSize(width: width, height: height)
guard let ctx = NSGraphicsContext(bitmapImageRep: rep) else { exit(1) }
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = ctx
let cg = ctx.cgContext

func color(_ r: CGFloat, _ g: CGFloat, _ b: CGFloat, _ a: CGFloat = 1) -> CGColor {
    return NSColor(calibratedRed: r, green: g, blue: b, alpha: a).cgColor
}

// Background gradient.
let space = CGColorSpaceCreateDeviceRGB()
if let gradient = CGGradient(colorsSpace: space,
                             colors: [color(0.035, 0.06, 0.145), color(0.03, 0.16, 0.42)] as CFArray,
                             locations: [0.0, 1.0]) {
    cg.drawLinearGradient(gradient,
                          start: CGPoint(x: 0, y: CGFloat(height)),
                          end: CGPoint(x: CGFloat(width), y: 0),
                          options: [])
}

// Soft glows behind the content.
func glow(center: CGPoint, radius: CGFloat, rgba: CGColor) {
    if let g = CGGradient(colorsSpace: space, colors: [rgba, color(0, 0, 0, 0)] as CFArray, locations: [0, 1]) {
        cg.drawRadialGradient(g, startCenter: center, startRadius: 0, endCenter: center, endRadius: radius, options: [])
    }
}
glow(center: CGPoint(x: 190, y: 420), radius: 420, rgba: color(0.10, 0.45, 1.0, 0.42))
glow(center: CGPoint(x: 1040, y: 120), radius: 460, rgba: color(0.45, 0.32, 0.98, 0.34))

// Icon with a soft shadow.
let iconSize: CGFloat = 196
let iconRect = NSRect(x: 86, y: 630 - 214 - iconSize, width: iconSize, height: iconSize)
NSGraphicsContext.saveGraphicsState()
let shadow = NSShadow()
shadow.shadowOffset = NSSize(width: 0, height: -14)
shadow.shadowBlurRadius = 36
shadow.shadowColor = NSColor(calibratedRed: 0, green: 0.05, blue: 0.2, alpha: 0.55)
shadow.set()
icon.draw(in: iconRect, from: .zero, operation: .sourceOver, fraction: 1.0)
NSGraphicsContext.restoreGraphicsState()

// Small label chip.
func drawChip(_ text: String, x: CGFloat, top: CGFloat) {
    let attrs: [NSAttributedString.Key: Any] = [
        .font: NSFont.systemFont(ofSize: 17, weight: .semibold),
        .foregroundColor: NSColor(calibratedRed: 0.62, green: 0.82, blue: 1.0, alpha: 1.0),
        .kern: 1.6,
    ]
    let str = NSAttributedString(string: text, attributes: attrs)
    let size = str.size()
    let padX: CGFloat = 16
    let padY: CGFloat = 10
    let rect = NSRect(x: x, y: CGFloat(height) - top - size.height - padY * 2, width: size.width + padX * 2, height: size.height + padY * 2)
    let path = NSBezierPath(roundedRect: rect, xRadius: rect.height / 2, yRadius: rect.height / 2)
    NSColor(calibratedRed: 0.36, green: 0.62, blue: 1.0, alpha: 0.18).setFill()
    path.fill()
    str.draw(at: NSPoint(x: rect.minX + padX, y: rect.minY + padY))
}

drawChip("FREE MACOS DISK SPACE ANALYZER", x: 322, top: 150)

func drawText(_ text: String, x: CGFloat, top: CGFloat, font: NSFont, textColor: NSColor, kern: CGFloat = 0) {
    let attrs: [NSAttributedString.Key: Any] = [
        .font: font,
        .foregroundColor: textColor,
        .kern: kern,
    ]
    let str = NSAttributedString(string: text, attributes: attrs)
    let size = str.size()
    str.draw(at: NSPoint(x: x, y: CGFloat(height) - top - size.height))
}

drawText("Omap", x: 320, top: 206, font: NSFont.systemFont(ofSize: 112, weight: .bold), textColor: .white, kern: -2.5)
drawText("See where your disk space went.",
         x: 324, top: 342,
         font: NSFont.systemFont(ofSize: 36, weight: .medium),
         textColor: NSColor(calibratedRed: 0.92, green: 0.95, blue: 1.0, alpha: 0.95))
drawText("Folder tree, sortable list and colour-coded map in one tiny native app.",
         x: 324, top: 410,
         font: NSFont.systemFont(ofSize: 23, weight: .regular),
         textColor: NSColor(calibratedRed: 0.72, green: 0.80, blue: 0.95, alpha: 0.92))
drawText("macOS 10.11+   ·   Universal: Intel + Apple silicon   ·   Free and open source",
         x: 324, top: 474,
         font: NSFont.systemFont(ofSize: 19, weight: .regular),
         textColor: NSColor(calibratedRed: 0.55, green: 0.68, blue: 0.9, alpha: 0.9))

NSGraphicsContext.restoreGraphicsState()
guard let data = rep.representation(using: .jpeg, properties: [.compressionFactor: 0.88]) else { exit(1) }
try data.write(to: outURL)
print("wrote \(outURL.path)")
