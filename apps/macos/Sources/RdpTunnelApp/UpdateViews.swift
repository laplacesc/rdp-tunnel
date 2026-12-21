import RdpTunnelFFI
import SwiftUI

/// Bottom-left of the console sidebar: shows the version; click checks for updates.
struct VersionButton: View {
    @ObservedObject var updater: Updater
    @Environment(\.t) private var t
    @State private var hovering = false

    var body: some View {
        Button { updater.check(t) } label: {
            HStack(spacing: 5) {
                switch updater.button {
                case .checking:
                    ProgressView().controlSize(.mini)
                    Text(t.updateChecking)
                case .upToDate:
                    Image(systemName: "checkmark")
                    Text(t.updateUpToDate)
                case .failed(let reason, _):
                    Text(t.updateCheckFailed(reason)).lineLimit(1).truncationMode(.tail)
                case .idle:
                    if let info = updater.available {
                        Text(t.updateNewVersion(info.version))
                    } else {
                        Text("v\(updater.version)")
                    }
                }
            }
            .font(.system(size: 11.5, design: .monospaced))
            .foregroundStyle(foreground)
            .padding(.horizontal, 6)
            .frame(minHeight: 24)
            .background(hovering ? DesignTokens.strokeDivider : .clear, in: RoundedRectangle(cornerRadius: 4))
            .overlay(alignment: .topTrailing) {
                if updater.available != nil && updater.button == .idle {
                    Circle()
                        .fill(DesignTokens.accent)
                        .frame(width: 7, height: 7)
                        .overlay(Circle().stroke(DesignTokens.surfaceSidebar, lineWidth: 1.5))
                        .offset(x: 4, y: -2)
                        .transition(.opacity)
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .padding(.leading, -6)
        .onHover { hovering = $0 }
        .help(helpText)
        .accessibilityLabel("\(t.updateCheck) (v\(updater.version))" + (updater.available.map { " · " + t.updateNewVersion($0.version) } ?? ""))
        .animation(.easeOut(duration: 0.15), value: updater.available)
    }

    /// The failure line is truncated in the sidebar; the tooltip carries the full reason.
    private var helpText: String {
        if case .failed(let reason, let detail) = updater.button {
            return [t.updateCheckFailed(reason), detail].compactMap { $0 }.joined(separator: "\n")
        }
        return t.updateCheck
    }

    private var foreground: Color {
        switch updater.button {
        case .upToDate: DesignTokens.roleSuccess
        case .failed: DesignTokens.roleDanger
        case .idle where updater.available != nil: DesignTokens.accent
        default: DesignTokens.textTertiary
        }
    }
}

struct UpdateSheet: View {
    @ObservedObject var updater: Updater
    @EnvironmentObject var store: TunnelStore
    @Environment(\.t) private var t

    var body: some View {
        if let info = updater.available, let state = updater.dialog {
            content(info, state)
        }
    }

    private func content(_ info: FfiReleaseInfo, _ state: Updater.DialogState) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .top, spacing: 12) {
                Image(nsImage: NSApp.applicationIconImage)
                    .resizable()
                    .frame(width: 48, height: 48)
                VStack(alignment: .leading, spacing: 3) {
                    Text(t.updateTitle(info.version)).font(.headline)
                    Text(t.updateCurrent(updater.version, String(info.publishedAt.prefix(10))))
                        .font(.caption)
                        .foregroundStyle(DesignTokens.textSecondary)
                }
            }

            if !info.notes.isEmpty {
                ScrollView {
                    Text(info.notes)
                        .font(.system(size: 12))
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(10)
                }
                .frame(maxHeight: 160)
                .fixedSize(horizontal: false, vertical: true)
                .background(DesignTokens.surfaceLog, in: RoundedRectangle(cornerRadius: 6))
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(DesignTokens.strokeDivider))
            }

            if let url = URL(string: info.htmlUrl) {
                Link("\(t.updateViewOnGitHub) ↗", destination: url).font(.caption)
            }

            if store.connectedHostCount > 0 {
                Label(t.updateDisconnects(store.connectedHostCount), systemImage: "exclamationmark.triangle.fill")
                    .font(.caption)
                    .foregroundStyle(DesignTokens.roleWarning)
            }

            switch state {
            case .prompt(let error, let detail, let manualLink):
                if let error {
                    HStack(spacing: 6) {
                        Text(error).foregroundStyle(DesignTokens.roleDanger).help(detail ?? "")
                        if manualLink, let url = URL(string: info.htmlUrl) {
                            Link(t.updateDownloadManually, destination: url)
                        }
                    }
                    .font(.caption)
                }
                HStack {
                    Spacer()
                    Button(t.updateLater) { updater.later() }
                        .keyboardShortcut(.cancelAction)
                    Button(t.updateDownloadAndUpdate) { updater.downloadAndInstall(t, store: store) }
                        .buttonStyle(.borderedProminent)
                        .keyboardShortcut(.defaultAction)
                }
            case .downloading(let done, let total):
                progress(value: total > 0 ? Double(done) / Double(total) : 0,
                         label: t.updateDownloading(Self.mb(done), Self.mb(total)))
            case .installing:
                progress(value: 1, label: t.updateInstalling)
            }
        }
        .padding(20)
        .frame(width: 420)
    }

    private func progress(value: Double, label: String) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            ProgressView(value: value)
            HStack {
                Text(label).font(.caption).foregroundStyle(DesignTokens.textSecondary)
                Spacer()
                Button(t.cancel) { updater.cancel() }
                    .disabled(updater.dialog == .installing)
            }
        }
    }

    private static func mb(_ bytes: UInt64) -> String {
        String(format: "%.1f MB", Double(bytes) / 1_048_576)
    }
}
