# app-update Specification

## Purpose

Defines how the macOS and Windows desktop controllers show their version, find newer releases manually and in the background, prompt the user, and download, verify, install and relaunch an update without leaving the app.

## Requirements

### Requirement: Version button in the sidebar footer
Both controllers SHALL show the running version as `v<major>.<minor>.<patch>` at the right end of the management window's one-row sidebar footer, beside the Settings button. The version text SHALL be a button whose tooltip reads "检查更新" / "Check for Updates" and whose accessibility label starts with that text followed by the running version, and names the newer version when one is available. The displayed version SHALL be the same value the update check compares against.

#### Scenario: Version is visible on launch
- **WHEN** the user opens the management window of controller version 1.1.1
- **THEN** the sidebar footer shows "v1.1.1" at its right end, and hovering it shows "检查更新"

#### Scenario: Version replaces the old footer text
- **WHEN** the user views the sidebar footer on either controller
- **THEN** the text "rdptun v1 · IronRDP" is no longer shown

#### Scenario: Long status text at minimum sidebar width
- **WHEN** the sidebar is at its minimum width and the button shows "检查失败：无法连接 GitHub"
- **THEN** the text is truncated on one line, its tooltip carries the full text, and the Settings button stays fully visible

### Requirement: Manual update check
Activating the version button SHALL query the latest stable release and show the outcome inline in the button: "正在检查…" with a spinner while running, "已是最新版本" for 3 seconds when no newer version exists, or a one-line failure reason for 5 seconds. A network failure SHALL be retried once after a short pause before it is reported, and SHALL be reported as a short message whose tooltip carries what to check and the raw error. If a newer version exists, the update dialog SHALL open. While a check or download is running the button SHALL NOT start another check.

#### Scenario: Already up to date
- **WHEN** the user clicks "v1.1.1" and the latest stable release is v1.1.1
- **THEN** the button shows a spinner and "正在检查…", then "已是最新版本" with a check mark for 3 seconds, then "v1.1.1" again

#### Scenario: Newer version found
- **WHEN** the user clicks "v1.1.1" and the latest stable release is v1.2.0
- **THEN** the update dialog for v1.2.0 opens

#### Scenario: Network failure
- **WHEN** the user clicks the version button and the release query fails twice (the second attempt is an automatic retry) or times out after 15 seconds
- **THEN** the button shows "检查失败：无法连接 GitHub" for 5 seconds, its tooltip reads "请检查网络或代理设置后重试。" followed by the raw error, and no dialog opens

### Requirement: Only newer stable releases count as updates
The update source SHALL be the latest published, non-prerelease GitHub Release of `laplacesc/rdp-tunnel`. A release SHALL be an update only when its tag, without the leading `v`, is a strictly greater semantic version than the running version. Drafts, prereleases and equal or older versions SHALL NOT be offered.

#### Scenario: Prerelease is ignored
- **WHEN** the newest tag is `v1.3.0-rc1` marked prerelease and the latest stable is v1.1.1, while running v1.1.1
- **THEN** the check reports up to date

#### Scenario: Numeric comparison
- **WHEN** running v1.9.0 and the latest stable release is v1.10.0
- **THEN** v1.10.0 is offered as an update

### Requirement: Background update check
Each controller SHALL check for updates once shortly after launch and then every 24 hours while running, with no user-facing setting. A background check SHALL NOT open a dialog, show a notification, or display failures. When it finds a newer version, the version button SHALL show a dot badge at its top-right corner and read "新版本 v<new>" in the accent color, until the app is updated or restarted on a version that is current.

#### Scenario: Badge after background check
- **WHEN** the controller runs v1.1.1 and the background check finds v1.2.0
- **THEN** no dialog opens, and the sidebar footer shows "新版本 v1.2.0" with an accent dot at the button's top-right

#### Scenario: Silent failure
- **WHEN** a background check fails because the machine is offline
- **THEN** the version button still reads "v1.1.1" with no badge and no error text

#### Scenario: Badge opens the dialog
- **WHEN** the badge is shown and the user clicks the version button
- **THEN** the update dialog for the badged version opens after a fresh check confirms it

### Requirement: Update dialog
The update dialog SHALL show the title "发现新版本 v<new>", the current version and the release date, the release notes from the release body rendered as Markdown (headings, bullet lists, inline code, bold and links) in a scrollable area, and a link "在 GitHub 查看" to the release page. When hosts are connected it SHALL state how many will be disconnected. It SHALL offer "稍后再说" and the primary "下载并更新". "稍后再说" SHALL close the dialog and keep the badge.

#### Scenario: Later keeps the hint
- **WHEN** the user clicks "稍后再说"
- **THEN** the dialog closes, nothing is downloaded, and the version button keeps its badge

#### Scenario: Connected hosts warning
- **WHEN** the dialog opens while 2 hosts are connected
- **THEN** it shows a caution line "更新会断开 2 个已连接的主机"

#### Scenario: Markdown release notes
- **WHEN** the release body contains `## 修复`, a `- ` bullet and a `[text](https://…)` link
- **THEN** the dialog shows a heading, a bulleted item and a clickable link without the Markdown markers, and any HTML in the body appears as literal text

#### Scenario: Long release notes
- **WHEN** the release body is longer than the notes area
- **THEN** the notes area scrolls inside the dialog and the buttons stay visible

### Requirement: In-app download with verified integrity
"下载并更新" SHALL download the release asset for the running platform and show a progress bar with downloaded and total size and a "取消" button. Before installing, the file's SHA-256 SHALL match its entry in the same release's `rdp-tunnel_<version>_checksums.txt`. A missing asset, missing checksum entry, mismatch, or interrupted download SHALL abort the update, delete the partial file, keep the running version, and show the reason in the dialog.

#### Scenario: Progress and cancel
- **WHEN** the download is at 12.4 MB of 20.0 MB and the user clicks "取消"
- **THEN** the download stops, the partial file is deleted, and the dialog returns to its "稍后再说" / "下载并更新" state

#### Scenario: Checksum mismatch
- **WHEN** the downloaded file's SHA-256 differs from `rdp-tunnel_<version>_checksums.txt`
- **THEN** nothing is installed and the dialog shows "校验失败，未安装更新"

#### Scenario: Platform asset
- **WHEN** a macOS arm64 controller downloads v1.2.0
- **THEN** it fetches `rdp-tunnel_1.2.0_darwin_arm64.zip`, and a Windows x64 controller fetches `rdp-tunnel_1.2.0_windows_amd64.exe`

### Requirement: Install and relaunch
After a verified download the controller SHALL disconnect all tunnels, replace its own application files with the new version, and relaunch the new version, which SHALL restore the user's hosts, rules, credentials and UI preferences. If replacement fails, the previous version SHALL remain intact and runnable and the dialog SHALL show the reason, including a link to download manually.

#### Scenario: Successful update
- **WHEN** the user confirms "下载并更新" for v1.2.0 and the download verifies
- **THEN** the app closes, the new version starts within a few seconds, its sidebar footer shows "v1.2.0" without a badge, and all hosts are still listed

#### Scenario: No write permission
- **WHEN** the application's location is not writable by the current user
- **THEN** the old version keeps running and the dialog shows "无法替换应用文件" with a "在 GitHub 下载" link
