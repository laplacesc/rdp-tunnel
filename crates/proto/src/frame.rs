use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::net::{Ipv4Addr, Ipv6Addr};
use thiserror::Error;

/// 4-byte wire magic prefix (`RTUN`).
pub const MAGIC: [u8; 4] = *b"RTUN";
/// Current wire protocol version.
pub const PROTOCOL_VERSION: u8 = 1;
/// Fixed frame header length in bytes: Magic(4) + Version(1) + Type(1) + StreamId(4) + PayloadLen(4).
pub const HEADER_LEN: usize = 14;
/// Maximum allowed payload size per frame (1 MiB) to bound memory allocation on malformed headers.
pub const MAX_PAYLOAD_LEN: usize = 1024 * 1024;
/// Default initial per-stream receive window in bytes (256 KiB).
pub const DEFAULT_INITIAL_WINDOW: u32 = 256 * 1024;
/// Default chunk size for `DATA` frames (16 KiB) to avoid head-of-line blocking across streams.
pub const DEFAULT_MAX_DATA_CHUNK: usize = 16 * 1024;
/// Custom RDP Static Virtual Channel name (`rdptun`, <= 7 ASCII chars per MS-RDPBCGR).
pub const SVC_CHANNEL_NAME: &str = "rdptun";
/// Capability bit announced by an agent that can sign out its own Windows session.
pub const CAP_LOGOFF: u32 = 1 << 0;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtoError {
    #[error("invalid frame magic: {0:02x?}")]
    InvalidMagic([u8; 4]),
    #[error("unsupported protocol version: {0}")]
    UnsupportedVersion(u8),
    #[error("unknown frame type: 0x{0:02x}")]
    UnknownFrameType(u8),
    #[error("payload length {0} exceeds maximum {MAX_PAYLOAD_LEN}")]
    PayloadTooLarge(usize),
    #[error("malformed payload for {0}: {1}")]
    MalformedPayload(&'static str, &'static str),
    #[error("stream id {0} is invalid for frame {1}")]
    InvalidStreamId(u32, &'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameType {
    Hello = 0x01,
    HelloAck = 0x02,
    Open = 0x03,
    OpenOk = 0x04,
    OpenErr = 0x05,
    Data = 0x06,
    WindowUpdate = 0x07,
    Fin = 0x08,
    Rst = 0x09,
    Ping = 0x0A,
    Pong = 0x0B,
    Logoff = 0x0C,
    LogoffResult = 0x0D,
}

impl TryFrom<u8> for FrameType {
    type Error = ProtoError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0x01 => Ok(Self::Hello),
            0x02 => Ok(Self::HelloAck),
            0x03 => Ok(Self::Open),
            0x04 => Ok(Self::OpenOk),
            0x05 => Ok(Self::OpenErr),
            0x06 => Ok(Self::Data),
            0x07 => Ok(Self::WindowUpdate),
            0x08 => Ok(Self::Fin),
            0x09 => Ok(Self::Rst),
            0x0A => Ok(Self::Ping),
            0x0B => Ok(Self::Pong),
            0x0C => Ok(Self::Logoff),
            0x0D => Ok(Self::LogoffResult),
            other => Err(ProtoError::UnknownFrameType(other)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetAddr {
    Ipv4(Ipv4Addr),
    Ipv6(Ipv6Addr),
    Domain(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OpenErrorCode {
    PolicyDenied = 1,
    DnsFailed = 2,
    ConnectRefused = 3,
    Timeout = 4,
    Internal = 5,
}

impl OpenErrorCode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::PolicyDenied,
            2 => Self::DnsFailed,
            3 => Self::ConnectRefused,
            4 => Self::Timeout,
            _ => Self::Internal,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    Hello {
        generation_id: u64,
        initial_window: u32,
        capabilities: u32,
    },
    HelloAck {
        generation_id: u64,
        initial_window: u32,
        capabilities: u32,
    },
    Open {
        stream_id: u32,
        target: TargetAddr,
        port: u16,
    },
    OpenOk {
        stream_id: u32,
    },
    OpenErr {
        stream_id: u32,
        code: OpenErrorCode,
        message: String,
    },
    Data {
        stream_id: u32,
        data: Bytes,
    },
    WindowUpdate {
        stream_id: u32,
        increment: u32,
    },
    Fin {
        stream_id: u32,
    },
    Rst {
        stream_id: u32,
        code: u8,
    },
    Ping {
        nonce: u64,
    },
    Pong {
        nonce: u64,
    },
    /// Controller asks the agent to sign out the Windows session it runs in.
    /// Only valid towards a peer that announced [`CAP_LOGOFF`]; older peers reset on it.
    Logoff,
    /// `Ok` means Windows accepted the request, not that the session has ended.
    LogoffResult {
        result: Result<(), String>,
    },
}

impl Frame {
    pub fn encode(&self, dst: &mut BytesMut) -> Result<(), ProtoError> {
        let mut payload = BytesMut::new();
        let (frame_type, stream_id) = match self {
            Frame::Hello {
                generation_id,
                initial_window,
                capabilities,
            } => {
                payload.put_u64(*generation_id);
                payload.put_u32(*initial_window);
                payload.put_u32(*capabilities);
                (FrameType::Hello, 0)
            }
            Frame::HelloAck {
                generation_id,
                initial_window,
                capabilities,
            } => {
                payload.put_u64(*generation_id);
                payload.put_u32(*initial_window);
                payload.put_u32(*capabilities);
                (FrameType::HelloAck, 0)
            }
            Frame::Open {
                stream_id,
                target,
                port,
            } => {
                if *stream_id == 0 {
                    return Err(ProtoError::InvalidStreamId(0, "OPEN"));
                }
                match target {
                    TargetAddr::Ipv4(ip) => {
                        payload.put_u8(1);
                        payload.put_slice(&ip.octets());
                    }
                    TargetAddr::Ipv6(ip) => {
                        payload.put_u8(2);
                        payload.put_slice(&ip.octets());
                    }
                    TargetAddr::Domain(host) => {
                        let bytes = host.as_bytes();
                        if bytes.is_empty() || bytes.len() > 255 {
                            return Err(ProtoError::MalformedPayload(
                                "OPEN",
                                "domain length must be 1..=255",
                            ));
                        }
                        payload.put_u8(3);
                        payload.put_u8(bytes.len() as u8);
                        payload.put_slice(bytes);
                    }
                }
                payload.put_u16(*port);
                (FrameType::Open, *stream_id)
            }
            Frame::OpenOk { stream_id } => {
                if *stream_id == 0 {
                    return Err(ProtoError::InvalidStreamId(0, "OPEN_OK"));
                }
                (FrameType::OpenOk, *stream_id)
            }
            Frame::OpenErr {
                stream_id,
                code,
                message,
            } => {
                if *stream_id == 0 {
                    return Err(ProtoError::InvalidStreamId(0, "OPEN_ERR"));
                }
                let msg_bytes = message.as_bytes();
                let clamped = &msg_bytes[..msg_bytes.len().min(u16::MAX as usize)];
                payload.put_u8(*code as u8);
                payload.put_u16(clamped.len() as u16);
                payload.put_slice(clamped);
                (FrameType::OpenErr, *stream_id)
            }
            Frame::Data { stream_id, data } => {
                if *stream_id == 0 {
                    return Err(ProtoError::InvalidStreamId(0, "DATA"));
                }
                if data.len() > MAX_PAYLOAD_LEN {
                    return Err(ProtoError::PayloadTooLarge(data.len()));
                }
                payload.put_slice(data);
                (FrameType::Data, *stream_id)
            }
            Frame::WindowUpdate {
                stream_id,
                increment,
            } => {
                if *stream_id == 0 {
                    return Err(ProtoError::InvalidStreamId(0, "WINDOW_UPDATE"));
                }
                payload.put_u32(*increment);
                (FrameType::WindowUpdate, *stream_id)
            }
            Frame::Fin { stream_id } => {
                if *stream_id == 0 {
                    return Err(ProtoError::InvalidStreamId(0, "FIN"));
                }
                (FrameType::Fin, *stream_id)
            }
            Frame::Rst { stream_id, code } => {
                if *stream_id == 0 {
                    return Err(ProtoError::InvalidStreamId(0, "RST"));
                }
                payload.put_u8(*code);
                (FrameType::Rst, *stream_id)
            }
            Frame::Ping { nonce } => {
                payload.put_u64(*nonce);
                (FrameType::Ping, 0)
            }
            Frame::Pong { nonce } => {
                payload.put_u64(*nonce);
                (FrameType::Pong, 0)
            }
            Frame::Logoff => (FrameType::Logoff, 0),
            Frame::LogoffResult { result } => {
                let msg_bytes = result.as_ref().err().map_or(&[][..], |m| m.as_bytes());
                let clamped = &msg_bytes[..msg_bytes.len().min(u16::MAX as usize)];
                payload.put_u8(result.is_err() as u8);
                payload.put_u16(clamped.len() as u16);
                payload.put_slice(clamped);
                (FrameType::LogoffResult, 0)
            }
        };

        if payload.len() > MAX_PAYLOAD_LEN {
            return Err(ProtoError::PayloadTooLarge(payload.len()));
        }

        dst.reserve(HEADER_LEN + payload.len());
        dst.put_slice(&MAGIC);
        dst.put_u8(PROTOCOL_VERSION);
        dst.put_u8(frame_type as u8);
        dst.put_u32(stream_id);
        dst.put_u32(payload.len() as u32);
        dst.put_slice(&payload);
        Ok(())
    }

    pub fn encode_to_bytes(&self) -> Result<Bytes, ProtoError> {
        let mut buf = BytesMut::new();
        self.encode(&mut buf)?;
        Ok(buf.freeze())
    }
}

/// Incremental binary frame decoder that reassembles arbitrary virtual channel chunks.
#[derive(Debug, Default)]
pub struct FrameDecoder {
    buf: BytesMut,
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self {
            buf: BytesMut::with_capacity(DEFAULT_MAX_DATA_CHUNK + HEADER_LEN),
        }
    }

    /// Appends raw bytes read from the virtual channel.
    pub fn push(&mut self, chunk: &[u8]) {
        self.buf.extend_from_slice(chunk);
    }

    /// Clears buffered bytes (used when resetting a corrupted/restarted channel).
    pub fn reset(&mut self) {
        self.buf.clear();
    }

    pub fn buffered_len(&self) -> usize {
        self.buf.len()
    }

    /// Decodes the next complete frame if available.
    ///
    /// On a protocol framing error, clears the internal buffer so a subsequent fresh session
    /// is never poisoned by stale bytes.
    pub fn decode_next(&mut self) -> Result<Option<Frame>, ProtoError> {
        if self.buf.len() < HEADER_LEN {
            return Ok(None);
        }

        let magic: [u8; 4] = self.buf[0..4].try_into().unwrap();
        if magic != MAGIC {
            self.reset();
            return Err(ProtoError::InvalidMagic(magic));
        }

        let version = self.buf[4];
        if version != PROTOCOL_VERSION {
            self.reset();
            return Err(ProtoError::UnsupportedVersion(version));
        }

        let frame_type = match FrameType::try_from(self.buf[5]) {
            Ok(t) => t,
            Err(err) => {
                self.reset();
                return Err(err);
            }
        };

        let stream_id = u32::from_be_bytes(self.buf[6..10].try_into().unwrap());
        let payload_len = u32::from_be_bytes(self.buf[10..14].try_into().unwrap()) as usize;
        if payload_len > MAX_PAYLOAD_LEN {
            self.reset();
            return Err(ProtoError::PayloadTooLarge(payload_len));
        }

        if self.buf.len() < HEADER_LEN + payload_len {
            return Ok(None);
        }

        self.buf.advance(HEADER_LEN);
        let payload = self.buf.split_to(payload_len).freeze();

        decode_payload(frame_type, stream_id, payload).inspect_err(|_| self.reset())
            .map(Some)
    }
}

fn decode_payload(
    frame_type: FrameType,
    stream_id: u32,
    mut payload: Bytes,
) -> Result<Frame, ProtoError> {
    match frame_type {
        FrameType::Hello => {
            if payload.len() != 16 {
                return Err(ProtoError::MalformedPayload("HELLO", "expected 16 bytes"));
            }
            Ok(Frame::Hello {
                generation_id: payload.get_u64(),
                initial_window: payload.get_u32(),
                capabilities: payload.get_u32(),
            })
        }
        FrameType::HelloAck => {
            if payload.len() != 16 {
                return Err(ProtoError::MalformedPayload(
                    "HELLO_ACK",
                    "expected 16 bytes",
                ));
            }
            Ok(Frame::HelloAck {
                generation_id: payload.get_u64(),
                initial_window: payload.get_u32(),
                capabilities: payload.get_u32(),
            })
        }
        FrameType::Open => {
            if stream_id == 0 {
                return Err(ProtoError::InvalidStreamId(0, "OPEN"));
            }
            if payload.is_empty() {
                return Err(ProtoError::MalformedPayload("OPEN", "missing addr type"));
            }
            let addr_type = payload.get_u8();
            let target = match addr_type {
                1 => {
                    if payload.len() != 6 {
                        return Err(ProtoError::MalformedPayload(
                            "OPEN",
                            "ipv4 payload must be 4B addr + 2B port",
                        ));
                    }
                    let mut octets = [0u8; 4];
                    payload.copy_to_slice(&mut octets);
                    TargetAddr::Ipv4(Ipv4Addr::from(octets))
                }
                2 => {
                    if payload.len() != 18 {
                        return Err(ProtoError::MalformedPayload(
                            "OPEN",
                            "ipv6 payload must be 16B addr + 2B port",
                        ));
                    }
                    let mut octets = [0u8; 16];
                    payload.copy_to_slice(&mut octets);
                    TargetAddr::Ipv6(Ipv6Addr::from(octets))
                }
                3 => {
                    if payload.is_empty() {
                        return Err(ProtoError::MalformedPayload("OPEN", "missing domain len"));
                    }
                    let len = payload.get_u8() as usize;
                    if len == 0 || payload.len() != len + 2 {
                        return Err(ProtoError::MalformedPayload(
                            "OPEN",
                            "domain length mismatch",
                        ));
                    }
                    let domain_bytes = payload.split_to(len);
                    let host = String::from_utf8(domain_bytes.to_vec())
                        .map_err(|_| ProtoError::MalformedPayload("OPEN", "domain not utf-8"))?;
                    TargetAddr::Domain(host)
                }
                _ => {
                    return Err(ProtoError::MalformedPayload("OPEN", "unknown addr type"));
                }
            };
            let port = payload.get_u16();
            Ok(Frame::Open {
                stream_id,
                target,
                port,
            })
        }
        FrameType::OpenOk => {
            if stream_id == 0 {
                return Err(ProtoError::InvalidStreamId(0, "OPEN_OK"));
            }
            if !payload.is_empty() {
                return Err(ProtoError::MalformedPayload(
                    "OPEN_OK",
                    "expected empty payload",
                ));
            }
            Ok(Frame::OpenOk { stream_id })
        }
        FrameType::OpenErr => {
            if stream_id == 0 {
                return Err(ProtoError::InvalidStreamId(0, "OPEN_ERR"));
            }
            if payload.len() < 3 {
                return Err(ProtoError::MalformedPayload("OPEN_ERR", "truncated header"));
            }
            let code = OpenErrorCode::from_u8(payload.get_u8());
            let msg_len = payload.get_u16() as usize;
            if payload.len() != msg_len {
                return Err(ProtoError::MalformedPayload(
                    "OPEN_ERR",
                    "message length mismatch",
                ));
            }
            let message = String::from_utf8_lossy(&payload).into_owned();
            Ok(Frame::OpenErr {
                stream_id,
                code,
                message,
            })
        }
        FrameType::Data => {
            if stream_id == 0 {
                return Err(ProtoError::InvalidStreamId(0, "DATA"));
            }
            Ok(Frame::Data {
                stream_id,
                data: payload,
            })
        }
        FrameType::WindowUpdate => {
            if stream_id == 0 {
                return Err(ProtoError::InvalidStreamId(0, "WINDOW_UPDATE"));
            }
            if payload.len() != 4 {
                return Err(ProtoError::MalformedPayload(
                    "WINDOW_UPDATE",
                    "expected 4 bytes",
                ));
            }
            Ok(Frame::WindowUpdate {
                stream_id,
                increment: payload.get_u32(),
            })
        }
        FrameType::Fin => {
            if stream_id == 0 {
                return Err(ProtoError::InvalidStreamId(0, "FIN"));
            }
            if !payload.is_empty() {
                return Err(ProtoError::MalformedPayload("FIN", "expected empty payload"));
            }
            Ok(Frame::Fin { stream_id })
        }
        FrameType::Rst => {
            if stream_id == 0 {
                return Err(ProtoError::InvalidStreamId(0, "RST"));
            }
            if payload.len() != 1 {
                return Err(ProtoError::MalformedPayload("RST", "expected 1 byte"));
            }
            Ok(Frame::Rst {
                stream_id,
                code: payload.get_u8(),
            })
        }
        FrameType::Ping => {
            if payload.len() != 8 {
                return Err(ProtoError::MalformedPayload("PING", "expected 8 bytes"));
            }
            Ok(Frame::Ping {
                nonce: payload.get_u64(),
            })
        }
        FrameType::Pong => {
            if payload.len() != 8 {
                return Err(ProtoError::MalformedPayload("PONG", "expected 8 bytes"));
            }
            Ok(Frame::Pong {
                nonce: payload.get_u64(),
            })
        }
        FrameType::Logoff => {
            if !payload.is_empty() {
                return Err(ProtoError::MalformedPayload("LOGOFF", "expected empty payload"));
            }
            Ok(Frame::Logoff)
        }
        FrameType::LogoffResult => {
            if payload.len() < 3 {
                return Err(ProtoError::MalformedPayload("LOGOFF_RESULT", "truncated header"));
            }
            let status = payload.get_u8();
            let msg_len = payload.get_u16() as usize;
            if payload.len() != msg_len {
                return Err(ProtoError::MalformedPayload(
                    "LOGOFF_RESULT",
                    "message length mismatch",
                ));
            }
            let result = match status {
                0 => Ok(()),
                1 => Err(String::from_utf8_lossy(&payload).into_owned()),
                _ => return Err(ProtoError::MalformedPayload("LOGOFF_RESULT", "unknown status")),
            };
            Ok(Frame::LogoffResult { result })
        }
    }
}
