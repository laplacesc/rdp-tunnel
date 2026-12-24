//! Shared binary wire protocol for `rdp-tunnel` over the `rdptun` RDP static virtual channel.

pub mod frame;
pub mod session;

pub use frame::{
    CAP_LOGOFF,
    DEFAULT_INITIAL_WINDOW, DEFAULT_MAX_DATA_CHUNK, Frame, FrameDecoder, FrameType, HEADER_LEN,
    MAGIC, MAX_PAYLOAD_LEN, OpenErrorCode, PROTOCOL_VERSION, ProtoError, SVC_CHANNEL_NAME,
    TargetAddr,
};
pub use session::{Role, SessionConfig, SessionEvent, SessionState, TunnelSession};

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::{Bytes, BytesMut};
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::time::{Duration, Instant};

    #[test]
    fn frame_codec_roundtrip_and_fragmented_reassembly() {
        let frames = vec![
            Frame::Hello {
                generation_id: 0x1122_3344_5566_7788,
                initial_window: DEFAULT_INITIAL_WINDOW,
                capabilities: 1,
            },
            Frame::HelloAck {
                generation_id: 0x8877_6655_4433_2211,
                initial_window: 131_072,
                capabilities: 0,
            },
            Frame::Open {
                stream_id: 1,
                target: TargetAddr::Ipv4(Ipv4Addr::new(10, 0, 1, 5)),
                port: 22,
            },
            Frame::Open {
                stream_id: 2,
                target: TargetAddr::Ipv6(Ipv6Addr::LOCALHOST),
                port: 8443,
            },
            Frame::Open {
                stream_id: 3,
                target: TargetAddr::Domain("git.internal.corp".to_string()),
                port: 443,
            },
            Frame::Logoff,
            Frame::LogoffResult { result: Ok(()) },
            Frame::LogoffResult {
                result: Err("拒绝访问".to_string()),
            },
            Frame::OpenOk { stream_id: 3 },
            Frame::OpenErr {
                stream_id: 4,
                code: OpenErrorCode::PolicyDenied,
                message: "target blocked".to_string(),
            },
            Frame::Data {
                stream_id: 3,
                data: Bytes::from_static(b"hello over rdptun"),
            },
            Frame::WindowUpdate {
                stream_id: 3,
                increment: 65_536,
            },
            Frame::Fin { stream_id: 3 },
            Frame::Rst {
                stream_id: 2,
                code: 9,
            },
            Frame::Ping { nonce: 42 },
            Frame::Pong { nonce: 42 },
        ];

        let mut wire = BytesMut::new();
        for f in &frames {
            f.encode(&mut wire).expect("encode frame");
        }

        // Feed 3 bytes at a time to simulate arbitrary SVC chunk boundaries.
        let mut decoder = FrameDecoder::new();
        let mut decoded = Vec::new();
        for chunk in wire.chunks(3) {
            decoder.push(chunk);
            while let Some(f) = decoder.decode_next().expect("decode fragmented") {
                decoded.push(f);
            }
        }
        assert_eq!(decoded, frames);
        assert_eq!(decoder.buffered_len(), 0);
    }

    #[test]
    fn frame_codec_rejects_invalid_magic_version_and_oversized_payload() {
        let mut decoder = FrameDecoder::new();

        // Invalid magic
        decoder.push(b"BAD!\x01\x0A\x00\x00\x00\x00\x00\x00\x00\x08");
        assert_eq!(
            decoder.decode_next(),
            Err(ProtoError::InvalidMagic(*b"BAD!"))
        );
        assert_eq!(decoder.buffered_len(), 0);

        // Unsupported version
        let mut bad_ver = Vec::from(MAGIC);
        bad_ver.extend_from_slice(&[99, FrameType::Ping as u8, 0, 0, 0, 0, 0, 0, 0, 8]);
        decoder.push(&bad_ver);
        assert!(matches!(
            decoder.decode_next(),
            Err(ProtoError::UnsupportedVersion(99))
        ));
        assert_eq!(decoder.buffered_len(), 0);

        // Oversized payload length (> MAX_PAYLOAD_LEN)
        let mut oversized = Vec::from(MAGIC);
        oversized.push(PROTOCOL_VERSION);
        oversized.push(FrameType::Data as u8);
        oversized.extend_from_slice(&1u32.to_be_bytes());
        oversized.extend_from_slice(&((MAX_PAYLOAD_LEN as u32) + 1).to_be_bytes());
        decoder.push(&oversized);
        assert!(matches!(
            decoder.decode_next(),
            Err(ProtoError::PayloadTooLarge(_))
        ));

        // After reset on error, a subsequent valid frame decodes cleanly.
        let valid = Frame::Ping { nonce: 7 }.encode_to_bytes().unwrap();
        decoder.push(&valid);
        assert_eq!(decoder.decode_next().unwrap(), Some(Frame::Ping { nonce: 7 }));
    }

    #[test]
    fn malformed_logoff_frames_are_rejected() {
        for (frame_type, payload) in [
            (FrameType::Logoff, &[1u8][..]),
            (FrameType::LogoffResult, &[1, 0]),
            (FrameType::LogoffResult, &[1, 0, 5, b'x']),
            (FrameType::LogoffResult, &[2, 0, 0]),
        ] {
            let mut raw = Vec::from(MAGIC);
            raw.extend_from_slice(&[PROTOCOL_VERSION, frame_type as u8, 0, 0, 0, 0]);
            raw.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            raw.extend_from_slice(payload);
            let mut decoder = FrameDecoder::new();
            decoder.push(&raw);
            assert!(matches!(
                decoder.decode_next(),
                Err(ProtoError::MalformedPayload(..))
            ));
        }
    }

    #[test]
    fn logoff_requires_announced_support_and_the_right_role() {
        let t0 = Instant::now();
        let mut ctrl = TunnelSession::new(Role::Controller, 100, SessionConfig::default(), t0);
        let mut agent = TunnelSession::new(Role::Agent, 200, SessionConfig::default(), t0);
        assert!(ctrl.request_logoff().is_err(), "not ready yet");

        ctrl.initiate_handshake(t0);
        pump_pair(&mut ctrl, &mut agent, t0);
        ctrl.request_logoff().unwrap();
        let (_, agent_ev) = pump_pair(&mut ctrl, &mut agent, t0);
        assert_eq!(agent_ev, vec![SessionEvent::LogoffRequested]);
        agent.reply_logoff(Err("denied".into()));
        let (ctrl_ev, _) = pump_pair(&mut ctrl, &mut agent, t0);
        assert_eq!(
            ctrl_ev,
            vec![SessionEvent::LogoffResult { result: Err("denied".into()) }]
        );

        // The controller never acts on an inbound request, and stays usable.
        let request = Frame::Logoff.encode_to_bytes().unwrap();
        assert!(ctrl.on_channel_bytes(&request, t0).is_empty());
        assert_eq!(ctrl.state(), SessionState::Ready);

        // An older agent takes over the channel: no request may be sent to it.
        let old_hello = Frame::Hello {
            generation_id: 300,
            initial_window: DEFAULT_INITIAL_WINDOW,
            capabilities: 0,
        };
        ctrl.on_channel_bytes(&old_hello.encode_to_bytes().unwrap(), t0);
        ctrl.drain_outbound_bytes().unwrap();
        assert!(ctrl.request_logoff().is_err());
        assert!(!ctrl.has_outbound());
    }

    fn pump_pair(
        a: &mut TunnelSession,
        b: &mut TunnelSession,
        now: Instant,
    ) -> (Vec<SessionEvent>, Vec<SessionEvent>) {
        let mut a_events = Vec::new();
        let mut b_events = Vec::new();
        loop {
            let a_bytes = a.drain_outbound_bytes().unwrap();
            let b_bytes = b.drain_outbound_bytes().unwrap();
            if a_bytes.is_empty() && b_bytes.is_empty() {
                break;
            }
            if !a_bytes.is_empty() {
                b_events.extend(b.on_channel_bytes(&a_bytes, now));
            }
            if !b_bytes.is_empty() {
                a_events.extend(a.on_channel_bytes(&b_bytes, now));
            }
        }
        (a_events, b_events)
    }

    #[test]
    fn handshake_and_generation_rollover_tears_down_old_streams() {
        let t0 = Instant::now();
        let mut ctrl = TunnelSession::new(Role::Controller, 100, SessionConfig::default(), t0);
        let mut agent = TunnelSession::new(Role::Agent, 200, SessionConfig::default(), t0);

        ctrl.initiate_handshake(t0);
        let (ctrl_ev, agent_ev) = pump_pair(&mut ctrl, &mut agent, t0);
        assert_eq!(ctrl.state(), SessionState::Ready);
        assert_eq!(agent.state(), SessionState::Ready);
        assert!(ctrl_ev.iter().any(|e| matches!(
            e,
            SessionEvent::Ready {
                local_generation: 100,
                peer_generation: 200,
                ..
            }
        )));
        assert!(agent_ev.iter().any(|e| matches!(
            e,
            SessionEvent::Ready {
                local_generation: 200,
                peer_generation: 100,
                ..
            }
        )));

        // Open a stream
        let sid = ctrl
            .open_stream(TargetAddr::Ipv4(Ipv4Addr::LOCALHOST), 8080)
            .unwrap();
        let (_, agent_ev) = pump_pair(&mut ctrl, &mut agent, t0);
        assert!(agent_ev
            .iter()
            .any(|e| matches!(e, SessionEvent::OpenRequested { stream_id, .. } if *stream_id == sid)));
        agent.accept_stream(sid);
        let (ctrl_ev, _) = pump_pair(&mut ctrl, &mut agent, t0);
        assert!(ctrl_ev
            .iter()
            .any(|e| matches!(e, SessionEvent::StreamOpened { stream_id } if *stream_id == sid)));
        assert_eq!(ctrl.active_stream_count(), 1);
        assert_eq!(agent.active_stream_count(), 1);

        // Agent restarts with new generation_id=201 and initiates fresh HELLO.
        let mut agent_restarted =
            TunnelSession::new(Role::Agent, 201, SessionConfig::default(), t0);
        agent_restarted.initiate_handshake(t0);
        let (ctrl_ev, agent_ev) = pump_pair(&mut ctrl, &mut agent_restarted, t0);
        assert!(ctrl_ev
            .iter()
            .any(|e| matches!(e, SessionEvent::StreamReset { stream_id, .. } if *stream_id == sid)));
        assert!(ctrl_ev.iter().any(|e| matches!(
            e,
            SessionEvent::Ready {
                peer_generation: 201,
                ..
            }
        )));
        assert!(agent_ev.iter().any(|e| matches!(
            e,
            SessionEvent::Ready {
                peer_generation: 100,
                ..
            }
        )));
        assert_eq!(ctrl.active_stream_count(), 0);
    }

    #[test]
    fn per_stream_flow_control_isolates_slow_receiver_from_sibling_stream() {
        let t0 = Instant::now();
        let cfg = SessionConfig {
            initial_window: 2048,
            max_data_chunk: 1024,
            ..Default::default()
        };
        let mut ctrl = TunnelSession::new(Role::Controller, 1, cfg.clone(), t0);
        let mut agent = TunnelSession::new(Role::Agent, 2, cfg, t0);
        ctrl.initiate_handshake(t0);
        pump_pair(&mut ctrl, &mut agent, t0);

        let s1 = ctrl
            .open_stream(TargetAddr::Ipv4(Ipv4Addr::LOCALHOST), 1001)
            .unwrap();
        let s2 = ctrl
            .open_stream(TargetAddr::Ipv4(Ipv4Addr::LOCALHOST), 1002)
            .unwrap();
        pump_pair(&mut ctrl, &mut agent, t0);
        agent.accept_stream(s1);
        agent.accept_stream(s2);
        pump_pair(&mut ctrl, &mut agent, t0);

        // Send 4096 bytes on s1 (double its 2048B window) and 512 bytes on s2.
        ctrl.send_data(s1, Bytes::from(vec![b'A'; 4096])).unwrap();
        ctrl.send_data(s2, Bytes::from(vec![b'B'; 512])).unwrap();

        let (_, agent_ev) = pump_pair(&mut ctrl, &mut agent, t0);
        let s1_received: usize = agent_ev
            .iter()
            .filter_map(|e| match e {
                SessionEvent::StreamData { stream_id, data } if *stream_id == s1 => {
                    Some(data.len())
                }
                _ => None,
            })
            .sum();
        let s2_received: usize = agent_ev
            .iter()
            .filter_map(|e| match e {
                SessionEvent::StreamData { stream_id, data } if *stream_id == s2 => {
                    Some(data.len())
                }
                _ => None,
            })
            .sum();

        // s1 pauses at its 2048B window while s2 flows through immediately.
        assert_eq!(s1_received, 2048);
        assert_eq!(s2_received, 512);
        assert_eq!(ctrl.stream_send_window(s1), Some(0));

        // Agent consumes s1 bytes -> emits WINDOW_UPDATE -> controller resumes remaining 2048B.
        agent.notify_consumed(s1, 2048);
        let (_, agent_ev2) = pump_pair(&mut ctrl, &mut agent, t0);
        let s1_resumed: usize = agent_ev2
            .iter()
            .filter_map(|e| match e {
                SessionEvent::StreamData { stream_id, data } if *stream_id == s1 => {
                    Some(data.len())
                }
                _ => None,
            })
            .sum();
        assert_eq!(s1_resumed, 2048);
    }

    #[test]
    fn heartbeat_timeout_marks_session_unhealthy_and_resets_streams() {
        let t0 = Instant::now();
        let cfg = SessionConfig {
            ping_interval: Duration::from_secs(5),
            liveness_timeout: Duration::from_secs(15),
            ..Default::default()
        };
        let mut ctrl = TunnelSession::new(Role::Controller, 1, cfg.clone(), t0);
        let mut agent = TunnelSession::new(Role::Agent, 2, cfg, t0);
        ctrl.initiate_handshake(t0);
        pump_pair(&mut ctrl, &mut agent, t0);

        let sid = ctrl
            .open_stream(TargetAddr::Ipv4(Ipv4Addr::LOCALHOST), 22)
            .unwrap();
        pump_pair(&mut ctrl, &mut agent, t0);
        agent.accept_stream(sid);
        pump_pair(&mut ctrl, &mut agent, t0);

        // At t+6s, controller emits a Ping.
        let ev = ctrl.on_tick(t0 + Duration::from_secs(6));
        assert!(ev.is_empty());
        assert!(matches!(ctrl.pop_outbound_frame(), Some(Frame::Ping { .. })));

        // If peer never replies by t+16s, controller declares session unhealthy and resets stream.
        let ev = ctrl.on_tick(t0 + Duration::from_secs(16));
        assert_eq!(ctrl.state(), SessionState::Unhealthy);
        assert!(ev
            .iter()
            .any(|e| matches!(e, SessionEvent::StreamReset { stream_id, .. } if *stream_id == sid)));
        assert!(ev
            .iter()
            .any(|e| matches!(e, SessionEvent::SessionUnhealthy { .. })));
    }
}
