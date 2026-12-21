import RdpTunnelFFI
import SwiftUI

/// Typed UI string table. One instance per language; the memberwise init makes a missing translation a compile error.
/// Brand names, addresses, ports and protocol identifiers (TCP, SOCKS5, SHA-256) stay untranslated.
struct L10n: Sendable {
    // Status names
    let idle: String
    let connecting: String
    let connected: String
    let retry: @Sendable (_ attempt: UInt32, _ secs: UInt64) -> String
    let yielded: String
    let yieldedSecs: @Sendable (UInt64) -> String
    let authFailed: String
    let trustCert: String
    let error: String

    // Common actions
    let connect: String
    let disconnect: String
    let reconnect: String
    let disconnectAll: String
    let quit: String
    let cancel: String
    let save: String
    let edit: String
    let delete: String
    let dismiss: String

    // UI preferences
    let language: String
    let appearance: String
    let followSystem: String
    let light: String
    let dark: String

    // App update
    let updateCheck: String
    let updateChecking: String
    let updateUpToDate: String
    let updateCheckFailed: @Sendable (String) -> String
    let updateNewVersion: @Sendable (String) -> String
    let updateTitle: @Sendable (String) -> String
    let updateCurrent: @Sendable (_ current: String, _ date: String) -> String
    let updateViewOnGitHub: String
    let updateDisconnects: @Sendable (Int) -> String
    let updateLater: String
    let updateDownloadAndUpdate: String
    let updateDownloading: @Sendable (_ done: String, _ total: String) -> String
    let updateInstalling: String
    let updateNetwork: String
    let updateNetworkHint: String
    let updateRateLimited: String
    let updateAssetMissing: String
    let updateChecksum: String
    let updateNotWritable: String
    let updateDownloadManually: String

    // Popover
    let console: String
    let consoleTitle: String
    let popoverSummary: @Sendable (_ connected: Int, _ streams: UInt32) -> String
    let certTrustRequired: String
    let review: String
    let noHosts: String
    let addHostInConsole: String
    let launchAtLogin: String
    let rulesCount: @Sendable (Int) -> String

    // Console
    let trustCertTitle: String
    let trustAndPin: String
    let certPromptMessage: @Sendable (_ endpoint: String, _ sha256: String, _ detail: String) -> String
    let deleteHostTitle: String
    let deleteHostMessage: @Sendable (_ name: String, _ address: String) -> String
    let deleteRuleTitle: String
    let deleteRuleMessage: @Sendable (_ name: String, _ address: String) -> String
    let hosts: String
    let addRdpHost: String
    let emptyDetailBody: String
    let addWindowsHost: String
    let tlsStrict: String
    let tlsTofu: String
    let tlsInsecure: String
    let sessionYieldedTitle: String
    let autoReclaimIn: @Sendable (_ reason: String, _ secs: UInt64) -> String
    let waitingManualReconnect: @Sendable (_ reason: String) -> String
    let reconnectNow: String
    let metricActiveStreams: String
    let metricUplink: String
    let metricDownlink: String
    let metricAgentGen: String
    let forwardingRules: String
    let addRulePlus: String
    let noRules: String
    let diagnosticLogs: String
    let filterLogs: String
    let copied: String
    let copyRedacted: String
    let dynamicSocks5: String
    let listening: @Sendable (_ active: UInt32) -> String
    let stopped: String
    let addHost: String
    let noLogEntries: String
    let deleteHostAction: String
    let deleteHostNote: String
    let deleteRuleAction: String
    let deleteRuleNote: String

    // Host sheet
    let addHostTitle: String
    let editHostTitle: String
    let displayName: String
    let hostOrIp: String
    let rdpPort: String
    let username: String
    let domain: String
    let password: String
    let tlsPolicy: String
    let autoConnect: String
    let displayNamePrompt: String
    let hostPrompt: String
    let optional: String
    let passwordNewPrompt: String
    let passwordKeepPrompt: String
    let tlsTofuOption: String
    let tlsStrictOption: String
    let tlsInsecureOption: String
    let connectOnLaunch: String
    let cannotBeEmpty: @Sendable (_ field: String) -> String
    let portRange: @Sendable (_ field: String) -> String

    // Rule sheet
    let addRuleTitle: String
    let editRuleTitle: String
    let ruleName: String
    let ruleType: String
    let tcpForward: String
    let socks5Proxy: String
    let localBindAddress: String
    let localBindPort: String
    let remoteTargetHost: String
    let remoteTargetPort: String
    let nonLoopbackBind: String
    let allowLanBind: String
    let addRule: String
    let tcpTargetHostEmpty: String

    // Store messages and notifications
    let coreInitFailed: @Sendable (String) -> String
    let coreNotInitialized: String
    let launchAtLoginFailed: @Sendable (String) -> String
    let notifYieldedTitle: String
    let notifAuthFailedTitle: String
    let notifCertTitle: String
    let notifCertBody: @Sendable (_ host: String, _ endpoint: String) -> String

    /// Resolves a preference (Follow System → OS first preferred language) to a string table.
    static func resolve(_ pref: FfiUiLanguage) -> L10n {
        ffiResolveLanguage(pref: pref, osTag: Locale.preferredLanguages.first) == .zhHans ? .zhHans : .en
    }

    static let en = L10n(
        idle: "Idle",
        connecting: "Connecting",
        connected: "Connected",
        retry: { "Retry #\($0) (\($1)s)" },
        yielded: "Yielded",
        yieldedSecs: { "Yielded (\($0)s)" },
        authFailed: "Auth Failed",
        trustCert: "Trust Cert",
        error: "Error",
        connect: "Connect",
        disconnect: "Disconnect",
        reconnect: "Reconnect",
        disconnectAll: "Disconnect All",
        quit: "Quit",
        cancel: "Cancel",
        save: "Save",
        edit: "Edit",
        delete: "Delete",
        dismiss: "Dismiss",
        language: "Language",
        appearance: "Appearance",
        followSystem: "Follow System",
        light: "Light",
        dark: "Dark",
        updateCheck: "Check for Updates",
        updateChecking: "Checking…",
        updateUpToDate: "Up to date",
        updateCheckFailed: { "Check failed: \($0)" },
        updateNewVersion: { "New version v\($0)" },
        updateTitle: { "Version \($0) is available" },
        updateCurrent: { "Current version v\($0) · released \($1)" },
        updateViewOnGitHub: "View on GitHub",
        updateDisconnects: { "Updating disconnects \($0) connected \($0 == 1 ? "host" : "hosts")" },
        updateLater: "Later",
        updateDownloadAndUpdate: "Download and Update",
        updateDownloading: { "Downloading… \($0) / \($1)" },
        updateInstalling: "Installing…",
        updateNetwork: "Can't reach GitHub",
        updateNetworkHint: "Check your network or proxy settings, then try again.",
        updateRateLimited: "Too many requests, try again later",
        updateAssetMissing: "This release has no package for this platform",
        updateChecksum: "Checksum mismatch, update not installed",
        updateNotWritable: "Cannot replace the application files",
        updateDownloadManually: "Download from GitHub",
        console: "Console",
        consoleTitle: "RDP Tunnel Console",
        popoverSummary: { connected, streams in
            "\(connected) connected · \(streams) active \(streams == 1 ? "stream" : "streams")"
        },
        certTrustRequired: "Certificate Trust Required",
        review: "Review",
        noHosts: "No Windows hosts configured",
        addHostInConsole: "Add Host in Console",
        launchAtLogin: "Launch at Login",
        rulesCount: { $0 == 1 ? "1 rule" : "\($0) rules" },
        trustCertTitle: "Trust RDP TLS Certificate?",
        trustAndPin: "Trust & Pin SHA-256",
        certPromptMessage: { "Endpoint: \($0)\nSHA-256: \($1)\n\($2)" },
        deleteHostTitle: "Delete Host?",
        deleteHostMessage: {
            "Delete \"\($0)\" (\($1)) and all its forwarding rules? Active connections for this host will be disconnected."
        },
        deleteRuleTitle: "Delete Forwarding Rule?",
        deleteRuleMessage: { "Remove rule \"\($0)\" on \($1)?" },
        hosts: "Hosts",
        addRdpHost: "Add Windows RDP Host",
        emptyDetailBody: "Add a Windows host running win-agent to start headless TCP and SOCKS5 forwarding over the rdptun virtual channel.",
        addWindowsHost: "Add Windows Host",
        tlsStrict: "Strict CA",
        tlsTofu: "TOFU Pin",
        tlsInsecure: "Insecure",
        sessionYieldedTitle: "Session Yielded to Interactive Desktop",
        autoReclaimIn: { "\($0) — auto-reclaim in \($1)s" },
        waitingManualReconnect: { "\($0) — waiting for manual reconnect." },
        reconnectNow: "Reconnect Now",
        metricActiveStreams: "Active Streams",
        metricUplink: "Uplink (TX)",
        metricDownlink: "Downlink (RX)",
        metricAgentGen: "Agent Gen",
        forwardingRules: "Forwarding Rules",
        addRulePlus: "+ Add Rule",
        noRules: "No TCP or SOCKS5 forwarding rules yet.",
        diagnosticLogs: "Diagnostic Logs",
        filterLogs: "Filter logs...",
        copied: "Copied",
        copyRedacted: "Copy Redacted",
        dynamicSocks5: "dynamic SOCKS5",
        listening: { "Listening · \($0) active" },
        stopped: "Stopped",
        addHost: "Add Host",
        noLogEntries: "No log entries",
        deleteHostAction: "Delete Host…",
        deleteHostNote: "Disconnects the tunnel and removes all of this host's forwarding rules.",
        deleteRuleAction: "Delete Rule…",
        deleteRuleNote: "Stops listening on this port and removes the rule.",
        addHostTitle: "Add Windows RDP Host",
        editHostTitle: "Edit Host",
        displayName: "Display Name",
        hostOrIp: "Host / IP",
        rdpPort: "RDP Port",
        username: "Username",
        domain: "Domain",
        password: "Password",
        tlsPolicy: "TLS Policy",
        autoConnect: "Auto-Connect",
        displayNamePrompt: "Defaults to host address",
        hostPrompt: "192.168.1.10 or win.local",
        optional: "Optional",
        passwordNewPrompt: "Encrypted locally",
        passwordKeepPrompt: "Leave blank to keep",
        tlsTofuOption: "TOFU (Trust on First Use)",
        tlsStrictOption: "Strict System CA",
        tlsInsecureOption: "Insecure (Skip Verify)",
        connectOnLaunch: "Connect on launch",
        cannotBeEmpty: { "\($0) cannot be empty." },
        portRange: { "\($0) must be an integer between 1 and 65535." },
        addRuleTitle: "Add Forwarding Rule",
        editRuleTitle: "Edit Forwarding Rule",
        ruleName: "Rule Name",
        ruleType: "Type",
        tcpForward: "TCP Port Forward",
        socks5Proxy: "SOCKS5 Proxy",
        localBindAddress: "Local Bind Address",
        localBindPort: "Local Bind Port",
        remoteTargetHost: "Remote Target Host",
        remoteTargetPort: "Remote Target Port",
        nonLoopbackBind: "Non-Loopback Bind",
        allowLanBind: "Allow 0.0.0.0 / LAN bind",
        addRule: "Add Rule",
        tcpTargetHostEmpty: "Remote Target Host cannot be empty for TCP rules.",
        coreInitFailed: { "Failed to initialize tunnel core: \($0)" },
        coreNotInitialized: "Tunnel core is not initialized.",
        launchAtLoginFailed: { "Launch at login update failed: \($0)" },
        notifYieldedTitle: "RDP Session Yielded",
        notifAuthFailedTitle: "RDP Authentication Failed",
        notifCertTitle: "Untrusted RDP Certificate",
        notifCertBody: { "\($0) (\($1)) requires certificate confirmation." }
    )

    static let zhHans = L10n(
        idle: "空闲",
        connecting: "连接中",
        connected: "已连接",
        retry: { "重试 #\($0)（\($1) 秒）" },
        yielded: "已让出",
        yieldedSecs: { "已让出（\($0) 秒）" },
        authFailed: "认证失败",
        trustCert: "信任证书",
        error: "错误",
        connect: "连接",
        disconnect: "断开",
        reconnect: "重新连接",
        disconnectAll: "全部断开",
        quit: "退出",
        cancel: "取消",
        save: "保存",
        edit: "编辑",
        delete: "删除",
        dismiss: "关闭",
        language: "语言",
        appearance: "外观",
        followSystem: "跟随系统",
        light: "浅色",
        dark: "深色",
        updateCheck: "检查更新",
        updateChecking: "正在检查…",
        updateUpToDate: "已是最新版本",
        updateCheckFailed: { "检查失败：\($0)" },
        updateNewVersion: { "新版本 v\($0)" },
        updateTitle: { "发现新版本 v\($0)" },
        updateCurrent: { "当前版本 v\($0) · \($1) 发布" },
        updateViewOnGitHub: "在 GitHub 查看",
        updateDisconnects: { "更新会断开 \($0) 个已连接的主机" },
        updateLater: "稍后再说",
        updateDownloadAndUpdate: "下载并更新",
        updateDownloading: { "正在下载… \($0) / \($1)" },
        updateInstalling: "正在安装…",
        updateNetwork: "无法连接 GitHub",
        updateNetworkHint: "请检查网络或代理设置后重试。",
        updateRateLimited: "请求过于频繁，请稍后再试",
        updateAssetMissing: "此版本没有适用于本平台的安装包",
        updateChecksum: "校验失败，未安装更新",
        updateNotWritable: "无法替换应用文件",
        updateDownloadManually: "在 GitHub 下载",
        console: "控制台",
        consoleTitle: "RDP Tunnel 控制台",
        popoverSummary: { "已连接 \($0) 台 · \($1) 个活动数据流" },
        certTrustRequired: "需要信任证书",
        review: "查看",
        noHosts: "尚未配置 Windows 主机",
        addHostInConsole: "在控制台中添加主机",
        launchAtLogin: "登录时启动",
        rulesCount: { "\($0) 条规则" },
        trustCertTitle: "信任 RDP TLS 证书？",
        trustAndPin: "信任并固定 SHA-256",
        certPromptMessage: { "端点：\($0)\nSHA-256：\($1)\n\($2)" },
        deleteHostTitle: "删除主机？",
        deleteHostMessage: { "删除“\($0)”（\($1)）及其全部转发规则？该主机的活动连接将被断开。" },
        deleteRuleTitle: "删除转发规则？",
        deleteRuleMessage: { "删除位于 \($1) 的规则“\($0)”？" },
        hosts: "主机",
        addRdpHost: "添加 Windows RDP 主机",
        emptyDetailBody: "添加一台运行 win-agent 的 Windows 主机，即可通过 rdptun 虚拟通道进行无界面的 TCP 与 SOCKS5 转发。",
        addWindowsHost: "添加 Windows 主机",
        tlsStrict: "严格 CA",
        tlsTofu: "TOFU 固定",
        tlsInsecure: "不安全",
        sessionYieldedTitle: "会话已让给交互式桌面",
        autoReclaimIn: { "\($0) — \($1) 秒后自动收回" },
        waitingManualReconnect: { "\($0) — 等待手动重连。" },
        reconnectNow: "立即重连",
        metricActiveStreams: "活动数据流",
        metricUplink: "上行 (TX)",
        metricDownlink: "下行 (RX)",
        metricAgentGen: "Agent 代次",
        forwardingRules: "转发规则",
        addRulePlus: "+ 添加规则",
        noRules: "尚无 TCP 或 SOCKS5 转发规则。",
        diagnosticLogs: "诊断日志",
        filterLogs: "筛选日志…",
        copied: "已复制",
        copyRedacted: "复制（已脱敏）",
        dynamicSocks5: "动态 SOCKS5",
        listening: { "监听中 · \($0) 个连接" },
        stopped: "已停止",
        addHost: "添加主机",
        noLogEntries: "暂无日志",
        deleteHostAction: "删除此主机…",
        deleteHostNote: "将断开隧道，并删除该主机的全部转发规则。",
        deleteRuleAction: "删除此规则…",
        deleteRuleNote: "将停止该端口的监听，并删除此规则。",
        addHostTitle: "添加 Windows RDP 主机",
        editHostTitle: "编辑主机",
        displayName: "显示名称",
        hostOrIp: "主机 / IP",
        rdpPort: "RDP 端口",
        username: "用户名",
        domain: "域",
        password: "密码",
        tlsPolicy: "TLS 策略",
        autoConnect: "自动连接",
        displayNamePrompt: "默认使用主机地址",
        hostPrompt: "192.168.1.10 或 win.local",
        optional: "可选",
        passwordNewPrompt: "仅在本机加密保存",
        passwordKeepPrompt: "留空则保持不变",
        tlsTofuOption: "TOFU（首次使用时信任）",
        tlsStrictOption: "严格系统 CA",
        tlsInsecureOption: "不安全（跳过验证）",
        connectOnLaunch: "启动时连接",
        cannotBeEmpty: { "\($0)不能为空。" },
        portRange: { "\($0)必须是 1 到 65535 之间的整数。" },
        addRuleTitle: "添加转发规则",
        editRuleTitle: "编辑转发规则",
        ruleName: "规则名称",
        ruleType: "类型",
        tcpForward: "TCP 端口转发",
        socks5Proxy: "SOCKS5 代理",
        localBindAddress: "本地绑定地址",
        localBindPort: "本地绑定端口",
        remoteTargetHost: "远程目标主机",
        remoteTargetPort: "远程目标端口",
        nonLoopbackBind: "非回环绑定",
        allowLanBind: "允许 0.0.0.0 / 局域网绑定",
        addRule: "添加规则",
        tcpTargetHostEmpty: "TCP 规则的远程目标主机不能为空。",
        coreInitFailed: { "隧道核心初始化失败：\($0)" },
        coreNotInitialized: "隧道核心未初始化。",
        launchAtLoginFailed: { "更新“登录时启动”失败：\($0)" },
        notifYieldedTitle: "RDP 会话已让出",
        notifAuthFailedTitle: "RDP 认证失败",
        notifCertTitle: "不受信任的 RDP 证书",
        notifCertBody: { "\($0)（\($1)）需要确认证书。" }
    )
}

private struct L10nKey: EnvironmentKey {
    static let defaultValue = L10n.en
}

extension EnvironmentValues {
    var t: L10n {
        get { self[L10nKey.self] }
        set { self[L10nKey.self] = newValue }
    }
}

/// Console sidebar footer controls (Stitch screen 80af3378…): icon segmented Appearance switch + globe Language menu.
struct UiPrefsPickers: View {
    @EnvironmentObject var store: TunnelStore
    @Environment(\.t) private var t

    var body: some View {
        HStack(spacing: 8) {
            HStack(spacing: 2) {
                themeSegment(.system, icon: "circle.lefthalf.filled", name: t.followSystem)
                themeSegment(.light, icon: "sun.max", name: t.light)
                themeSegment(.dark, icon: "moon", name: t.dark)
            }
            .padding(2)
            .background(DesignTokens.controlTrack, in: RoundedRectangle(cornerRadius: 6))
            .animation(.easeOut(duration: 0.2), value: store.themePref)

            Spacer(minLength: 0)

            Menu {
                Picker(t.language, selection: Binding(
                    get: { store.languagePref },
                    set: { store.setUiPrefs(language: $0) }
                )) {
                    ForEach(languages, id: \.0) { Text($0.1).tag($0.0) }
                }
                .pickerStyle(.inline)
                .labelsHidden()
            } label: {
                Label(languageName(store.languagePref), systemImage: "globe")
                    .font(.system(size: 12, weight: .medium))
                    .padding(.horizontal, 6)
                    .frame(height: 26)
                    .contentShape(Rectangle())
            }
            // .borderlessButton draws the label via AppKit and drops the font/foreground below.
            .menuStyle(.button)
            .buttonStyle(.plain)
            .menuIndicator(.hidden)
            .fixedSize()
            .foregroundStyle(DesignTokens.textSecondary)
            .help("\(t.language): \(languageName(store.languagePref))")
            .accessibilityLabel(t.language)
            .accessibilityValue(languageName(store.languagePref))
        }
    }

    private var languages: [(FfiUiLanguage, String)] {
        [(.system, t.followSystem), (.zhHans, "简体中文"), (.en, "English")]
    }

    private func languageName(_ lang: FfiUiLanguage) -> String {
        languages.first { $0.0 == lang }?.1 ?? t.followSystem
    }

    private func themeSegment(_ theme: FfiUiTheme, icon: String, name: String) -> some View {
        let selected = store.themePref == theme
        return Button {
            store.setUiPrefs(theme: theme)
        } label: {
            Image(systemName: icon)
                .font(.system(size: 12, weight: .medium))
                .frame(width: 28, height: 22)
                .foregroundStyle(selected ? DesignTokens.textPrimary : DesignTokens.textTertiary)
                .background {
                    if selected {
                        RoundedRectangle(cornerRadius: 4).fill(DesignTokens.controlSelected)
                    }
                }
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help("\(t.appearance): \(name)")
        .accessibilityLabel("\(t.appearance): \(name)")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}
