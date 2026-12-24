# RDP Tunnel Desktop — Design

Both desktop controllers share one set of meanings (surfaces, status roles, terms, interaction rules) and render them in their own platform's style: macOS looks like a native macOS app, Windows looks like Windows 11 (Fluent 2). Neither tries to look like the other.

## Tokens

`design/tokens.json` is the only place colors, type, radius and spacing are defined.

- `status` maps every connection state from the core (`HostState.state`) to one role: `neutral`, `progress`, `success`, `warning`, `danger`.
- `mac` and `win` are two sets with the same keys and different values. Every color has a `light` and `dark` value.

Generated files (never edit by hand):

| Output | Used by |
|---|---|
| `apps/macos/Sources/RdpTunnelApp/DesignTokens.generated.swift` | `DesignTokens.*` colors/fonts/radius/space, `StatusRole`, `DesignTokens.statusRole[...]`, `color/background/border(_:)` |
| `apps/windows/src/tokens.generated.css` | CSS variables (`--surface-*`, `--role-*`, `--radius-*` …) and `[data-status="…"]` → `--status-fg/-bg/-border` |

Workflow after editing `design/tokens.json`:

```sh
node scripts/gen-tokens.mjs          # regenerate both outputs
node scripts/gen-tokens.mjs --check  # CI: fails on missing keys, set mismatch, or stale outputs
```

### Semantic keys

| Group | Keys |
|---|---|
| surface | window, card, elevated, sidebar, popover, log, hover, scrim |
| control | fill, fillHover, track, selected |
| stroke | divider, control |
| text | primary, secondary, tertiary, onAccent, onWarning |
| accent | accent, accent.subtle |
| role | neutral, progress, success, warning, danger, each with `.bg` and `.border` |
| type | title, section, body, caption, metric, monoSmall |
| radius | small, control, card, dialog |
| space | xs 4, sm 8, md 12, lg 16, xl 20 |

### Status roles

| State | Role |
|---|---|
| idle | neutral |
| connecting, reconnecting | progress |
| connected | success |
| yielded | warning |
| auth_failed, cert_untrusted, error | danger |

Status color marks the badge dot, tint and border only. Badge text stays `text.primary`, and every status has a text label, so meaning never depends on color.

## macOS style

- System font (SF Pro / SF Mono) at Apple's sizes: title 22 semibold, section 15 semibold, body 13, caption 11.5. No serif.
- Grey layered surfaces, translucent sidebar over `.ultraThinMaterial`, 1px dividers.
- Radius: control 6, card 10, dialog 12. System accent blue.
- Settings live in their own window, opened from the sidebar footer, the popover or ⌘,.
- Editors and Settings are `Form` with `.formStyle(.grouped)`; buttons use `.bordered` / `.borderedProminent`.
- Button sizes: regular control size (~28pt) for actions in the console and the popover header; `.small` (~22pt) only for row actions inside dense popover rows and banners. Never `.mini`. Text-only and icon controls keep a hit target of at least 22pt.

## Windows style (Fluent 2)

- Segoe UI Variable, Cascadia Mono. Body 14px; title and section use the `--type-*` variables.
- Mica-like window surface, white/grey cards with 1px stroke.
- Radius: controls 4px, cards and dialogs 8px. Buttons 32px high; accent button uses `--accent` with `--text-on-accent`.
- Settings are a page in the main pane, opened from the sidebar footer: one card per setting, control on the right.
- Inputs: filled control with an accent bottom border on focus. Rule enable is a toggle switch (`role="switch"`).

## Interaction rules

These come from the `ui-interaction` spec and hold on both controllers.

1. **Buttons carry a text label.** Icon-only is allowed only for dismissing a banner or sheet and for window chrome; those carry an accessibility label and a tooltip.
2. **Destructive actions live in the editor.** Delete Host… / Delete Rule… sits at the bottom of the item's editor, in red, separated from Save/Cancel, with a one-line consequence. The detail header and rule rows only offer Edit.
3. **Destructive actions are confirmed.** A dialog names the item and the consequence; Cancel is the default.
4. **Hosts and rules are editable** in a sheet pre-filled with current values. Leaving the password blank keeps the stored one.
5. **The diagnostic log is collapsed by default** to one line with the latest entry's time, level text (DBG/INF/WRN/ERR) and message. Expanding shows the full log, filter and Copy Redacted.
6. **Same concept, same term** on both controllers in each language (metric titles, rule status, action labels). `apps/macos/Sources/RdpTunnelApp/L10n.swift` and `apps/windows/src/i18n.ts` must stay in step.

Themes: Follow System (default), Light, Dark. Switching never interrupts running tunnels.

## Screenshots

`design/screenshots/` is shot from fake data (RFC 5737 addresses, user `demo`), never from real hosts or accounts. `README.md` uses the English images, `README.zh-CN.md` the Chinese ones (`-en` suffix):

- macOS: `RDPTUN_DEMO=1` before launching the app (`open -n --env RDPTUN_DEMO=1 dist/RdpTunnelDesktop.app --args -AppleLanguages "(en)"`, or `"(zh-Hans)"`); data in `apps/macos/Sources/RdpTunnelApp/DemoData.swift`.
- Windows: `npm run dev` in `apps/windows`, then open `http://localhost:1420/?demo&theme=light` (or `dark`; add `&lang=en` for English) at 1100×672; data in `apps/windows/src/demo.ts`, dev builds only.

## History

`design/STITCH.json` and the earlier "macOS Vibrancy" style reference (Georgia headlines, one shared look on both platforms) are historical. They are superseded by this document and `design/tokens.json`.
