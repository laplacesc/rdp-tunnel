import RdpTunnelFFI
import SwiftUI

struct StateBadge: View {
    @Environment(\.t) private var t
    let state: FfiHostState

    var body: some View {
        HStack(spacing: 6) {
            Circle()
                .fill(dotColor)
                .frame(width: 7, height: 7)
            Text(label)
                .font(.system(size: 11.5, weight: .medium))
                .foregroundStyle(textColor)
                .monospacedDigit()
        }
        .padding(.horizontal, 9)
        .padding(.vertical, 3.5)
        .background(backgroundColor)
        .overlay(
            Capsule().stroke(borderColor, lineWidth: 1)
        )
        .clipShape(Capsule())
    }

    private var label: String {
        switch state {
        case .idle:
            return t.idle
        case .connecting:
            return t.connecting
        case .connected:
            return t.connected
        case .reconnecting(let attempt, let secs, _):
            return t.retry(attempt, secs)
        case .yielded(_, let secs):
            if let s = secs {
                return t.yieldedSecs(s)
            }
            return t.yielded
        case .authFailed:
            return t.authFailed
        case .certUntrusted:
            return t.trustCert
        case .error:
            return t.error
        }
    }

    private var dotColor: Color {
        switch state {
        case .idle:
            return VibrancyTokens.systemGray
        case .connecting, .reconnecting:
            return VibrancyTokens.systemBlue
        case .connected:
            return VibrancyTokens.systemGreen
        case .yielded:
            return VibrancyTokens.systemOrange
        case .authFailed, .certUntrusted, .error:
            return VibrancyTokens.systemRed
        }
    }

    // Badge text stays primary so contrast never depends on green/orange over a light ground.
    private var textColor: Color {
        VibrancyTokens.textPrimary
    }

    private var backgroundColor: Color {
        switch state {
        case .idle:
            return VibrancyTokens.systemGray.opacity(0.20)
        default:
            return dotColor.opacity(0.16)
        }
    }

    private var borderColor: Color {
        switch state {
        case .idle:
            return VibrancyTokens.systemGray.opacity(0.38)
        default:
            return dotColor.opacity(0.35)
        }
    }
}

struct MenuBarPopoverView: View {
    @EnvironmentObject var store: TunnelStore
    @Environment(\.openWindow) private var openWindow
    @Environment(\.t) private var t

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            // Header
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("RDP Tunnel")
                        .font(VibrancyTokens.serifSection)
                        .foregroundStyle(VibrancyTokens.textPrimary)
                    Text(t.popoverSummary(store.connectedHostCount, store.totalActiveStreams))
                        .font(VibrancyTokens.monoSmall)
                        .monospacedDigit()
                        .foregroundStyle(VibrancyTokens.textSecondary)
                }
                Spacer()
                Button(t.console) {
                    openConsole()
                }
                .buttonStyle(.borderedProminent)
                .tint(VibrancyTokens.systemBlue)
                .controlSize(.small)
            }
            .padding(14)

            Divider().overlay(VibrancyTokens.hairline)

            if let err = store.errorBanner {
                HStack(alignment: .top, spacing: 8) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .font(.system(size: 11.5))
                        .foregroundStyle(VibrancyTokens.systemRed)
                        .padding(.top, 1)
                    Text(err)
                        .font(.system(size: 11.5))
                        .foregroundStyle(VibrancyTokens.textPrimary)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 4)
                    Button {
                        store.errorBanner = nil
                    } label: {
                        Image(systemName: "xmark")
                            .font(.system(size: 10, weight: .semibold))
                            .foregroundStyle(VibrancyTokens.textSecondary)
                    }
                    .buttonStyle(.plain)
                    .help(t.dismiss)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 9)
                .background(VibrancyTokens.systemRed.opacity(0.16))
                .overlay(
                    Rectangle()
                        .frame(height: 1)
                        .foregroundStyle(VibrancyTokens.systemRed.opacity(0.32)),
                    alignment: .bottom
                )
            }

            if let prompt = store.pendingCertPrompt {
                HStack(alignment: .center, spacing: 8) {
                    Image(systemName: "lock.trianglebadge.exclamationmark.fill")
                        .font(.system(size: 13))
                        .foregroundStyle(VibrancyTokens.systemOrange)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(t.certTrustRequired)
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(VibrancyTokens.systemOrange)
                        Text(prompt.endpoint)
                            .font(VibrancyTokens.monoSmall)
                            .monospacedDigit()
                            .foregroundStyle(VibrancyTokens.textSecondary)
                            .lineLimit(1)
                    }
                    Spacer(minLength: 4)
                    Button(t.review) {
                        openConsole()
                    }
                    .controlSize(.mini)
                    .buttonStyle(.borderedProminent)
                    .tint(VibrancyTokens.systemOrange)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 9)
                .background(VibrancyTokens.systemOrange.opacity(0.14))
                .overlay(
                    Rectangle()
                        .frame(height: 1)
                        .foregroundStyle(VibrancyTokens.systemOrange.opacity(0.32)),
                    alignment: .bottom
                )
            }

            if store.hosts.isEmpty {
                VStack(spacing: 8) {
                    Text(t.noHosts)
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(VibrancyTokens.textSecondary)
                    Button(t.addHostInConsole) {
                        openConsole()
                    }
                    .controlSize(.small)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 24)
            } else if store.hosts.count <= 3 {
                hostList
                    .fixedSize(horizontal: false, vertical: true)
            } else {
                ScrollView {
                    hostList
                }
                .frame(height: 280)
            }

            Divider().overlay(VibrancyTokens.hairline)

            HStack {
                Toggle(t.launchAtLogin, isOn: Binding(
                    get: { store.launchAtLogin },
                    set: { store.setLaunchAtLogin($0) }
                ))
                .toggleStyle(.switch)
                .controlSize(.mini)
                .tint(VibrancyTokens.systemBlue)
                .font(.system(size: 12))
                .foregroundStyle(VibrancyTokens.textSecondary)

                Spacer()

                if store.connectedHostCount > 0 {
                    Button(t.disconnectAll) {
                        store.disconnectAll()
                    }
                    .buttonStyle(.plain)
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(VibrancyTokens.systemOrange)
                }

                Button(t.quit) {
                    store.disconnectAll()
                    NSApp.terminate(nil)
                }
                .buttonStyle(.plain)
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(VibrancyTokens.textSecondary)
                .padding(.leading, 8)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
        }
        .frame(width: 340)
        .onAppear {
            store.refreshAll()
        }
        .onChange(of: store.pendingCertPrompt) { _, newPrompt in
            if newPrompt != nil {
                openConsole()
            }
        }
    }

    private func openConsole() {
        openWindow(id: "console")
        NSApp.activate(ignoringOtherApps: true)
    }

    private var hostList: some View {
        VStack(spacing: 8) {
            ForEach(store.hosts, id: \.id) { host in
                let tel = store.telemetry(for: host.id)
                PopoverHostRow(host: host, telemetry: tel)
            }
        }
        .padding(12)
    }
}

private struct PopoverHostRow: View {
    @EnvironmentObject var store: TunnelStore
    @Environment(\.t) private var t
    let host: FfiHostProfile
    let telemetry: FfiHostTelemetry

    private var isActive: Bool {
        switch telemetry.state {
        case .connected, .connecting, .reconnecting:
            return true
        default:
            return false
        }
    }

    var body: some View {
        let enabledCount = host.rules.filter(\.enabled).count
        let rulesLabel = t.rulesCount(enabledCount)

        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .center) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(host.name)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(VibrancyTokens.textPrimary)
                    Text("\(host.host):\(String(host.port))")
                        .font(VibrancyTokens.monoSmall)
                        .monospacedDigit()
                        .foregroundStyle(VibrancyTokens.textSecondary)
                }
                Spacer()
                StateBadge(state: telemetry.state)
            }

            HStack {
                Text("\(rulesLabel) · ↑ \(formatBytes(telemetry.totalBytesTx)) · ↓ \(formatBytes(telemetry.totalBytesRx))")
                    .font(VibrancyTokens.monoSmall)
                    .monospacedDigit()
                    .foregroundStyle(VibrancyTokens.textTertiary)
                Spacer()
                if case .yielded = telemetry.state {
                    Button(t.reconnect) {
                        store.connect(hostId: host.id)
                    }
                    .controlSize(.mini)
                    .buttonStyle(.borderedProminent)
                    .tint(VibrancyTokens.systemOrange)
                } else if isActive {
                    Button(t.disconnect) {
                        store.disconnect(hostId: host.id)
                    }
                    .controlSize(.mini)
                    .buttonStyle(.borderedProminent)
                    .tint(VibrancyTokens.systemRed)
                } else {
                    Button(t.connect) {
                        store.connect(hostId: host.id)
                    }
                    .controlSize(.mini)
                    .buttonStyle(.borderedProminent)
                    .tint(VibrancyTokens.systemBlue)
                }
            }
        }
        .padding(10)
        .background(VibrancyTokens.bgMid.opacity(0.86))
        .overlay(
            RoundedRectangle(cornerRadius: 8)
                .stroke(VibrancyTokens.hairlineStrong, lineWidth: 1)
        )
        .clipShape(RoundedRectangle(cornerRadius: 8))
    }
}
