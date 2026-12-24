import Foundation
import RdpTunnelFFI

/// Fake data for README screenshots: launch with `RDPTUN_DEMO=1`.
/// Uses documentation addresses (RFC 5737) and no real hosts or accounts; mirrors apps/windows/src/demo.ts.
extension TunnelStore {
    func loadDemoData() {
        func rule(_ id: String, _ name: String, _ port: UInt16, _ target: String, _ targetPort: UInt16, kind: FfiRuleKind = .tcp) -> FfiForwardRule {
            FfiForwardRule(id: id, name: name, kind: kind, bindAddr: "127.0.0.1", bindPort: port,
                           targetHost: target, targetPort: targetPort, enabled: true, allowNonLoopback: false)
        }
        func host(_ id: String, _ name: String, _ ip: String, _ rules: [FfiForwardRule]) -> FfiHostProfile {
            FfiHostProfile(id: id, name: name, host: ip, port: 3389, username: "demo", domain: nil,
                           tlsPolicy: .tofu, pinnedCertSha256: String(repeating: "00", count: 32),
                           yieldPolicy: .waitManual, autoConnect: false, rules: rules)
        }
        func ruleTel(_ id: String, _ conns: UInt32, _ tx: UInt64, _ rx: UInt64) -> FfiRuleTelemetry {
            FfiRuleTelemetry(ruleId: id, listening: true, activeConnections: conns, bytesTx: tx, bytesRx: rx, lastError: nil)
        }

        hosts = [
            host("lab", "Lab Jump Host", "192.0.2.10", [
                rule("web", "Web admin", 8080, "10.0.0.10", 80),
                rule("socks", "SOCKS5", 1080, "", 0, kind: .socks5),
                rule("pg", "Postgres", 15432, "10.0.0.21", 5432),
            ]),
            host("build", "Build Server", "192.0.2.20", [rule("ssh", "SSH", 2222, "10.0.1.5", 22)]),
            host("staging", "Staging", "198.51.100.30", []),
        ]
        selectedHostId = "lab"
        // RDPTUN_DEMO_LOGOFF=unsupported|pending|failed|timeout shows the other sign-out states.
        let logoff: FfiLogoffStatus = switch ProcessInfo.processInfo.environment["RDPTUN_DEMO_LOGOFF"] {
        case "unsupported": .unsupported
        case "pending": .pending
        case "failed": .failed(reason: "Access is denied. (0x80070005)")
        case "timeout": .timedOut
        default: .available
        }
        telemetryByHost = [
            "lab": FfiHostTelemetry(
                hostId: "lab", state: .connected, activeStreams: 3,
                totalBytesTx: 1_887_436, totalBytesRx: 24_117_248, rttMs: 18, remoteGeneration: 0x5f3a9c21,
                logoff: logoff,
                rules: [
                    ruleTel("web", 2, 1_258_291, 20_971_520),
                    ruleTel("socks", 1, 629_145, 3_145_728),
                    ruleTel("pg", 0, 0, 0),
                ]),
            "staging": FfiHostTelemetry(
                hostId: "staging", state: .reconnecting(attempt: 2, nextRetrySecs: 8, reason: "connection reset"),
                activeStreams: 0, totalBytesTx: 0, totalBytesRx: 0, rttMs: nil, remoteGeneration: nil,
                logoff: .unknown, rules: []),
        ]
        let t0 = UInt64(Date().timeIntervalSince1970 * 1000) - 300_000
        logs = [
            (0, FfiLogLevel.info, "lab", "Connecting to 192.0.2.10:3389"),
            (2_000, .info, "lab", "TLS certificate matches pinned fingerprint"),
            (3_500, .info, "lab", "Agent ready, generation 5f3a9c21"),
            (4_000, .info, "lab", "Listening on 127.0.0.1:8080 (Web admin)"),
            (4_100, .info, "lab", "Listening on 127.0.0.1:1080 (SOCKS5)"),
            (4_200, .info, "lab", "Listening on 127.0.0.1:15432 (Postgres)"),
            (240_000, .warn, "staging", "Connection reset, retry #2 in 8s"),
        ].map { FfiLogEntry(timestampMs: t0 + UInt64($0.0), level: $0.1, hostId: $0.2, message: $0.3) }
    }
}
