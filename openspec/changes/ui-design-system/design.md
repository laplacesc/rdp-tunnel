# Design

## Context

- `design/DESIGN.md` is the StyleKit `macos-vibrancy` template. Its values are hand-copied into `apps/macos/Sources/RdpTunnelApp/Theme.swift` (`VibrancyTokens`, NSColor dynamic light/dark) and `apps/windows/src/styles.css` (`:root` light, `@media (prefers-color-scheme: dark)` dark, `[data-theme]` override). Nothing checks that the two copies agree.
- Windows frontend (`App.tsx`) only has add-host, add-rule, toggle-rule and remove-rule. The backend already supports editing and deleting: `upsert_host(profile, password: Option)` keeps the stored password when `password` is empty, and `delete_host` disconnects first (`crates/client-core/src/manager.rs:99`, `:137`).
- macOS console header shows Edit / Delete / Disconnect side by side. Rule rows use `Image(systemName: "pencil")` and `"trash"` (`ConsoleView.swift:532`, `:541`). Sheets use a custom `SheetFormRow` with fixed `labelWidth` (`Sheets.swift:4`).
- String tables are separate: `L10n.swift` (typed struct, missing key = compile error) and `i18n.ts` (`Messages` interface, missing key = `tsc` error).
- CI already runs `npm ci && npm run build` for Windows and `scripts/build-macos-app.sh` for macOS. Node is available on both runners.

## Goals / Non-Goals

**Goals:**
- One token file and a zero-dependency generator that the existing CI can run.
- Windows reads as a Fluent 2 app with React and plain CSS. No component library.
- Each surface keeps its current layout skeleton (sidebar + detail). Only the hierarchy inside the detail pane changes.

**Non-Goals:**
- Merging `L10n.swift` and `i18n.ts` into one string source. Terminology drift is fixed by hand now; a shared source is a separate change if drift recurs.
- Mica/Acrylic, system accent color, Windows 11 snap layouts.
- Redesigning the macOS menu-bar popover layout.

## Decisions

### D1. Token file shape: semantic keys, per-platform values

```
design/tokens.json
{
  "status": { "connected": "success", "reconnecting": "warning", ... },   // shared, platform-free
  "mac": { "color": { "surface.window": {"light": "#f2f2f7", "dark": "#1c1c1e"}, ... },
           "font": {...}, "radius": {...}, "space": {...} },
  "win": { "color": { "surface.window": {"light": "#f3f3f3", "dark": "#202020"}, ... }, ... }
}
```

- Keys are semantic (`surface.window`, `surface.card`, `surface.sidebar`, `surface.log`, `stroke.divider`, `stroke.control`, `text.primary/secondary/tertiary`, `accent.default/hover/pressed`, `role.success/warning/danger/progress/neutral` + `.bg`). This lets both platforms share a vocabulary while values differ.
- Colors are hex with optional alpha (`#rrggbbaa`). This is simpler than separate alpha fields and maps directly to CSS and to `NSColor(srgbRed:…alpha:)`.
- Alternative considered: Snug-style `system` references to semantic NSColors. Rejected because the Windows side has no equivalent, and explicit hex keeps the drift check exact.

### D2. Generator: one Node ESM script, no dependencies

`scripts/gen-tokens.mjs` reads `design/tokens.json` and writes:
- `apps/macos/Sources/RdpTunnelApp/DesignTokens.generated.swift`: `enum DesignTokens` with dynamic `Color`s (same `NSColor(name:)` appearance closure `Theme.swift` uses today), `Font`s and `CGFloat` constants.
- `apps/windows/src/tokens.generated.css`: `:root` light block, `@media (prefers-color-scheme: dark) { :root:not([data-theme="light"]) }` and `:root[data-theme="dark"]` blocks. These are the same three selectors `styles.css` uses today, so the theme switching in `ui-theme` is unchanged.

`--check` regenerates to memory, compares the result with the files on disk, and also validates the key-set parity and the light/dark completeness from the `ui-tokens` spec. It exits 1 with a diff summary.

- Why Node: CI already has it on the Windows job, and macOS runners ship it. A Swift generator would not run on the Windows job. A Rust build script would couple design tokens to the cargo build.
- Why commit generated files: SwiftPM and Vite build without an extra step, and reviewers see value changes in the diff. The `--check` step in CI keeps them honest.

### D3. Windows Fluent mapping

| Aspect | Value |
|---|---|
| Font | `"Segoe UI Variable Text", "Segoe UI", system-ui`; mono `"Cascadia Mono", Consolas` |
| Type ramp | Caption 12 / Body 14 / Body Strong 14 semibold / Subtitle 20 semibold / Title 28 semibold |
| Layers (light / dark) | window `#f3f3f3`/`#202020`, card `#ffffff`/`#2b2b2b`, sidebar `#ebebeb`/`#1c1c1c`, log `#fafafa`/`#1a1a1a` |
| Strokes | card `#0000000f`/`#ffffff14`, control `#0000001a`/`#ffffff17` |
| Accent | `#0067c0`/`#4cc2ff` (Fluent default blue; text on dark accent is black) |
| Status | success `#0f7b0f`/`#6ccb5f`, warning `#9d5d00`/`#fce100`, danger `#c42b1c`/`#ff99a4` |
| Radius | control 4px, card 8px, dialog 8px |
| Controls | toggle switch 40×20 for rule enable, standard/accent buttons 32px high |

Values come from Fluent 2 / WinUI 3 default theme resources. Status text in badges uses `text.primary` on the role's `.bg` fill, as today, so contrast does not depend on the role hue.

### D4. macOS adjustments

- Replace `VibrancyTokens` with generated `DesignTokens`. The `mac` values equal today's `VibrancyTokens` values, so there is no visual change beyond the font. Delete `Theme.swift`'s token section and keep the formatting helpers (`formatBytes`, `formatTimestampMs`, etc.) where they are.
- `serifHeadline`/`serifSection` become `.system(size:weight:)` at the same sizes.
- `HostEditorSheet` / `RuleEditorSheet` use `Form { Section {...} }.formStyle(.grouped)`. A trailing `Section` holds the red delete button with its consequence footnote, shown only when editing an existing item. `SheetFormRow` and `SheetInlineError` are removed. Inline validation moves to `Section` footers.
- The existing delete `.alert`s in `ConsoleView` (lines ~76–112) are reused for confirmation. Only the trigger moves into the sheet.

### D5. Log disclosure

- macOS: `DisclosureGroup` whose label is the latest-entry row (time, level text, message, truncated to one line). The expanded content is the existing filter field, copy button and log list.
- Windows: `<details>`/`<summary>` with the same content. This gives native keyboard and accessibility support for free.
- Expanded/collapsed state is per window session and not persisted. Persisting is not required by spec, and every launch starts collapsed.

### D6. Terminology fixes

Fix the known drifts by picking one term per concept and editing both tables:

| Key | zh-Hans | en |
|---|---|---|
| agent metric (peer generation, per log `peer generation N`) | `Agent 代次` | `Agent Gen` |
| rule active count | `{n} 个连接` | `{n} active` |
| rule remove → moved into editor | `删除规则…` | `Delete Rule…` |

During implementation, diff the two tables side by side to catch any others. That diff is a task, not a spec item.

## Risks / Trade-offs

- [Fluent look built by hand in CSS drifts from real WinUI] → Values come from WinUI theme resources (D3). Verify by placing a screenshot next to Windows Settings in both themes.
- [Generated files edited by hand anyway] → The CI `--check` step fails the build. The generated file header says "DO NOT EDIT — run scripts/gen-tokens.mjs".
- [Moving Delete into the editor adds a click] → Deletion is rare and irreversible. The extra step is the point.
- [Collapsed log hides a fresh error] → The one-line summary always shows the latest entry with its level text, so a new WRN/ERR is visible without expanding.

## Migration Plan

Pure client-side UI change. Config, FFI and Tauri commands are untouched, so rollback is reverting the commit. Ship macOS and Windows in the same release so the READMEs' screenshots match both.
