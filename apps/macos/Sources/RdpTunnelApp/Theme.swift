import Foundation
import RdpTunnelFFI

// Design tokens live in DesignTokens.generated.swift (from design/tokens.json).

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
