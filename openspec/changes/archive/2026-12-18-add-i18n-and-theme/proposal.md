# Proposal

## Why

Both desktop controllers and the Windows agent tray are English-only, and the controllers are locked to a dark palette (macOS forces `darkAqua`; the Windows UI ships only dark CSS variables). The primary users read Chinese and many run a light or auto-switching OS appearance, so the UI should follow their language and theme, with a way to override both.

## What Changes

- Add a language preference with three choices: **Follow System** (default), **简体中文**, **English**. Follow System picks Simplified Chinese when the OS preferred language is any Chinese locale, otherwise English.
- Localize every user-facing string in the macOS app (menu-bar popover, management console, sheets, alerts, native notifications), the Windows Tauri app (management console, tray menu, dialogs), and the Windows agent (tray tooltip and tray menu).
- Add a theme preference for both controllers with three choices: **Follow System** (default), **Light**, **Dark**. Follow System tracks live OS appearance changes without restart.
- Add a light variant of every design token in `design/DESIGN.md`, mirrored in the macOS token layer and the Windows CSS variables, keeping status semantics identical across themes.
- Language and theme switch instantly while tunnels stay connected; choices persist across restarts.
- Windows agent gains a `Language` submenu in its tray menu (Follow System / 简体中文 / English).
- **Behavior change (not breaking):** existing users on a light OS appearance will see the controllers switch from dark to light after upgrade, because the default becomes Follow System. Existing config files remain valid.

Out of scope: core engine log lines and error detail text from `client-core`/`proto` (stay English for diagnostics and support), `rdptun-cli`, the agent's `agent.toml` comments and `--help` output, and agent theming (Win32 tray menus already follow the OS).

## Capabilities

### New Capabilities
- `ui-localization`: Language preference, resolution from OS locale, live switching, persistence, and localized strings across the macOS controller, Windows controller, and Windows agent tray.
- `ui-theme`: Light/dark/follow-system appearance preference for the desktop controllers, live OS-appearance tracking, and persistence.

### Modified Capabilities
- `desktop-controller`: The "Unified design system and visual consistency" requirement now requires both light and dark token sets with identical status semantics, instead of a single dark palette.
- `windows-agent-tray`: The "Interactive tray context menu" requirement adds a `Language` submenu, and menu/tooltip labels are rendered in the selected language.

## Impact

- `crates/client-core/src/config.rs`: `AppConfig` gains UI preference fields (serde defaults keep old config files loading).
- `crates/client-ffi`: expose get/set for UI preferences to Swift.
- `apps/macos/Sources/RdpTunnelApp/*`: remove forced `darkAqua`; dynamic light/dark tokens in `Theme.swift`; string catalog for zh-Hans/en; preference controls in the console sidebar (not in the menu-bar popover).
- `apps/windows/src/*`, `apps/windows/src-tauri/src/main.rs`: string dictionaries, `data-theme` CSS variables, `prefers-color-scheme` tracking, localized tray menu rebuilt on language change, new Tauri commands for preferences.
- `crates/win-agent/src/tray.rs` (+ settings storage): localized tooltip/menu strings, Language submenu, persisted choice; existing English assertions in tray unit tests change to cover both languages.
- `design/DESIGN.md`: light palette section.
- No new third-party dependencies required beyond what each platform already provides (OS locale APIs are native).
