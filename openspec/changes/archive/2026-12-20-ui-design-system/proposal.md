# Proposal

## Why

The two controllers have drifted apart: the same metric is labeled "Agent 实例" on macOS and "Agent 代次" on Windows, rule toggles are a switch on one and a checkbox on the other, and Windows has no way to edit or delete a host at all. The root cause is that `design/DESIGN.md` is a generic StyleKit template ("macOS Vibrancy") whose values are hand-copied into `Theme.swift` and `styles.css`, with nothing keeping them in sync. The template also forces a macOS look (Georgia serif headings, Apple grays) onto Windows, and the console breaks basic desktop conventions: Delete sits next to Disconnect in the header, rule rows use icon-only pencil/trash buttons, and the diagnostic log takes half of the detail pane.

Reviewing [Snug](https://github.com/zephyr4123/snug) prompted this change. Its lesson is a process, not a look: one token file as the only source of truth, with platform outputs generated from it and checked against it.

## What Changes

- Add `design/tokens.json` as the only source of truth for colors, type, spacing, radius and status semantics. It has two platform sets, `mac` and `win`, that MUST define the same semantic keys. A generator writes the macOS Swift token layer and the Windows CSS variables, and a check mode fails CI when either output is stale or a key is missing on one platform.
- **macOS** keeps its current palette but drops the Georgia serif for the system font. Host and rule sheets move to the native grouped form style.
- **Windows** switches to Fluent 2: Segoe UI Variable, Fluent neutral layers and strokes, Fluent accent and status colors, 4px control and 8px card radius, and a toggle switch for rule enablement. The window uses solid Fluent layer colors, not Mica or Acrylic.
- Interaction rules for both controllers:
  - Buttons carry a text label, with a short explicit list of icon-only exceptions.
  - Destructive actions (delete host, delete rule) leave the header and row and move to the bottom of their editor sheet. They are shown in red, state the consequence, and ask for confirmation.
  - The diagnostic log is collapsed by default to a one-line latest-entry summary.
- Windows gains host editing and in-editor host deletion, closing a functional-parity gap with macOS. The backend `delete_host` command already exists.
- Fix terminology divergences so the same concept uses the same term on both controllers in both languages.
- Replace `design/DESIGN.md` with the project's own design document that describes the token file, both platform styles and the interaction rules. Re-shoot `design/screenshots/` and update both READMEs.
- **Behavior change (not breaking):** Windows users see a different visual style after upgrade, and the host Delete button moves into the edit sheet on macOS. Config files are unaffected.

Out of scope: Mica/Acrylic window materials, following the Windows system accent color, merging the Swift and TypeScript string tables into one source, the menu-bar popover layout (only tokens and fonts change there), and the Windows agent tray (native Win32 menus).

## Capabilities

### New Capabilities
- `ui-tokens`: A single design-token source with per-platform sets (`mac`, `win`) that share one semantic key set, generated platform outputs, a staleness check, and a status-to-semantic-role mapping shared by both controllers.
- `ui-interaction`: Controller interaction conventions: labeled buttons with explicit exceptions, destructive-action placement and confirmation, the collapsed-by-default log, and shared terminology across platforms.

### Modified Capabilities
- `desktop-controller`: "Unified design system and visual consistency" is removed. It required identical StyleKit/Stitch token values and StyleKit lint. It is replaced by "Platform-native design system with shared semantics": the same semantic tokens and hierarchy from `design/tokens.json`, rendered in each platform's native style.

## Impact

- `design/`: new `tokens.json` and generator script; `DESIGN.md` rewritten; screenshots re-shot. `STITCH.json` stays but is no longer normative.
- `apps/macos/Sources/RdpTunnelApp/`: `Theme.swift` is replaced by a generated token file. `ConsoleView.swift` changes header actions, rule rows and the log disclosure. `Sheets.swift` moves to grouped `Form` and gains a delete section. `MenuBarPopoverView.swift` gets font and token changes only. `L10n.swift` gets terminology fixes and new strings.
- `apps/windows/src/`: `styles.css` gets generated variables and Fluent component styles. `App.tsx` gains a host edit/delete flow, the rule toggle switch, labeled buttons and the log disclosure. `i18n.ts` gets terminology fixes and new strings.
- CI (`.github/workflows/ci.yml`): adds the token check step.
- `README.md`, `README.en.md`: screenshot references.
- No change to the core engine, FFI, Tauri commands, config schema or the Windows agent.
