# Proposal

## Why

Settings have piled up in places meant for navigation and status. The macOS console sidebar footer now stacks a theme switch, a language menu, a Dock icon toggle and the version, while Launch at Login sits in the menu-bar popover. It looks crowded, and there is no single place to look for a setting.

## What Changes

- macOS gets a separate Settings window, as in Tailscale. It holds all four settings in two groups: General (Launch at Login, Keep in Dock When Closed) and Appearance & Language (Appearance, Language).
- The macOS window opens from the console sidebar, the menu-bar popover and the app menu (⌘,). It works without opening the console.
- Windows gets a Settings page inside the management window, opened from the sidebar footer. It holds Launch at Login, Appearance and Language.
- Windows gains Launch at Login, which it did not have. A login start goes to the tray without showing the window. Starting the app again shows the running window instead of opening a second copy.
- The sidebar footer on both controllers shrinks to one row: Settings on the left, the version button on the right.
- The Launch at Login toggle leaves the macOS popover; a Settings button takes its place.
- The macOS Dock icon stays visible while either the console or the Settings window is open.
- If a macOS setting cannot be saved, the reason appears in the Settings window.

Out of scope: other new settings, settings tabs or search, changes to the update flow, a Windows tray entry, and the Windows agent's tray menu.

## Capabilities

### New Capabilities

- `app-settings`: where the desktop controllers' settings live, how the user reaches them, and how changes, failures and the macOS Dock icon behave.

### Modified Capabilities

- `app-update`: the version button moves to the right end of the one-row sidebar footer.
- `ui-interaction`: the theme control now has text labels, so its icon-only exception is removed.

## Impact

- Code: `apps/macos/Sources/RdpTunnelApp`, `apps/windows/src` and `apps/windows/src-tauri` (login entry, hidden start). No change to `crates/` or the FFI.
- Stored preferences keep their keys and formats, so there is nothing to migrate.
- Docs: `README.md`, `README.en.md`, `design/DESIGN.md` and the images in `design/screenshots/`.
- Dependencies: none added.
