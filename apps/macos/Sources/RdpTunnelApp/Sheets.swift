import RdpTunnelFFI
import SwiftUI

/// Bottom section of an editor sheet: red delete action plus its one-line consequence, confirmed in an alert.
private struct DeleteSection: View {
    @Environment(\.t) private var t
    let action: String
    let note: String
    let confirmTitle: String
    let confirmMessage: String
    let onConfirm: () -> Void
    @State private var confirming = false

    var body: some View {
        Section {
            Button(action, role: .destructive) { confirming = true }
                .buttonStyle(.borderless)
                .foregroundStyle(DesignTokens.roleDanger)
        } footer: {
            Text(note)
                .font(DesignTokens.fontCaption)
                .foregroundStyle(DesignTokens.textSecondary)
        }
        .alert(confirmTitle, isPresented: $confirming) {
            Button(t.cancel, role: .cancel) {}
            Button(t.delete, role: .destructive, action: onConfirm)
        } message: {
            Text(confirmMessage)
        }
    }
}

/// Cancel + primary action row under the form.
private struct SheetButtons: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.t) private var t
    let primary: String
    let onSave: () -> Void

    var body: some View {
        HStack {
            Spacer()
            Button(t.cancel) { dismiss() }
                .keyboardShortcut(.cancelAction)
            Button(primary, action: onSave)
                .keyboardShortcut(.defaultAction)
                .buttonStyle(.borderedProminent)
                .tint(DesignTokens.accent)
        }
        .padding(.horizontal, 20)
        .padding(.bottom, 16)
    }
}

/// Inline validation error shown as a form section footer.
private struct ValidationFooter: View {
    let message: String?

    var body: some View {
        if let message {
            Label(message, systemImage: "exclamationmark.triangle.fill")
                .font(DesignTokens.fontCaption)
                .foregroundStyle(DesignTokens.roleDanger)
        }
    }
}

struct HostEditorSheet: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.t) private var t
    let existing: FfiHostProfile?
    let onSave: (FfiHostProfile, String?) -> String?
    let onDelete: (() -> Void)?

    @State private var name: String
    @State private var host: String
    @State private var port: String
    @State private var username: String
    @State private var domain: String
    @State private var password: String = ""
    @State private var tlsPolicy: FfiTlsPolicy
    @State private var autoConnect: Bool
    @State private var validationError: String?

    init(
        existing: FfiHostProfile?,
        onSave: @escaping (FfiHostProfile, String?) -> String?,
        onDelete: (() -> Void)? = nil
    ) {
        self.existing = existing
        self.onSave = onSave
        self.onDelete = onDelete
        _name = State(initialValue: existing?.name ?? "")
        _host = State(initialValue: existing?.host ?? "")
        _port = State(initialValue: String(existing?.port ?? 3389))
        _username = State(initialValue: existing?.username ?? "")
        _domain = State(initialValue: existing?.domain ?? "")
        _tlsPolicy = State(initialValue: existing?.tlsPolicy ?? .tofu)
        _autoConnect = State(initialValue: existing?.autoConnect ?? false)
    }

    var body: some View {
        VStack(spacing: 0) {
            Form {
                Section {
                    TextField(t.displayName, text: $name, prompt: Text(t.displayNamePrompt))
                    TextField(t.hostOrIp, text: $host, prompt: Text(t.hostPrompt))
                    TextField(t.rdpPort, text: $port, prompt: Text("3389"))
                        .monospacedDigit()
                    TextField(t.username, text: $username, prompt: Text("Administrator"))
                    TextField(t.domain, text: $domain, prompt: Text(t.optional))
                    SecureField(
                        t.password,
                        text: $password,
                        prompt: Text(existing == nil ? t.passwordNewPrompt : t.passwordKeepPrompt)
                    )
                } header: {
                    Text(existing == nil ? t.addHostTitle : t.editHostTitle)
                        .font(DesignTokens.fontSection)
                        .foregroundStyle(DesignTokens.textPrimary)
                        .textCase(nil)
                } footer: {
                    ValidationFooter(message: validationError)
                }

                Section {
                    Picker(t.tlsPolicy, selection: $tlsPolicy) {
                        Text(t.tlsTofuOption).tag(FfiTlsPolicy.tofu)
                        Text(t.tlsStrictOption).tag(FfiTlsPolicy.strict)
                        Text(t.tlsInsecureOption).tag(FfiTlsPolicy.insecure)
                    }
                    Toggle(t.connectOnLaunch, isOn: $autoConnect)
                }

                if let existing, let onDelete {
                    DeleteSection(
                        action: t.deleteHostAction,
                        note: t.deleteHostNote,
                        confirmTitle: t.deleteHostTitle,
                        confirmMessage: t.deleteHostMessage(existing.name, "\(existing.host):\(String(existing.port))"),
                        onConfirm: {
                            onDelete()
                            dismiss()
                        }
                    )
                }
            }
            .formStyle(.grouped)

            SheetButtons(primary: t.save, onSave: saveHost)
        }
        .frame(width: 460)
        .fixedSize(horizontal: false, vertical: true)
    }

    private func saveHost() {
        let trimmedHost = host.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedUsername = username.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedName = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedDomain = domain.trimmingCharacters(in: .whitespacesAndNewlines)

        guard !trimmedHost.isEmpty else {
            validationError = t.cannotBeEmpty(t.hostOrIp)
            return
        }
        guard let parsedPort = parseValidPort(port) else {
            validationError = t.portRange(t.rdpPort)
            return
        }
        guard !trimmedUsername.isEmpty else {
            validationError = t.cannotBeEmpty(t.username)
            return
        }

        let profile = FfiHostProfile(
            id: existing?.id ?? UUID().uuidString,
            name: trimmedName.isEmpty ? trimmedHost : trimmedName,
            host: trimmedHost,
            port: parsedPort,
            username: trimmedUsername,
            domain: trimmedDomain.isEmpty ? nil : trimmedDomain,
            tlsPolicy: tlsPolicy,
            pinnedCertSha256: existing?.pinnedCertSha256,
            yieldPolicy: existing?.yieldPolicy ?? .waitManual,
            autoConnect: autoConnect,
            rules: existing?.rules ?? []
        )

        if let err = onSave(profile, password.isEmpty ? nil : password) {
            validationError = err
        } else {
            validationError = nil
            dismiss()
        }
    }
}

struct RuleEditorSheet: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.t) private var t
    let existing: FfiForwardRule?
    let onSave: (FfiForwardRule) -> String?
    let onDelete: (() -> Void)?

    @State private var name: String
    @State private var kind: FfiRuleKind
    @State private var bindAddr: String
    @State private var bindPort: String
    @State private var targetHost: String
    @State private var targetPort: String
    @State private var allowNonLoopback: Bool
    @State private var validationError: String?

    init(
        existing: FfiForwardRule? = nil,
        onSave: @escaping (FfiForwardRule) -> String?,
        onDelete: (() -> Void)? = nil
    ) {
        self.existing = existing
        self.onSave = onSave
        self.onDelete = onDelete
        _name = State(initialValue: existing?.name ?? "")
        _kind = State(initialValue: existing?.kind ?? .tcp)
        _bindAddr = State(initialValue: existing?.bindAddr ?? "127.0.0.1")
        _bindPort = State(initialValue: existing.map { String($0.bindPort) } ?? "2222")
        _targetHost = State(initialValue: (existing?.targetHost.isEmpty ?? true) ? "10.0.0.10" : (existing?.targetHost ?? "10.0.0.10"))
        _targetPort = State(initialValue: (existing?.targetPort ?? 0) == 0 ? "22" : String(existing?.targetPort ?? 22))
        _allowNonLoopback = State(initialValue: existing?.allowNonLoopback ?? false)
    }

    var body: some View {
        VStack(spacing: 0) {
            Form {
                Section {
                    TextField(
                        t.ruleName,
                        text: $name,
                        prompt: Text(kind == .socks5 ? "SOCKS5" : "TCP \(bindPort)")
                    )
                    Picker(t.ruleType, selection: $kind) {
                        Text(t.tcpForward).tag(FfiRuleKind.tcp)
                        Text(t.socks5Proxy).tag(FfiRuleKind.socks5)
                    }
                } header: {
                    Text(existing == nil ? t.addRuleTitle : t.editRuleTitle)
                        .font(DesignTokens.fontSection)
                        .foregroundStyle(DesignTokens.textPrimary)
                        .textCase(nil)
                }

                Section {
                    TextField(t.localBindAddress, text: $bindAddr, prompt: Text("127.0.0.1"))
                    TextField(t.localBindPort, text: $bindPort, prompt: Text(kind == .socks5 ? "1080" : "2222"))
                        .monospacedDigit()
                    if kind == .tcp {
                        TextField(t.remoteTargetHost, text: $targetHost, prompt: Text("10.0.0.10"))
                        TextField(t.remoteTargetPort, text: $targetPort, prompt: Text("22"))
                            .monospacedDigit()
                    }
                    Toggle(t.allowLanBind, isOn: $allowNonLoopback)
                } footer: {
                    ValidationFooter(message: validationError)
                }

                if let existing, let onDelete {
                    DeleteSection(
                        action: t.deleteRuleAction,
                        note: t.deleteRuleNote,
                        confirmTitle: t.deleteRuleTitle,
                        confirmMessage: t.deleteRuleMessage(existing.name, "\(existing.bindAddr):\(String(existing.bindPort))"),
                        onConfirm: {
                            onDelete()
                            dismiss()
                        }
                    )
                }
            }
            .formStyle(.grouped)

            SheetButtons(primary: existing == nil ? t.addRule : t.save, onSave: saveRule)
        }
        .frame(width: 460)
        .fixedSize(horizontal: false, vertical: true)
        .onChange(of: kind) { _, newKind in
            if newKind == .socks5 && bindPort.trimmingCharacters(in: .whitespacesAndNewlines) == "2222" {
                bindPort = "1080"
            }
            validationError = nil
        }
    }

    private func saveRule() {
        let trimmedBindAddr = bindAddr.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedName = name.trimmingCharacters(in: .whitespacesAndNewlines)

        guard !trimmedBindAddr.isEmpty else {
            validationError = t.cannotBeEmpty(t.localBindAddress)
            return
        }
        guard let parsedBindPort = parseValidPort(bindPort) else {
            validationError = t.portRange(t.localBindPort)
            return
        }

        let resolvedTargetHost: String
        let resolvedTargetPort: UInt16
        if kind == .tcp {
            let trimmedTarget = targetHost.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmedTarget.isEmpty else {
                validationError = t.tcpTargetHostEmpty
                return
            }
            guard let parsedTargetPort = parseValidPort(targetPort) else {
                validationError = t.portRange(t.remoteTargetPort)
                return
            }
            resolvedTargetHost = trimmedTarget
            resolvedTargetPort = parsedTargetPort
        } else {
            resolvedTargetHost = ""
            resolvedTargetPort = 0
        }

        let rule = FfiForwardRule(
            id: existing?.id ?? UUID().uuidString,
            name: trimmedName.isEmpty ? (kind == .socks5 ? "SOCKS5" : "TCP \(String(parsedBindPort))") : trimmedName,
            kind: kind,
            bindAddr: trimmedBindAddr,
            bindPort: parsedBindPort,
            targetHost: resolvedTargetHost,
            targetPort: resolvedTargetPort,
            enabled: existing?.enabled ?? true,
            allowNonLoopback: allowNonLoopback
        )

        if let err = onSave(rule) {
            validationError = err
        } else {
            validationError = nil
            dismiss()
        }
    }
}
