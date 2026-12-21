# Tasks

## 1. Version source

- [x] 1.1 `scripts/build-macos-app.sh` reads `CFBundleShortVersionString` from root `Cargo.toml` and sets `CFBundleVersion` to `git rev-list --count HEAD`; verify `plutil -p build/RdpTunnelDesktop.app/Contents/Info.plist` shows 1.1.1
- [x] 1.2 Remove `version` from `apps/windows/src-tauri/tauri.conf.json`; add a check to the CI release step that `apps/windows/src-tauri/Cargo.toml` version equals the root version; verify `npm run build` and the `sed` check pass locally

## 2. Core update module (`crates/client-core/src/update.rs`)

- [x] 2.1 Add `ureq` (rustls) to the workspace and client-core; `current_version()`, the `major.minor.patch` parser and comparison (suffix = ineligible); unit tests: `1.10.0 > 1.9.0`, `1.1.1 == v1.1.1`, `1.3.0-rc1` rejected, garbage rejected
- [x] 2.2 `check_latest()`: GET `releases/latest` with `User-Agent` and 15 s timeout, parse into `ReleaseInfo`, cut notes at `\n## 下载`, pick the platform asset and `SHA256SUMS.txt`, map 403/429 to `RateLimited`; unit test the parsing on a fixed v1.1.1 release JSON fixture (notes cut, asset chosen, missing asset → `AssetMissing`)
- [x] 2.3 `download()`: stream to a `.part` file in 64 KiB chunks, report progress, check the cancel flag, hash while streaming, compare with the `SHA256SUMS.txt` line, rename on match, delete the directory on any failure; unit test the sums-line lookup and the mismatch/cancel cleanup with a local file source
- [x] 2.4 `cargo test -p client-core update` passes; `cargo clippy -p client-core` is clean

## 3. Bindings

- [x] 3.1 `client-ffi`: `check_for_update()`, `download_update(observer)`, `cancel_update_download()`, `UpdateProgressObserver` callback, `ReleaseInfo`/`UpdateError` records; regenerate the Swift bindings; `cargo build -p client-ffi` and the macOS app build succeed
- [x] 3.2 Tauri `main.rs`: commands `app_version`, `check_for_update`, `download_update`, `cancel_update_download`, `install_update`; emit `rdptun://update-progress` and `rdptun://update-available`; background task 10 s after setup and then every 24 h; delete leftover `<exe>.old` on startup; `cargo build --release` in `apps/windows/src-tauri` succeeds

## 4. Strings

- [x] 4.1 Add every new string to `L10n.swift` and `i18n.ts` in both languages (检查更新, 正在检查…, 已是最新版本, 检查失败：…, 新版本 v…, 发现新版本 v…, 当前版本 … · … 发布, 在 GitHub 查看, 更新会断开 N 个已连接的主机, 稍后再说, 下载并更新, 正在下载…, 取消, 校验失败，未安装更新, 无法替换应用文件, 在 GitHub 下载, 请求过于频繁，请稍后再试, 正在安装…); both builds compile with no missing keys

## 5. Windows UI (`apps/windows/src`)

- [x] 5.1 Replace the `rdptun v1 · IronRDP` footer with the version button: idle / checking / up-to-date 3 s / failed 5 s / available with an accent dot and "新版本 v…" (styles from tokens in `styles.css`); demo `?demo` shows all states
- [x] 5.2 Update dialog using the `modal-card` pattern: title, version and date, notes box (`pre-wrap`, max 160 px, scrolls), GitHub link, connected-hosts caution, "稍后再说" / "下载并更新"; download state with a 4 px progress bar, sizes and "取消"; error line; Escape closes it unless installing
- [x] 5.3 Demo backend returns a fixed v1.2.0 release and fake progress; verify in the browser at 1060×580 and 1060×900 (light and dark) that the badge, dialog, long-notes scrolling and progress match `mockups/footer.png` and `mockups/dialog.png`

## 6. macOS UI (`apps/macos/Sources/RdpTunnelApp`)

- [x] 6.1 `TunnelStore`: update state machine, background `Task` (10 s, then every 24 h), manual check, download with progress observer, cancel; demo mode returns v1.2.0 with fake progress
- [x] 6.2 `ConsoleView` sidebar footer: borderless version button with the same states and an accent dot overlay; `.help` and accessibility label "检查更新"
- [x] 6.3 Update sheet matching `mockups/macos-dialog.png`: icon, title, version and date, scrolling notes, GitHub link, connected-hosts caution, "稍后再说" / "下载并更新" (`.borderedProminent`), progress and cancel, error with a download link
- [x] 6.4 Install: precheck writability (refuse on read-only DMG mounts or when not in a bundle), unzip with `ditto`, check the bundle id, start the detached swap script (wait for PID, move old to `.old`, move new in, roll back on failure, `open`), disconnect all hosts, terminate; verify with `RDPTUN_DEMO=1` screenshots and `scripts/build-macos-app.sh`

## 7. End-to-end verification

- [x] 7.1 Point the release URL at a local fixture server (env override `RDPTUN_UPDATE_URL`, debug builds only) that serves a v9.9.9 release built from the current tree: on macOS, the badge appears after launch, clicking updates, the app relaunches showing v9.9.9, and hosts are preserved
- [x] 7.2 Same fixture on Windows (VM or real machine): the exe is swapped, relaunches, `.old` is deleted on the next start; a corrupted checksum shows "校验失败，未安装更新" and the old exe keeps running
- [x] 7.3 `openspec validate add-update-check --strict` passes
