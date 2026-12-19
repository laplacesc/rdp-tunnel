# macOS Vibrancy — Style Reference

> Three greys, system-level blur and almost no ornament — the calm of a desktop app.

**Theme:** dark and light (both supported; the app follows the OS appearance by default, see "Themes" under Colors)

This style reproduces native macOS material: a window built from three greys (#1c1c1e deepest, #2c2c2e middle, #3a3a3c lightest), a sidebar at 80% opacity with a large backdrop blur for vibrancy, and every divider a 1px white line at 8% to 12% — never thicker. Serif headlines (Georgia) converse with a sans body, which is what separates it from a generic dark dashboard. Motion may only change color, over 200ms ease-out; any translation or scale reminds the eye this is a web page.

## Colors

| Name | Value (Dark) | Value (Light) | Token | Role |
|---|---|---|---|---|
| Deepest Grey | `#1c1c1e` | `#f2f2f7` | `--color-deepest` | Window ground and sidebar base. The deepest layer; every other grey stacks above it. |
| Mid Grey | `#2c2c2e` | `#ffffff` | `--color-mid` | Content area and list rows, one step above the deepest grey to separate sidebar from canvas. |
| Light Grey | `#3a3a3c` | `#e5e5ea` | `--color-light-grey` | Toolbars, floating panels and any surface that should sit one layer closer to the viewer. |
| Log Ground | `#161618` | `#fafafa` | `--color-log` | Log panel background. |
| System Blue | `#0a84ff` | `#007aff` | `--color-system-blue` | Selection, links and the primary button — the system accent, and the only one. |
| System Green | `#30d158` | `#34c759` | `--color-system-green` | Success, presence and completion; small marks only when blue is also on screen. |
| System Orange | `#ff9f0a` | `#ff9500` | `--color-system-orange` | Warnings and pending items — 'look at this', not 'this failed'. |
| System Red | `#ff453a` | `#ff3b30` | `--color-system-red` | Destructive and irreversible actions. Its presence implies a cost. |
| System Gray | `#8e8e93` | `#8e8e93` | `--color-system-gray` | Disconnected and inactive states. |

### Themes

Overlay and text tokens also have two variants:

| Token | Dark | Light |
|---|---|---|
| Hairline | white 8% | black 8% |
| Hairline strong | white 12% | black 12% |
| Text primary | white 95% | black 88% |
| Text secondary | white 65% | black 60% |
| Text tertiary | white 45% | black 42% |

- Sidebar hover is the primary overlay at 8%; selection is system blue at 18%, in both themes.
- Status colors mark dots and badges only. Badge text uses the primary text color, never the status color, so contrast does not depend on green or orange on white. Every status also carries a text label.
- The user picks Follow System (default), Light or Dark; the choice never interrupts running tunnels.

## Typography

### Georgia — Window titles and large headings. The serif is the only human touch in this dark UI; without it the page reads as a generic dashboard.

- **Substitute:** 'New York', 'Times New Roman', serif
- **Weights:** 400, 700
- **Sizes:** 24, 32, 40
- **Line height:** 1.15 (display), 1.25 (headings), 1.6 (body)
- **Letter spacing:** -0.01em on display, 0.02em on uppercase labels

### SF Pro Text — Body, controls and menus at desktop density — 11 to 17px, not web scale.

- **Substitute:** -apple-system, BlinkMacSystemFont, 'Segoe UI', system-ui, sans-serif
- **Weights:** 400, 500, 600
- **Sizes:** 11, 12, 13, 15, 17
- **Line height:** 1.2 (display), 1.3 (headings), 1.5 (body)
- **Letter spacing:** -0.01em on display, 0.02em on uppercase labels

### SF Mono — Code blocks, paths and figures. Used for all monospaced content and nothing decorative.

- **Substitute:** ui-monospace, SFMono-Regular, Menlo, monospace
- **Weights:** 400, 500
- **Sizes:** 12, 13
- **Line height:** 1.4 (display), 1.4 (headings), 1.6 (body)
- **Letter spacing:** 0 on display, 0.02em on uppercase labels

### Type Scale

| Role | Family | Weight | Size | Line Height | Letter Spacing | Token |
|---|---|---|---|---|---|---|
| display | Georgia | 700 | 40px | 1.15 | -0.01em | `--text-display` |
| heading | Georgia | 400 | 32px | 1.25 | — | `--text-heading` |
| subheading | SF Pro Text | 600 | 17px | 1.3 | — | `--text-subheading` |
| body | SF Pro Text | 400 | 15px | 1.5 | — | `--text-body` |
| body-sm | SF Pro Text | 400 | 13px | 1.5 | — | `--text-body-sm` |
| label | SF Pro Text | 500 | 11px | 1.4 | 0.02em | `--text-label` |
| code | SF Mono | 400 | 13px | 1.6 | — | `--text-code` |

## Spacing & Layout

**Base unit:** 4px
**Density:** compact

### Spacing Scale

| Name | Value | Token |
|---|---|---|
| 4 | 4px | `--spacing-4` |
| 8 | 8px | `--spacing-8` |
| 12 | 12px | `--spacing-12` |
| 16 | 16px | `--spacing-16` |
| 24 | 24px | `--spacing-24` |
| 32 | 32px | `--spacing-32` |
| 48 | 48px | `--spacing-48` |
| 64 | 64px | `--spacing-64` |

### Border Radius

| Element | Value |
|---|---|
| cards | 10px |
| buttons | 6px |
| inputs | 6px |
| panels | 14px |
| pills | 999px |

- **Page max-width:** 1280px
- **Section gap:** 48px
- **Card padding:** 16px
- **Element gap:** 8px

## Components

### Vibrancy Sidebar

**Role:** Sidebar and overlay background

80%-opaque deep grey with a 40px backdrop blur and a single 1px white border at 10% on the right edge. 240px wide, 12px padding. Selected items take 18% system blue on a 6px radius; hover uses 8% white. No translation and no scaling.

- **States:** hover: white 8%; selected: blue 18%

### System Button

**Role:** Primary and toolbar buttons

System blue fill, white text, 6px radius, no border, 13px type at weight 500, 6px 14px padding. Hover brightens the fill by 8% and press dims it by 10%, over 200ms with color as the only animated property. Disabled uses a 12% white fill with text at 40%.

- **States:** hover: +8% brightness; active: -10%; disabled: 12% white fill

### List Row

**Role:** Settings, file and message rows

44px tall, 12px horizontal padding, 6px radius, no background. Rows separate with a 1px white line at 8%. Hover fills 6% white; selection fills 18% system blue. The leading icon is 16px and the trailing note is 13px at 60% white.

### Segmented Control

**Role:** View switch and filters

The track is 6% white on an 8px radius, 28px tall; the selected segment fills light grey #3a3a3c on a 6px radius with an inset 0 1px 0 at 6% white. Type is 11px at weight 500. Switching animates color and position only, over 200ms.

### Vibrancy Toolbar

**Role:** Window toolbar

52px tall, light grey #3a3a3c fill, a 1px white border at 10% along the bottom, no shadow. Three 12px traffic-light dots sit on the left, a 13px serif title is centred, and tool buttons sit on the right. The title is centred, not left-aligned.

## Do's and Don'ts

### Do

- Use only three greys; hierarchy comes from luminance, not borders
- Sidebars and overlays get vibrancy through 80% opacity plus deep blur
- Every divider is a 1px white line at 8% to 12%
- Serif for titles, system sans for body
- Motion is 200ms and only changes color
- Density follows the desktop: 44px rows, type between 11 and 17px

### Don't

- No border thicker than 1px
- Never add translation or scale to a transition
- No saturated light blobs as in glassmorphism; this is system material, not decoration
- Never fill large areas with an accent color
- Do not break desktop density with web-scale type
- No panel radius above 14px

## Surfaces

| Level | Name | Value | Purpose |
|---|---|---|---|
| 0 | Deepest | `#1c1c1e` | 窗口底与侧边栏 |
| 1 | Mid | `#2c2c2e` | 内容区与列表行 |
| 2 | Light Grey | `#3a3a3c` | 工具栏与浮动面板 |
| 3 | Vibrancy | `rgba(28,28,30,0.8)` | 配 backdrop-blur 的通透层 |

## Elevation

- **Panel:** `0 1px 0 rgba(255,255,255,0.08) inset, 0 20px 48px rgba(0,0,0,0.5)`
- **Popover:** `0 12px 32px rgba(0,0,0,0.55)`

## Imagery

App and window screenshots, with a light wallpaper behind them so vibrancy has something to pick up. Real interface density — grids and lists — is welcome. No illustration, cartoon icons or saturated photography.

## Layout

Capped at 1280px with a fixed 240px sidebar beside the content column. Rows are 44px, sections 48px apart, padding 16px — noticeably denser than the web. The toolbar stays pinned; the content column scrolls on its own while the sidebar does not.

## Agent Prompt Guide

### Implementation Contract

- Use the requested page, user task and real content as the brief. Implement only the requested scope; identify missing business information instead of inventing data or capabilities.
- Inspect the current project, stack and components first. Reuse its structure, routes, dependencies and components; do not rebuild unrelated pages or features.
- Use the project's breakpoints to adapt columns and spacing for narrow and desktop screens. Preserve hierarchy and prevent accidental horizontal overflow.
- For interactions in scope, support keyboard focus and reduced motion, with applicable disabled, loading, empty and error states.
- Run the project's existing checks after implementation. Report only tests and visual checks actually run, and list unverified behavior.

QUICK COLOR REFERENCE:

- text: `rgba(255,255,255,0.92)`
- background: `#1c1c1e`
- panel: `#2c2c2e`
- toolbar: `#3a3a3c`
- accent: `#0a84ff`
- border: `rgba(255,255,255,0.10)`

EXAMPLE COMPONENT PROMPTS:

1. Build a macOS-style sidebar: 240px wide, background rgba(28,28,30,0.8), backdrop-filter blur(40px), and a 1px rgba(255,255,255,0.10) border on the right. Rows are 44px tall on a 6px radius with 12px padding; hover fills rgba(255,255,255,0.08) and selection fills rgba(10,132,255,0.18). Every transition is 200ms and animates color only.

## Similar Brands

- **Linear** — Shares the dark desktop register, though Linear allows translation and stronger glow
- **Apple** — Same system material and serif titles, translated to the web

## Quick Start

```css

:root {
  /* Colors */
  --color-deepest: #1c1c1e;
  --color-mid: #2c2c2e;
  --color-light-grey: #3a3a3c;
  --color-system-blue: #0a84ff;
  --color-system-green: #30d158;
  --color-system-orange: #ff9f0a;
  --color-system-red: #ff453a;

  /* Typography — Font Families */
  --font-serif: 'Georgia', ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  --font-sans: 'SF Pro Text', ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  --font-mono: 'SF Mono', ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;

  /* Typography — Scale */
  --text-display: 40px;
  --leading-display: 1.15;
  --tracking-display: -0.01em;
  --text-heading: 32px;
  --leading-heading: 1.25;
  --text-subheading: 17px;
  --leading-subheading: 1.3;
  --text-body: 15px;
  --leading-body: 1.5;
  --text-body-sm: 13px;
  --leading-body-sm: 1.5;
  --text-label: 11px;
  --leading-label: 1.4;
  --tracking-label: 0.02em;
  --text-code: 13px;
  --leading-code: 1.6;

  /* Typography — Weights */
  --font-weight-regular: 400;
  --font-weight-medium: 500;
  --font-weight-semibold: 600;
  --font-weight-bold: 700;

  /* Spacing */
  --spacing-unit: 4px;
  --spacing-4: 4px;
  --spacing-8: 8px;
  --spacing-12: 12px;
  --spacing-16: 16px;
  --spacing-24: 24px;
  --spacing-32: 32px;
  --spacing-48: 48px;
  --spacing-64: 64px;

  /* Layout */
  --page-max-width: 1280px;
  --section-gap: 48px;
  --card-padding: 16px;
  --element-gap: 8px;
  --density: compact;

  /* Border Radius */
  --radius-cards: 10px;
  --radius-buttons: 6px;
  --radius-inputs: 6px;
  --radius-panels: 14px;
  --radius-pills: 999px;

  /* Surfaces */
  --surface-deepest: #1c1c1e;
  --surface-mid: #2c2c2e;
  --surface-light-grey: #3a3a3c;
  --surface-vibrancy: rgba(28,28,30,0.8);
}

```


Canonical design.md URL: http://127.0.0.1:13000/api/design/macos-vibrancy/design.md?locale=en

Full machine-readable brief JSON: http://127.0.0.1:13000/api/styles/macos-vibrancy/brief

## Tokens
Origin: live.

---

## RDP Tunnel Desktop — Product Extension

### Product Surfaces
1. **Menu Bar / System Tray Popover** (macOS `MenuBarExtra` & Windows Tauri Tray Popover):
   - Compact 340px floating vibrancy surface (`#2c2c2e` / 82% translucent backdrop blur).
   - Header: app title, aggregate active-host badge (`#30d158` green dot when running, `#ff9f0a` orange when yielded/reconnecting, `#ff453a` red on auth/cert error).
   - Host list rows: host display name, `endpoint:port`, state pill (`Connected`, `Yielded`, `Reconnecting`, `Disconnected`, `AuthError`, `CertError`), live `active_streams` & `TX/RX` counters in SF Mono, one-click Connect / Disconnect / Resume toggle.
   - Active port summary badges (`TCP 127.0.0.1:2222 -> 10.0.0.10:22`, `SOCKS5 127.0.0.1:1080`).
   - Footer: "Open Console..." (`#0a84ff` link) and "Quit".

2. **Management Console Window** (macOS SwiftUI `NavigationSplitView` & Windows Tauri 2 React):
   - Three-grey hierarchy: Sidebar `#1c1c1e` (80% opacity vibrancy), Main Content `#2c2c2e`, Toolbar / Inspector / Cards `#3a3a3c`, 1px white dividers at 8–12% opacity (`rgba(255,255,255,0.10)`).
   - Sidebar navigation:
     - **Hosts** (status dot + host name + rule count)
     - **Rules** (cross-host active TCP & SOCKS5 forwarding table)
     - **Logs** (live redacted structured log stream with level/host filter & copy)
     - **Settings** (TLS policy defaults, auto-start, yield-on-takeover behavior, config export)
   - Host Detail view:
     - Georgia serif host title + SF Mono endpoint (`192.0.2.10:3389`) + Status pill + Primary Connect/Disconnect/Resume button (`#0a84ff`).
     - Yielded banner (`#ff9f0a`): explains another RDP client (e.g. Windows App) took over the session and offers a single-click "Resume Tunnel" action.
     - CertError / TOFU banner: displays SHA-256 fingerprint in SF Mono with "Trust Fingerprint & Retry" button.
     - Telemetry strip: Active Streams, Bytes Sent, Bytes Received, Remote Agent Generation (`SF Mono`, tabular numerals).
     - Forwarding Rules table: Name, Kind (`TCP` / `SOCKS5`), Listen (`127.0.0.1:port`), Target (`host:port` or `Dynamic`), Live Status dot, Connections, TX/RX, Toggle switch, Edit/Delete.
     - Add/Edit Rule modal sheet with non-loopback bind warning (`#ff9f0a`) and port-conflict validation (`#ff453a`).

### Motion & Interaction Constraints
- Color-only transitions (`200ms ease-out`); zero translate/scale hover animations.
- Tabular numerals (`font-variant-numeric: tabular-nums` / `.monospacedDigit()`) for all throughput, stream count, port, and RTT figures.
- All credentials stored in OS Keychain / Credential Manager; UI never displays stored passwords in plaintext.
