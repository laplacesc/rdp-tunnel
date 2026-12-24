use crate::frame::{
    CAP_LOGOFF,
    DEFAULT_INITIAL_WINDOW, DEFAULT_MAX_DATA_CHUNK, Frame, FrameDecoder, OpenErrorCode, ProtoError,
    TargetAddr,
};
use bytes::{Bytes, BytesMut};
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Controller,
    Agent,
}

#[derive(Debug, Clone)]
pub struct SessionConfig {
    pub initial_window: u32,
    pub max_data_chunk: usize,
    pub ping_interval: Duration,
    pub liveness_timeout: Duration,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            initial_window: DEFAULT_INITIAL_WINDOW,
            max_data_chunk: DEFAULT_MAX_DATA_CHUNK,
            ping_interval: Duration::from_secs(10),
            liveness_timeout: Duration::from_secs(30),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Handshaking,
    Ready,
    Unhealthy,
}

/// Actions emitted by [`TunnelSession`] for the host transport/socket layer to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// Handshake succeeded (or rolled over to a fresh peer generation).
    Ready {
        local_generation: u64,
        peer_generation: u64,
        peer_initial_window: u32,
    },
    /// Peer requested opening an outbound TCP stream (Agent side).
    OpenRequested {
        stream_id: u32,
        target: TargetAddr,
        port: u16,
    },
    /// Peer confirmed an outbound stream open (Controller side).
    StreamOpened { stream_id: u32 },
    /// Peer rejected an outbound stream open (Controller side).
    StreamOpenFailed {
        stream_id: u32,
        code: OpenErrorCode,
        message: String,
    },
    /// Ordered payload bytes received for an active stream.
    StreamData { stream_id: u32, data: Bytes },
    /// Peer closed its write half for this stream.
    StreamFin { stream_id: u32 },
    /// Stream was abruptly reset or torn down (e.g. peer restart or RST frame).
    StreamReset { stream_id: u32, code: u8 },
    /// Peer asked to sign out the Windows session (Agent side).
    LogoffRequested,
    /// Peer answered a sign-out request (Controller side).
    LogoffResult { result: Result<(), String> },
    /// Heartbeat timed out or framing error invalidated the channel; transport must recover.
    SessionUnhealthy { reason: String },
}

#[derive(Debug)]
struct StreamState {
    /// Remaining bytes we are allowed to send to peer on this stream.
    send_window: u32,
    /// Queued outbound data chunks waiting for send_window credit.
    pending_send: VecDeque<Bytes>,
    /// Whether a local FIN should be sent once `pending_send` drains.
    pending_fin: bool,
    /// Whether local FIN was already transmitted.
    local_fin_sent: bool,
    /// Whether remote FIN was received.
    remote_fin_recv: bool,
    /// Bytes delivered to the local consumer since the last WINDOW_UPDATE sent to peer.
    unacked_recv: u32,
}

impl StreamState {
    fn new(peer_initial_window: u32) -> Self {
        Self {
            send_window: peer_initial_window,
            pending_send: VecDeque::new(),
            pending_fin: false,
            local_fin_sent: false,
            remote_fin_recv: false,
            unacked_recv: 0,
        }
    }

    fn is_fully_closed(&self) -> bool {
        self.local_fin_sent && self.remote_fin_recv
    }
}

/// Deterministic sans-I/O state machine for the `rdptun` multiplexed tunnel session.
#[derive(Debug)]
pub struct TunnelSession {
    role: Role,
    config: SessionConfig,
    state: SessionState,
    local_generation: u64,
    peer_generation: Option<u64>,
    peer_capabilities: u32,
    peer_initial_window: u32,
    next_stream_id: u32,
    decoder: FrameDecoder,
    outbound: VecDeque<Frame>,
    streams: BTreeMap<u32, StreamState>,
    last_rx: Instant,
    last_ping_sent: Option<Instant>,
    ping_nonce: u64,
}

impl TunnelSession {
    pub fn new(role: Role, local_generation: u64, config: SessionConfig, now: Instant) -> Self {
        Self {
            role,
            config,
            state: SessionState::Handshaking,
            local_generation,
            peer_generation: None,
            peer_capabilities: 0,
            peer_initial_window: DEFAULT_INITIAL_WINDOW,
            next_stream_id: 1,
            decoder: FrameDecoder::new(),
            outbound: VecDeque::new(),
            streams: BTreeMap::new(),
            last_rx: now,
            last_ping_sent: None,
            ping_nonce: 1,
        }
    }

    pub fn state(&self) -> SessionState {
        self.state
    }

    pub fn local_generation(&self) -> u64 {
        self.local_generation
    }

    pub fn peer_generation(&self) -> Option<u64> {
        self.peer_generation
    }

    fn local_capabilities(&self) -> u32 {
        match self.role {
            Role::Agent => CAP_LOGOFF,
            Role::Controller => 0,
        }
    }

    pub fn peer_supports_logoff(&self) -> bool {
        self.peer_capabilities & CAP_LOGOFF != 0
    }

    /// Queues a sign-out request (Controller side).
    pub fn request_logoff(&mut self) -> Result<(), &'static str> {
        if self.state != SessionState::Ready {
            return Err("tunnel session is not ready");
        }
        if !self.peer_supports_logoff() {
            return Err("agent does not support sign-out");
        }
        self.outbound.push_back(Frame::Logoff);
        Ok(())
    }

    /// Answers a sign-out request (Agent side).
    pub fn reply_logoff(&mut self, result: Result<(), String>) {
        self.outbound.push_back(Frame::LogoffResult { result });
    }

    pub fn active_stream_count(&self) -> usize {
        self.streams.len()
    }

    /// Initiates handshake by queuing a `HELLO` frame.
    pub fn initiate_handshake(&mut self, now: Instant) {
        self.state = SessionState::Handshaking;
        self.last_rx = now;
        self.last_ping_sent = None;
        self.outbound.push_back(Frame::Hello {
            generation_id: self.local_generation,
            initial_window: self.config.initial_window,
            capabilities: self.local_capabilities(),
        });
    }

    /// Resets session for a brand-new local generation (e.g., after WTS channel re-open).
    pub fn reset_for_new_generation(&mut self, new_generation: u64, now: Instant) -> Vec<SessionEvent> {
        let mut events = Vec::new();
        for stream_id in std::mem::take(&mut self.streams).into_keys() {
            events.push(SessionEvent::StreamReset { stream_id, code: 0 });
        }
        self.local_generation = new_generation;
        self.peer_generation = None;
        self.peer_capabilities = 0;
        self.decoder.reset();
        self.outbound.clear();
        self.next_stream_id = 1;
        self.initiate_handshake(now);
        events
    }

    /// Allocates a stream id and queues an `OPEN` frame (Controller side).
    pub fn open_stream(&mut self, target: TargetAddr, port: u16) -> Result<u32, &'static str> {
        if self.state != SessionState::Ready {
            return Err("tunnel session is not ready");
        }
        let stream_id = self.next_stream_id;
        self.next_stream_id = self.next_stream_id.wrapping_add(1).max(1);
        self.streams
            .insert(stream_id, StreamState::new(self.peer_initial_window));
        self.outbound.push_back(Frame::Open {
            stream_id,
            target,
            port,
        });
        Ok(stream_id)
    }

    /// Agent replies that an inbound `OPEN` succeeded and allocates local stream tracking.
    pub fn accept_stream(&mut self, stream_id: u32) {
        if self.state != SessionState::Ready {
            return;
        }
        self.streams
            .insert(stream_id, StreamState::new(self.peer_initial_window));
        self.outbound.push_back(Frame::OpenOk { stream_id });
    }

    /// Agent replies that an inbound `OPEN` failed without allocating an active stream.
    pub fn reject_stream(&mut self, stream_id: u32, code: OpenErrorCode, message: impl Into<String>) {
        self.streams.remove(&stream_id);
        self.outbound.push_back(Frame::OpenErr {
            stream_id,
            code,
            message: message.into(),
        });
    }

    /// Queues outbound TCP payload bytes for `stream_id`, subject to per-stream credit window.
    pub fn send_data(&mut self, stream_id: u32, data: Bytes) -> Result<(), &'static str> {
        if self.state != SessionState::Ready {
            return Err("tunnel session is not ready");
        }
        let Some(stream) = self.streams.get_mut(&stream_id) else {
            return Err("unknown stream");
        };
        if stream.pending_fin || stream.local_fin_sent {
            return Err("stream write half closed");
        }
        if !data.is_empty() {
            stream.pending_send.push_back(data);
            self.flush_stream(stream_id);
        }
        Ok(())
    }

    /// Marks the local write half as closed (`FIN` is sent after queued data drains).
    pub fn send_fin(&mut self, stream_id: u32) {
        if let Some(stream) = self.streams.get_mut(&stream_id) {
            if !stream.local_fin_sent {
                stream.pending_fin = true;
                self.flush_stream(stream_id);
            }
        }
    }

    /// Abruptly terminates a stream and sends `RST`.
    pub fn send_rst(&mut self, stream_id: u32, code: u8) {
        if self.streams.remove(&stream_id).is_some() {
            self.outbound.push_back(Frame::Rst { stream_id, code });
        }
    }

    /// Called by the local TCP writer after draining `bytes_consumed` from a stream,
    /// emitting a `WINDOW_UPDATE` once at least 50% of the initial window has been consumed.
    pub fn notify_consumed(&mut self, stream_id: u32, bytes_consumed: u32) {
        if bytes_consumed == 0 || self.state != SessionState::Ready {
            return;
        }
        let threshold = (self.config.initial_window / 2).max(1);
        if let Some(stream) = self.streams.get_mut(&stream_id) {
            stream.unacked_recv = stream.unacked_recv.saturating_add(bytes_consumed);
            if stream.unacked_recv >= threshold {
                let increment = stream.unacked_recv;
                stream.unacked_recv = 0;
                self.outbound.push_back(Frame::WindowUpdate {
                    stream_id,
                    increment,
                });
            }
        }
    }

    /// Feeds raw bytes from the RDP virtual channel and returns emitted [`SessionEvent`]s.
    pub fn on_channel_bytes(&mut self, chunk: &[u8], now: Instant) -> Vec<SessionEvent> {
        let mut events = Vec::new();
        if chunk.is_empty() {
            return events;
        }
        self.last_rx = now;
        self.decoder.push(chunk);

        loop {
            match self.decoder.decode_next() {
                Ok(Some(frame)) => self.handle_frame(frame, now, &mut events),
                Ok(None) => break,
                Err(err) => {
                    self.mark_unhealthy(format!("protocol error: {err}"), &mut events);
                    break;
                }
            }
        }
        events
    }

    /// Advances handshake retry and heartbeat timers; call periodically (e.g. every 1s).
    pub fn on_tick(&mut self, now: Instant) -> Vec<SessionEvent> {
        let mut events = Vec::new();
        if self.state == SessionState::Handshaking {
            // Re-emit HELLO periodically while waiting for the peer (e.g. win-agent opens
            // the WTS virtual channel up to ~2s after the RDP session attaches).
            let should_retry_hello = match self.last_ping_sent {
                None => now.saturating_duration_since(self.last_rx) >= Duration::from_secs(1),
                Some(last) => now.saturating_duration_since(last) >= Duration::from_secs(1),
            };
            if should_retry_hello {
                self.last_ping_sent = Some(now);
                self.outbound.push_back(Frame::Hello {
                    generation_id: self.local_generation,
                    initial_window: self.config.initial_window,
                    capabilities: self.local_capabilities(),
                });
            }
            return events;
        }
        if self.state != SessionState::Ready {
            return events;
        }

        if now.saturating_duration_since(self.last_rx) >= self.config.liveness_timeout {
            self.mark_unhealthy("heartbeat liveness timeout".to_string(), &mut events);
            return events;
        }

        let should_ping = match self.last_ping_sent {
            None => now.saturating_duration_since(self.last_rx) >= self.config.ping_interval,
            Some(last) => now.saturating_duration_since(last) >= self.config.ping_interval,
        };
        if should_ping {
            let nonce = self.ping_nonce;
            self.ping_nonce = self.ping_nonce.wrapping_add(1);
            self.last_ping_sent = Some(now);
            self.outbound.push_back(Frame::Ping { nonce });
        }

        events
    }

    /// Drains all queued outbound frames encoded into a contiguous `Bytes` buffer.
    pub fn drain_outbound_bytes(&mut self) -> Result<Bytes, ProtoError> {
        if self.outbound.is_empty() {
            return Ok(Bytes::new());
        }
        let mut buf = BytesMut::new();
        while let Some(frame) = self.outbound.pop_front() {
            frame.encode(&mut buf)?;
        }
        Ok(buf.freeze())
    }

    /// Pops a single outbound frame (useful for testing and per-frame scheduling).
    pub fn pop_outbound_frame(&mut self) -> Option<Frame> {
        self.outbound.pop_front()
    }

    pub fn has_outbound(&self) -> bool {
        !self.outbound.is_empty()
    }

    /// Exposes remaining send credit for a stream (primarily for diagnostics/tests).
    pub fn stream_send_window(&self, stream_id: u32) -> Option<u32> {
        self.streams.get(&stream_id).map(|s| s.send_window)
    }

    fn handle_frame(&mut self, frame: Frame, now: Instant, events: &mut Vec<SessionEvent>) {
        match frame {
            Frame::Hello {
                generation_id,
                initial_window,
                capabilities,
            } => {
                self.peer_capabilities = capabilities;
                self.handle_peer_hello(generation_id, initial_window, true, now, events);
            }
            Frame::HelloAck {
                generation_id,
                initial_window,
                capabilities,
            } => {
                self.peer_capabilities = capabilities;
                self.handle_peer_hello(generation_id, initial_window, false, now, events);
            }
            Frame::Ping { nonce } => {
                self.outbound.push_back(Frame::Pong { nonce });
            }
            Frame::Pong { .. } => {
                // `last_rx` already refreshed on byte receipt.
            }
            Frame::Logoff => {
                if self.role == Role::Agent && self.state == SessionState::Ready {
                    events.push(SessionEvent::LogoffRequested);
                }
            }
            Frame::LogoffResult { result } => {
                if self.role == Role::Controller {
                    events.push(SessionEvent::LogoffResult { result });
                }
            }
            Frame::Open {
                stream_id,
                target,
                port,
            } => {
                if self.state != SessionState::Ready {
                    self.outbound.push_back(Frame::OpenErr {
                        stream_id,
                        code: OpenErrorCode::Internal,
                        message: "session not ready".to_string(),
                    });
                    return;
                }
                events.push(SessionEvent::OpenRequested {
                    stream_id,
                    target,
                    port,
                });
            }
            Frame::OpenOk { stream_id } => {
                if self.streams.contains_key(&stream_id) {
                    events.push(SessionEvent::StreamOpened { stream_id });
                }
            }
            Frame::OpenErr {
                stream_id,
                code,
                message,
            } => {
                self.streams.remove(&stream_id);
                events.push(SessionEvent::StreamOpenFailed {
                    stream_id,
                    code,
                    message,
                });
            }
            Frame::Data { stream_id, data } => {
                if self.state != SessionState::Ready {
                    return;
                }
                if self.streams.contains_key(&stream_id) {
                    events.push(SessionEvent::StreamData { stream_id, data });
                } else {
                    self.outbound.push_back(Frame::Rst { stream_id, code: 1 });
                }
            }
            Frame::WindowUpdate {
                stream_id,
                increment,
            } => {
                if let Some(stream) = self.streams.get_mut(&stream_id) {
                    stream.send_window = stream.send_window.saturating_add(increment);
                    self.flush_stream(stream_id);
                }
            }
            Frame::Fin { stream_id } => {
                let mut should_remove = false;
                if let Some(stream) = self.streams.get_mut(&stream_id) {
                    stream.remote_fin_recv = true;
                    should_remove = stream.is_fully_closed();
                    events.push(SessionEvent::StreamFin { stream_id });
                }
                if should_remove {
                    self.streams.remove(&stream_id);
                }
            }
            Frame::Rst { stream_id, code } => {
                if self.streams.remove(&stream_id).is_some() {
                    events.push(SessionEvent::StreamReset { stream_id, code });
                }
            }
        }
    }

    fn handle_peer_hello(
        &mut self,
        generation_id: u64,
        initial_window: u32,
        is_hello: bool,
        now: Instant,
        events: &mut Vec<SessionEvent>,
    ) {
        let effective_window = initial_window.max(1024);
        let generation_changed = self.peer_generation != Some(generation_id);

        if generation_changed {
            // Peer restarted or freshly attached: tear down any streams from the previous generation.
            for stream_id in std::mem::take(&mut self.streams).into_keys() {
                events.push(SessionEvent::StreamReset { stream_id, code: 0 });
            }
            self.peer_generation = Some(generation_id);
            self.peer_initial_window = effective_window;
            self.last_rx = now;
            self.last_ping_sent = None;
        }

        if is_hello {
            self.outbound.push_back(Frame::HelloAck {
                generation_id: self.local_generation,
                initial_window: self.config.initial_window,
                capabilities: self.local_capabilities(),
            });
        }

        if generation_changed || self.state != SessionState::Ready {
            self.state = SessionState::Ready;
            events.push(SessionEvent::Ready {
                local_generation: self.local_generation,
                peer_generation: generation_id,
                peer_initial_window: effective_window,
            });
        }
    }

    fn flush_stream(&mut self, stream_id: u32) {
        let max_chunk = self.config.max_data_chunk.max(1);
        let mut remove_stream = false;

        if let Some(stream) = self.streams.get_mut(&stream_id) {
            while stream.send_window > 0 {
                let Some(mut front) = stream.pending_send.pop_front() else {
                    break;
                };
                let allowed = (stream.send_window as usize).min(max_chunk);
                if front.len() <= allowed {
                    stream.send_window -= front.len() as u32;
                    self.outbound.push_back(Frame::Data {
                        stream_id,
                        data: front,
                    });
                } else {
                    let piece = front.split_to(allowed);
                    stream.send_window -= piece.len() as u32;
                    stream.pending_send.push_front(front);
                    self.outbound.push_back(Frame::Data {
                        stream_id,
                        data: piece,
                    });
                }
            }

            if stream.pending_send.is_empty() && stream.pending_fin && !stream.local_fin_sent {
                stream.local_fin_sent = true;
                self.outbound.push_back(Frame::Fin { stream_id });
                remove_stream = stream.is_fully_closed();
            }
        }

        if remove_stream {
            self.streams.remove(&stream_id);
        }
    }

    fn mark_unhealthy(&mut self, reason: String, events: &mut Vec<SessionEvent>) {
        self.state = SessionState::Unhealthy;
        self.decoder.reset();
        self.outbound.clear();
        for stream_id in std::mem::take(&mut self.streams).into_keys() {
            events.push(SessionEvent::StreamReset { stream_id, code: 0 });
        }
        events.push(SessionEvent::SessionUnhealthy { reason });
    }

    pub fn role(&self) -> Role {
        self.role
    }
}
