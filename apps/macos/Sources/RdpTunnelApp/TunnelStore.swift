import Foundation
import RdpTunnelFFI
import ServiceManagement
import SwiftUI
import UserNotifications

struct PendingCertPrompt: Equatable {
    let hostId: String
    let endpoint: String
    let sha256: String
    let detail: String
}

final class CoreObserverBridge: EventObserver, @unchecked Sendable {
    private let onEventClosure: @Sendable (FfiCoreEvent) -> Void

    init(_ handler: @escaping @Sendable (FfiCoreEvent) -> Void) {
        self.onEventClosure = handler
    }

    func onEvent(event: FfiCoreEvent) {
        onEventClosure(event)
    }
}

@MainActor
final class TunnelStore: ObservableObject {
    @Published var hosts: [FfiHostProfile] = []
    @Published var telemetryByHost: [String: FfiHostTelemetry] = [:]
    @Published var logs: [FfiLogEntry] = []
    @Published var selectedHostId: String?
    @Published var errorBanner: String?
    /// Shown in the Settings window; `errorBanner` is for hosts and tunnels.
    @Published var settingsError: String?
    @Published var pendingCertPrompt: PendingCertPrompt?
    @Published var launchAtLogin: Bool = false
    @Published private(set) var languagePref: FfiUiLanguage = .system
    @Published private(set) var themePref: FfiUiTheme = .system
    @Published private(set) var t: L10n = .resolve(.system)

    private let controller: RdpTunnelController?
    let updater: Updater
    private var notificationAuthRequested = false

    private var canUseUserNotifications: Bool {
        Bundle.main.bundleURL.pathExtension == "app" && Bundle.main.bundleIdentifier != nil
    }

    init() {
        let demo = ProcessInfo.processInfo.environment["RDPTUN_DEMO"] != nil
        updater = Updater(demo: demo)
        if demo {
            controller = nil
            loadDemoData()
            return
        }
        do {
            let ctrl = try RdpTunnelController(configPath: nil, useMemoryKeyring: false)
            self.controller = ctrl
            languagePref = ctrl.uiLanguage()
            themePref = ctrl.uiTheme()
            t = .resolve(languagePref)
            refreshAll()
            let observer = CoreObserverBridge { [weak self] event in
                Task { @MainActor [weak self] in
                    self?.handleEvent(event)
                }
            }
            ctrl.registerObserver(observer: observer)
        } catch {
            self.controller = nil
            self.errorBanner = t.coreInitFailed(readableErrorMessage(error))
        }
        applyAppearance()
        self.launchAtLogin = SMAppService.mainApp.status == .enabled
        requestNotificationPermissionIfNeeded()
        // Follow System: re-resolve when the OS preferred language list changes.
        NotificationCenter.default.addObserver(
            forName: NSLocale.currentLocaleDidChangeNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                guard let self else { return }
                self.t = .resolve(self.languagePref)
            }
        }
    }

    /// Persists and applies UI preferences live; tunnels are not touched.
    func setUiPrefs(language: FfiUiLanguage? = nil, theme: FfiUiTheme? = nil) {
        let nextLanguage = language ?? languagePref
        let nextTheme = theme ?? themePref
        do {
            try controller?.setUiPrefs(language: nextLanguage, theme: nextTheme)
        } catch {
            settingsError = readableErrorMessage(error)
            return
        }
        settingsError = nil
        languagePref = nextLanguage
        themePref = nextTheme
        t = .resolve(nextLanguage)
        applyAppearance()
    }

    /// `nil` appearance makes AppKit follow the OS light/dark setting live.
    private func applyAppearance() {
        switch themePref {
        case .system: NSApplication.shared.appearance = nil
        case .light: NSApplication.shared.appearance = NSAppearance(named: .aqua)
        case .dark: NSApplication.shared.appearance = NSAppearance(named: .darkAqua)
        }
    }

    var selectedHost: FfiHostProfile? {
        hosts.first { $0.id == selectedHostId } ?? hosts.first
    }

    var connectedHostCount: Int {
        telemetryByHost.values.filter {
            if case .connected = $0.state { return true }
            return false
        }.count
    }

    var totalActiveStreams: UInt32 {
        telemetryByHost.values.reduce(0) { $0 + $1.activeStreams }
    }

    enum TrayIconState: Hashable {
        case idle
        case connecting
        case connected
        case yielded
        case error
    }

    var trayIconState: TrayIconState {
        var hasYielded = false
        var hasConnecting = false
        for t in telemetryByHost.values {
            switch t.state {
            case .authFailed, .certUntrusted, .error:
                return .error
            case .yielded:
                hasYielded = true
            case .connecting, .reconnecting:
                hasConnecting = true
            case .connected, .idle:
                break
            }
        }
        if hasYielded { return .yielded }
        if connectedHostCount > 0 { return .connected }
        if hasConnecting { return .connecting }
        return .idle
    }

    func refreshAll() {
        guard let ctrl = controller else { return }
        hosts = ctrl.listHosts()
        if selectedHostId == nil || !hosts.contains(where: { $0.id == selectedHostId }) {
            selectedHostId = hosts.first?.id
        }
        var map: [String: FfiHostTelemetry] = [:]
        for t in ctrl.telemetrySnapshot() {
            map[t.hostId] = t
        }
        telemetryByHost = map
        logs = ctrl.recentLogs(limit: 200, hostId: nil)
    }

    func telemetry(for hostId: String) -> FfiHostTelemetry {
        telemetryByHost[hostId] ?? FfiHostTelemetry(
            hostId: hostId,
            state: .idle,
            activeStreams: 0,
            totalBytesTx: 0,
            totalBytesRx: 0,
            rttMs: nil,
            remoteGeneration: nil,
            logoff: .unknown,
            rules: []
        )
    }

    func connect(hostId: String) {
        guard let ctrl = controller else { return }
        do {
            try ctrl.connectHost(hostId: hostId)
            errorBanner = nil
        } catch {
            errorBanner = readableErrorMessage(error)
        }
    }

    func disconnect(hostId: String) {
        controller?.disconnectHost(hostId: hostId)
    }

    func logoff(hostId: String) {
        do {
            try controller?.logoffHost(hostId: hostId)
            errorBanner = nil
        } catch {
            errorBanner = readableErrorMessage(error)
        }
    }

    func disconnectAll() {
        controller?.disconnectAll()
    }

    @discardableResult
    func upsertHost(
        _ profile: FfiHostProfile,
        password: String?,
        reportToBanner: Bool = true
    ) -> String? {
        guard let ctrl = controller else {
            let msg = t.coreNotInitialized
            if reportToBanner { errorBanner = msg }
            return msg
        }
        do {
            try ctrl.upsertHost(profile: profile, password: password)
            selectedHostId = profile.id
            errorBanner = nil
            refreshAll()
            return nil
        } catch {
            let msg = readableErrorMessage(error)
            if reportToBanner { errorBanner = msg }
            return msg
        }
    }

    func deleteHost(hostId: String) {
        guard let ctrl = controller else { return }
        do {
            try ctrl.deleteHost(hostId: hostId)
            if pendingCertPrompt?.hostId == hostId {
                pendingCertPrompt = nil
            }
            errorBanner = nil
            refreshAll()
        } catch {
            errorBanner = readableErrorMessage(error)
        }
    }

    @discardableResult
    func updateRules(
        hostId: String,
        rules: [FfiForwardRule],
        reportToBanner: Bool = true
    ) -> String? {
        guard let ctrl = controller else {
            let msg = t.coreNotInitialized
            if reportToBanner { errorBanner = msg }
            return msg
        }
        do {
            try ctrl.setHostRules(hostId: hostId, rules: rules)
            errorBanner = nil
            refreshAll()
            return nil
        } catch {
            let msg = readableErrorMessage(error)
            if reportToBanner { errorBanner = msg }
            return msg
        }
    }

    func trustPendingCertificate() {
        guard let ctrl = controller, let prompt = pendingCertPrompt else { return }
        do {
            try ctrl.trustCertificate(hostId: prompt.hostId, sha256: prompt.sha256)
            pendingCertPrompt = nil
            try ctrl.connectHost(hostId: prompt.hostId)
            errorBanner = nil
        } catch {
            errorBanner = readableErrorMessage(error)
        }
    }

    func exportLogs(hostId: String? = nil) -> String {
        controller?.exportLogs(hostId: hostId) ?? ""
    }

    func setLaunchAtLogin(_ enabled: Bool) {
        do {
            if enabled {
                try SMAppService.mainApp.register()
            } else {
                try SMAppService.mainApp.unregister()
            }
            settingsError = nil
            launchAtLogin = SMAppService.mainApp.status == .enabled
        } catch {
            settingsError = t.launchAtLoginFailed(readableErrorMessage(error))
            launchAtLogin = SMAppService.mainApp.status == .enabled
        }
    }

    private func requestNotificationPermissionIfNeeded() {
        guard canUseUserNotifications, !notificationAuthRequested else { return }
        notificationAuthRequested = true
        Task { @MainActor in
            let center = UNUserNotificationCenter.current()
            let settings = await center.notificationSettings()
            guard settings.authorizationStatus == .notDetermined else { return }
            _ = try? await center.requestAuthorization(options: [.alert, .sound])
        }
    }

    private func postSystemNotification(title: String, body: String, identifier: String) {
        guard canUseUserNotifications else { return }
        Task { @MainActor in
            let center = UNUserNotificationCenter.current()
            let settings = await center.notificationSettings()
            let allowed: Bool
            switch settings.authorizationStatus {
            case .authorized, .provisional:
                allowed = true
            case .notDetermined:
                allowed = (try? await center.requestAuthorization(options: [.alert, .sound])) ?? false
            default:
                allowed = false
            }
            guard allowed else { return }

            let content = UNMutableNotificationContent()
            content.title = title
            content.body = body
            content.sound = .default
            let request = UNNotificationRequest(
                identifier: identifier,
                content: content,
                trigger: nil
            )
            try? await center.add(request)
        }
    }

    private func hostDisplayName(for hostId: String) -> String {
        hosts.first { $0.id == hostId }?.name ?? hostId
    }

    private func handleEvent(_ event: FfiCoreEvent) {
        switch event {
        case .configUpdated:
            refreshAll()
        case .hostStateChanged(let hostId, let state):
            let previousState = telemetryByHost[hostId]?.state
            var current = telemetry(for: hostId)
            current = FfiHostTelemetry(
                hostId: hostId,
                state: state,
                activeStreams: current.activeStreams,
                totalBytesTx: current.totalBytesTx,
                totalBytesRx: current.totalBytesRx,
                rttMs: current.rttMs,
                remoteGeneration: current.remoteGeneration,
                logoff: current.logoff,
                rules: current.rules
            )
            telemetryByHost[hostId] = current

            if case .certUntrusted(let endpoint, let sha256, let detail) = state {
                pendingCertPrompt = PendingCertPrompt(
                    hostId: hostId,
                    endpoint: endpoint,
                    sha256: sha256,
                    detail: detail
                )
            }

            if previousState != state {
                let hostName = hostDisplayName(for: hostId)
                switch state {
                case .yielded(let reason, _):
                    postSystemNotification(
                        title: t.notifYieldedTitle,
                        body: "\(hostName): \(reason)",
                        identifier: "yielded-\(hostId)"
                    )
                case .authFailed(let detail):
                    postSystemNotification(
                        title: t.notifAuthFailedTitle,
                        body: "\(hostName): \(detail)",
                        identifier: "auth-\(hostId)"
                    )
                case .certUntrusted(let endpoint, _, _):
                    postSystemNotification(
                        title: t.notifCertTitle,
                        body: t.notifCertBody(hostName, endpoint),
                        identifier: "cert-\(hostId)"
                    )
                default:
                    break
                }
            }
        case .telemetryUpdated(let tel):
            telemetryByHost[tel.hostId] = tel
        case .logAppended(let entry):
            logs.append(entry)
            if logs.count > 500 {
                logs.removeFirst(logs.count - 500)
            }
        }
    }
}
