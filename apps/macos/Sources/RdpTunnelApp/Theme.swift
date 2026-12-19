import AppKit
import RdpTunnelFFI
import SwiftUI

/// Design tokens aligned with `design/DESIGN.md` (StyleKit `macos-vibrancy`, light + dark).
/// Each color resolves against the effective appearance, so `NSApp.appearance` switches every view live.
enum VibrancyTokens {
    static let bgDeep = dynamic(dark: 0x1c1c1e, light: 0xf2f2f7)
    static let bgMid = dynamic(dark: 0x2c2c2e, light: 0xffffff)
    static let bgElevated = dynamic(dark: 0x3a3a3c, light: 0xe5e5ea)
    static let bgLog = dynamic(dark: 0x161618, light: 0xfafafa)
    /// Selected segment fill: the light grey in dark mode, white in light mode (#e5e5ea vanishes on the light track).
    static let segmentSelected = dynamic(dark: 0x3a3a3c, light: 0xffffff)

    /// Primary overlay (white on dark, black on light); hover fills and hairlines derive from it.
    static let overlay = dynamic(dark: 0xffffff, light: 0x000000)
    static let hairline = dynamic(dark: 0xffffff, light: 0x000000, darkAlpha: 0.08, lightAlpha: 0.08)
    static let hairlineStrong = dynamic(dark: 0xffffff, light: 0x000000, darkAlpha: 0.12, lightAlpha: 0.12)

    static let textPrimary = dynamic(dark: 0xffffff, light: 0x000000, darkAlpha: 0.95, lightAlpha: 0.88)
    static let textSecondary = dynamic(dark: 0xffffff, light: 0x000000, darkAlpha: 0.65, lightAlpha: 0.60)
    static let textTertiary = dynamic(dark: 0xffffff, light: 0x000000, darkAlpha: 0.45, lightAlpha: 0.42)

    static let systemBlue = dynamic(dark: 0x0a84ff, light: 0x007aff)
    static let systemGreen = dynamic(dark: 0x30d158, light: 0x34c759)
    static let systemOrange = dynamic(dark: 0xff9f0a, light: 0xff9500)
    static let systemRed = dynamic(dark: 0xff453a, light: 0xff3b30)
    static let systemGray = dynamic(dark: 0x8e8e93, light: 0x8e8e93)

    private static func dynamic(
        dark: UInt32,
        light: UInt32,
        darkAlpha: CGFloat = 1,
        lightAlpha: CGFloat = 1
    ) -> Color {
        Color(nsColor: NSColor(name: nil) { appearance in
            let isDark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            let hex = isDark ? dark : light
            return NSColor(
                srgbRed: CGFloat((hex >> 16) & 0xff) / 255,
                green: CGFloat((hex >> 8) & 0xff) / 255,
                blue: CGFloat(hex & 0xff) / 255,
                alpha: isDark ? darkAlpha : lightAlpha
            )
        })
    }

    static let serifHeadline = Font.custom("Georgia", size: 22).weight(.semibold)
    static let serifSection = Font.custom("Georgia", size: 15).weight(.semibold)
    static let monoMetric = Font.system(size: 13, weight: .medium, design: .monospaced)
    static let monoSmall = Font.system(size: 11.5, weight: .regular, design: .monospaced)
}

func formatBytes(_ bytes: UInt64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"]
    var value = Double(bytes)
    var idx = 0
    while value >= 1024.0 && idx < units.count - 1 {
        value /= 1024.0
        idx += 1
    }
    if idx == 0 {
        return "\(bytes) B"
    }
    return String(format: "%.1f %@", value, units[idx])
}

private let logTimeFormatter: DateFormatter = {
    let fmt = DateFormatter()
    fmt.dateFormat = "HH:mm:ss"
    return fmt
}()

@MainActor
func formatTimestampMs(_ ms: UInt64) -> String {
    let date = Date(timeIntervalSince1970: TimeInterval(ms) / 1000.0)
    return logTimeFormatter.string(from: date)
}

func readableErrorMessage(_ error: Error) -> String {
    if let ffiErr = error as? FfiError {
        switch ffiErr {
        case .Message(let message):
            return message
        }
    }
    return error.localizedDescription
}

func parseValidPort(_ raw: String) -> UInt16? {
    let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    guard let value = UInt16(trimmed), value >= 1 else {
        return nil
    }
    return value
}
