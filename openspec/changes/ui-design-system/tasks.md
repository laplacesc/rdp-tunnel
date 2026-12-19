# Tasks

## 1. Token source and generator

- [x] 1.1 Create `design/tokens.json` with the shared `status` → role map, the `mac` set (values equal to today's `VibrancyTokens`, system fonts) and the `win` set (Fluent values from design D3). Verify every color has `light` and `dark` and both sets have identical key lists by running `node scripts/gen-tokens.mjs --check`.
- [x] 1.2 Write `scripts/gen-tokens.mjs` (Node ESM, no deps). It emits `apps/macos/Sources/RdpTunnelApp/DesignTokens.generated.swift` and `apps/windows/src/tokens.generated.css` with a DO-NOT-EDIT header. `--check` validates parity and completeness and diffs against disk. Verify by deleting a `win` key → exit 1 naming key and platform; hand-editing a generated hex → exit 1 naming the file; clean tree → exit 0.
- [x] 1.3 Add `node scripts/gen-tokens.mjs --check` to `.github/workflows/ci.yml` (Linux test job). Verify the step runs green on a branch build.

## 2. macOS controller

- [x] 2.1 Replace `VibrancyTokens` usages with generated `DesignTokens`. Delete the token section of `Theme.swift` and keep the formatting helpers. Swap the Georgia fonts for `.system` at the same sizes. Verify `./scripts/build-macos-app.sh` builds and no `Georgia`/`VibrancyTokens` references remain (`grep`).
- [x] 2.2 Convert `HostEditorSheet`/`RuleEditorSheet` to `Form` + `.formStyle(.grouped)` and remove `SheetFormRow`/`SheetInlineError`. When editing an existing item, add a trailing red "Delete Host…"/"Delete Rule…" section with a one-line consequence note that triggers the existing confirmation alerts. Verify in the running app: add, edit, cancel-delete (item kept), confirm-delete on a connected host (tunnel stops, host gone from console and popover).
- [x] 2.3 Host detail header: remove Delete and keep Edit + Connect/Disconnect. Rule rows: replace the pencil/trash icons with a labeled "Edit" button. Verify visually in both themes.
- [x] 2.4 Wrap the log in a `DisclosureGroup`, collapsed by default, with a label showing the latest entry's time, level text and message on one line. Verify that a new WRN entry appears in the collapsed label, and that expanding shows the filter and the copy (redacted) action.
- [x] 2.5 Add the icon-only exceptions' accessibility labels and tooltips (banner dismiss, theme segments). Add the new L10n keys (delete host/rule, consequence notes, log summary) in both languages and apply the D6 terminology fixes. Verify that the build compiles (the typed `L10n` makes a missing key a compile error) and that VoiceOver reads the theme segment names.

## 3. Windows controller

- [x] 3.1 Import `tokens.generated.css` and remove the hand-written variable blocks from `styles.css`. Restyle components to Fluent (Segoe UI Variable, 4px controls, 8px cards, 32px buttons, accent button, toggle switch for rule enable replacing the checkbox). Verify `npm run build` passes and compare both themes in the running app against Windows Settings.
- [x] 3.2 Add host editing: an "Edit" button in the header opens the host modal pre-filled. Save calls `upsert_host` with the same `id` and `password: null` when the field is empty. Verify that changing the port and saving keeps the ability to connect without re-entering the password.
- [x] 3.3 Add a trailing red "Delete Host…" section to the host editor and a "Delete Rule…" section to a new rule edit modal (pre-filled, reached from a labeled "Edit" row button that replaces "Remove"). Both go through a confirmation dialog that names the item. Verify cancel keeps the item, and that confirming on a connected host calls `delete_host` and removes it from the list and the tray.
- [x] 3.4 Wrap the log in `<details>`/`<summary>`, collapsed by default, with a one-line latest-entry summary. Verify keyboard toggling (Enter/Space) and that filter and copy work when expanded.
- [x] 3.5 Add `aria-label`/`title` to icon-only controls. Add the new `i18n.ts` keys in both languages and apply the D6 terminology fixes. Verify `npm run build` (`tsc` catches missing keys).

## 4. Design docs and integration

- [x] 4.1 Rewrite `design/DESIGN.md` as the project design doc: the token file and generator workflow, the mac and win style summaries, and the interaction rules from `ui-interaction`. Mark `design/STITCH.json` as historical reference in the doc. Verify that the doc's regenerate command runs as written.
- [x] 4.2 Diff `L10n.swift` and `i18n.ts` side by side in both languages and fix any remaining term divergences. Verify by spot-checking every metric title, rule status and action label on both apps in zh-Hans and en.
- [x] 4.3 Re-shoot `design/screenshots/` (macOS console + popover, Windows console, light and dark) and check that `README.md`/`README.en.md` references still resolve. Verify the images render on the GitHub README preview.
- [x] 4.4 Cross-platform check against the specs: same host in each status (connected, reconnecting, paused, auth error) shows the same label and role color mapping on both apps; theme switch while connected keeps the tunnel up (`ui-theme`). Record the results in the PR description.

## Workflow follow-up

- Run `openspec validate ui-design-system --strict` before review.
- Archive the change after merge so `ui-tokens` and `ui-interaction` land in `openspec/specs/` and `desktop-controller` is updated.
