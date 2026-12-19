import RdpTunnelFFI
import SwiftUI

struct ConsoleView: View {
    @EnvironmentObject var store: TunnelStore
    @Environment(\.t) private var t
    @State private var showAddHostSheet = false
    @State private var editingHost: FfiHostProfile?
    @State private var hostToDelete: FfiHostProfile?
    @State private var showAddRuleSheet = false
    @State private var editingRule: FfiForwardRule?
    @State private var ruleToDelete: (hostId: String, rule: FfiForwardRule)?
    @State private var searchLogText = ""
    @State private var copiedLogs = false
    @State private var copyResetTask: Task<Void, Never>?

    var body: some View {
        NavigationSplitView {
            sidebar
        } detail: {
            if let host = store.selectedHost {
                hostDetail(host)
            } else {
                emptyDetail
            }
        }
        .frame(minWidth: 960, minHeight: 620)
        .background(VibrancyTokens.bgDeep)
        // Scene titles are captured once; this keeps the window title in step with language switches.
        .navigationTitle(t.consoleTitle)
        .sheet(isPresented: $showAddHostSheet) {
            HostEditorSheet(existing: nil) { profile, password in
                store.upsertHost(profile, password: password, reportToBanner: false)
            }
        }
        .sheet(item: $editingHost) { host in
            HostEditorSheet(existing: host) { profile, password in
                store.upsertHost(profile, password: password, reportToBanner: false)
            }
        }
        .sheet(isPresented: $showAddRuleSheet) {
            if let host = store.selectedHost {
                RuleEditorSheet(existing: nil) { newRule in
                    var updated = host.rules
                    updated.append(newRule)
                    return store.updateRules(hostId: host.id, rules: updated, reportToBanner: false)
                }
            }
        }
        .sheet(item: $editingRule) { rule in
            if let host = store.selectedHost {
                RuleEditorSheet(existing: rule) { editedRule in
                    let updated = host.rules.map { $0.id == rule.id ? editedRule : $0 }
                    return store.updateRules(hostId: host.id, rules: updated, reportToBanner: false)
                }
            }
        }
        .alert(
            t.trustCertTitle,
            isPresented: Binding(
                get: { store.pendingCertPrompt != nil },
                set: { if !$0 { store.pendingCertPrompt = nil } }
            )
        ) {
            Button(t.trustAndPin) {
                store.trustPendingCertificate()
            }
            Button(t.cancel, role: .cancel) {
                store.pendingCertPrompt = nil
            }
        } message: {
            if let prompt = store.pendingCertPrompt {
                Text(t.certPromptMessage(prompt.endpoint, prompt.sha256, prompt.detail))
            }
        }
        .alert(
            t.deleteHostTitle,
            isPresented: Binding(
                get: { hostToDelete != nil },
                set: { if !$0 { hostToDelete = nil } }
            )
        ) {
            Button(t.delete, role: .destructive) {
                if let host = hostToDelete {
                    store.deleteHost(hostId: host.id)
                    hostToDelete = nil
                }
            }
            Button(t.cancel, role: .cancel) {
                hostToDelete = nil
            }
        } message: {
            if let host = hostToDelete {
                Text(t.deleteHostMessage(host.name, "\(host.host):\(String(host.port))"))
            }
        }
        .alert(
            t.deleteRuleTitle,
            isPresented: Binding(
                get: { ruleToDelete != nil },
                set: { if !$0 { ruleToDelete = nil } }
            )
        ) {
            Button(t.delete, role: .destructive) {
                if let target = ruleToDelete,
                   let host = store.hosts.first(where: { $0.id == target.hostId }) {
                    let updated = host.rules.filter { $0.id != target.rule.id }
                    store.updateRules(hostId: host.id, rules: updated)
                }
                ruleToDelete = nil
            }
            Button(t.cancel, role: .cancel) {
                ruleToDelete = nil
            }
        } message: {
            if let target = ruleToDelete {
                Text(t.deleteRuleMessage(target.rule.name, "\(target.rule.bindAddr):\(String(target.rule.bindPort))"))
            }
        }
    }

    private var sidebar: some View {
        VStack(spacing: 0) {
            HStack {
                Text(t.hosts)
                    .font(VibrancyTokens.serifSection)
                    .foregroundStyle(VibrancyTokens.textPrimary)
                Spacer()
                Button {
                    showAddHostSheet = true
                } label: {
                    Image(systemName: "plus")
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
                .help(t.addRdpHost)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)

            Divider().overlay(VibrancyTokens.hairline)

            ScrollView {
                LazyVStack(spacing: 4) {
                    ForEach(store.hosts, id: \.id) { host in
                        let tel = store.telemetry(for: host.id)
                        let isSelected = store.selectedHost?.id == host.id
                        SidebarHostRow(
                            host: host,
                            state: tel.state,
                            isSelected: isSelected,
                            onSelect: { store.selectedHostId = host.id },
                            onEdit: { editingHost = host },
                            onDelete: { hostToDelete = host }
                        )
                    }
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 10)
            }

            Divider().overlay(VibrancyTokens.hairline)

            VStack(alignment: .leading, spacing: 8) {
                UiPrefsPickers()
                Text("rdptun v1 · IronRDP")
                    .font(.system(size: 10.5, design: .monospaced))
                    .foregroundStyle(VibrancyTokens.textTertiary)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
        }
        .navigationSplitViewColumnWidth(min: 230, ideal: 260, max: 320)
        .background {
            ZStack {
                Rectangle().fill(.ultraThinMaterial)
                VibrancyTokens.bgDeep.opacity(0.80)
            }
        }
    }

    private var emptyDetail: some View {
        VStack(spacing: 14) {
            Text("RDP Tunnel Desktop")
                .font(VibrancyTokens.serifHeadline)
                .foregroundStyle(VibrancyTokens.textPrimary)
            Text(t.emptyDetailBody)
                .font(.system(size: 13))
                .foregroundStyle(VibrancyTokens.textSecondary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 420)
            Button(t.addWindowsHost) {
                showAddHostSheet = true
            }
            .buttonStyle(.borderedProminent)
            .tint(VibrancyTokens.systemBlue)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(VibrancyTokens.bgDeep)
    }

    private func hostDetail(_ host: FfiHostProfile) -> some View {
        let tel = store.telemetry(for: host.id)
        let isRunning: Bool = {
            switch tel.state {
            case .connected, .connecting, .reconnecting:
                return true
            default:
                return false
            }
        }()

        let filteredLogs = store.logs.filter { entry in
            let hostMatches = entry.hostId == nil || entry.hostId == host.id
            let textMatches = searchLogText.isEmpty || entry.message.localizedCaseInsensitiveContains(searchLogText)
            return hostMatches && textMatches
        }

        return VStack(alignment: .leading, spacing: 16) {
            if let err = store.errorBanner {
                HStack {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(VibrancyTokens.systemRed)
                    Text(err)
                        .font(.system(size: 12.5))
                        .foregroundStyle(VibrancyTokens.textPrimary)
                    Spacer()
                    Button(t.dismiss) { store.errorBanner = nil }
                        .buttonStyle(.plain)
                        .font(.system(size: 11.5))
                        .foregroundStyle(VibrancyTokens.textSecondary)
                }
                .padding(10)
                .background(VibrancyTokens.systemRed.opacity(0.14))
                .overlay(RoundedRectangle(cornerRadius: 8).stroke(VibrancyTokens.systemRed.opacity(0.35), lineWidth: 1))
                .clipShape(RoundedRectangle(cornerRadius: 8))
            }

            // Header Bar
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 10) {
                        Text(host.name)
                            .font(VibrancyTokens.serifHeadline)
                            .foregroundStyle(VibrancyTokens.textPrimary)
                        StateBadge(state: tel.state)
                    }
                    Text("\(host.username)@\(host.host):\(String(host.port)) · TLS: \(tlsPolicyLabel(host.tlsPolicy))")
                        .font(VibrancyTokens.monoSmall)
                        .monospacedDigit()
                        .foregroundStyle(VibrancyTokens.textSecondary)
                }
                Spacer()
                HStack(spacing: 8) {
                    Button(t.edit) {
                        editingHost = host
                    }
                    .buttonStyle(.bordered)

                    Button(t.delete, role: .destructive) {
                        hostToDelete = host
                    }
                    .buttonStyle(.bordered)
                    .tint(VibrancyTokens.systemRed)

                    if isRunning {
                        Button(t.disconnect) {
                            store.disconnect(hostId: host.id)
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(VibrancyTokens.systemRed)
                    } else {
                        Button(t.connect) {
                            store.connect(hostId: host.id)
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(VibrancyTokens.systemBlue)
                    }
                }
            }

            // Yielded Banner
            if case .yielded(let reason, let reclaim) = tel.state {
                HStack {
                    Image(systemName: "desktopcomputer")
                        .foregroundStyle(VibrancyTokens.systemOrange)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(t.sessionYieldedTitle)
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(VibrancyTokens.systemOrange)
                        Text(reclaim.map { t.autoReclaimIn(reason, $0) } ?? t.waitingManualReconnect(reason))
                            .font(.system(size: 12))
                            .monospacedDigit()
                            .foregroundStyle(VibrancyTokens.textSecondary)
                    }
                    Spacer()
                    Button(t.reconnectNow) {
                        store.connect(hostId: host.id)
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(VibrancyTokens.systemOrange)
                    .controlSize(.small)
                }
                .padding(12)
                .background(VibrancyTokens.systemOrange.opacity(0.12))
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(VibrancyTokens.systemOrange.opacity(0.35), lineWidth: 1))
                .clipShape(RoundedRectangle(cornerRadius: 10))
            }

            // 4-Metric Telemetry Strip
            HStack(spacing: 12) {
                metricCard(t.metricActiveStreams, "\(tel.activeStreams)")
                metricCard(t.metricUplink, formatBytes(tel.totalBytesTx))
                metricCard(t.metricDownlink, formatBytes(tel.totalBytesRx))
                metricCard(t.metricAgentGen, tel.remoteGeneration.map { String(format: "%llx", $0).prefix(8).description } ?? "—")
            }

            // Forwarding Rules Section
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text(t.forwardingRules)
                        .font(VibrancyTokens.serifSection)
                        .foregroundStyle(VibrancyTokens.textPrimary)
                    Spacer()
                    Button(t.addRulePlus) {
                        showAddRuleSheet = true
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }

                Group {
                    if host.rules.isEmpty {
                        Text(t.noRules)
                            .font(.system(size: 12.5))
                            .foregroundStyle(VibrancyTokens.textSecondary)
                            .padding(18)
                            .frame(maxWidth: .infinity)
                    } else if host.rules.count <= 3 {
                        rulesRowsStack(host: host, telemetry: tel)
                    } else {
                        ScrollView {
                            rulesRowsStack(host: host, telemetry: tel)
                        }
                        .frame(height: 196)
                    }
                }
                .background(VibrancyTokens.bgMid)
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(VibrancyTokens.hairline, lineWidth: 1))
                .clipShape(RoundedRectangle(cornerRadius: 10))
            }

            // Live Diagnostic Log Drawer (expands to fill remaining vertical space, no nested scroll conflict)
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text(t.diagnosticLogs)
                        .font(VibrancyTokens.serifSection)
                        .foregroundStyle(VibrancyTokens.textPrimary)
                    Spacer()
                    TextField(t.filterLogs, text: $searchLogText)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: 200)
                    Button {
                        let exported = store.exportLogs(hostId: host.id)
                        NSPasteboard.general.clearContents()
                        NSPasteboard.general.setString(exported, forType: .string)
                        copiedLogs = true
                        copyResetTask?.cancel()
                        copyResetTask = Task { @MainActor in
                            try? await Task.sleep(nanoseconds: 1_500_000_000)
                            if !Task.isCancelled {
                                copiedLogs = false
                            }
                        }
                    } label: {
                        if copiedLogs {
                            Label(t.copied, systemImage: "checkmark")
                                .foregroundStyle(VibrancyTokens.systemGreen)
                        } else {
                            Text(t.copyRedacted)
                        }
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }

                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 4) {
                        ForEach(Array(filteredLogs.suffix(200).enumerated()), id: \.offset) { _, entry in
                            HStack(alignment: .top, spacing: 8) {
                                // fixedSize: long messages must not compress the leading columns.
                                Text(formatTimestampMs(entry.timestampMs))
                                    .font(VibrancyTokens.monoSmall)
                                    .monospacedDigit()
                                    .foregroundStyle(VibrancyTokens.textTertiary)
                                    .fixedSize()
                                Text(logLevelTag(entry.level))
                                    .font(VibrancyTokens.monoSmall)
                                    .foregroundStyle(logLevelColor(entry.level))
                                    .fixedSize()
                                    .frame(width: 28, alignment: .leading)
                                Text(entry.message)
                                    .font(VibrancyTokens.monoSmall)
                                    .foregroundStyle(VibrancyTokens.textPrimary)
                                    .textSelection(.enabled)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }
                        }
                    }
                    .padding(10)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(minHeight: 160, maxHeight: .infinity)
                .background(VibrancyTokens.bgLog)
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(VibrancyTokens.hairline, lineWidth: 1))
                .clipShape(RoundedRectangle(cornerRadius: 10))
            }
            .frame(maxHeight: .infinity)
        }
        .padding(20)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(VibrancyTokens.bgDeep)
    }

    private func rulesRowsStack(host: FfiHostProfile, telemetry tel: FfiHostTelemetry) -> some View {
        VStack(spacing: 0) {
            ForEach(Array(host.rules.enumerated()), id: \.element.id) { idx, rule in
                let rt = tel.rules.first { $0.ruleId == rule.id }
                ruleRow(host: host, rule: rule, telemetry: rt)
                if idx < host.rules.count - 1 {
                    Divider().overlay(VibrancyTokens.hairline)
                }
            }
        }
    }

    private func metricCard(_ title: String, _ value: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title)
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(VibrancyTokens.textSecondary)
            Text(value)
                .font(VibrancyTokens.monoMetric)
                .monospacedDigit()
                .foregroundStyle(VibrancyTokens.textPrimary)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(12)
        .background(VibrancyTokens.bgMid)
        .overlay(RoundedRectangle(cornerRadius: 10).stroke(VibrancyTokens.hairline, lineWidth: 1))
        .clipShape(RoundedRectangle(cornerRadius: 10))
    }

    private func ruleRow(host: FfiHostProfile, rule: FfiForwardRule, telemetry: FfiRuleTelemetry?) -> some View {
        HStack(spacing: 12) {
            Toggle("", isOn: Binding(
                get: { rule.enabled },
                set: { newValue in
                    let updated = host.rules.map { r in
                        r.id == rule.id
                            ? FfiForwardRule(
                                id: r.id,
                                name: r.name,
                                kind: r.kind,
                                bindAddr: r.bindAddr,
                                bindPort: r.bindPort,
                                targetHost: r.targetHost,
                                targetPort: r.targetPort,
                                enabled: newValue,
                                allowNonLoopback: r.allowNonLoopback
                            )
                            : r
                    }
                    store.updateRules(hostId: host.id, rules: updated)
                }
            ))
            .labelsHidden()
            .toggleStyle(.switch)
            .controlSize(.small)
            .tint(VibrancyTokens.systemBlue)

            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(rule.name)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(VibrancyTokens.textPrimary)
                    Text(rule.kind == .socks5 ? "SOCKS5" : "TCP")
                        .font(.system(size: 10, weight: .semibold, design: .monospaced))
                        .padding(.horizontal, 5)
                        .padding(.vertical, 1.5)
                        .background(VibrancyTokens.bgElevated)
                        .clipShape(RoundedRectangle(cornerRadius: 4))
                }
                if rule.kind == .socks5 {
                    Text("\(rule.bindAddr):\(String(rule.bindPort)) → \(t.dynamicSocks5)")
                        .font(VibrancyTokens.monoSmall)
                        .monospacedDigit()
                        .foregroundStyle(VibrancyTokens.textSecondary)
                } else {
                    Text("\(rule.bindAddr):\(String(rule.bindPort)) → \(rule.targetHost):\(String(rule.targetPort))")
                        .font(VibrancyTokens.monoSmall)
                        .monospacedDigit()
                        .foregroundStyle(VibrancyTokens.textSecondary)
                }
                if let err = telemetry?.lastError {
                    Text(err)
                        .font(VibrancyTokens.monoSmall)
                        .foregroundStyle(VibrancyTokens.systemRed)
                }
            }

            Spacer()

            if let rt = telemetry {
                VStack(alignment: .trailing, spacing: 2) {
                    Text(rt.listening ? t.listening(rt.activeConnections) : t.stopped)
                        .font(VibrancyTokens.monoSmall)
                        .monospacedDigit()
                        .foregroundStyle(rt.listening ? VibrancyTokens.systemGreen : VibrancyTokens.textTertiary)
                    Text("↑ \(formatBytes(rt.bytesTx))  ↓ \(formatBytes(rt.bytesRx))")
                        .font(VibrancyTokens.monoSmall)
                        .monospacedDigit()
                        .foregroundStyle(VibrancyTokens.textTertiary)
                }
            }

            HStack(spacing: 10) {
                Button {
                    editingRule = rule
                } label: {
                    Image(systemName: "pencil")
                }
                .buttonStyle(.plain)
                .foregroundStyle(VibrancyTokens.textSecondary)
                .help(t.editRule)

                Button(role: .destructive) {
                    ruleToDelete = (hostId: host.id, rule: rule)
                } label: {
                    Image(systemName: "trash")
                }
                .buttonStyle(.plain)
                .foregroundStyle(VibrancyTokens.textTertiary)
                .help(t.deleteRule)
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
    }

    private func tlsPolicyLabel(_ p: FfiTlsPolicy) -> String {
        switch p {
        case .strict: return t.tlsStrict
        case .tofu: return t.tlsTofu
        case .insecure: return t.tlsInsecure
        }
    }

    private func logLevelTag(_ l: FfiLogLevel) -> String {
        switch l {
        case .debug: return "DBG"
        case .info: return "INF"
        case .warn: return "WRN"
        case .error: return "ERR"
        }
    }

    private func logLevelColor(_ l: FfiLogLevel) -> Color {
        switch l {
        case .debug: return VibrancyTokens.textTertiary
        case .info: return VibrancyTokens.systemBlue
        case .warn: return VibrancyTokens.systemOrange
        case .error: return VibrancyTokens.systemRed
        }
    }
}

private struct SidebarHostRow: View {
    @Environment(\.t) private var t
    let host: FfiHostProfile
    let state: FfiHostState
    let isSelected: Bool
    let onSelect: () -> Void
    let onEdit: () -> Void
    let onDelete: () -> Void

    @State private var isHovered = false

    private var rowBackground: Color {
        if isSelected {
            return VibrancyTokens.systemBlue.opacity(0.18)
        } else if isHovered {
            return VibrancyTokens.overlay.opacity(0.08)
        }
        return Color.clear
    }

    var body: some View {
        Button(action: onSelect) {
            HStack(spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(host.name)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(VibrancyTokens.textPrimary)
                        .lineLimit(1)
                    Text("\(host.host):\(String(host.port))")
                        .font(VibrancyTokens.monoSmall)
                        .monospacedDigit()
                        .foregroundStyle(VibrancyTokens.textSecondary)
                        .lineLimit(1)
                }
                Spacer(minLength: 6)
                StateBadge(state: state)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 8)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 6)
                    .fill(rowBackground)
            )
            .contentShape(RoundedRectangle(cornerRadius: 6))
        }
        .buttonStyle(.plain)
        .animation(.easeOut(duration: 0.2), value: isSelected)
        .animation(.easeOut(duration: 0.2), value: isHovered)
        .onHover { hovering in
            isHovered = hovering
        }
        .contextMenu {
            Button(t.editHostMenu) {
                onEdit()
            }
            Divider()
            Button(t.deleteHostMenu, role: .destructive) {
                onDelete()
            }
        }
    }
}

extension FfiHostProfile: Identifiable {}
extension FfiForwardRule: Identifiable {}
