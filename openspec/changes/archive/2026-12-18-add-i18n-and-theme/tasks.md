# Tasks

## 1. Shared preferences (client-core + client-ffi)

- [x] 1.1 Add `UiLanguage { System, ZhHans, En }` and `UiTheme { System, Light, Dark }` (serde `system`/`zh-Hans`/`en`, `system`/`light`/`dark`, `Default = System`) plus `#[serde(default)] ui_language` / `ui_theme` fields to `AppConfig` in `crates/client-core/src/config.rs`. Verify with new unit tests in its `mod tests`: a JSON without the fields loads as `System/System`, and a round-trip of each variant preserves it.
- [x] 1.2 Add `resolve_language(pref, os_tag: Option<&str>) -> UiLanguage` (never returns `System`; `zh*` case-insensitive → `ZhHans`, else `En`; explicit pref wins). Verify with unit tests for `zh-Hans-CN`, `zh-TW`, `ZH-hk`, `ja-JP`, `en-US`, `None`, and explicit `En` on a `zh` tag.
- [x] 1.3 Add `TunnelManager::get_ui_prefs()` / `set_ui_prefs(lang, theme)` that persist via the existing config save path without touching host or tunnel state. Verify with a test that sets prefs on a manager with a connected-state host fixture (or the existing manager test harness) and asserts that the config file contains the new values and that the host list and rules are unchanged.
- [x] 1.4 Expose `get_ui_prefs` / `set_ui_prefs` and the two enums through `crates/client-ffi/src/lib.rs`, then regenerate the Swift bindings with `./scripts/build-macos-app.sh debug`. Verify that `cargo test -p client-core -p client-ffi` passes and the generated `client_ffi.swift` contains the new methods.

## 2. Design tokens

- [x] 2.1 Add the light palette (design.md D4 table) to `design/DESIGN.md` as a Light column beside each existing color token, and add a "Themes" note: badge text uses primary text color. Verify that every color token in the doc has both a dark and a light value.

## 3. macOS controller

- [x] 3.1 Add `Lang` and the `L10n` string table (`apps/macos/Sources/RdpTunnelApp/L10n.swift`) covering every user-facing literal in `ConsoleView.swift`, `MenuBarPopoverView.swift`, `Sheets.swift`, `RdpTunnelApp.swift` (window title), and `TunnelStore.swift` (error banners, notification title/body), including status names and pluralized stream counts. Replace the literals and verify with `swift build`, then confirm that `rg -n 'Text\("[A-Z]|Toggle\("[A-Z]|Button\("[A-Z]|title: "[A-Z]' apps/macos/Sources/RdpTunnelApp` returns only intentional non-translated identifiers.
- [x] 3.2 Make `VibrancyTokens` colors dynamic light/dark (`NSColor(name:dynamicProvider:)`) per D4, and replace the remaining `Color.white`/`Color.black` uses in views with tokens. Verify with `swift build`.
- [x] 3.3 Remove the forced `darkAqua` from `RdpTunnelDesktopApp.init()`. In `TunnelStore`, load prefs, publish resolved `lang` and `themePref`, and apply `NSApp.appearance` (`nil`/`.aqua`/`.darkAqua`) before the first scene renders and on every change. Verify by launching with the Dark preference on a light OS: the first frame is dark.
- [x] 3.4 Add Language and Appearance `Picker`s to the console sidebar footer per D6 (none in the menu-bar popover), wired to `set_ui_prefs`. Verify that both pickers show the persisted value after relaunch.
- [x] 3.5 Verify the live behavior in the built app (`./scripts/build-macos-app.sh release`) with a connected host: switching language and theme updates the popover, console, and an open Add Host sheet immediately, and the host stays connected with byte counters still advancing. With Follow System, toggling System Settings → Appearance switches within one second.
- [x] 3.6 Capture screenshots of the popover and console in zh-Hans light, zh-Hans dark, en light, and en dark. Check for truncated or overlapping text and fix the layouts. Update `design/screenshots/` with one light and one dark pair.

## 4. Windows controller (Tauri)

- [x] 4.1 In `apps/windows/src-tauri`: add a direct `windows` dependency (`Win32_Globalization`), an `i18n.rs` with OS-language detection (`GetUserPreferredUILanguages`) and localized tray labels, and the `get_ui_prefs` / `set_ui_prefs` commands. `set_ui_prefs` saves, rebuilds the tray menu with `set_menu`, applies `set_theme`, and emits `rdptun://ui-prefs`. Build the initial tray menu in the resolved language and apply the saved theme before showing the window. Verify with `cargo build --target x86_64-pc-windows-msvc` and a unit test for the tray label table covering both languages.
- [x] 4.2 Verify early on a Windows machine that `set_theme(Some(Dark))` on a light OS flips `prefers-color-scheme` inside WebView2. If it does not, implement the D4 fallback (`data-theme` + `matchMedia`) instead. Record the result in a one-line comment at the call site.
- [x] 4.3 Add `src/i18n.ts` (`Lang`, typed `Messages` interface, `messages: Record<Lang, Messages>`, plural helper) and a `useT()` context fed by `get_ui_prefs` and the `rdptun://ui-prefs` event. Replace every literal in `App.tsx` (status badges, buttons, headers, placeholders, confirm/alert text, empty states) and set `<html lang>`. Verify with `npm run build` (tsc exhaustiveness), then confirm that `rg -n '>[A-Z][a-z]+[ <]|"[A-Z][a-z]+ [a-z]' apps/windows/src/App.tsx` returns only intentional identifiers.
- [x] 4.4 Rewrite `src/styles.css` with light values in `:root` and dark values under `@media (prefers-color-scheme: dark)`, and replace all hard-coded hex/rgba with tokens. Verify with `npm run build` and `rg -n '#[0-9a-fA-F]{3,6}|rgba\(' apps/windows/src/styles.css`: hits appear only inside the two token blocks.
- [x] 4.5 Add Language and Appearance selects to the sidebar footer wired to `set_ui_prefs`. Verify with the StyleKit lint (`stylekit_lint_code`) on `App.tsx` + `styles.css`: no blocking violations.
- [x] 4.6 (Verified on a Windows 11 controller connected to a Windows Server 2016 host: badge stayed Connected / 已连接 through every language and theme switch, listeners kept listening, Follow System tracked the OS. Found and fixed the frontend reading `type` instead of the serde tag `event` on core events, which left the badge at Idle while the session was up.) Verify on Windows with a connected host: switching language updates the console and the tray menu, switching theme updates the console, and Follow System tracks the OS light/dark toggle. The tunnel stays connected throughout. Capture zh-Hans and en screenshots in both themes and fix any layout breakage.

## 5. Windows agent

- [x] 5.1 Add `crates/win-agent/src/i18n.rs` with `Lang`, `resolve` (reuse the `zh*` rule; the agent does not depend on client-core, so keep its own 5-line copy), and all tray strings: tooltip, status line with singular/plural English, and menu labels including `Language` and its three items. Update `TrayStatus::tooltip_text()` / `menu_status_text()` to take `Lang`. Update the existing tray unit tests to assert both the English strings (unchanged text) and the Chinese strings from the spec (`RDP Tunnel Agent — 等待 RDP 连接`, `已连接（1 个数据流）`). Verify with `cargo test -p win-agent`.
- [x] 5.2 Persist the language preference in `HKCU\Software\RdpTunnelAgent\Language` (load at startup; missing/unknown → system). Read the OS language via `GetUserPreferredUILanguages` (add the `Win32_Globalization` feature). Verify with a Windows-only test, or a manual `reg query` check, that selecting a language writes the value and that a relaunch restores it.
- [x] 5.3 Add the `Language` radio submenu to `show_context_menu`, handle its commands (save, update `TrayState`, `update_tray_icon(state, true)`), and render every menu label in the resolved language. Verify with `cargo build -p win-agent --target x86_64-pc-windows-msvc`. Then verify on a Windows host with an active tunnel: choosing 简体中文 updates the tooltip immediately, the next menu opens in Chinese with the item checked, and active streams are not interrupted.
- [x] 5.4 Update `README.md` and `README.en.md`: mention the tray `Language` submenu in the win-agent section and the Language/Appearance pickers in the controller sections. Verify that both READMEs describe the same options.

## 6. Integration check

- [x] 6.1 Run `cargo test --workspace --exclude win-agent`, `cargo test -p win-agent`, `(cd apps/windows && npm run build)`, and `openspec validate add-i18n-and-theme --strict`. All pass.
