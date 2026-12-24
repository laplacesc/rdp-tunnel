# headless-rdp-transport Specification

## Purpose

Defines headless RDP session connectivity over TCP 3389, static virtual channel transport attachment, display output suppression, and disconnect-reason-aware reconnection versus takeover yielding.

## Requirements

### Requirement: Headless RDP session establishment
The transport SHALL establish an encrypted RDP session directly over TCP 3389 using TLS and CredSSP/NLA authentication without opening a remote desktop window or requiring external RDP client binaries.

#### Scenario: Connect successfully with valid host credentials
- **WHEN** the user initiates a tunnel connection to a reachable Windows host with valid RDP credentials
- **THEN** the transport completes TLS and NLA authentication, attaches the custom static virtual channel, and waits for the remote agent handshake without displaying a desktop window

#### Scenario: TLS certificate verification policy
- **WHEN** a host presents a self-signed or untrusted TLS certificate
- **THEN** the transport rejects the connection by default unless the user explicitly configured trust-on-first-use or certificate-ignore for that host profile

### Requirement: Display update suppression
The transport SHALL instruct the RDP server to suppress display updates once the session becomes active and MUST silently discard any incidental graphics or pointer frames received from the server.

#### Scenario: Server sends graphics frames during an active headless session
- **WHEN** the session enters active state and the server emits incidental bitmap, graphics, or pointer update frames
- **THEN** the transport requests display output suppression and discards those graphics frames without failing or interrupting virtual channel traffic

### Requirement: Static virtual channel readiness synchronization
The transport MUST bind the tunnel protocol exclusively to the negotiated custom static virtual channel without channel compression enabled and MUST only transmit tunnel frames after the virtual channel is connected.

#### Scenario: Tunnel traffic waits until virtual channel is connected
- **WHEN** the controller prepares an initial handshake before the RDP session finishes channel activation
- **THEN** the transport delays sending protocol frames until the static virtual channel reports connected state

### Requirement: Disconnect-reason-aware reconnect and takeover yielding
The transport MUST inspect server-provided RDP disconnect error information to distinguish unexpected network drops from session takeover by another RDP client, automatically reconnecting with exponential backoff on network errors while yielding into a paused state on session takeover.

#### Scenario: Network interruption triggers automatic exponential-backoff reconnect
- **WHEN** an active headless session disconnects due to TCP timeout, socket reset, or sleep/wake network change without a session-takeover error code
- **THEN** the transport closes active forwarded streams, transitions to reconnecting state, and retries connection with bounded exponential backoff until connected or cancelled by the user

#### Scenario: Takeover by another RDP client pauses the tunnel without fighting
- **WHEN** the server terminates the headless session with a disconnect reason indicating takeover by another connection (such as an interactive Windows App remote desktop login)
- **THEN** the transport immediately stops automatic reconnection, transitions the host session to paused (yielded) state, and emits a takeover event for user notification

#### Scenario: Manual resume after takeover
- **WHEN** the user triggers resume on a paused host session after closing the interactive remote desktop client
- **THEN** the transport re-establishes the headless RDP session and restores the tunnel without restarting the application

### Requirement: Graceful disconnect
The transport SHALL send a clean RDP disconnect sequence when the user disconnects a host or quits the application, terminating all local listeners and active streams bound to that host.

#### Scenario: User manually disconnects an active host
- **WHEN** the user clicks disconnect on a connected host
- **THEN** the transport closes all active streams, releases local listening sockets for that host, sends a graceful disconnect, and enters idle disconnected state without auto-reconnecting

### Requirement: No reconnect after a requested sign-out
When the RDP session ends while a sign-out requested by the user is pending, or ends with a logoff reason after that request timed out, the transport MUST enter the idle disconnected state and MUST NOT reconnect automatically, whatever the host's yield policy is. A takeover by another RDP client MUST still be handled as a takeover.

#### Scenario: Session ends after sign-out
- **WHEN** a sign-out is pending and the server ends the session with a logoff reason or by closing the connection
- **THEN** the host becomes disconnected, its local listeners are released, and no reconnect or auto-reclaim is scheduled

#### Scenario: Sign-out finishes after the timeout
- **WHEN** a sign-out request timed out and the server later ends the session with a logoff reason
- **THEN** the host becomes disconnected, and no reconnect or auto-reclaim is scheduled

#### Scenario: Takeover while a sign-out is pending
- **WHEN** a sign-out is pending and the server reports that another connection took over the session
- **THEN** the host enters the paused (yielded) state as for any other takeover

#### Scenario: Connection drops after a failed sign-out
- **WHEN** a sign-out was refused or timed out and the network connection drops later
- **THEN** the transport reconnects with exponential backoff as usual

#### Scenario: Connect again after sign-out
- **WHEN** the user clicks Connect on a host that was signed out
- **THEN** the transport establishes a new RDP session normally
