import RdpTunnelFFI
import SwiftUI

private struct SheetFormRow<Content: View>: View {
    let label: String
    let labelWidth: CGFloat
    @ViewBuilder let content: () -> Content

    var body: some View {
        HStack(alignment: .center, spacing: 12) {
            Text(label)
                .font(.system(size: 12.5, weight: .medium))
                .foregroundStyle(VibrancyTokens.textSecondary)
                .lineLimit(1)
                .frame(width: labelWidth, alignment: .trailing)
            content()
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 9)
    }
}

private struct SheetInlineError: View {
    let message: String

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            Image(systemName: "exclamationmark.triangle.fill")
                .font(.system(size: 12))
                .foregroundStyle(VibrancyTokens.systemRed)
                .padding(.top, 1)
            Text(message)
                .font(.system(size: 12))
                .foregroundStyle(VibrancyTokens.textPrimary)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
        }
        .padding(10)
        .background(VibrancyTokens.systemRed.opacity(0.14))
        .overlay(
            RoundedRectangle(cornerRadius: 8)
                .stroke(VibrancyTokens.systemRed.opacity(0.35), lineWidth: 1)
        )
        .clipShape(RoundedRectangle(cornerRadius: 8))
    }
}

struct HostEditorSheet: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.t) private var t
    let existing: FfiHostProfile?
    let onSave: (FfiHostProfile, String?) -> String?

    @State private var name: String
    @State private var host: String
    @State private var port: String
    @State private var username: String
    @State private var domain: String
    @State private var password: String = ""
    @State private var tlsPolicy: FfiTlsPolicy
    @State private var autoConnect: Bool
    @State private var validationError: String?

    init(existing: FfiHostProfile?, onSave: @escaping (FfiHostProfile, String?) -> String?) {
        self.existing = existing
        self.onSave = onSave
        _name = State(initialValue: existing?.name ?? "")
        _host = State(initialValue: existing?.host ?? "")
        _port = State(initialValue: String(existing?.port ?? 3389))
        _username = State(initialValue: existing?.username ?? "")
        _domain = State(initialValue: existing?.domain ?? "")
        _tlsPolicy = State(initialValue: existing?.tlsPolicy ?? .tofu)
        _autoConnect = State(initialValue: existing?.autoConnect ?? false)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(existing == nil ? t.addHostTitle : t.editHostTitle)
                .font(VibrancyTokens.serifSection)
                .foregroundStyle(VibrancyTokens.textPrimary)

            VStack(spacing: 0) {
                SheetFormRow(label: t.displayName, labelWidth: 112) {
                    TextField("", text: $name, prompt: Text(t.displayNamePrompt))
                        .textFieldStyle(.roundedBorder)
                }
                Divider().overlay(VibrancyTokens.hairline)
                SheetFormRow(label: t.hostOrIp, labelWidth: 112) {
                    TextField("", text: $host, prompt: Text(t.hostPrompt))
                        .textFieldStyle(.roundedBorder)
                }
                Divider().overlay(VibrancyTokens.hairline)
                SheetFormRow(label: t.rdpPort, labelWidth: 112) {
                    TextField("", text: $port, prompt: Text("3389"))
                        .textFieldStyle(.roundedBorder)
                        .monospacedDigit()
                }
                Divider().overlay(VibrancyTokens.hairline)
                SheetFormRow(label: t.username, labelWidth: 112) {
                    TextField("", text: $username, prompt: Text("Administrator"))
                        .textFieldStyle(.roundedBorder)
                }
                Divider().overlay(VibrancyTokens.hairline)
                SheetFormRow(label: t.domain, labelWidth: 112) {
                    TextField("", text: $domain, prompt: Text(t.optional))
                        .textFieldStyle(.roundedBorder)
                }
                Divider().overlay(VibrancyTokens.hairline)
                SheetFormRow(label: t.password, labelWidth: 112) {
                    SecureField(
                        "",
                        text: $password,
                        prompt: Text(existing == nil ? t.passwordNewPrompt : t.passwordKeepPrompt)
                    )
                    .textFieldStyle(.roundedBorder)
                }
                Divider().overlay(VibrancyTokens.hairline)
                SheetFormRow(label: t.tlsPolicy, labelWidth: 112) {
                    Picker("", selection: $tlsPolicy) {
                        Text(t.tlsTofuOption).tag(FfiTlsPolicy.tofu)
                        Text(t.tlsStrictOption).tag(FfiTlsPolicy.strict)
                        Text(t.tlsInsecureOption).tag(FfiTlsPolicy.insecure)
                    }
                    .labelsHidden()
                }
                Divider().overlay(VibrancyTokens.hairline)
                SheetFormRow(label: t.autoConnect, labelWidth: 112) {
                    Toggle(t.connectOnLaunch, isOn: $autoConnect)
                        .toggleStyle(.switch)
                        .controlSize(.small)
                        .tint(VibrancyTokens.systemBlue)
                        .font(.system(size: 12.5))
                        .foregroundStyle(VibrancyTokens.textPrimary)
                }
            }
            .background(VibrancyTokens.bgMid)
            .overlay(
                RoundedRectangle(cornerRadius: 10)
                    .stroke(VibrancyTokens.hairline, lineWidth: 1)
            )
            .clipShape(RoundedRectangle(cornerRadius: 10))

            if let err = validationError {
                SheetInlineError(message: err)
            }

            HStack {
                Spacer()
                Button(t.cancel) { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button(t.save) { saveHost() }
                    .keyboardShortcut(.defaultAction)
                    .buttonStyle(.borderedProminent)
                    .tint(VibrancyTokens.systemBlue)
            }
        }
        .padding(18)
        .frame(width: 440)
        .fixedSize(horizontal: false, vertical: true)
        .background(VibrancyTokens.bgDeep)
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

    @State private var name: String
    @State private var kind: FfiRuleKind
    @State private var bindAddr: String
    @State private var bindPort: String
    @State private var targetHost: String
    @State private var targetPort: String
    @State private var allowNonLoopback: Bool
    @State private var validationError: String?

    init(existing: FfiForwardRule? = nil, onSave: @escaping (FfiForwardRule) -> String?) {
        self.existing = existing
        self.onSave = onSave
        _name = State(initialValue: existing?.name ?? "")
        _kind = State(initialValue: existing?.kind ?? .tcp)
        _bindAddr = State(initialValue: existing?.bindAddr ?? "127.0.0.1")
        _bindPort = State(initialValue: existing.map { String($0.bindPort) } ?? "2222")
        _targetHost = State(initialValue: (existing?.targetHost.isEmpty ?? true) ? "10.0.0.10" : (existing?.targetHost ?? "10.0.0.10"))
        _targetPort = State(initialValue: (existing?.targetPort ?? 0) == 0 ? "22" : String(existing?.targetPort ?? 22))
        _allowNonLoopback = State(initialValue: existing?.allowNonLoopback ?? false)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(existing == nil ? t.addRuleTitle : t.editRuleTitle)
                .font(VibrancyTokens.serifSection)
                .foregroundStyle(VibrancyTokens.textPrimary)

            VStack(spacing: 0) {
                SheetFormRow(label: t.ruleName, labelWidth: 132) {
                    TextField(
                        "",
                        text: $name,
                        prompt: Text(kind == .socks5 ? "SOCKS5" : "TCP \(bindPort)")
                    )
                    .textFieldStyle(.roundedBorder)
                }
                Divider().overlay(VibrancyTokens.hairline)
                SheetFormRow(label: t.ruleType, labelWidth: 132) {
                    Picker("", selection: $kind) {
                        Text(t.tcpForward).tag(FfiRuleKind.tcp)
                        Text(t.socks5Proxy).tag(FfiRuleKind.socks5)
                    }
                    .labelsHidden()
                }
                Divider().overlay(VibrancyTokens.hairline)
                SheetFormRow(label: t.localBindAddress, labelWidth: 132) {
                    TextField("", text: $bindAddr, prompt: Text("127.0.0.1"))
                        .textFieldStyle(.roundedBorder)
                }
                Divider().overlay(VibrancyTokens.hairline)
                SheetFormRow(label: t.localBindPort, labelWidth: 132) {
                    TextField("", text: $bindPort, prompt: Text(kind == .socks5 ? "1080" : "2222"))
                        .textFieldStyle(.roundedBorder)
                        .monospacedDigit()
                }
                if kind == .tcp {
                    Divider().overlay(VibrancyTokens.hairline)
                    SheetFormRow(label: t.remoteTargetHost, labelWidth: 132) {
                        TextField("", text: $targetHost, prompt: Text("10.0.0.10"))
                            .textFieldStyle(.roundedBorder)
                    }
                    Divider().overlay(VibrancyTokens.hairline)
                    SheetFormRow(label: t.remoteTargetPort, labelWidth: 132) {
                        TextField("", text: $targetPort, prompt: Text("22"))
                            .textFieldStyle(.roundedBorder)
                            .monospacedDigit()
                    }
                }
                Divider().overlay(VibrancyTokens.hairline)
                SheetFormRow(label: t.nonLoopbackBind, labelWidth: 132) {
                    Toggle(t.allowLanBind, isOn: $allowNonLoopback)
                        .toggleStyle(.switch)
                        .controlSize(.small)
                        .tint(VibrancyTokens.systemBlue)
                        .font(.system(size: 12.5))
                        .foregroundStyle(VibrancyTokens.textPrimary)
                }
            }
            .background(VibrancyTokens.bgMid)
            .overlay(
                RoundedRectangle(cornerRadius: 10)
                    .stroke(VibrancyTokens.hairline, lineWidth: 1)
            )
            .clipShape(RoundedRectangle(cornerRadius: 10))

            if let err = validationError {
                SheetInlineError(message: err)
            }

            HStack {
                Spacer()
                Button(t.cancel) { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button(existing == nil ? t.addRule : t.save) { saveRule() }
                    .keyboardShortcut(.defaultAction)
                    .buttonStyle(.borderedProminent)
                    .tint(VibrancyTokens.systemBlue)
            }
        }
        .padding(18)
        .frame(width: 430)
        .fixedSize(horizontal: false, vertical: true)
        .background(VibrancyTokens.bgDeep)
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
