# Design

## Context

See proposal.md for motivation. What shapes the approach:

- `Hello` and `HelloAck` already carry a `capabilities: u32`. Both sides send 0 and ignore the received value (`crates/proto/src/session.rs`).
- `FrameDecoder::decode_next` returns `UnknownFrameType` for a new frame type, which marks the session unhealthy. Sending a new frame to an old agent would therefore drop the tunnel.
- A server-side logoff is classified as `AdminDisconnect`, which yields and, with `AutoReclaim`, reconnects. A plain connection close is `NetworkDrop`, which retries. Either could sign the user straight back in.
- `EngineControl` already carries commands from `TunnelManager` to the engine loop, and engine telemetry already flows back to both UIs.

## Goals / Non-Goals

**Goals:**
- Work when the remote desktop shows nothing and accepts no input.
- Stay compatible in both directions without raising `PROTOCOL_VERSION`.

**Non-Goals:**
- A general remote command channel. The request has no parameters.

## Decisions

### Capability bit plus two frames

- `CAP_LOGOFF = 1 << 0`, sent by `Role::Agent` in `Hello` (including the retry in `on_tick`) and `HelloAck`. `Role::Controller` keeps sending 0.
- `TunnelSession` stores the peer's capabilities from every handshake frame, and clears them in `reset_for_new_generation`.
- `Logoff = 0x0C`: stream id 0, empty payload.
- `LogoffResult = 0x0D`: stream id 0, one status byte (0 accepted, 1 refused), then a `u16` length and a UTF-8 message, as in `OpenErr`.
- `TunnelSession::request_logoff` returns an error unless the session is ready and the peer announced the bit. `Logoff` becomes an event only for `Role::Agent`, and `LogoffResult` only for `Role::Controller`.

Alternative: raise the protocol version. Rejected, because every old agent would stop working. Alternative: a magic `Open` target. Rejected, because it hides a control action in the egress policy path.

### `WTSLogoffSession` on the current session

The agent calls `WTSLogoffSession(WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, false)` in `wts.rs`, with a non-Windows stub that returns an error, like the other functions there. `bWait = false` lets the call return while the session is still up, so the result can normally be sent. The call runs in `spawn_blocking` and returns through `AgentEvent`, so it cannot stall the mux loop.

`run_agent_session` receives the logoff function as a parameter, so tests can pass a fake and never sign out the machine running them.

Alternative: `ExitWindowsEx(EWX_LOGOFF)`. Rejected, because an application can hold it up with a prompt nobody can see on a black screen. Alternative: `shutdown /l` or simulated keys. Rejected, because they add a process or depend on the desktop.

### The engine owns the pending state

The engine loop sets a deadline 30 seconds after the request and checks it on the existing one-second tick. One telemetry field describes everything the UI needs:

`LogoffStatus`: `Unknown` (no handshake yet), `Unsupported`, `Available`, `Pending`, `Failed { reason }` (Windows refused), `TimedOut`.

`Failed` and `TimedOut` still allow another request. `update_host_state` resets the field to `Unknown` when the host is not connected, as it does for `remote_generation`. Each UI localizes the timeout message. A Windows error is shown as received.

### Suppressing the reconnect

`EngineControl` shares a logoff intent with the engine: `None`, `Pending` or `TimedOut`. The engine sets `Pending` when the request is queued, `TimedOut` after 30 seconds, and `None` only on an explicit refusal. After `run_rdp_session` returns, `TunnelManager` reads the intent before it clears the control slot:

- `Pending`: every reason except `OtherConnection` is treated as `UserStopped`.
- `TimedOut`: only `AdminDisconnect` is treated as `UserStopped`, because Windows can finish an accepted sign-out late. Other reasons, such as `NetworkDrop`, are handled as usual.
- `None`: no change.

Telemetry is not used for this decision, because its forwarder task can lag behind the end of the session. The accepted result is not required either, because the session can end before that frame arrives.

### UI

- The header button is a normal button with a text label. Only the confirming button in the dialog is destructive, reusing the existing alert (macOS) and confirm dialog (Windows).
- The dialog adds one line: after the next sign-in, the tunnel works only if the agent's login auto-start is on.
- Terms: "注销" and "Sign Out", the words Windows uses.

## Risks / Trade-offs

- [Unsaved work is lost] → Confirmation with an explicit warning, and Cancel as the default.
- [Agent auto-start is off, so the next connection has no agent] → Stated in the dialog.
- [The network drops while a sign-out is pending, and the host stays disconnected although it was not signed out] → Accepted. The window is at most 30 seconds, and the log says the session ended after a sign-out request, not that the sign-out was confirmed.
- [A sign-out finishes after the timeout and Windows only closes the connection, without a logoff reason] → Accepted. It looks like a network drop, so the controller reconnects.
- [Windows accepts the request, but a badly broken session never finishes] → The 30-second timeout reports it. A restart from outside is still needed then.
- [It is unproven that the sign-out works in the black-screen state that motivated this] → The API does not use the desktop, but only a real case can confirm it. The manual check covers a healthy session.

## Migration Plan

Release the controller and agent together as usual. Either can be updated first: a new controller shows the action as unavailable with an old agent, and an old controller ignores the capability bit. Rolling back either side needs no data change.
