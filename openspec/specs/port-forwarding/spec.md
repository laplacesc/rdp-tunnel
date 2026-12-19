# port-forwarding Specification

## Purpose

Defines client-side TCP port forwarding, SOCKS5 proxying with remote DNS resolution, multi-host local port conflict protection, and runtime rule updates without disconnecting the underlying RDP session.

## Requirements

### Requirement: Local TCP port forwarding
The forwarding engine SHALL bind configured local TCP listen addresses (defaulting to loopback `127.0.0.1`) once a host tunnel becomes ready, and forward each accepted local TCP connection through a dedicated multiplexed stream to the configured remote target host and port.

#### Scenario: Local client connects through a forwarded port
- **WHEN** a local application connects to a bound local forward port while the host tunnel is ready
- **THEN** the engine opens a tunnel stream to the configured target host and port and relays bytes bidirectionally until either endpoint closes

#### Scenario: Forwarding listeners clean up on tunnel disconnect
- **WHEN** a host tunnel disconnects or pauses
- **THEN** the engine stops accepting new connections on listeners belonging to that host and closes active forwarded sockets bound to that session

### Requirement: SOCKS5 proxy with remote hostname resolution
The forwarding engine SHALL support optional local SOCKS5 listeners (RFC 1928, CONNECT command, no-auth mode) per host profile, forwarding IPv4, IPv6, and domain-name targets so hostname DNS resolution executes on the remote Windows host.

#### Scenario: SOCKS5 CONNECT with domain name resolves remotely
- **WHEN** a local tool issues a SOCKS5 CONNECT request specifying an internal domain name (ATYP domain)
- **THEN** the engine sends the unresolved domain name and port in the stream open request so the Windows agent resolves it on the internal network

#### Scenario: Unsupported SOCKS5 command is rejected cleanly
- **WHEN** a local client sends a BIND or UDP ASSOCIATE request to the SOCKS5 listener
- **THEN** the listener returns the standard SOCKS5 command-not-supported reply code and closes the control connection

### Requirement: Multi-host concurrency and local port conflict validation
The forwarding engine MUST allow multiple Windows hosts to maintain independent concurrent tunnels simultaneously and MUST detect and reject conflicting local listen addresses before binding or activating rules.

#### Scenario: Two hosts run concurrent tunnels on distinct ports
- **WHEN** two host profiles are connected at the same time with non-overlapping local forward and SOCKS5 ports
- **THEN** both tunnels operate independently without interfering with each other's listeners or streams

#### Scenario: Conflicting local listen port is rejected
- **WHEN** a user adds or activates a forwarding or SOCKS5 rule whose local listen address collides with an already active rule or an occupied system port
- **THEN** the engine refuses to activate the conflicting rule and surfaces a clear error naming the conflicting address

### Requirement: Runtime dynamic forwarding rule updates
The forwarding engine SHALL allow adding, disabling, and removing local TCP forwarding or SOCKS5 rules on an already connected host without dropping the RDP session or interrupting unrelated active streams.

#### Scenario: Add a new local forward while connected
- **WHEN** a user adds a valid local forward rule to a currently connected host
- **THEN** the engine immediately binds the new local port and begins forwarding traffic over the existing tunnel session

#### Scenario: Remove an existing local forward while connected
- **WHEN** a user removes an active local forward rule from a connected host
- **THEN** the engine stops listening on that port and closes streams created by that rule while keeping the RDP tunnel and other rules active
