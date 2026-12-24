# Design

## Context

See `proposal.md` for motivation. Mockups generated in Stitch (project `4332858328403927550`):

- `mockup-macos.png`: screen `e2e2d68c6c5a452ca0ade4755fdb4389`
- `mockup-windows.png`: screen `c6c763ba46404f2282f96926e4704bdf`

They fix layout, grouping and wording. Colors, type and radius still come from `design/tokens.json`. The Windows mockup predates Launch at Login; that setting goes in a General group above the one shown.

Current state:

- macOS: `UiPrefsPickers` (`L10n.swift`), `DockIconToggle` (`RdpTunnelApp.swift`) and `VersionButton` are stacked in the `ConsoleView` sidebar. Launch at Login is in `MenuBarPopoverView`.
- `AppDelegate.updateDockIcon(consoleOpen:)` only knows about the console window.
- `setUiPrefs` and `setLaunchAtLogin` in `TunnelStore` report failures through `errorBanner`, which only the popover shows reliably.
- Windows: the theme and language controls are inline in the `App.tsx` sidebar footer. Failures already go to the main pane's error banner.

## Goals / Non-Goals

**Goals:**

- Use native controls on each platform and remove the hand-built ones they replace.

**Non-Goals:**

- A shared settings model across platforms, or any change to how preferences are stored.

## Decisions

### macOS: a `Window` scene, not the `Settings` scene

Add `Window(id: "settings")` and open it with `openWindow` plus `NSApp.activate`, exactly as the console does. `CommandGroup(replacing: .appSettings)` supplies the app menu item and ⌘,.

The `Settings` scene would give the menu item for free, but opening it from a `MenuBarExtra` in an app without a Dock icon is a known weak spot, and this app is `LSUIElement`. The console already proves the `Window` route. `Window` is also single-instance, which the spec requires.

The view is a `Form` with `.formStyle(.grouped)`, like the existing editors: two `Toggle`s, a `.segmented` `Picker` for Appearance and a `.menu` `Picker` for Language. Width is 520pt so the English Appearance row fits on one line, with `.windowResizability(.contentSize)`. `.navigationTitle` keeps the title in step with language switches, as in the console.

### Windows: a page in the main pane, not a window

Windows 11 apps put Settings at the bottom of the navigation and show it as a page. A second Tauri window would need its own preference sync and capability entry for three controls. The page is one boolean of view state in `App.tsx`; `selectedHostId` is kept, so returning needs no extra logic. Appearance and Language use the native `<select>`; Launch at Login uses the existing switch.

### Windows launch at login: the per-user `Run` key

Same mechanism as the agent, written with the `windows` crate the app already depends on. The agent uses a different version of that crate, so the few calls are not shared. `tauri-plugin-autostart` would add a dependency for one registry value. The entry passes `--background`; the window is created hidden and shown in setup unless that argument is present, so a login start does not flash it.

### No tabs

Four settings fit on one screen. Tabs in the Tailscale style can come when there is a reason for them.

### The version button stays in the sidebar

Moving it to an About section would hide the update badge and separate the check from the update dialog, which is attached to the console. Keeping it needs no change to the updater.

### Dock icon follows a set of open windows

Replace the `consoleOpen` boolean with a set of open window IDs, updated from each window's `onAppear` and `onDisappear`. The icon is shown when the set is not empty or the preference is on. A boolean per call would let one window closing hide the icon while the other is still open.

### A separate error field for settings

`setUiPrefs` and `setLaunchAtLogin` are only called from Settings after this change, so they write to a new `settingsError` instead of `errorBanner`. The window shows it below the groups. It is cleared by the next successful change and when the window opens. Reusing `errorBanner` would show unrelated host errors in Settings.

## Risks / Trade-offs

- [An entry disabled in Task Manager still reads as on] → Accepted, as in the agent; Windows keeps that state in an undocumented value.
- [A login start shows no window, so users may start the app again and get a second copy competing for the same ports] → `tauri-plugin-single-instance`: the second copy shows and focuses the running window, then exits. The in-app update releases the lock before it starts the new version.
- [`onDisappear` might not fire when a window closes, leaving the Dock icon visible] → The console already relies on it; the tasks check both closing orders for the new window.
- [Changing the activation policy can take focus away from the window] → The policy does not change while a window is open, because the set is not empty.
- [Theme and language take one more click] → They are changed rarely, and ⌘, opens them directly on macOS.
- [`add-remote-logoff` is uncommitted and edits the same files] → Commit that change before starting this one. Their spec deltas touch different requirements.
