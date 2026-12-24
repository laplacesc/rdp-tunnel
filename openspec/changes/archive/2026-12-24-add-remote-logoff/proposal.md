# Proposal

## Why

A Windows session can become unusable from a remote desktop client (for example a permanently black screen) while the agent inside it still answers over the tunnel. Today the controller has no way to end that session, so the user needs hypervisor or physical access just to sign out.

## What Changes

- Add a "注销" / "Sign Out" action to the host detail header on the macOS and Windows controllers. One click plus one confirmation signs out the remote Windows session.
- The agent signs out the Windows session it runs in, using the operating system API. It does not depend on the desktop, the keyboard or the screen working.
- Agents announce sign-out support in the handshake. The controller never sends the request to an agent that did not announce it, so older agents keep working and the action is shown as unavailable.
- After a requested sign-out the host becomes disconnected and stays so. The controller does not reconnect, because reconnecting would immediately create a new session.
- A refused or unfinished sign-out is reported in the host detail view, and the tunnel stays up.

Out of scope: restart and shutdown, signing out other users' sessions, a tray or menu-bar entry, a CLI command, and signing out while the tunnel is paused or disconnected.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `tunnel-protocol`: capability announcement in the handshake, and a sign-out request and result.
- `windows-agent`: signs out its own Windows session on request.
- `headless-rdp-transport`: a session that ends because of a requested sign-out does not reconnect.
- `desktop-controller`: sign-out action, confirmation, availability and failure reporting.
- `ui-interaction`: the host detail header may contain the sign-out action.

## Impact

- Code: `crates/proto`, `crates/win-agent`, `crates/client-core`, `crates/client-ffi` (regenerated Swift bindings), `apps/macos`, `apps/windows`.
- Dependencies: none added. `win-agent` already enables the `Win32_System_RemoteDesktop` feature.
- Deployment: both the controller and the agent must be updated. The new agent has to be running in a session before that session can be signed out this way, so this change cannot recover a session that is already stuck with an older agent.
