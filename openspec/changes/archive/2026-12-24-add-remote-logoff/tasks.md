# Tasks

## 1. Protocol

- [x] 1.1 Add `CAP_LOGOFF`, `Logoff` (0x0C) and `LogoffResult` (0x0D) to `crates/proto/src/frame.rs`; verify with round-trip tests and tests that reject a non-empty `Logoff` and a truncated `LogoffResult`
- [x] 1.2 Announce the bit for `Role::Agent` in all three handshake sends, store peer capabilities, and add `request_logoff`, the result reply and the role-checked events in `crates/proto/src/session.rs`; verify with session tests for: supported, unsupported (no frame queued), new generation without the bit, and a controller ignoring an inbound `Logoff`. Run `cargo test -p proto`

## 2. Windows agent

- [x] 2.1 Add `logoff_current_session` to `crates/win-agent/src/wts.rs` with a non-Windows stub; verify that `win-agent` compiles for Windows with the README build command or in the Windows CI job
- [x] 2.2 Handle the request in `crates/win-agent/src/mux.rs` through an injected logoff function, log it, and send the result; verify with tests using a fake that accepts and one that refuses, the latter also checking that an open stream still transfers data. Run `cargo test -p win-agent`

## 3. Controller core

- [x] 3.1 Add `LogoffStatus` to the engine snapshot and host telemetry, plus the engine command, 30-second deadline and shared logoff intent in `crates/client-core/src/proxy.rs`; verify with engine tests for accepted, refused, timed out and unsupported
- [x] 3.2 Add `TunnelManager::logoff_host`, reset the status when not connected, log request and outcome, and map the end reason while pending; verify with tests that logoff, network-drop and other reasons become idle under `AutoReclaim`, that `OtherConnection` still yields, that after a timeout `AdminDisconnect` becomes idle while a network drop retries, and that a refused request changes nothing. Run `cargo test -p client-core`

## 4. macOS controller

- [x] 4.1 Expose `logoff_host` and `LogoffStatus` in `crates/client-ffi/src/lib.rs` and regenerate the Swift bindings with `scripts/build-macos-app.sh`; verify that the script completes
- [x] 4.2 Add the header action, tooltip, confirmation, in-progress state and failure message, with Chinese and English text in `L10n.swift` and demo data; verify by building the app and checking the enabled, unsupported, pending and failed states in both themes and both languages

## 5. Windows controller

- [x] 5.1 Add and register the `logoff_host` Tauri command in `apps/windows/src-tauri/src/main.rs`; verify that it compiles in the Windows CI job
- [x] 5.2 Add the same action, states and texts in `App.tsx`, `types.ts`, `i18n.ts` and `demo.ts`, using the same terms as macOS; verify with `npm run build` and by checking the same states in the demo UI

## 6. Integration

- [x] 6.1 Document the action, the agent version requirement and the auto-start note in `README.md`; verify that the wording matches the UI labels
- [x] 6.2 Run `cargo test --workspace --exclude win-agent` and `cargo test -p win-agent`; verify that both pass
- [x] 6.3 On a real Windows host with no unsaved work, sign out from the controller; verify that `quser` no longer lists the session, the host stays disconnected with `AutoReclaim` on, and Connect creates a new session
- [x] 6.4 Connect the new controller to a host running the previous agent release; verify that forwarding works and Sign Out is disabled with the update hint
