# Design

## Context

- macOS controller (`apps/macos`, SwiftUI, macOS 14, SPM executable packaged by `scripts/build-macos-app.sh`) forces dark mode in `RdpTunnelDesktopApp.init()` via `NSApplication.shared.appearance = NSAppearance(named: .darkAqua)`. `Theme.swift` `VibrancyTokens` holds static dark colors. All UI strings are inline English literals (`Text("…")`, `Toggle("Launch at Login", …)`, notification `title`/`body` in `TunnelStore.postSystemNotification`). The app has no resource bundle or `.lproj`.
- Windows controller (`apps/windows`, Tauri 2 + React 18, no test runner, `npm run build` = `tsc && vite build`): `src/styles.css` defines one dark set of `:root` variables, plus about 19 hard-coded hex/rgba values. The tray menu is built once in `src-tauri/src/main.rs` setup (`MenuItem::with_id(app, "show", "Open Management Console", …)`). Status labels live in `App.tsx` (`label: "Connected"`). It currently sends no native notifications.
- Both controllers share `client_core::config::AppConfig` (`schema_version`, `launch_at_login`, `hosts`), loaded and saved by `TunnelManager`; macOS reaches it through `crates/client-ffi` (`RdpTunnelController`).
- Windows agent (`crates/win-agent`, depends only on `proto`): `tray.rs` builds the tooltip and status text in `TrayStatus::tooltip_text()` / `menu_status_text()` (unit-tested with exact English strings) and builds the popup menu in `show_context_menu`. `agent.toml` is user-edited policy, hot-reloaded every 3 s. The agent already writes to `HKCU` for autostart.

## Goals / Non-Goals

**Goals:**
- Use one string-table pattern per platform. A missing translation fails the build instead of showing a raw key at runtime.
- Make language and theme switches live, keep them off the tunnel path, and avoid a wrong-theme flash on launch.

**Non-Goals:**
- Runtime-loadable or third-party translation files, or languages beyond zh-Hans and en.
- Live re-resolution when the OS *language* changes while the app runs. Follow System resolves language at launch and whenever the preference changes; OS theme changes are tracked live.
- Translating `client-core` error/log text (see proposal, out of scope).

## Decisions

### D1. Preference storage
- **Controllers:** add `ui_language: UiLanguage` (`system` | `zh-Hans` | `en`) and `ui_theme: UiTheme` (`system` | `light` | `dark`) to `AppConfig` with `#[serde(default)]`, defaulting to `system`. Old files load unchanged and need no `schema_version` bump. Expose `get_ui_prefs` / `set_ui_prefs` through `TunnelManager`, `client-ffi`, and new Tauri commands.
  - *Why:* it follows the existing `launch_at_login` convention and gives both controllers one schema. The Tauri Rust side needs the language before any webview runs, to build the tray menu.
  - *Alternatives:* `UserDefaults` on macOS and `localStorage` on Windows would add a second persistence convention, and the Rust tray could not read `localStorage`.
- **Agent:** `HKCU\Software\RdpTunnelAgent`, value `Language` (REG_SZ `system`/`zh-Hans`/`en`; missing or unknown means `system`).
  - *Why:* no admin rights are needed, and registry features are already enabled.
  - *Alternative:* writing into `agent.toml` would let the tray rewrite a user-edited, hot-reloaded policy file and could destroy comments.

### D2. String tables live in code, not in platform localization resources
- **Swift:** an `L10n` enum with one `case` per string. `func text(_ lang: Lang) -> String` switches over both languages, so the compiler enforces exhaustiveness. Formatted strings are functions, e.g. `streams(n)`. Views read the resolved `Lang` from `TunnelStore` (`@Published`), so changing it re-renders everything.
- **TypeScript:** `src/i18n.ts` exports `const messages: Record<Lang, Messages>`, where `Messages` is an interface. `tsc` fails if either language misses a key. A React context `useT()` provides it.
- **Rust (Tauri tray and agent):** `match (key, lang)` functions in a small `i18n.rs` per crate.
- *Why over `.xcstrings` / `Bundle` / `AppleLanguages`:* bundle lookup follows the process language. An in-app override needs `AppleLanguages` and a relaunch, which violates the live-switch requirement. SwiftUI `.environment(\.locale)` does not reliably change string lookup, and `UNNotification` and `NSMenu` text sit outside SwiftUI anyway. The SPM packaging script would also need resource-bundle copying. With roughly 150 strings per app, a typed table is smaller and checked at compile time.
- *Why over an i18n library (i18next, fluent):* two languages with no plural complexity beyond English singular/plural (Chinese has none) do not justify a dependency.

### D3. Resolving Follow System
`resolve(pref, osFirstLanguage) -> Lang`: an explicit preference wins. Otherwise the result is `zh-Hans` if the tag starts with `zh`, case-insensitive, else `en`. Each platform has one pure, unit-tested function.
- macOS: `Locale.preferredLanguages.first`.
- Windows controller (Rust) and agent: Win32 `GetUserPreferredUILanguages(MUI_LANGUAGE_NAME)`, first entry. The Tauri crate gains a direct `windows` dependency with the `Win32_Globalization` feature (already in its lockfile transitively); the agent adds the feature to its existing `windows` dependency.
- The Windows frontend never detects the language itself. It receives `{ pref, resolved }` from `get_ui_prefs`, so the tray and webview cannot disagree.

### D4. Theme application
- **macOS:** `NSApp.appearance = nil` (system) / `.aqua` / `.darkAqua`, set in `TunnelStore.init` before the first scene renders and again on change. `VibrancyTokens` colors become dynamic: `Color(nsColor: NSColor(name: nil) { $0.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light })`. With `nil`, AppKit tracks OS changes live, and every token, the `MenuBarExtra` window, and sheets follow with no observer code.
- **Windows:** `styles.css` declares light values in `:root` and dark values under `@media (prefers-color-scheme: dark)`. Rust calls `WebviewWindow::set_theme(None | Some(Light) | Some(Dark))` at setup and on change. WebView2's preferred color scheme follows the window theme, so the media query handles system tracking and explicit overrides without JS and with no flash.
  - *Fallback if verification (task 4.2) shows WebView2 ignores `set_theme`:* the frontend sets `<html data-theme>` from `get_ui_prefs` and listens to `matchMedia` changes. It keeps the same CSS variables under `[data-theme=dark]`.
- **Tokens:** `design/DESIGN.md` gains a Light column. Every hard-coded color in `styles.css` and the two `Color.white`/`Color.black` uses in Swift views becomes a token.

| Token | Dark (existing) | Light |
| --- | --- | --- |
| bg-deep | #1c1c1e | #f2f2f7 |
| bg-mid | #2c2c2e | #ffffff |
| bg-elevated | #3a3a3c | #e5e5ea |
| bg-log | #161618 | #fafafa |
| hairline / strong | white 8% / 12% | black 8% / 12% |
| text primary / secondary / tertiary | white 95/65/45% | black 88/60/42% |
| accent blue | #0a84ff | #007aff |
| green / orange / red / gray | #30d158 / #ff9f0a / #ff453a / #8e8e93 | #34c759 / #ff9500 / #ff3b30 / #8e8e93 |

Light status colors are used for dots and badges with a text label. Badge text uses primary text color, not the status color, so contrast does not depend on green or orange on white.

### D5. Live switching path
`set_ui_prefs` only saves `AppConfig` and updates UI state. It does not touch `TunnelManager` host state, so tunnels are unaffected by construction.
- **Tauri:** saves, rebuilds the tray menu (`tray.set_menu`), calls `set_theme`, and emits `rdptun://ui-prefs` so every webview re-renders.
- **macOS:** `TunnelStore` updates `@Published lang` and `NSApp.appearance`.
- **Agent:** the tray thread stores the new value in the registry and in `TrayState`, refreshes the tooltip immediately (`update_tray_icon(state, true)`), and builds the menu per open, so the next open shows the new language.

### D6. Preference UI placement
- **macOS:** a "Language" and "Appearance" pair of `Picker`s in the console sidebar footer only; the menu-bar popover carries no preference controls.
- **Windows:** the same two selects in the console sidebar footer; the tray menu itself carries no preference items.
- **Agent:** `Language` submenu in the tray menu, per the spec delta, because the tray is the agent's only UI.

## Risks / Trade-offs

- [Light theme switch surprises existing macOS/Windows users on light OS appearance] → Proposal records it. The pickers are one click away, and an explicit Dark choice restores the old look permanently.
- [WebView2 may not propagate `set_theme` to `prefers-color-scheme`] → Task 4.2 verifies this early; D4 fallback keeps the same tokens.
- [String extraction misses a literal] → After extraction, grep for remaining capitalized English literals in `Text(`/`Toggle(`/JSX text/`MenuItem::with_id`/`to_wide(` and review the hits. Compile-time exhaustiveness only covers keys that exist.
- [Chinese text is wider or narrower, breaking fixed layouts] → Verify both languages visually on the popover, console, and sheets (tasks 3.6, 4.6); avoid fixed widths on labels.
- [Agent tooltip limit is 128 UTF-16 units] → The Chinese strings are short; the existing truncation in `update_tray_icon` stays.

## Migration Plan

No data migration. New `AppConfig` fields default via serde. Older app versions ignore unknown fields on load (serde default is not `deny_unknown_fields`) but drop them on save. Downgrading therefore resets preferences to Follow System, which is acceptable. A missing agent registry value means Follow System.
