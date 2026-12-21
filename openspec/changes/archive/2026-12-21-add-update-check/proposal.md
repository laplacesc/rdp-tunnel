# Proposal

## Why

The controllers don't show their version, and they have no way to tell the user that a newer release exists. Today users only update if they happen to visit the GitHub Releases page. Because the controller is unsigned, each update also takes several manual steps: download, unzip, and replace the old copy. Fixes such as the diagnostic log scrolling fix therefore reach users late.

## What Changes

- The bottom-left corner of the sidebar shows the current version, for example `v1.1.1`. The version is also a button: clicking it checks for updates.
- A manual check shows its result next to the button: "正在检查…", "已是最新版本" (for 3 seconds), or an error message.
- When a newer version is found, a dialog opens. It shows the new version number, its release date, and the release notes (from the GitHub Release body). It also warns how many connected hosts will be disconnected. The buttons are "稍后再说" and "下载并更新".
- "下载并更新" downloads the asset for the current platform inside the app and shows a progress bar that can be cancelled. The download is checked against `SHA256SUMS.txt` from the same release. The app then replaces itself and restarts. If any step fails, the current version keeps running and the dialog shows the reason.
- Automatic check in the background: once at startup, then every 24 hours. It shows nothing unless a newer version is found. In that case a dot badge appears at the top-right of the version button and the button text changes to "新版本 vX.Y.Z". The background check never opens a dialog on its own.
- The source of truth is the GitHub Releases `latest` endpoint of `laplacesc/rdp-tunnel`, which excludes prereleases. Versions are compared as semver.
- macOS and Windows behave the same. The update logic lives in `client-core`, so both platforms use one implementation.

## Capabilities

### New Capabilities

- `app-update`: how the controller shows its version, checks for updates manually and automatically, shows the update prompt, and downloads, verifies, installs, and restarts in the app.

### Modified Capabilities

(none. The existing localization and cross-platform parity requirements already cover the new UI text and the equal behavior on both platforms.)

## Impact

- `crates/client-core`: new `update` module covering the release query, version comparison, asset selection, download with progress and cancellation, and SHA-256 verification. Adds an HTTPS client dependency (rustls).
- `crates/client-ffi`: exposes the check, download, and install interfaces and the progress callback to Swift.
- `apps/macos`: version button and badge in the sidebar footer of `ConsoleView.swift`, the update sheet, and `.app` bundle replacement and relaunch.
- `apps/windows`: version button and badge in the `.sidebar-footer` of `App.tsx`, the update dialog, Tauri commands and events, and replacement and relaunch of the running exe.
- `L10n.swift` and `i18n.ts`: new strings added to both in the same change.
- `scripts/build-macos-app.sh`: the `CFBundleShortVersionString` that is currently hard-coded is taken from the workspace version instead, so that the displayed version and the one used for comparison come from the same source.
- Network: the controller sends anonymous requests to `api.github.com` and `github.com` (the unauthenticated rate limit is 60 per hour, far above what 1 check per day needs).
