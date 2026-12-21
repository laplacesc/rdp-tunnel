# Design

## Context

- Version sources today: `Cargo.toml` `[workspace.package] version = "1.1.1"` (CI's release job requires the tag to equal it), `apps/windows/src-tauri/Cargo.toml` and `tauri.conf.json` each hard-code 1.1.1, and `scripts/build-macos-app.sh` hard-codes `CFBundleShortVersionString 1.1.1` / `CFBundleVersion 8`. The UI doesn't show any version: the footer text is the fixed string `rdptun v1 · IronRDP` (`ConsoleView.swift` sidebar, `apps/windows/src/App.tsx` `.sidebar-footer`).
- Release assets produced by CI: `RdpTunnelDesktop-macos-arm64.zip/.dmg`, `rdp-tunnel-windows.exe` and `rdp-tunnel-windows-x64.zip`, and `SHA256SUMS.txt` in `sha256sum` format. The release body is the tag annotation plus a fixed `## 下载` table. Tags with `-` are published as prerelease and never become "Latest".
- Distribution: the macOS app is ad-hoc signed and not notarized. The Windows controller is a single exe with no installer, no Tauri updater, and no single-instance lock.
- `client-core` is shared by both controllers (directly in Tauri, through uniffi `client-ffi` in Swift). It has tokio, serde_json and sha2, but no HTTP client.
- Windows already has a modal pattern (`modal-card`, `role="alertdialog"`, Escape handling, focus return) in `App.tsx`. macOS uses `.sheet`.

## Goals / Non-Goals

**Goals:**
- One update implementation in `client-core`: query, compare, choose the asset, download, verify. The platforms only do UI, scheduling, and the final file swap.
- Version shown in the UI = `CARGO_PKG_VERSION` = release tag. One source.
- A failed update never leaves a broken app.

**Non-Goals:**
- Signing or notarizing the macOS app or code-signing the Windows exe (separate effort; checksum verification is the integrity check in this change).
- Delta updates, update channels/beta opt-in, a "skip this version" option, or a toggle for automatic checks.
- Updating the `win-agent` on remote hosts.
- Rendering release notes as rich Markdown.

## Decisions

### D1. HTTP client: `ureq` 3 with rustls, called via `spawn_blocking`
- Workspace already pulls rustls (ironrdp-tls). `ureq` adds a small tree compared with `reqwest`+hyper, and blocking reads make progress reporting and cancellation easy: an `AtomicBool` is checked between 64 KiB chunks.
- Requests send a `User-Agent: rdptun/<version>` header (the GitHub API requires one) and `Accept: application/vnd.github+json`. Connect/read timeout is 15 s for the check and 30 s per read for the download. Redirects to `objects.githubusercontent.com` are followed.
- Alternative: `reqwest`. Rejected for this change: it would mean more dependencies and the async streaming would only provide the same features.

### D2. Version comparison: hand-parsed `major.minor.patch`
- Strip a leading `v`. Parse three `u64`s. Any pre-release or build suffix makes the release ineligible (the endpoint already excludes prereleases; this is a second guard). Compare tuples.
- Alternative: the `semver` crate. Rejected because three integers do not justify a dependency.

### D3. Core API (`client_core::update`)
```
pub struct ReleaseInfo { version, tag, published_at, notes, html_url, asset_url, asset_name, sums_url }
pub fn current_version() -> &'static str                          // env!("CARGO_PKG_VERSION")
pub fn check_latest() -> Result<Option<ReleaseInfo>, UpdateError>  // None = up to date
pub fn download(&ReleaseInfo, progress: impl Fn(u64, Option<u64>), cancel: &AtomicBool) -> Result<PathBuf, UpdateError>
```
- `notes` = release body cut at the first `\n## 下载`, trimmed. It is shown as plain text in both UIs (`white-space: pre-wrap` / `Text`). No HTML rendering, so a crafted release body cannot inject markup.
- Asset is chosen by exact name, set at compile time: macOS `RdpTunnelDesktop-macos-arm64.zip`, Windows `rdp-tunnel-windows.exe`. If the asset or the `SHA256SUMS.txt` line is missing, the result is `UpdateError::AssetMissing`.
- `download` writes `<tmp>/rdptun-update-<version>/<asset>.part`, hashes while streaming, compares with the `SHA256SUMS.txt` entry, and renames to the final name only on a match. On any error or cancel, it deletes the directory.
- In debug builds only, `RDPTUN_UPDATE_URL` overrides the `releases/latest` URL for end-to-end tests against a local fixture. Release builds ignore it, so the update source cannot be redirected by an environment variable.
- `UpdateError` has user-facing kinds: `Network`, `RateLimited`, `AssetMissing`, `Checksum`, `Cancelled`, `Io`. The UI maps each kind to a localized string.
- Exposed through `client-ffi` as `check_for_update()`, `download_update(observer)` and `cancel_update_download()`, with progress passed through a callback interface like the existing `EventObserver`. Tauri wraps the same functions in commands and emits `rdptun://update-progress`.

### D4. Install = the platform swaps its own files after quitting
- **macOS** (`TunnelStore`): `ditto -x -k` the zip into the temp dir and check that it contains `RdpTunnelDesktop.app` with the expected `CFBundleIdentifier`. Then write a small `/bin/sh` script and start it detached (`nohup`). The script waits for the current PID to exit, moves the old bundle to `<tmp>/RdpTunnelDesktop.app.old`, moves the new one into `Bundle.main.bundleURL`, and runs `open` on it. If the move fails, it moves the old bundle back and opens that. The app then disconnects all hosts and calls `NSApp.terminate`. Files downloaded by ureq don't get `com.apple.quarantine`, so Gatekeeper doesn't block the relaunch. The script still runs `xattr -dr com.apple.quarantine` on the new bundle as a safeguard.
- **Windows** (Tauri `main.rs`): Windows lets you rename a running exe but not overwrite it. The steps: rename `current_exe()` to `<exe>.old`, move the downloaded exe to the original path, start it with `Command::spawn`, and call `app.exit(0)` after all hosts are disconnected. If the move fails, rename `.old` back. On startup, delete any leftover `<exe>.old` (best effort).
- Precheck before downloading: the app directory must be writable. macOS also refuses when the app runs from a read-only DMG mount or isn't in a bundle (`swift run`). In that case the dialog shows "无法替换应用文件" with a link to the release page, before the download starts.
- Alternative: the Tauri updater plugin. Rejected because it needs signed update bundles and an installer format we don't ship, and it doesn't help macOS.

### D5. Scheduling and UI state live in each controller
- State machine (same on both): `idle → checking → (upToDate 3 s | failed 5 s | available(ReleaseInfo)) → downloading(progress) → installing`. `available` sets the badge and persists until restart. A manual check always re-queries, so a stale badge gets corrected.
- Background: the first check runs 10 s after launch so it doesn't compete with auto-connect, then repeats every 24 h. macOS uses a `Task` loop in `TunnelStore`. Windows runs a tokio task in Tauri `setup` that emits `rdptun://update-available`. Background errors are only logged at `debug` level.
- Demo mode (`RDPTUN_DEMO=1`, `?demo`): returns a fixed v1.2.0 release with fake progress so the screens can be shot without network. Install is disabled in demo mode.

### D6. Visuals follow the existing tokens (StyleKit + Stitch mockups in `mockups/`)
- Version button: monospace 11–12 px, `text.tertiary`. Hover gets a subtle fill (Windows) or a `.borderless` button (macOS). Badge: 8 px circle in `accent.default` with a 2 px ring in the sidebar color, at the top-right. Updated text uses `accent.default`. StyleKit `fluent-design` reserves red for irreversible actions and yellow for warnings, so the badge uses the accent color rather than red.
- Dialog: Windows reuses `modal-card` (440 px, radius 8, layered shadow). macOS uses a `.sheet` with radius 12. Primary button: `.borderedProminent` / Fluent accent. Notes box: `surface.log` fill, max 160 px tall, scrolls. The caution line uses `role.warning`. The progress bar is 4 px `accent.default` on `stroke.divider`.
- Motion: badge fades in over 150 ms. No pulsing (Fluent motion stays within 150–250 ms, and the badge is a hint, not an alarm).
- `mockups/footer.png` (four button states), `mockups/dialog.png` (Windows prompt and download progress), and `mockups/macos-dialog.png` (macOS sheet) are reference only. Text and tokens in this design take precedence over them (for example, the mockup dot is drawn without the sidebar ring).

### D7. One version source
- `build-macos-app.sh` reads the version from root `Cargo.toml` (same `sed` as CI) into `CFBundleShortVersionString`. `CFBundleVersion` becomes the commit count (`git rev-list --count HEAD`).
- `apps/windows/src-tauri/Cargo.toml` is its own `[workspace]`, so it cannot inherit the version. CI's release step also checks that its `version` equals the root version (same pattern as the tag check). `tauri.conf.json` drops `version`, so Tauri uses the crate version.
- The UI displays `current_version()` from core, not the bundle plist, so display and comparison can't disagree.

## Risks / Trade-offs

- [Unsigned binaries + checksum from the same release] → An attacker who can modify the release could also replace `SHA256SUMS.txt`. The checksum protects against corrupted or truncated downloads and CDN tampering, not against a compromised repository. Code signing is the real fix and is listed as a non-goal.
- [GitHub unauthenticated rate limit 60/h per IP] → Behind a corporate NAT with many users, `RateLimited` may show up. Background checks fail silently; a manual check shows "请求过于频繁，请稍后再试".
- [Network reachability: GitHub blocked or slow in some networks] → The check fails after 15 s with a clear message. No mirror is added in this change.
- [Windows antivirus may lock or quarantine the new exe] → The swap fails and the old exe is restored from `.old`. The dialog offers the manual download link.
- [Relaunch drops active RDP sessions] → The dialog states how many hosts will be disconnected before the user confirms. Auto-connect on launch reconnects them.
- [macOS app moved while running, or two copies installed] → The swap targets `Bundle.main.bundleURL` at the time of the click. This is the copy the user ran, which is the expected behavior.
