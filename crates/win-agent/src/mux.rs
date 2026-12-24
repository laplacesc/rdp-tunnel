use arc_swap::ArcSwap;
use bytes::Bytes;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

use proto::{OpenErrorCode, Role, SessionConfig, SessionEvent, TargetAddr, TunnelSession};

use crate::policy::CompiledPolicy;
use crate::tray::AgentStatus;

struct SessionStatusGuard(Arc<AgentStatus>);
impl Drop for SessionStatusGuard {
    fn drop(&mut self) {
        self.0.set_connected(false);
    }
}

enum AgentEvent {
    DialResult {
        stream_id: u32,
        result: Result<TcpStream, (OpenErrorCode, String)>,
    },
    SocketData {
        stream_id: u32,
        data: Bytes,
    },
    SocketFin {
        stream_id: u32,
    },
    SocketErr {
        stream_id: u32,
    },
    LogoffDone(Result<(), String>),
}

/// Runs the transport-agnostic `rdptun` Agent multiplexer over a virtual channel pair.
pub async fn run_agent_session(
    policy_slot: Arc<ArcSwap<CompiledPolicy>>,
    status: Arc<AgentStatus>,
    session_config: SessionConfig,
    connect_timeout: Duration,
    max_streams: usize,
    mut ch_in_rx: mpsc::UnboundedReceiver<Vec<u8>>,
    ch_out_tx: std::sync::mpsc::Sender<Vec<u8>>,
    logoff: fn() -> Result<(), String>,
) -> Result<(), String> {
    let _status_guard = SessionStatusGuard(Arc::clone(&status));
    let local_gen: u64 = rand::random::<u64>().max(1);
    let mut session = TunnelSession::new(Role::Agent, local_gen, session_config, Instant::now());
    // Send initial HELLO immediately upon opening the WTS channel so the controller
    // completes the handshake even if it connected before win-agent opened the channel.
    session.initiate_handshake(Instant::now());
    flush_agent(&mut session, &ch_out_tx)?;

    let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<AgentEvent>();
    let mut writers: HashMap<u32, mpsc::Sender<Bytes>> = HashMap::new();

    let mut tick_interval = tokio::time::interval(Duration::from_secs(1));
    tick_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let mut exit_res = Ok(());

    'main: loop {
        tokio::select! {
            maybe_chunk = ch_in_rx.recv() => {
                let Some(chunk) = maybe_chunk else {
                    break 'main;
                };
                let events = session.on_channel_bytes(&chunk, Instant::now());
                for ev in events {
                    match ev {
                        SessionEvent::Ready { peer_generation, .. } => {
                            info!(local_gen, peer_generation, "win-agent rdptun session ready");
                            status.set_connected(true);
                            status.set_active_streams(writers.len());
                        }
                        SessionEvent::OpenRequested { stream_id, target, port } => {
                            if writers.len() >= max_streams {
                                session.reject_stream(
                                    stream_id,
                                    OpenErrorCode::PolicyDenied,
                                    "max concurrent streams reached",
                                );
                                continue;
                            }
                            let policy = policy_slot.load_full();
                            if let Err(reason) = policy.check_target(&target, port) {
                                warn!(stream_id, ?target, port, %reason, "target denied by policy");
                                session.reject_stream(stream_id, OpenErrorCode::PolicyDenied, reason);
                                continue;
                            }
                            let ev_tx_clone = ev_tx.clone();
                            tokio::spawn(async move {
                                let res = dial_with_policy(target, port, policy, connect_timeout).await;
                                let _ = ev_tx_clone.send(AgentEvent::DialResult {
                                    stream_id,
                                    result: res,
                                });
                            });
                        }
                        SessionEvent::StreamData { stream_id, data } => {
                            let len = data.len() as u32;
                            if let Some(writer) = writers.get(&stream_id) {
                                if writer.send(data).await.is_err() {
                                    writers.remove(&stream_id);
                                    status.set_active_streams(writers.len());
                                    session.send_rst(stream_id, 1);
                                } else {
                                    session.notify_consumed(stream_id, len);
                                }
                            } else {
                                session.send_rst(stream_id, 1);
                            }
                        }
                        SessionEvent::StreamFin { stream_id } => {
                            // Dropping the writer channel signals the writer task to half-close (`shutdown()`).
                            writers.remove(&stream_id);
                            status.set_active_streams(writers.len());
                        }
                        SessionEvent::StreamReset { stream_id, .. } => {
                            writers.remove(&stream_id);
                            status.set_active_streams(writers.len());
                        }
                        SessionEvent::LogoffRequested => {
                            info!("controller requested sign-out of this Windows session");
                            let ev_tx = ev_tx.clone();
                            tokio::task::spawn_blocking(move || {
                                let _ = ev_tx.send(AgentEvent::LogoffDone(logoff()));
                            });
                        }
                        SessionEvent::SessionUnhealthy { reason } => {
                            warn!(%reason, "win-agent session unhealthy");
                            exit_res = Err(reason);
                            break 'main;
                        }
                        _ => {}
                    }
                }
                if let Err(e) = flush_agent(&mut session, &ch_out_tx) {
                    exit_res = Err(e);
                    break 'main;
                }
            }
            maybe_ev = ev_rx.recv() => {
                let Some(ev) = maybe_ev else { break 'main; };
                match ev {
                    AgentEvent::DialResult { stream_id, result } => {
                        match result {
                            Ok(stream) => {
                                let _ = stream.set_nodelay(true);
                                session.accept_stream(stream_id);
                                let (mut rd, mut wr) = stream.into_split();
                                let (w_tx, mut w_rx) = mpsc::channel::<Bytes>(128);
                                writers.insert(stream_id, w_tx);
                                status.set_active_streams(writers.len());

                                tokio::spawn(async move {
                                    while let Some(data) = w_rx.recv().await {
                                        if wr.write_all(&data).await.is_err() {
                                            break;
                                        }
                                    }
                                    let _ = wr.shutdown().await;
                                });

                                let ev_tx_rd = ev_tx.clone();
                                tokio::spawn(async move {
                                    let mut buf = vec![0u8; proto::DEFAULT_MAX_DATA_CHUNK];
                                    loop {
                                        match rd.read(&mut buf).await {
                                            Ok(0) => {
                                                let _ = ev_tx_rd.send(AgentEvent::SocketFin { stream_id });
                                                break;
                                            }
                                            Ok(n) => {
                                                if ev_tx_rd
                                                    .send(AgentEvent::SocketData {
                                                        stream_id,
                                                        data: Bytes::copy_from_slice(&buf[..n]),
                                                    })
                                                    .is_err()
                                                {
                                                    break;
                                                }
                                            }
                                            Err(_) => {
                                                let _ = ev_tx_rd.send(AgentEvent::SocketErr { stream_id });
                                                break;
                                            }
                                        }
                                    }
                                });
                            }
                            Err((code, msg)) => {
                                debug!(stream_id, ?code, %msg, "outbound dial failed");
                                session.reject_stream(stream_id, code, msg);
                            }
                        }
                    }
                    AgentEvent::SocketData { stream_id, data } => {
                        if session.send_data(stream_id, data).is_err() {
                            writers.remove(&stream_id);
                            status.set_active_streams(writers.len());
                        }
                    }
                    AgentEvent::SocketFin { stream_id } => {
                        session.send_fin(stream_id);
                    }
                    AgentEvent::SocketErr { stream_id } => {
                        writers.remove(&stream_id);
                        status.set_active_streams(writers.len());
                        session.send_rst(stream_id, 1);
                    }
                    AgentEvent::LogoffDone(result) => {
                        match &result {
                            Ok(()) => info!("Windows accepted the sign-out"),
                            Err(e) => warn!(%e, "Windows refused the sign-out"),
                        }
                        session.reply_logoff(result);
                    }
                }
                if let Err(e) = flush_agent(&mut session, &ch_out_tx) {
                    exit_res = Err(e);
                    break 'main;
                }
            }
            _ = tick_interval.tick() => {
                let events = session.on_tick(Instant::now());
                if let Err(e) = flush_agent(&mut session, &ch_out_tx) {
                    exit_res = Err(e);
                    break 'main;
                }
                for ev in events {
                    if let SessionEvent::SessionUnhealthy { reason } = ev {
                        exit_res = Err(reason);
                        break 'main;
                    }
                }
            }
        }
    }

    writers.clear();
    exit_res
}

fn flush_agent(
    session: &mut TunnelSession,
    ch_out_tx: &std::sync::mpsc::Sender<Vec<u8>>,
) -> Result<(), String> {
    if !session.has_outbound() {
        return Ok(());
    }
    let bytes = session
        .drain_outbound_bytes()
        .map_err(|e| format!("encode error: {e}"))?;
    if !bytes.is_empty() {
        ch_out_tx
            .send(bytes.to_vec())
            .map_err(|_| "WTS channel writer closed".to_string())?;
    }
    Ok(())
}

async fn dial_with_policy(
    target: TargetAddr,
    port: u16,
    policy: Arc<CompiledPolicy>,
    timeout: Duration,
) -> Result<TcpStream, (OpenErrorCode, String)> {
    let addrs: Vec<SocketAddr> = match target {
        TargetAddr::Ipv4(v4) => vec![SocketAddr::from((v4, port))],
        TargetAddr::Ipv6(v6) => vec![SocketAddr::from((v6, port))],
        TargetAddr::Domain(domain) => {
            let lookup = tokio::time::timeout(
                timeout,
                tokio::net::lookup_host((domain.as_str(), port)),
            )
            .await
            .map_err(|_| (OpenErrorCode::Timeout, "DNS lookup timed out".to_string()))?
            .map_err(|e| (OpenErrorCode::DnsFailed, format!("DNS lookup failed: {e}")))?;

            let resolved: Vec<SocketAddr> = lookup.collect();
            if resolved.is_empty() {
                return Err((OpenErrorCode::DnsFailed, "DNS returned no addresses".into()));
            }
            resolved
        }
    };

    // Enforce post-DNS IP policy on every resolved candidate to prevent DNS rebinding.
    let mut allowed = Vec::new();
    let mut last_deny = None;
    for addr in addrs {
        match policy.check_resolved_ip(addr.ip()) {
            Ok(()) => allowed.push(addr),
            Err(reason) => last_deny = Some(reason),
        }
    }
    if allowed.is_empty() {
        return Err((
            OpenErrorCode::PolicyDenied,
            last_deny.unwrap_or_else(|| "no permitted IP after DNS resolution".into()),
        ));
    }

    let mut last_err = String::new();
    for addr in allowed {
        match tokio::time::timeout(timeout, TcpStream::connect(addr)).await {
            Ok(Ok(stream)) => return Ok(stream),
            Ok(Err(e)) => last_err = e.to_string(),
            Err(_) => {
                return Err((
                    OpenErrorCode::Timeout,
                    format!("TCP connect to {addr} timed out"),
                ))
            }
        }
    }
    Err((OpenErrorCode::ConnectRefused, last_err))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::PolicyConfig;

    struct Controller {
        session: TunnelSession,
        to_agent: mpsc::UnboundedSender<Vec<u8>>,
        from_agent: std::sync::mpsc::Receiver<Vec<u8>>,
    }

    impl Controller {
        /// Starts an agent with the given fake sign-out and completes the handshake.
        async fn connect(logoff: fn() -> Result<(), String>) -> Self {
            let policy = CompiledPolicy::compile(&PolicyConfig {
                allow_loopback: true,
                allow_all: true,
                ..Default::default()
            })
            .unwrap();
            let (to_agent, agent_in) = mpsc::unbounded_channel();
            let (agent_out, from_agent) = std::sync::mpsc::channel();
            tokio::spawn(run_agent_session(
                Arc::new(ArcSwap::from_pointee(policy)),
                Arc::new(AgentStatus::new()),
                SessionConfig::default(),
                Duration::from_secs(2),
                8,
                agent_in,
                agent_out,
                logoff,
            ));
            let session =
                TunnelSession::new(Role::Controller, 1, SessionConfig::default(), Instant::now());
            let mut ctrl = Self { session, to_agent, from_agent };
            ctrl.wait_for(|e| matches!(e, SessionEvent::Ready { .. })).await;
            ctrl
        }

        async fn wait_for(&mut self, want: fn(&SessionEvent) -> bool) -> SessionEvent {
            for _ in 0..500 {
                let out = self.session.drain_outbound_bytes().unwrap();
                if !out.is_empty() {
                    self.to_agent.send(out.to_vec()).unwrap();
                }
                if let Ok(bytes) = self.from_agent.try_recv() {
                    let events = self.session.on_channel_bytes(&bytes, Instant::now());
                    if let Some(ev) = events.into_iter().find(want) {
                        return ev;
                    }
                } else {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            }
            panic!("agent did not send the expected event");
        }

        async fn logoff(&mut self) -> Result<(), String> {
            self.session.request_logoff().unwrap();
            match self.wait_for(|e| matches!(e, SessionEvent::LogoffResult { .. })).await {
                SessionEvent::LogoffResult { result } => result,
                _ => unreachable!(),
            }
        }
    }

    #[tokio::test]
    async fn accepted_logoff_is_reported() {
        let mut ctrl = Controller::connect(|| Ok(())).await;
        assert_eq!(ctrl.logoff().await, Ok(()));
    }

    #[tokio::test]
    async fn refused_logoff_is_reported_and_streams_survive() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let (mut rd, mut wr) = s.split();
            let _ = tokio::io::copy(&mut rd, &mut wr).await;
        });

        let mut ctrl = Controller::connect(|| Err("denied".into())).await;
        let target = TargetAddr::Ipv4(std::net::Ipv4Addr::LOCALHOST);
        let stream_id = ctrl.session.open_stream(target, port).unwrap();
        ctrl.wait_for(|e| matches!(e, SessionEvent::StreamOpened { .. })).await;

        assert_eq!(ctrl.logoff().await, Err("denied".to_string()));

        ctrl.session.send_data(stream_id, Bytes::from_static(b"still up")).unwrap();
        let echoed = ctrl.wait_for(|e| matches!(e, SessionEvent::StreamData { .. })).await;
        assert_eq!(
            echoed,
            SessionEvent::StreamData { stream_id, data: Bytes::from_static(b"still up") }
        );
    }
}
