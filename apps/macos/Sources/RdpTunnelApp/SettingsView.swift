import RdpTunnelFFI
import SwiftUI

struct SettingsView: View {
    @EnvironmentObject var store: TunnelStore
    @Environment(\.t) private var t
    @AppStorage(AppDelegate.keepDockIconKey) private var keepDockIcon = true

    var body: some View {
        Form {
            Section(t.general) {
                Toggle(t.launchAtLogin, isOn: Binding(
                    get: { store.launchAtLogin },
                    set: { store.setLaunchAtLogin($0) }
                ))
                Toggle(isOn: $keepDockIcon) {
                    Text(t.keepDockIcon)
                    Text(t.keepDockIconHint)
                }
                .accessibilityLabel(t.keepDockIcon)
                .accessibilityHint(t.keepDockIconHint)
            }
            Section(t.appearanceAndLanguage) {
                Picker(t.appearance, selection: Binding(
                    get: { store.themePref },
                    set: { store.setUiPrefs(theme: $0) }
                )) {
                    Text(t.followSystem).tag(FfiUiTheme.system)
                    Text(t.light).tag(FfiUiTheme.light)
                    Text(t.dark).tag(FfiUiTheme.dark)
                }
                .pickerStyle(.segmented)
                Picker(t.language, selection: Binding(
                    get: { store.languagePref },
                    set: { store.setUiPrefs(language: $0) }
                )) {
                    Text(t.followSystem).tag(FfiUiLanguage.system)
                    Text("简体中文").tag(FfiUiLanguage.zhHans)
                    Text("English").tag(FfiUiLanguage.en)
                }
                .pickerStyle(.menu)
            }
            if let err = store.settingsError {
                Section {
                    Label {
                        Text(err).foregroundStyle(DesignTokens.textPrimary)
                    } icon: {
                        Image(systemName: "exclamationmark.triangle.fill")
                            .foregroundStyle(DesignTokens.roleDanger)
                    }
                }
            }
        }
        .formStyle(.grouped)
        // The window fits its content; without this an always-visible system scroll bar shows up.
        .scrollIndicators(.never)
        .frame(width: 520)
        .fixedSize(horizontal: false, vertical: true)
        // Scene titles are captured once; this keeps the window title in step with language switches.
        .navigationTitle(t.settings)
        .onAppear { store.settingsError = nil }
    }
}
