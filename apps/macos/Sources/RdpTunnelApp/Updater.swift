import AppKit
import Foundation
import RdpTunnelFFI

final class UpdateProgressBridge: UpdateProgressObserver, @unchecked Sendable {
    private let handler: @Sendable (UInt64, UInt64) -> Void

    init(_ handler: @escaping @Sendable (UInt64, UInt64) -> Void) {
        self.handler = handler
    }

    func onProgress(downloaded: UInt64, total: UInt64) {
        handler(downloaded, total)
    }
}

/// Version button, background check and in-app update. Logic (query, compare, download, verify)
/// lives in client-core; this only schedules it and swaps the .app bundle.
@MainActor
final class Updater: ObservableObject {
    enum ButtonState: Equatable {
        case idle, checking, upToDate
        /// `detail` is the raw network error, shown only in the tooltip.
        case failed(String, detail: String?)
    }

    enum DialogState: Equatable {
        case prompt(error: String? = nil, detail: String? = nil, manualLink: Bool = false)
        case downloading(done: UInt64, total: UInt64)
        case installing
    }

    @Published private(set) var available: FfiReleaseInfo?
    @Published private(set) var button: ButtonState = .idle
    @Published var dialog: DialogState?

    /// Downloading or installing: the sheet must not be dismissed.
    var isBusy: Bool {
        if case .prompt = dialog { return false }
        return dialog != nil
    }

    let version: String
    private let demo: Bool
    private var resetTask: Task<Void, Never>?
    private var demoCancelled = false

    init(demo: Bool) {
        self.demo = demo
        version = appVersion()
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(demo ? 0.5 : 10))
            while let self {
                if let info = try? await self.fetchLatest() {
                    self.available = info
                }
                try? await Task.sleep(for: .seconds(24 * 60 * 60))
            }
        }
    }

    private func fetchLatest() async throws -> FfiReleaseInfo? {
        if demo {
            try? await Task.sleep(for: .milliseconds(800))
            return ProcessInfo.processInfo.environment["RDPTUN_DEMO_UPDATE"] != nil ? Self.demoRelease : nil
        }
        return try await Task.detached { try checkForUpdate() }.value
    }

    func check(_ t: L10n) {
        guard button != .checking, dialog == nil else { return }
        button = .checking
        Task {
            do {
                available = try await fetchLatest()
                if available != nil {
                    button = .idle
                    dialog = .prompt()
                } else {
                    flash(.upToDate, seconds: 3)
                }
            } catch {
                flash(.failed(Self.message(error, t), detail: Self.detail(error, t)), seconds: 5)
            }
        }
    }

    private func flash(_ state: ButtonState, seconds: Double) {
        button = state
        resetTask?.cancel()
        resetTask = Task {
            try? await Task.sleep(for: .seconds(seconds))
            if !Task.isCancelled { button = .idle }
        }
    }

    func later() {
        if case .prompt = dialog { dialog = nil }
    }

    func cancel() {
        demoCancelled = true
        cancelUpdateDownload()
    }

    func downloadAndInstall(_ t: L10n, store: TunnelStore) {
        guard let info = available else { return }
        // Refuse before downloading when the bundle cannot be swapped (DMG mount, `swift run`, no write access).
        let bundle = Bundle.main.bundleURL
        guard demo || (bundle.pathExtension == "app"
            && FileManager.default.isWritableFile(atPath: bundle.deletingLastPathComponent().path))
        else {
            dialog = .prompt(error: t.updateNotWritable, manualLink: true)
            return
        }
        dialog = .downloading(done: 0, total: info.assetSize)
        Task {
            do {
                let zip = try await download(info)
                dialog = .installing
                try await install(zip: URL(fileURLWithPath: zip))
                store.disconnectAll()
                // terminate() is ignored while the update sheet is attached; close it first.
                dialog = nil
                try? await Task.sleep(for: .milliseconds(300))
                NSApp.terminate(nil)
            } catch FfiUpdateError.Cancelled {
                dialog = .prompt()
            } catch {
                if case FfiUpdateError.NotWritable = error {
                    dialog = .prompt(error: t.updateNotWritable, manualLink: true)
                } else {
                    dialog = .prompt(error: Self.message(error, t), detail: Self.detail(error, t))
                }
            }
        }
    }

    private func download(_ info: FfiReleaseInfo) async throws -> String {
        let progress = UpdateProgressBridge { [weak self] done, total in
            Task { @MainActor [weak self] in
                if case .downloading = self?.dialog { self?.dialog = .downloading(done: done, total: total) }
            }
        }
        if demo {
            demoCancelled = false
            for done in stride(from: UInt64(0), through: info.assetSize, by: 1_048_576) {
                if demoCancelled { throw FfiUpdateError.Cancelled }
                progress.onProgress(downloaded: done, total: info.assetSize)
                try await Task.sleep(for: .milliseconds(200))
            }
            throw FfiUpdateError.Io(detail: "demo mode: install disabled")
        }
        return try await Task.detached { try downloadUpdate(info: info, observer: progress) }.value
    }

    /// Unzips next to the download, checks the bundle id, then hands the swap to a detached
    /// script that runs after this process exits (a running bundle cannot replace itself).
    private func install(zip: URL) async throws {
        let staging = zip.deletingLastPathComponent()
        let current = Bundle.main.bundleURL
        let newApp = staging.appendingPathComponent(current.lastPathComponent)
        try await Self.run("/usr/bin/ditto", ["-x", "-k", zip.path, staging.path])
        guard Bundle(url: newApp)?.bundleIdentifier == Bundle.main.bundleIdentifier else {
            throw FfiUpdateError.Io(detail: "unexpected bundle in \(zip.lastPathComponent)")
        }
        let script = """
        while kill -0 "$PID" 2>/dev/null; do sleep 0.2; done
        rm -rf "$OLD"
        if mv "$CUR" "$OLD"; then
          if mv "$NEW" "$CUR"; then
            xattr -dr com.apple.quarantine "$CUR" 2>/dev/null
            rm -rf "$OLD" "$STAGING"
          else
            mv "$OLD" "$CUR"
          fi
        fi
        open "$CUR"
        """
        let proc = Process()
        proc.executableURL = URL(fileURLWithPath: "/bin/sh")
        proc.arguments = ["-c", script]
        proc.environment = [
            "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
            "PID": String(ProcessInfo.processInfo.processIdentifier),
            "CUR": current.path,
            "NEW": newApp.path,
            "OLD": staging.appendingPathComponent("previous.app").path,
            "STAGING": staging.path,
        ]
        try proc.run()
    }

    private static func run(_ tool: String, _ args: [String]) async throws {
        try await Task.detached {
            let p = Process()
            p.executableURL = URL(fileURLWithPath: tool)
            p.arguments = args
            try p.run()
            p.waitUntilExit()
            if p.terminationStatus != 0 {
                throw FfiUpdateError.Io(detail: "\(tool) exited with \(p.terminationStatus)")
            }
        }.value
    }

    static func message(_ error: Error, _ t: L10n) -> String {
        switch error as? FfiUpdateError {
        case .Network: t.updateNetwork
        case .RateLimited: t.updateRateLimited
        case .AssetMissing: t.updateAssetMissing
        case .Checksum: t.updateChecksum
        case .NotWritable: t.updateNotWritable
        case .Io(let detail): detail
        case .Cancelled, nil: error.localizedDescription
        }
    }

    /// Tooltip for network failures: what to check, then the raw error for diagnosis.
    static func detail(_ error: Error, _ t: L10n) -> String? {
        guard case .Network(let raw) = error as? FfiUpdateError else { return nil }
        return "\(t.updateNetworkHint)\n\(raw)"
    }

    private static let demoRelease = FfiReleaseInfo(
        version: "1.4.0",
        publishedAt: "2026-12-20T08:00:00Z",
        notes: "# v1.4.0 — 2026-12-20\n\n## 重点变化\n- 控制端左下角显示版本号，可检查更新\n- 后台每日自动检查新版本并在版本号上提示\n- 下载更新前校验 `SHA-256`\n\n## 修复\n- 修复诊断日志展开后无法滚动、底部被截断\n\n## 贡献者\n感谢 @laplacesc 的贡献。查看 [完整变更日志](https://github.com/laplacesc/rdp-tunnel/compare/v1.3.0...v1.4.0)。",
        htmlUrl: "https://github.com/laplacesc/rdp-tunnel/releases/tag/v1.4.0",
        assetName: "rdp-tunnel_1.4.0_darwin_arm64.zip",
        assetUrl: "https://example.invalid/rdp-tunnel_1.4.0_darwin_arm64.zip",
        assetSize: 20 * 1_048_576,
        sumsUrl: "https://example.invalid/rdp-tunnel_1.4.0_checksums.txt"
    )
}
