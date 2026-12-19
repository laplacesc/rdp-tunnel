// DO NOT EDIT. Generated from design/tokens.json by scripts/gen-tokens.mjs; edit the JSON and rerun.
import AppKit
import SwiftUI

enum StatusRole {
    case neutral, progress, success, warning, danger
}

/// macOS token set. Colors resolve against the effective appearance, so `NSApp.appearance` switches every view live.
enum DesignTokens {
    static let surfaceWindow = dynamic(light: (242, 242, 247, 1), dark: (28, 28, 30, 1))
    static let surfaceCard = dynamic(light: (255, 255, 255, 1), dark: (44, 44, 46, 1))
    static let surfaceElevated = dynamic(light: (229, 229, 234, 1), dark: (58, 58, 60, 1))
    static let surfaceSidebar = dynamic(light: (242, 242, 247, 0.8), dark: (28, 28, 30, 0.8))
    static let surfacePopover = dynamic(light: (255, 255, 255, 0.859), dark: (44, 44, 46, 0.859))
    static let surfaceLog = dynamic(light: (250, 250, 250, 1), dark: (22, 22, 24, 1))
    static let surfaceHover = dynamic(light: (0, 0, 0, 0.078), dark: (255, 255, 255, 0.078))
    static let surfaceScrim = dynamic(light: (0, 0, 0, 0.349), dark: (0, 0, 0, 0.549))
    static let controlFill = dynamic(light: (255, 255, 255, 1), dark: (44, 44, 46, 1))
    static let controlFillHover = dynamic(light: (229, 229, 234, 1), dark: (58, 58, 60, 1))
    static let controlTrack = dynamic(light: (0, 0, 0, 0.059), dark: (255, 255, 255, 0.059))
    static let controlSelected = dynamic(light: (255, 255, 255, 1), dark: (58, 58, 60, 1))
    static let strokeDivider = dynamic(light: (0, 0, 0, 0.078), dark: (255, 255, 255, 0.078))
    static let strokeControl = dynamic(light: (0, 0, 0, 0.122), dark: (255, 255, 255, 0.122))
    static let textPrimary = dynamic(light: (0, 0, 0, 0.878), dark: (255, 255, 255, 0.949))
    static let textSecondary = dynamic(light: (0, 0, 0, 0.6), dark: (255, 255, 255, 0.651))
    static let textTertiary = dynamic(light: (0, 0, 0, 0.42), dark: (255, 255, 255, 0.451))
    static let textOnAccent = dynamic(light: (255, 255, 255, 1), dark: (255, 255, 255, 1))
    static let textOnWarning = dynamic(light: (28, 28, 30, 1), dark: (28, 28, 30, 1))
    static let accent = dynamic(light: (0, 122, 255, 1), dark: (10, 132, 255, 1))
    static let accentSubtle = dynamic(light: (0, 122, 255, 0.18), dark: (10, 132, 255, 0.18))
    static let roleNeutral = dynamic(light: (142, 142, 147, 1), dark: (142, 142, 147, 1))
    static let roleNeutralBg = dynamic(light: (142, 142, 147, 0.141), dark: (142, 142, 147, 0.141))
    static let roleNeutralBorder = dynamic(light: (142, 142, 147, 0.302), dark: (142, 142, 147, 0.302))
    static let roleProgress = dynamic(light: (0, 122, 255, 1), dark: (10, 132, 255, 1))
    static let roleProgressBg = dynamic(light: (0, 122, 255, 0.122), dark: (10, 132, 255, 0.149))
    static let roleProgressBorder = dynamic(light: (0, 122, 255, 0.349), dark: (10, 132, 255, 0.349))
    static let roleSuccess = dynamic(light: (52, 199, 89, 1), dark: (48, 209, 88, 1))
    static let roleSuccessBg = dynamic(light: (52, 199, 89, 0.141), dark: (48, 209, 88, 0.141))
    static let roleSuccessBorder = dynamic(light: (52, 199, 89, 0.4), dark: (48, 209, 88, 0.349))
    static let roleWarning = dynamic(light: (255, 149, 0, 1), dark: (255, 159, 10, 1))
    static let roleWarningBg = dynamic(light: (255, 149, 0, 0.141), dark: (255, 159, 10, 0.141))
    static let roleWarningBorder = dynamic(light: (255, 149, 0, 0.4), dark: (255, 159, 10, 0.349))
    static let roleDanger = dynamic(light: (255, 59, 48, 1), dark: (255, 69, 58, 1))
    static let roleDangerBg = dynamic(light: (255, 59, 48, 0.122), dark: (255, 69, 58, 0.141))
    static let roleDangerBorder = dynamic(light: (255, 59, 48, 0.349), dark: (255, 69, 58, 0.349))

    static let fontTitle = Font.system(size: 22, weight: .semibold)
    static let fontSection = Font.system(size: 15, weight: .semibold)
    static let fontBody = Font.system(size: 13, weight: .regular)
    static let fontCaption = Font.system(size: 11.5, weight: .regular)
    static let fontMetric = Font.system(size: 13, weight: .medium, design: .monospaced)
    static let fontMonoSmall = Font.system(size: 11.5, weight: .regular, design: .monospaced)

    static let radiusSmall: CGFloat = 4
    static let radiusControl: CGFloat = 6
    static let radiusCard: CGFloat = 10
    static let radiusDialog: CGFloat = 12
    static let spaceXs: CGFloat = 4
    static let spaceSm: CGFloat = 8
    static let spaceMd: CGFloat = 12
    static let spaceLg: CGFloat = 16
    static let spaceXl: CGFloat = 20

    /// Status → role, keyed by the core's snake_case state name.
    static let statusRole: [String: StatusRole] = [
        "idle": .neutral,
        "connecting": .progress,
        "connected": .success,
        "reconnecting": .progress,
        "yielded": .warning,
        "auth_failed": .danger,
        "cert_untrusted": .danger,
        "error": .danger,
    ]

    static func color(_ role: StatusRole) -> Color {
        switch role {
        case .neutral: return roleNeutral
        case .progress: return roleProgress
        case .success: return roleSuccess
        case .warning: return roleWarning
        case .danger: return roleDanger
        }
    }

    static func background(_ role: StatusRole) -> Color {
        switch role {
        case .neutral: return roleNeutralBg
        case .progress: return roleProgressBg
        case .success: return roleSuccessBg
        case .warning: return roleWarningBg
        case .danger: return roleDangerBg
        }
    }

    static func border(_ role: StatusRole) -> Color {
        switch role {
        case .neutral: return roleNeutralBorder
        case .progress: return roleProgressBorder
        case .success: return roleSuccessBorder
        case .warning: return roleWarningBorder
        case .danger: return roleDangerBorder
        }
    }

    private typealias RGBA = (r: CGFloat, g: CGFloat, b: CGFloat, a: CGFloat)

    private static func dynamic(light: RGBA, dark: RGBA) -> Color {
        Color(nsColor: NSColor(name: nil) { appearance in
            let c = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light
            return NSColor(srgbRed: c.r / 255, green: c.g / 255, blue: c.b / 255, alpha: c.a)
        })
    }
}
