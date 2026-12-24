import RdpTunnelFFI
import SwiftUI

struct ConsoleView: View {
    @EnvironmentObject var store: TunnelStore
    @EnvironmentObject var updater: Updater
    @Environment(\.openWindow) private var openWindow
    @Environment(\.t) private var t
    @State private var showAddHostSheet = false
    @State private var editingHost: FfiHostProfile?
    @State private var logoffHost: FfiHostProfile?
    @State private var showAddRuleSheet = false
    @State private var editingRule: FfiForwardRule?
    @State private var searchLogText = ""
    @State private var copiedLogs = false
    @State private var copyResetTask: Task<Void, Never>?
    @State private var logExpanded = false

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
        .background(DesignTokens.surfaceWindow)
        // Scene titles are captured once; this keeps the window title in step with language switches.
        .navigationTitle(t.consoleTitle)
        .sheet(isPresented: $showAddHostSheet) {
            HostEditorSheet(existing: nil) { profile, password in
                store.upsertHost(profile, password: password, reportToBanner: false)
            }
        }
        .sheet(item: $editingHost) { host in
            HostEditorSheet(
                existing: host,
                onSave: { profile, password in
                    store.upsertHost(profile, password: password, reportToBanner: false)
                },
                onDelete: { store.deleteHost(hostId: host.id) }
            )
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
                RuleEditorSheet(
                    existing: rule,
                    onSave: { editedRule in
                        let updated = host.rules.map { $0.id == rule.id ? editedRule : $0 }
                        return store.updateRules(hostId: host.id, rules: updated, reportToBanner: false)
                    },
                    onDelete: {
                        store.updateRules(hostId: host.id, rules: host.rules.filter { $0.id != rule.id })
                    }
                )
            }
        }
        .sheet(isPresented: Binding(
            get: { updater.dialog != nil },
            set: { if !$0 { updater.later() } }
        )) {
            UpdateSheet(updater: updater)
                .interactiveDismissDisabled(updater.isBusy)
        }
        .alert(
            t.logoffTitle,
            isPresented: Binding(
                get: { logoffHost != nil },
                set: { if !$0 { logoffHost = nil } }
            ),
            presenting: logoffHost
        ) { host in
            Button(t.cancel, role: .cancel) {}
            Button(t.logoffConfirm, role: .destructive) {
                store.logoff(hostId: host.id)
            }
        } message: { host in
            Text(t.logoffMessage(host.name))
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
    }

    private var sidebar: some View {
        VStack(spacing: 0) {
            HStack {
                Text(t.hosts)
                    .font(DesignTokens.fontSection)
                    .foregroundStyle(DesignTokens.textPrimary)
                Spacer()
                Button {
                    showAddHostSheet = true
                } label: {
                    Label(t.addHost, systemImage: "plus")
                }
                .buttonStyle(.bordered)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)

            Divider().overlay(DesignTokens.strokeDivider)

            ScrollView {
                LazyVStack(spacing: 4) {
                    ForEach(store.hosts, id: \.id) { host in
                        let tel = store.telemetry(for: host.id)
                        let isSelected = store.selectedHost?.id == host.id
                        SidebarHostRow(
                            host: host,
                            state: tel.state,
                            isSelected: isSelected,
                            onSelect: { store.selectedHostId = host.id }
                        )
                    }
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 10)
            }

            Divider().overlay(DesignTokens.strokeDivider)

            HStack(spacing: 8) {
                Button {
                    openWindow.inFront("settings")
                } label: {
                    Label(t.settings, systemImage: "gearshape")
                }
                .buttonStyle(.bordered)
                .fixedSize()
                Spacer(minLength: 0)
                VersionButton(updater: updater)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
        }
        .navigationSplitViewColumnWidth(min: 230, ideal: 260, max: 320)
        .background {
            ZStack {
                Rectangle().fill(.ultraThinMaterial)
                DesignTokens.surfaceSidebar
            }
        }
    }

    private var emptyDetail: some View {
        VStack(spacing: 14) {
            Text("RDP Tunnel Desktop")
                .font(DesignTokens.fontTitle)
                .foregroundStyle(DesignTokens.textPrimary)
            Text(t.emptyDetailBody)
                .font(.system(size: 13))
                .foregroundStyle(DesignTokens.textSecondary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 420)
            Button(t.addWindowsHost) {
                showAddHostSheet = true
            }
            .buttonStyle(.borderedProminent)
            .tint(DesignTokens.accent)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(DesignTokens.surfaceWindow)
    }

    @ViewBuilder
    private func logoffButton(_ host: FfiHostProfile, _ status: FfiLogoffStatus) -> some View {
        let (enabled, help): (Bool, String) = switch status {
        case .available, .failed, .timedOut: (true, "")
        case .unsupported: (false, t.logoffUnsupported)
        case .unknown, .pending: (false, "")
        }
        Button(status == .pending ? t.logoffPending : t.logoff) {
            logoffHost = host
        }
        .buttonStyle(.bordered)
        .disabled(!enabled)
        .help(help)
    }

    private func logoffFailure(_ status: FfiLogoffStatus) -> String? {
        switch status {
        case .failed(let reason): reason
        case .timedOut: t.logoffTimedOut
        default: nil
        }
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

        let hostLogs = store.logs.filter { $0.hostId == nil || $0.hostId == host.id }
        let filteredLogs = searchLogText.isEmpty
            ? hostLogs
            : hostLogs.filter { $0.message.localizedCaseInsensitiveContains(searchLogText) }

        return VStack(alignment: .leading, spacing: 16) {
            if let err = store.errorBanner {
                HStack {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(DesignTokens.roleDanger)
                    Text(err)
                        .font(.system(size: 12.5))
                        .foregroundStyle(DesignTokens.textPrimary)
                    Spacer()
                    Button(t.dismiss) { store.errorBanner = nil }
                        .buttonStyle(.bordered)
                }
                .padding(10)
                .background(DesignTokens.roleDangerBg)
                .overlay(RoundedRectangle(cornerRadius: 8).stroke(DesignTokens.roleDangerBorder, lineWidth: 1))
                .clipShape(RoundedRectangle(cornerRadius: 8))
            }

            // Header Bar
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 10) {
                        Text(host.name)
                            .font(DesignTokens.fontTitle)
                            .foregroundStyle(DesignTokens.textPrimary)
                        StateBadge(state: tel.state)
                    }
                    Text("\(host.username)@\(host.host):\(String(host.port)) · TLS: \(tlsPolicyLabel(host.tlsPolicy))")
                        .font(DesignTokens.fontMonoSmall)
                        .monospacedDigit()
                        .foregroundStyle(DesignTokens.textSecondary)
                }
                Spacer()
                HStack(spacing: 8) {
                    Button(t.edit) {
                        editingHost = host
                    }
                    .buttonStyle(.bordered)

                    if tel.state == .connected {
                        logoffButton(host, tel.logoff)
                    }

                    if isRunning {
                        Button(t.disconnect) {
                            store.disconnect(hostId: host.id)
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(DesignTokens.roleDanger)
                    } else {
                        Button(t.connect) {
                            store.connect(hostId: host.id)
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(DesignTokens.accent)
                    }
                }
            }

            if tel.state == .connected, let failure = logoffFailure(tel.logoff) {
                HStack {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(DesignTokens.roleDanger)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(t.logoffFailedTitle)
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(DesignTokens.textPrimary)
                        Text(failure)
                            .font(.system(size: 12))
                            .foregroundStyle(DesignTokens.textSecondary)
                    }
                    Spacer()
                }
                .padding(12)
                .background(DesignTokens.roleDangerBg)
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(DesignTokens.roleDangerBorder, lineWidth: 1))
                .clipShape(RoundedRectangle(cornerRadius: 10))
            }

            // Yielded Banner
            if case .yielded(let reason, let reclaim) = tel.state {
                HStack {
                    Image(systemName: "desktopcomputer")
                        .foregroundStyle(DesignTokens.roleWarning)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(t.sessionYieldedTitle)
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(DesignTokens.roleWarning)
                        Text(reclaim.map { t.autoReclaimIn(reason, $0) } ?? t.waitingManualReconnect(reason))
                            .font(.system(size: 12))
                            .monospacedDigit()
                            .foregroundStyle(DesignTokens.textSecondary)
                    }
                    Spacer()
                    Button(t.reconnectNow) {
                        store.connect(hostId: host.id)
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(DesignTokens.roleWarning)
                }
                .padding(12)
                .background(DesignTokens.roleWarningBg)
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(DesignTokens.roleWarningBorder, lineWidth: 1))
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
                        .font(DesignTokens.fontSection)
                        .foregroundStyle(DesignTokens.textPrimary)
                    Spacer()
                    Button(t.addRulePlus) {
                        showAddRuleSheet = true
                    }
                    .buttonStyle(.bordered)
                }

                Group {
                    if host.rules.isEmpty {
                        Text(t.noRules)
                            .font(.system(size: 12.5))
                            .foregroundStyle(DesignTokens.textSecondary)
                            .padding(18)
                            .frame(maxWidth: .infinity)
                    } else if host.rules.count <= 3 {
                        rulesRowsStack(host: host, telemetry: tel)
                    } else {
                        // Takes the space the collapsed log leaves free.
                        ScrollView {
                            rulesRowsStack(host: host, telemetry: tel)
                        }
                        // Shrinks while the log is open so both fit the minimum window height.
                        .frame(minHeight: logExpanded ? 120 : 196, maxHeight: .infinity)
                    }
                }
                .background(DesignTokens.surfaceCard)
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(DesignTokens.strokeDivider, lineWidth: 1))
                .clipShape(RoundedRectangle(cornerRadius: 10))
            }

            // Diagnostic log: collapsed by default, latest entry stays visible in the header.
            // Not a DisclosureGroup: on macOS it sizes its content to ideal height, so the log
            // ScrollView grew to full content height, overflowed the detail pane and never scrolled.
            VStack(alignment: .leading, spacing: 8) {
                Button {
                    withAnimation(.easeOut(duration: 0.2)) { logExpanded.toggle() }
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "chevron.right")
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(DesignTokens.textSecondary)
                            .rotationEffect(.degrees(logExpanded ? 90 : 0))
                        Text(t.diagnosticLogs)
                            .font(DesignTokens.fontSection)
                            .foregroundStyle(DesignTokens.textPrimary)
                            .fixedSize()
                        if let latest = hostLogs.last {
                            logLine(latest)
                                .lineLimit(1)
                        } else {
                            Text(t.noLogEntries)
                                .font(DesignTokens.fontMonoSmall)
                                .foregroundStyle(DesignTokens.textTertiary)
                        }
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)

                if logExpanded {
                    HStack {
                        TextField(t.filterLogs, text: $searchLogText)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: 220)
                        Spacer()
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
                                    .foregroundStyle(DesignTokens.roleSuccess)
                            } else {
                                Text(t.copyRedacted)
                            }
                        }
                        .buttonStyle(.bordered)
                    }

                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 4) {
                            ForEach(Array(filteredLogs.suffix(200).enumerated()), id: \.offset) { _, entry in
                                logLine(entry)
                            }
                        }
                        .textSelection(.enabled)
                        .padding(10)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .frame(minHeight: 120, maxHeight: .infinity)
                    .background(DesignTokens.surfaceLog)
                    .overlay(RoundedRectangle(cornerRadius: DesignTokens.radiusCard).stroke(DesignTokens.strokeDivider, lineWidth: 1))
                    .clipShape(RoundedRectangle(cornerRadius: DesignTokens.radiusCard))
                }
            }
            .frame(maxHeight: logExpanded ? .infinity : nil, alignment: .top)
        }
        .padding(20)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(DesignTokens.surfaceWindow)
    }

    private func logLine(_ entry: FfiLogEntry) -> some View {
        HStack(alignment: .top, spacing: 8) {
            // fixedSize: long messages must not compress the leading columns.
            Text(formatTimestampMs(entry.timestampMs))
                .font(DesignTokens.fontMonoSmall)
                .monospacedDigit()
                .foregroundStyle(DesignTokens.textTertiary)
                .fixedSize()
            Text(logLevelTag(entry.level))
                .font(DesignTokens.fontMonoSmall)
                .foregroundStyle(logLevelColor(entry.level))
                .fixedSize()
                .frame(width: 28, alignment: .leading)
            Text(entry.message)
                .font(DesignTokens.fontMonoSmall)
                .foregroundStyle(DesignTokens.textPrimary)
                .truncationMode(.tail)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func rulesRowsStack(host: FfiHostProfile, telemetry tel: FfiHostTelemetry) -> some View {
        VStack(spacing: 0) {
            ForEach(Array(host.rules.enumerated()), id: \.element.id) { idx, rule in
                let rt = tel.rules.first { $0.ruleId == rule.id }
                ruleRow(host: host, rule: rule, telemetry: rt)
                if idx < host.rules.count - 1 {
                    Divider().overlay(DesignTokens.strokeDivider)
                }
            }
        }
    }

    private func metricCard(_ title: String, _ value: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title)
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(DesignTokens.textSecondary)
            Text(value)
                .font(DesignTokens.fontMetric)
                .monospacedDigit()
                .foregroundStyle(DesignTokens.textPrimary)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(12)
        .background(DesignTokens.surfaceCard)
        .overlay(RoundedRectangle(cornerRadius: 10).stroke(DesignTokens.strokeDivider, lineWidth: 1))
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
            .tint(DesignTokens.accent)
            .accessibilityLabel(rule.name)

            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(rule.name)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(DesignTokens.textPrimary)
                    Text(rule.kind == .socks5 ? "SOCKS5" : "TCP")
                        .font(.system(size: 10, weight: .semibold, design: .monospaced))
                        .padding(.horizontal, 5)
                        .padding(.vertical, 1.5)
                        .background(DesignTokens.surfaceElevated)
                        .clipShape(RoundedRectangle(cornerRadius: 4))
                }
                if rule.kind == .socks5 {
                    Text("\(rule.bindAddr):\(String(rule.bindPort)) → \(t.dynamicSocks5)")
                        .font(DesignTokens.fontMonoSmall)
                        .monospacedDigit()
                        .foregroundStyle(DesignTokens.textSecondary)
                } else {
                    Text("\(rule.bindAddr):\(String(rule.bindPort)) → \(rule.targetHost):\(String(rule.targetPort))")
                        .font(DesignTokens.fontMonoSmall)
                        .monospacedDigit()
                        .foregroundStyle(DesignTokens.textSecondary)
                }
                if let err = telemetry?.lastError {
                    Text(err)
                        .font(DesignTokens.fontMonoSmall)
                        .foregroundStyle(DesignTokens.roleDanger)
                }
            }

            Spacer()

            if let rt = telemetry {
                VStack(alignment: .trailing, spacing: 2) {
                    Text(rt.listening ? t.listening(rt.activeConnections) : t.stopped)
                        .font(DesignTokens.fontMonoSmall)
                        .monospacedDigit()
                        .foregroundStyle(rt.listening ? DesignTokens.roleSuccess : DesignTokens.textTertiary)
                    Text("↑ \(formatBytes(rt.bytesTx))  ↓ \(formatBytes(rt.bytesRx))")
                        .font(DesignTokens.fontMonoSmall)
                        .monospacedDigit()
                        .foregroundStyle(DesignTokens.textTertiary)
                }
            }

            Button(t.edit) {
                editingRule = rule
            }
            .buttonStyle(.bordered)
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
        case .debug: return DesignTokens.textTertiary
        case .info: return DesignTokens.accent
        case .warn: return DesignTokens.roleWarning
        case .error: return DesignTokens.roleDanger
        }
    }
}

private struct SidebarHostRow: View {
    let host: FfiHostProfile
    let state: FfiHostState
    let isSelected: Bool
    let onSelect: () -> Void

    @State private var isHovered = false

    private var rowBackground: Color {
        if isSelected {
            return DesignTokens.accentSubtle
        } else if isHovered {
            return DesignTokens.surfaceHover
        }
        return Color.clear
    }

    var body: some View {
        Button(action: onSelect) {
            HStack(spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(host.name)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(DesignTokens.textPrimary)
                        .lineLimit(1)
                    Text("\(host.host):\(String(host.port))")
                        .font(DesignTokens.fontMonoSmall)
                        .monospacedDigit()
                        .foregroundStyle(DesignTokens.textSecondary)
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
    }
}

extension FfiHostProfile: Identifiable {}
extension FfiForwardRule: Identifiable {}
