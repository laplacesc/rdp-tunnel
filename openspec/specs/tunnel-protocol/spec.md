# tunnel-protocol Specification

## Purpose

Defines the binary framing, session handshake, stream multiplexing, flow control, and keepalive protocol carried over an RDP static virtual channel between the controller and the Windows agent.

## Requirements

### Requirement: Length-prefixed binary framing
The tunnel protocol MUST frame all control and stream payloads as length-prefixed binary records with a protocol magic prefix, version identifier, frame type, stream identifier, and payload length, and MUST reject malformed or unsupported-version frames without corrupting subsequent sessions.

#### Scenario: Decode valid frame across fragmented channel reads
- **WHEN** a single protocol frame arrives split across multiple static virtual channel chunks
- **THEN** the receiver buffers and reassembles the chunks before dispatching the complete frame

#### Scenario: Reject unsupported protocol version
- **WHEN** a peer receives a frame whose magic header is invalid or whose protocol version is unsupported
- **THEN** the peer rejects the frame, reports a protocol error, and resets the tunnel session state

### Requirement: Generation-scoped session handshake
Both peers MUST exchange handshake frames containing a session generation identifier and capabilities before opening any forwarded TCP stream, and MUST accept a fresh handshake with a new generation identifier when the remote peer restarts or reattaches.

#### Scenario: Normal handshake establishes active tunnel
- **WHEN** the controller and agent complete the bidirectional handshake exchange over an attached virtual channel
- **THEN** both peers transition the tunnel to ready state and allow stream open requests

#### Scenario: Peer restarts and sends a new generation handshake
- **WHEN** an active or handshaking peer receives a handshake carrying a new generation identifier
- **THEN** the peer tears down streams belonging to the previous generation and completes a clean handshake for the new generation

### Requirement: Multiplexed bidirectional TCP streams
The protocol SHALL multiplex independent bidirectional TCP streams over a single virtual channel using unique stream identifiers, supporting open request, open acknowledgement or error rejection, ordered data transfer, half-close, and immediate reset.

#### Scenario: Open stream succeeds and transfers data
- **WHEN** the controller sends a stream open frame with a target host and port that the agent permits and connects to
- **THEN** the agent replies with a stream open acknowledgement and relays bidirectional stream data frames until closed

#### Scenario: Open stream rejected by target or policy
- **WHEN** the agent cannot reach the target address or blocks it by egress policy
- **THEN** the agent replies with a stream open failure containing a structured reason code and does not allocate an active stream

#### Scenario: Half-close and reset lifecycle
- **WHEN** either side closes its write half or encounters a socket error
- **THEN** it sends a stream FIN or RST frame so the peer closes the corresponding socket without affecting other active streams

### Requirement: Per-stream flow control
The protocol MUST enforce per-stream credit-based flow control so a single slow or stalled TCP consumer cannot starve other multiplexed streams sharing the same virtual channel.

#### Scenario: Slow receiver pauses sender without blocking sibling streams
- **WHEN** one stream exhausts its receive window credit while another stream still has available credit
- **THEN** the sender pauses data frames only for the exhausted stream and continues delivering frames for other streams

#### Scenario: Receiver replenishes window credit
- **WHEN** the consumer drains buffered bytes from a paused stream
- **THEN** it sends a window update frame and the sender resumes transmitting queued data for that stream

### Requirement: Heartbeat and liveness detection
The protocol SHALL exchange periodic ping and pong control frames to detect unresponsive virtual channels and half-open sessions.

#### Scenario: Unanswered heartbeat triggers liveness failure
- **WHEN** a peer receives no pong or channel traffic within the configured liveness timeout after sending ping frames
- **THEN** the peer declares the tunnel unhealthy, closes active streams, and notifies the transport layer to recover
