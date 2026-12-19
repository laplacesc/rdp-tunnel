#!/usr/bin/env swift
import AppKit
import CoreGraphics
import Foundation

// Renders the Stitch-designed app icon (`design/app-icon.svg`, Stitch screen cd085bedc347484ba630f6af26c3c6b1)
// at every macOS iconset resolution and compiles `AppIcon.icns` via `iconutil`.

guard CommandLine.arguments.count >= 2 else {
    fputs("Usage: generate-macos-icon.swift <output.icns> | --windows-icons <output-dir>\n", stderr)
    exit(2)
}

let isWindowsMode = CommandLine.arguments[1] == "--windows-icons"
if isWindowsMode && CommandLine.arguments.count < 3 {
    fputs("Usage: generate-macos-icon.swift --windows-icons <output-dir>\n", stderr)
    exit(2)
}

let fm = FileManager.default

let colorSpace = CGColorSpaceCreateDeviceRGB()

func rgba(_ r: CGFloat, _ g: CGFloat, _ b: CGFloat, _ a: CGFloat = 1.0) -> CGColor {
    CGColor(colorSpace: colorSpace, components: [r / 255.0, g / 255.0, b / 255.0, a])!
}

func drawVerticalGradientRoundedRect(
    _ ctx: CGContext,
    rect: CGRect,
    radius: CGFloat,
    topColor: CGColor,
    bottomColor: CGColor,
    strokeColor: CGColor? = nil,
    strokeWidth: CGFloat = 0
) {
    let path = CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
    ctx.saveGState()
    ctx.addPath(path)
    ctx.clip()
    if let grad = CGGradient(
        colorsSpace: colorSpace,
        colors: [topColor, bottomColor] as CFArray,
        locations: [0.0, 1.0]
    ) {
        ctx.drawLinearGradient(
            grad,
            start: CGPoint(x: rect.midX, y: rect.minY),
            end: CGPoint(x: rect.midX, y: rect.maxY),
            options: []
        )
    }
    ctx.restoreGState()

    if let strokeColor, strokeWidth > 0 {
        ctx.saveGState()
        ctx.addPath(path)
        ctx.setStrokeColor(strokeColor)
        ctx.setLineWidth(strokeWidth)
        ctx.strokePath()
        ctx.restoreGState()
    }
}

func renderIcon(pixelSize: Int) -> Data? {
    let size = CGFloat(pixelSize)
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: pixelSize,
        pixelsHigh: pixelSize,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    ) else {
        return nil
    }

    NSGraphicsContext.saveGraphicsState()
    guard let nsCtx = NSGraphicsContext(bitmapImageRep: rep) else {
        return nil
    }
    NSGraphicsContext.current = nsCtx
    let ctx = nsCtx.cgContext
    ctx.setShouldAntialias(true)
    ctx.setAllowsAntialiasing(true)

    // Flip to top-left origin so all coordinates match `design/app-icon.svg` 1:1 (1024x1024).
    let scale = size / 1024.0
    ctx.translateBy(x: 0, y: size)
    ctx.scaleBy(x: scale, y: -scale)

    // Standard macOS squircle silhouette (824x824 centered, rx=185) with elevation shadow
    let cardRect = CGRect(x: 100, y: 100, width: 824, height: 824)
    let cardPath = CGPath(roundedRect: cardRect, cornerWidth: 185, cornerHeight: 185, transform: nil)
    ctx.saveGState()
    ctx.setShadow(
        offset: CGSize(width: 0, height: -24 * scale),
        blur: 56 * scale,
        color: rgba(0, 0, 0, 0.65)
    )
    ctx.addPath(cardPath)
    ctx.setFillColor(rgba(28, 28, 30, 1.0))
    ctx.fillPath()
    ctx.restoreGState()

    // Base graphite vertical gradient (#2c2c2e -> #1c1c1e)
    drawVerticalGradientRoundedRect(
        ctx,
        rect: cardRect,
        radius: 185,
        topColor: rgba(44, 44, 46),
        bottomColor: rgba(28, 28, 30)
    )

    // Top inner specular rim (gradient stroke fading from rgba(255,255,255,0.22) down to transparent)
    let rimRect = CGRect(x: 101, y: 101, width: 822, height: 822)
    let rimPath = CGPath(roundedRect: rimRect, cornerWidth: 184, cornerHeight: 184, transform: nil)
    ctx.saveGState()
    ctx.addPath(rimPath)
    ctx.setLineWidth(2.5)
    ctx.replacePathWithStrokedPath()
    ctx.clip()
    if let rimGrad = CGGradient(
        colorsSpace: colorSpace,
        colors: [
            rgba(255, 255, 255, 0.22),
            rgba(255, 255, 255, 0.05),
            rgba(255, 255, 255, 0.0),
        ] as CFArray,
        locations: [0.0, 0.25, 1.0]
    ) {
        ctx.drawLinearGradient(
            rimGrad,
            start: CGPoint(x: 512, y: 101),
            end: CGPoint(x: 512, y: 923),
            options: []
        )
    }
    ctx.restoreGState()

    // Concentric Rounded-Square Perspective Tunnel Arches
    // Outer Arch (Layer 1)
    drawVerticalGradientRoundedRect(
        ctx,
        rect: CGRect(x: 192, y: 192, width: 640, height: 640),
        radius: 136,
        topColor: rgba(58, 58, 60),
        bottomColor: rgba(36, 36, 38),
        strokeColor: rgba(255, 255, 255, 0.12),
        strokeWidth: 2
    )

    // Middle Arch (Layer 2)
    drawVerticalGradientRoundedRect(
        ctx,
        rect: CGRect(x: 268, y: 268, width: 488, height: 488),
        radius: 98,
        topColor: rgba(48, 48, 51),
        bottomColor: rgba(28, 28, 30),
        strokeColor: rgba(255, 255, 255, 0.10),
        strokeWidth: 2
    )

    // Inner Arch (Layer 3)
    drawVerticalGradientRoundedRect(
        ctx,
        rect: CGRect(x: 340, y: 340, width: 344, height: 344),
        radius: 68,
        topColor: rgba(38, 38, 41),
        bottomColor: rgba(20, 20, 22),
        strokeColor: rgba(255, 255, 255, 0.08),
        strokeWidth: 2
    )

    // Deep Obsidian Cavity (radial gradient #0d0d0f -> #141416 -> #1c1c1e)
    let cavityRect = CGRect(x: 404, y: 404, width: 216, height: 216)
    let cavityPath = CGPath(roundedRect: cavityRect, cornerWidth: 44, cornerHeight: 44, transform: nil)
    ctx.saveGState()
    ctx.addPath(cavityPath)
    ctx.clip()
    if let cavityGrad = CGGradient(
        colorsSpace: colorSpace,
        colors: [
            rgba(13, 13, 15),
            rgba(20, 20, 22),
            rgba(28, 28, 30),
        ] as CFArray,
        locations: [0.0, 0.70, 1.0]
    ) {
        ctx.drawRadialGradient(
            cavityGrad,
            startCenter: CGPoint(x: 512, y: 512),
            startRadius: 0,
            endCenter: CGPoint(x: 512, y: 512),
            endRadius: 120,
            options: [.drawsAfterEndLocation]
        )
    }
    ctx.restoreGState()
    ctx.saveGState()
    ctx.addPath(cavityPath)
    ctx.setStrokeColor(rgba(255, 255, 255, 0.06))
    ctx.setLineWidth(1.5)
    ctx.strokePath()
    ctx.restoreGState()

    // Ambient System Blue glow at center
    ctx.saveGState()
    if let blueGlow = CGGradient(
        colorsSpace: colorSpace,
        colors: [
            rgba(10, 132, 255, 0.35),
            rgba(10, 132, 255, 0.08),
            rgba(10, 132, 255, 0.0),
        ] as CFArray,
        locations: [0.0, 0.55, 1.0]
    ) {
        ctx.drawRadialGradient(
            blueGlow,
            startCenter: CGPoint(x: 512, y: 512),
            startRadius: 0,
            endCenter: CGPoint(x: 512, y: 512),
            endRadius: 220,
            options: []
        )
    }
    ctx.restoreGState()

    // Bold Luminous System Blue Precision Bidirectional Conduit Core
    // Outer soft halo
    let haloPath = CGPath(
        roundedRect: CGRect(x: 264, y: 476, width: 496, height: 72),
        cornerWidth: 36,
        cornerHeight: 36,
        transform: nil
    )
    ctx.saveGState()
    ctx.addPath(haloPath)
    ctx.setFillColor(rgba(10, 132, 255, 0.22))
    ctx.fillPath()
    ctx.restoreGState()

    // Core conduit bar (#0a84ff -> #409cff -> #0a84ff)
    let barRect = CGRect(x: 284, y: 488, width: 456, height: 48)
    let barPath = CGPath(roundedRect: barRect, cornerWidth: 24, cornerHeight: 24, transform: nil)
    ctx.saveGState()
    ctx.addPath(barPath)
    ctx.clip()
    if let beamGrad = CGGradient(
        colorsSpace: colorSpace,
        colors: [
            rgba(10, 132, 255),
            rgba(64, 156, 255),
            rgba(10, 132, 255),
        ] as CFArray,
        locations: [0.0, 0.5, 1.0]
    ) {
        ctx.drawLinearGradient(
            beamGrad,
            start: CGPoint(x: barRect.minX, y: barRect.midY),
            end: CGPoint(x: barRect.maxX, y: barRect.midY),
            options: []
        )
    }
    ctx.restoreGState()

    // Crisp top specular highlight on conduit bar
    let highlightPath = CGPath(
        roundedRect: CGRect(x: 308, y: 493, width: 408, height: 5),
        cornerWidth: 2.5,
        cornerHeight: 2.5,
        transform: nil
    )
    ctx.saveGState()
    ctx.addPath(highlightPath)
    ctx.setFillColor(rgba(255, 255, 255, 0.50))
    ctx.fillPath()
    ctx.restoreGState()

    // Bidirectional precision arrow heads
    ctx.saveGState()
    ctx.setStrokeColor(rgba(255, 255, 255, 1.0))
    ctx.setLineWidth(7)
    ctx.setLineCap(.round)
    ctx.setLineJoin(.round)
    ctx.move(to: CGPoint(x: 332, y: 496))
    ctx.addLine(to: CGPoint(x: 308, y: 512))
    ctx.addLine(to: CGPoint(x: 332, y: 528))
    ctx.move(to: CGPoint(x: 692, y: 496))
    ctx.addLine(to: CGPoint(x: 716, y: 512))
    ctx.addLine(to: CGPoint(x: 692, y: 528))
    ctx.strokePath()
    ctx.restoreGState()

    // Center encryption node divider
    ctx.saveGState()
    ctx.setFillColor(rgba(255, 255, 255, 0.95))
    ctx.fillEllipse(in: CGRect(x: 502, y: 502, width: 20, height: 20))
    ctx.restoreGState()

    // Crisp System Green Live Endpoint Status Dot at (748, 276)
    let dotCenter = CGPoint(x: 748, y: 276)
    ctx.saveGState()
    if let greenGlow = CGGradient(
        colorsSpace: colorSpace,
        colors: [
            rgba(48, 209, 88, 0.55),
            rgba(48, 209, 88, 0.0),
        ] as CFArray,
        locations: [0.0, 1.0]
    ) {
        ctx.drawRadialGradient(
            greenGlow,
            startCenter: dotCenter,
            startRadius: 0,
            endCenter: dotCenter,
            endRadius: 36,
            options: []
        )
    }
    let dotRect = CGRect(x: dotCenter.x - 18, y: dotCenter.y - 18, width: 36, height: 36)
    ctx.setFillColor(rgba(48, 209, 88, 1.0))
    ctx.fillEllipse(in: dotRect)
    ctx.setStrokeColor(rgba(28, 28, 30, 1.0))
    ctx.setLineWidth(5)
    ctx.strokeEllipse(in: dotRect)
    ctx.restoreGState()

    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])
}

func buildIcoData(sizes: [Int]) -> Data? {
    var images: [(size: Int, png: Data)] = []
    for s in sizes {
        guard let png = renderIcon(pixelSize: s) else { return nil }
        images.append((s, png))
    }

    var out = Data()
    func appendLE16(_ v: UInt16) {
        var le = v.littleEndian
        out.append(Data(bytes: &le, count: 2))
    }
    func appendLE32(_ v: UInt32) {
        var le = v.littleEndian
        out.append(Data(bytes: &le, count: 4))
    }

    // ICONDIR: reserved(0), type(1=ICO), count
    appendLE16(0)
    appendLE16(1)
    appendLE16(UInt16(images.count))

    var offset = 6 + images.count * 16
    for entry in images {
        let dim: UInt8 = entry.size >= 256 ? 0 : UInt8(entry.size)
        out.append(dim)               // width
        out.append(dim)               // height
        out.append(0)                 // color count
        out.append(0)                 // reserved
        appendLE16(1)                 // color planes
        appendLE16(32)                // bits per pixel
        appendLE32(UInt32(entry.png.count))
        appendLE32(UInt32(offset))
        offset += entry.png.count
    }

    for entry in images {
        out.append(entry.png)
    }
    return out
}

if isWindowsMode {
    let outDir = URL(fileURLWithPath: CommandLine.arguments[2], isDirectory: true)
    try fm.createDirectory(at: outDir, withIntermediateDirectories: true)
    guard let png512 = renderIcon(pixelSize: 512),
          let icoData = buildIcoData(sizes: [16, 24, 32, 48, 64, 128, 256]) else {
        fputs("Failed to render Windows icons\n", stderr)
        exit(1)
    }
    try png512.write(to: outDir.appendingPathComponent("icon.png"))
    try icoData.write(to: outDir.appendingPathComponent("icon.ico"))
} else {
    let outputIcnsPath = CommandLine.arguments[1]
    let tempDir = fm.temporaryDirectory.appendingPathComponent("rdptunnel-icon-\(UUID().uuidString)")
    let iconsetDir = tempDir.appendingPathComponent("AppIcon.iconset")
    try fm.createDirectory(at: iconsetDir, withIntermediateDirectories: true)
    defer { try? fm.removeItem(at: tempDir) }

    let specs: [(name: String, px: Int)] = [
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

    for spec in specs {
        guard let data = renderIcon(pixelSize: spec.px) else {
            fputs("Failed to render \(spec.name)\n", stderr)
            exit(1)
        }
        try data.write(to: iconsetDir.appendingPathComponent(spec.name))
    }

    let proc = Process()
    proc.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
    proc.arguments = ["-c", "icns", iconsetDir.path, "-o", outputIcnsPath]
    try proc.run()
    proc.waitUntilExit()
    if proc.terminationStatus != 0 {
        fputs("iconutil exited with status \(proc.terminationStatus)\n", stderr)
        exit(proc.terminationStatus)
    }
}
