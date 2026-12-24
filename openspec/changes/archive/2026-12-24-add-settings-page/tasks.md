# Tasks

## 1. macOS controller

- [x] 1.1 Add a `SettingsView` with the two groups and the Chinese and English texts in `L10n.swift`, and register it as `Window(id: "settings")` with the app menu item and ⌘,; verify that `scripts/build-macos-app.sh` completes and that ⌘, opens one window matching `mockup-macos.png`
- [x] 1.2 Track open windows by ID in `AppDelegate` in place of `consoleOpen`; with the preference off, verify that the Dock icon stays while either window is open, in both closing orders, and disappears after the last one closes
- [x] 1.3 Report `setUiPrefs` and `setLaunchAtLogin` failures through `settingsError` in the Settings window; verify by forcing each failure once in a debug run that the control returns to its previous value and the reason is shown
- [x] 1.4 Reduce the console sidebar footer to one row (Settings, version) and replace the popover toggle with a Settings button, then delete `UiPrefsPickers`, `DockIconToggle` and unused strings; verify that Settings opens from the popover with the console closed, and that a long update message truncates at the 230pt minimum sidebar width
- [x] 1.5 Verify in the demo build that switching theme and language updates the open Settings window and its title, in both themes and both languages

## 2. Windows controller

- [x] 2.1 Add the Settings page and its texts in `App.tsx` and `i18n.ts`, using the same terms as macOS; verify with `npm run build`, and in the `?demo` UI that the page opens with and without hosts and that selecting or adding a host leaves it
- [x] 2.2 Reduce the sidebar footer to one row and delete the unused `.segmented`, `.segment`, `.pref-row` and `.lang-menu` styles; verify in the `?demo` UI, in both themes and both languages, that the page matches `mockup-windows.png` and a long update message truncates beside the Settings button

- [x] 2.3 Add Launch at Login to the Settings page and a `Run` key module with its two commands in `apps/windows/src-tauri`, start hidden with `--background`; verify that the backend compiles for Windows and that toggling and a forced failure behave in the `?demo` UI
- [x] 2.4 On a real Windows machine, turn the setting on and sign in again, then turn it off and sign in again; verify that the app starts in the tray without a window, that starting it again shows that window with only one tray icon, that after turning the setting off it does not start, and that an in-app update from this version still relaunches the app

## 3. Documentation

- [x] 3.1 Update the settings descriptions in `README.md` and `README.en.md`, and the button rule and macOS/Windows sections in `design/DESIGN.md`; verify that names match the UI labels and nothing still describes the old footer controls
- [x] 3.2 Retake the six images in `design/screenshots/` from demo data; verify that they show the new footer and popover in the matching theme

## 4. Integration

- [x] 4.1 With a host connected in the packaged macOS app, change every setting, close Settings, then quit and relaunch; verify that the host stayed connected through the changes and every setting was restored
