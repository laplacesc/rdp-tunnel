use bytes::Bytes;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot, watch};
use tracing::{debug, info, warn};

use proto::{OpenErrorCode, Role, SessionConfig, SessionEvent, TargetAddr, TunnelSession};

use crate::config::{ForwardRule, RuleKind};
use crate::state::LogoffIntent;
use crate::telemetry::{LogoffStatus, RuleTelemetry};

/// How long a requested sign-out may take before it is reported as unfinished.
const LOGOFF_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Default)]
pub struct EngineTelemetrySnapshot {
    pub active_streams: u32,
    pub total_bytes_tx: u64,
    pub total_bytes_rx: u64,
    pub rtt_ms: Option<u32>,
    pub remote_generation: Option<u64>,
    pub logoff: LogoffStatus,
    pub rules: HashMap<String, RuleTelemetry>,
}

enum MuxCmd {
    OpenStream {
        rule_id: String,
        target: TargetAddr,
        port: u16,
        reply_tx: oneshot::Sender<Result<OpenStreamHandle, OpenErrorCode>>,
    },
    LocalData {
        stream_id: u32,
        rule_id: String,
        data: Bytes,
    },
    LocalFin {
        stream_id: u32,
    },
    LocalRst {
        stream_id: u32,
        code: u8,
    },
    LocalConsumed {
        stream_id: u32,
        bytes: u32,
    },
    UpdateRules(Vec<ForwardRule>),
    Logoff,
    Shutdown,
}

struct OpenStreamHandle {
    stream_id: u32,
    downlink_rx: mpsc::Receiver<DownlinkMsg>,
}

enum DownlinkMsg {
    Data(Bytes),
    Fin,
    Rst(#[allow(dead_code)] u8),
}

struct ActiveStream {
    rule_id: String,
    downlink_tx: mpsc::Sender<DownlinkMsg>,
}

struct PendingOpen {
    rule_id: String,
    reply_tx: oneshot::Sender<Result<OpenStreamHandle, OpenErrorCode>>,
}

struct ActiveListener {
    rule: ForwardRule,
    shutdown_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for ActiveListener {
    fn drop(&mut self) {
        let _ = self.shutdown_tx.send(true);
        self.task.abort();
    }
}

#[derive(Clone)]
pub struct EngineControl {
    cmd_tx: mpsc::UnboundedSender<MuxCmd>,
    logoff_intent: Arc<Mutex<LogoffIntent>>,
}

impl EngineControl {
    pub fn update_rules(&self, rules: Vec<ForwardRule>) {
        let _ = self.cmd_tx.send(MuxCmd::UpdateRules(rules));
    }

    pub fn request_logoff(&self) {
        let _ = self.cmd_tx.send(MuxCmd::Logoff);
    }

    pub fn logoff_intent(&self) -> LogoffIntent {
        *self.logoff_intent.lock().unwrap()
    }

    pub fn shutdown(&self) {
        let _ = self.cmd_tx.send(MuxCmd::Shutdown);
    }
}

/// Transport-agnostic client-side tunnel mux + local TCP / SOCKS5 proxy engine.
pub async fn run_tunnel_engine(
    initial_rules: Vec<ForwardRule>,
    session_config: SessionConfig,
    mut svc_in_rx: mpsc::UnboundedReceiver<Vec<u8>>,
    svc_out_tx: mpsc::UnboundedSender<Vec<u8>>,
    telemetry_tx: watch::Sender<EngineTelemetrySnapshot>,
    control_tx: Option<oneshot::Sender<EngineControl>>,
) -> Result<(), String> {
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<MuxCmd>();
    let logoff_intent = Arc::new(Mutex::new(LogoffIntent::None));
    let mut logoff = LogoffStatus::Unknown;
    let mut logoff_deadline = tokio::time::Instant::now();
    if let Some(tx) = control_tx {
        let _ = tx.send(EngineControl {
            cmd_tx: cmd_tx.clone(),
            logoff_intent: Arc::clone(&logoff_intent),
        });
    }

    let local_gen: u64 = rand::random::<u64>().max(1);
    let mut session = TunnelSession::new(Role::Controller, local_gen, session_config, Instant::now());
    let mut pending_opens: HashMap<u32, PendingOpen> = HashMap::new();
    let mut active_streams: HashMap<u32, ActiveStream> = HashMap::new();
    let mut listeners: HashMap<String, ActiveListener> = HashMap::new();
    let mut rule_stats: HashMap<String, RuleTelemetry> = HashMap::new();
    let mut total_tx: u64 = 0;
    let mut total_rx: u64 = 0;
    let last_rtt_ms: Option<u32> = None;

    session.initiate_handshake(Instant::now());
    flush_session(&mut session, &svc_out_tx)?;

    reconcile_listeners(&initial_rules, &mut listeners, &mut rule_stats, &cmd_tx).await;
    publish_telemetry(
        &telemetry_tx,
        &active_streams,
        total_tx,
        total_rx,
        last_rtt_ms,
        session.peer_generation(),
        &logoff,
        &rule_stats,
    );

    let mut tick_interval = tokio::time::interval(Duration::from_secs(1));
    tick_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let mut exit_result: Result<(), String> = Ok(());

    'main: loop {
        tokio::select! {
            maybe_chunk = svc_in_rx.recv() => {
                let Some(chunk) = maybe_chunk else {
                    break 'main;
                };
                let events = session.on_channel_bytes(&chunk, Instant::now());
                for event in events {
                    match event {
                        SessionEvent::Ready { peer_generation, .. } => {
                            info!(peer_generation, "rdptun handshake complete");
                            if logoff != LogoffStatus::Pending {
                                logoff = if session.peer_supports_logoff() {
                                    LogoffStatus::Available
                                } else {
                                    LogoffStatus::Unsupported
                                };
                            }
                        }
                        SessionEvent::LogoffResult { result } => {
                            // Accepted: keep waiting for the session to end.
                            if let Err(reason) = result {
                                *logoff_intent.lock().unwrap() = LogoffIntent::None;
                                logoff = LogoffStatus::Failed { reason };
                            }
                        }
                        // Agent-side event; the session never emits it for a controller.
                        SessionEvent::LogoffRequested => {}
                        SessionEvent::StreamOpened { stream_id } => {
                            if let Some(pending) = pending_opens.remove(&stream_id) {
                                let (dl_tx, dl_rx) = mpsc::channel(128);
                                let rule_id = pending.rule_id.clone();
                                if pending.reply_tx.send(Ok(OpenStreamHandle {
                                    stream_id,
                                    downlink_rx: dl_rx,
                                })).is_ok() {
                                    increment_rule_conn(&mut rule_stats, &rule_id);
                                    active_streams.insert(stream_id, ActiveStream {
                                        rule_id,
                                        downlink_tx: dl_tx,
                                    });
                                } else {
                                    session.send_rst(stream_id, 0);
                                }
                            }
                        }
                        SessionEvent::StreamOpenFailed { stream_id, code, message } => {
                            debug!(stream_id, ?code, %message, "remote OPEN rejected");
                            if let Some(pending) = pending_opens.remove(&stream_id) {
                                let _ = pending.reply_tx.send(Err(code));
                            }
                        }
                        SessionEvent::StreamData { stream_id, data } => {
                            let len = data.len() as u64;
                            total_rx = total_rx.saturating_add(len);
                            if let Some(stream) = active_streams.get(&stream_id) {
                                if let Some(st) = rule_stats.get_mut(&stream.rule_id) {
                                    st.bytes_rx = st.bytes_rx.saturating_add(len);
                                }
                                if stream.downlink_tx.send(DownlinkMsg::Data(data)).await.is_err() {
                                    session.send_rst(stream_id, 0);
                                    if let Some(removed) = active_streams.remove(&stream_id) {
                                        decrement_rule_conn(&mut rule_stats, &removed.rule_id);
                                    }
                                }
                            }
                        }
                        SessionEvent::StreamFin { stream_id } => {
                            if let Some(stream) = active_streams.get(&stream_id) {
                                let _ = stream.downlink_tx.send(DownlinkMsg::Fin).await;
                            }
                        }
                        SessionEvent::StreamReset { stream_id, code } => {
                            if let Some(pending) = pending_opens.remove(&stream_id) {
                                let _ = pending.reply_tx.send(Err(OpenErrorCode::Internal));
                            }
                            if let Some(removed) = active_streams.remove(&stream_id) {
                                decrement_rule_conn(&mut rule_stats, &removed.rule_id);
                                let _ = removed.downlink_tx.try_send(DownlinkMsg::Rst(code));
                            }
                        }
                        SessionEvent::OpenRequested { stream_id, .. } => {
                            session.reject_stream(
                                stream_id,
                                OpenErrorCode::PolicyDenied,
                                "controller rejects inbound OPEN",
                            );
                        }
                        SessionEvent::SessionUnhealthy { reason } => {
                            warn!(%reason, "rdptun session unhealthy");
                            exit_result = Err(reason);
                            break 'main;
                        }
                    }
                }
                if let Err(e) = flush_session(&mut session, &svc_out_tx) {
                    exit_result = Err(e);
                    break 'main;
                }
            }
            _ = tick_interval.tick() => {
                if logoff == LogoffStatus::Pending && tokio::time::Instant::now() >= logoff_deadline {
                    *logoff_intent.lock().unwrap() = LogoffIntent::TimedOut;
                    logoff = LogoffStatus::TimedOut;
                }
                let events = session.on_tick(Instant::now());
                if let Err(e) = flush_session(&mut session, &svc_out_tx) {
                    exit_result = Err(e);
                    break 'main;
                }
                for event in events {
                    if let SessionEvent::SessionUnhealthy { reason } = event {
                        exit_result = Err(reason);
                        break 'main;
                    }
                }
            }
            maybe_cmd = cmd_rx.recv() => {
                let Some(cmd) = maybe_cmd else { break 'main; };
                match cmd {
                    MuxCmd::Shutdown => break 'main,
                    MuxCmd::Logoff => {
                        if logoff.can_request() && session.request_logoff().is_ok() {
                            *logoff_intent.lock().unwrap() = LogoffIntent::Pending;
                            logoff = LogoffStatus::Pending;
                            logoff_deadline = tokio::time::Instant::now() + LOGOFF_TIMEOUT;
                            if let Err(e) = flush_session(&mut session, &svc_out_tx) {
                                exit_result = Err(e);
                                break 'main;
                            }
                        }
                    }
                    MuxCmd::UpdateRules(rules) => {
                        reconcile_listeners(&rules, &mut listeners, &mut rule_stats, &cmd_tx).await;
                    }
                    MuxCmd::OpenStream { rule_id, target, port, reply_tx } => {
                        match session.open_stream(target, port) {
                            Ok(stream_id) => {
                                pending_opens.insert(stream_id, PendingOpen { rule_id, reply_tx });
                                if let Err(e) = flush_session(&mut session, &svc_out_tx) {
                                    exit_result = Err(e);
                                    break 'main;
                                }
                            }
                            Err(_) => {
                                let _ = reply_tx.send(Err(OpenErrorCode::Internal));
                            }
                        }
                    }
                    MuxCmd::LocalData { stream_id, rule_id, data } => {
                        let len = data.len() as u64;
                        if session.send_data(stream_id, data).is_ok() {
                            total_tx = total_tx.saturating_add(len);
                            if let Some(st) = rule_stats.get_mut(&rule_id) {
                                st.bytes_tx = st.bytes_tx.saturating_add(len);
                            }
                            if let Err(e) = flush_session(&mut session, &svc_out_tx) {
                                exit_result = Err(e);
                                break 'main;
                            }
                        }
                    }
                    MuxCmd::LocalFin { stream_id } => {
                        session.send_fin(stream_id);
                        if let Err(e) = flush_session(&mut session, &svc_out_tx) {
                            exit_result = Err(e);
                            break 'main;
                        }
                        if let Some(s) = active_streams.remove(&stream_id) {
                            decrement_rule_conn(&mut rule_stats, &s.rule_id);
                        }
                    }
                    MuxCmd::LocalRst { stream_id, code } => {
                        session.send_rst(stream_id, code);
                        let _ = flush_session(&mut session, &svc_out_tx);
                        if let Some(s) = active_streams.remove(&stream_id) {
                            decrement_rule_conn(&mut rule_stats, &s.rule_id);
                        }
                    }
                    MuxCmd::LocalConsumed { stream_id, bytes } => {
                        session.notify_consumed(stream_id, bytes);
                        if let Err(e) = flush_session(&mut session, &svc_out_tx) {
                            exit_result = Err(e);
                            break 'main;
                        }
                    }
                }
            }
        }
        publish_telemetry(
            &telemetry_tx,
            &active_streams,
            total_tx,
            total_rx,
            last_rtt_ms,
            session.peer_generation(),
            &logoff,
            &rule_stats,
        );
    }

    cleanup_listeners(&mut listeners).await;
    for (_, pending) in pending_opens.drain() {
        let _ = pending.reply_tx.send(Err(OpenErrorCode::Internal));
    }
    for (_, stream) in active_streams.drain() {
        let _ = stream.downlink_tx.try_send(DownlinkMsg::Rst(0));
    }
    exit_result
}

fn flush_session(
    session: &mut TunnelSession,
    svc_out_tx: &mpsc::UnboundedSender<Vec<u8>>,
) -> Result<(), String> {
    if !session.has_outbound() {
        return Ok(());
    }
    let bytes = session
        .drain_outbound_bytes()
        .map_err(|e| format!("encode error: {e}"))?;
    if !bytes.is_empty() {
        svc_out_tx
            .send(bytes.to_vec())
            .map_err(|_| "RDP virtual channel closed".to_string())?;
    }
    Ok(())
}

fn increment_rule_conn(stats: &mut HashMap<String, RuleTelemetry>, rule_id: &str) {
    let entry = stats
        .entry(rule_id.to_string())
        .or_insert_with(|| RuleTelemetry {
            rule_id: rule_id.to_string(),
            ..Default::default()
        });
    entry.active_connections = entry.active_connections.saturating_add(1);
}

fn decrement_rule_conn(stats: &mut HashMap<String, RuleTelemetry>, rule_id: &str) {
    if let Some(entry) = stats.get_mut(rule_id) {
        entry.active_connections = entry.active_connections.saturating_sub(1);
    }
}

fn publish_telemetry(
    tx: &watch::Sender<EngineTelemetrySnapshot>,
    active_streams: &HashMap<u32, ActiveStream>,
    total_bytes_tx: u64,
    total_bytes_rx: u64,
    rtt_ms: Option<u32>,
    remote_generation: Option<u64>,
    logoff: &LogoffStatus,
    rule_stats: &HashMap<String, RuleTelemetry>,
) {
    let _ = tx.send(EngineTelemetrySnapshot {
        active_streams: active_streams.len() as u32,
        total_bytes_tx,
        total_bytes_rx,
        rtt_ms,
        remote_generation,
        logoff: logoff.clone(),
        rules: rule_stats.clone(),
    });
}

async fn reconcile_listeners(
    desired: &[ForwardRule],
    active: &mut HashMap<String, ActiveListener>,
    rule_stats: &mut HashMap<String, RuleTelemetry>,
    cmd_tx: &mpsc::UnboundedSender<MuxCmd>,
) {
    let desired_enabled: HashMap<String, ForwardRule> = desired
        .iter()
        .filter(|r| r.enabled)
        .map(|r| (r.id.clone(), r.clone()))
        .collect();

    let to_stop: Vec<String> = active
        .iter()
        .filter(|(id, listener)| desired_enabled.get(*id) != Some(&listener.rule))
        .map(|(id, _)| id.clone())
        .collect();

    for id in to_stop {
        if let Some(mut listener) = active.remove(&id) {
            let _ = listener.shutdown_tx.send(true);
            listener.task.abort();
            // Wait for the task to drop its socket, so an edited rule can rebind the same port.
            let _ = (&mut listener.task).await;
        }
        if let Some(st) = rule_stats.get_mut(&id) {
            st.listening = false;
        }
    }

    for (id, rule) in desired_enabled {
        if active.contains_key(&id) {
            continue;
        }
        let bind_spec = format!("{}:{}", rule.bind_addr, rule.bind_port);
        match TcpListener::bind(&bind_spec).await {
            Ok(listener) => {
                info!(rule = %rule.name, kind = ?rule.kind, bind = %bind_spec, "started local listener");
                let (shutdown_tx, shutdown_rx) = watch::channel(false);
                let rule_clone = rule.clone();
                let cmd_tx_clone = cmd_tx.clone();
                let task = tokio::spawn(async move {
                    run_listener_loop(listener, rule_clone, cmd_tx_clone, shutdown_rx).await;
                });
                active.insert(
                    id.clone(),
                    ActiveListener {
                        rule,
                        shutdown_tx,
                        task,
                    },
                );
                let entry = rule_stats
                    .entry(id.clone())
                    .or_insert_with(|| RuleTelemetry {
                        rule_id: id,
                        ..Default::default()
                    });
                entry.listening = true;
                entry.last_error = None;
            }
            Err(err) => {
                warn!(rule = %rule.name, bind = %bind_spec, %err, "failed to bind local listener");
                let entry = rule_stats
                    .entry(id.clone())
                    .or_insert_with(|| RuleTelemetry {
                        rule_id: id,
                        ..Default::default()
                    });
                entry.listening = false;
                entry.last_error = Some(err.to_string());
            }
        }
    }
}

async fn cleanup_listeners(active: &mut HashMap<String, ActiveListener>) {
    for (_, listener) in active.drain() {
        let _ = listener.shutdown_tx.send(true);
        listener.task.abort();
    }
}

async fn run_listener_loop(
    listener: TcpListener,
    rule: ForwardRule,
    cmd_tx: mpsc::UnboundedSender<MuxCmd>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            res = shutdown_rx.changed() => {
                if res.is_err() || *shutdown_rx.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok((socket, peer)) => {
                        let _ = socket.set_nodelay(true);
                        let rule_clone = rule.clone();
                        let cmd_tx_clone = cmd_tx.clone();
                        tokio::spawn(async move {
                            match rule_clone.kind {
                                RuleKind::Tcp => {
                                    handle_tcp_forward(socket, rule_clone, cmd_tx_clone).await;
                                }
                                RuleKind::Socks5 => {
                                    handle_socks5(socket, rule_clone, cmd_tx_clone).await;
                                }
                            }
                            debug!(%peer, "local client connection closed");
                        });
                    }
                    Err(err) => {
                        warn!(rule = %rule.name, %err, "listener accept failed");
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                }
            }
        }
    }
}

async fn handle_tcp_forward(
    socket: TcpStream,
    rule: ForwardRule,
    cmd_tx: mpsc::UnboundedSender<MuxCmd>,
) {
    let target = parse_target_addr(&rule.target_host);
    let (reply_tx, reply_rx) = oneshot::channel();
    if cmd_tx
        .send(MuxCmd::OpenStream {
            rule_id: rule.id.clone(),
            target,
            port: rule.target_port,
            reply_tx,
        })
        .is_err()
    {
        return;
    }

    if let Ok(Ok(handle)) = reply_rx.await {
        relay_stream(socket, rule.id, handle, cmd_tx).await;
    }
}

/// Minimal RFC 1928 SOCKS5 server (NO AUTH + CONNECT for IPv4/IPv6/Domain).
async fn handle_socks5(
    mut socket: TcpStream,
    rule: ForwardRule,
    cmd_tx: mpsc::UnboundedSender<MuxCmd>,
) {
    let mut header = [0u8; 2];
    if socket.read_exact(&mut header).await.is_err() || header[0] != 0x05 {
        return;
    }
    let nmethods = header[1] as usize;
    let mut methods = vec![0u8; nmethods];
    if socket.read_exact(&mut methods).await.is_err() {
        return;
    }
    if !methods.contains(&0x00) {
        let _ = socket.write_all(&[0x05, 0xFF]).await;
        return;
    }
    if socket.write_all(&[0x05, 0x00]).await.is_err() {
        return;
    }

    let mut req = [0u8; 4];
    if socket.read_exact(&mut req).await.is_err() || req[0] != 0x05 {
        return;
    }
    let cmd = req[1];
    let atyp = req[3];
    if cmd != 0x01 {
        let _ = write_socks5_reply(&mut socket, 0x07).await;
        return;
    }

    let (target, port) = match atyp {
        0x01 => {
            let mut ip = [0u8; 4];
            if socket.read_exact(&mut ip).await.is_err() {
                return;
            }
            let mut port_buf = [0u8; 2];
            if socket.read_exact(&mut port_buf).await.is_err() {
                return;
            }
            (
                TargetAddr::Ipv4(Ipv4Addr::from(ip)),
                u16::from_be_bytes(port_buf),
            )
        }
        0x03 => {
            let mut len_buf = [0u8; 1];
            if socket.read_exact(&mut len_buf).await.is_err() {
                return;
            }
            let mut domain_buf = vec![0u8; len_buf[0] as usize];
            if socket.read_exact(&mut domain_buf).await.is_err() {
                return;
            }
            let mut port_buf = [0u8; 2];
            if socket.read_exact(&mut port_buf).await.is_err() {
                return;
            }
            let Ok(domain) = String::from_utf8(domain_buf) else {
                let _ = write_socks5_reply(&mut socket, 0x08).await;
                return;
            };
            (TargetAddr::Domain(domain), u16::from_be_bytes(port_buf))
        }
        0x04 => {
            let mut ip = [0u8; 16];
            if socket.read_exact(&mut ip).await.is_err() {
                return;
            }
            let mut port_buf = [0u8; 2];
            if socket.read_exact(&mut port_buf).await.is_err() {
                return;
            }
            (
                TargetAddr::Ipv6(Ipv6Addr::from(ip)),
                u16::from_be_bytes(port_buf),
            )
        }
        _ => {
            let _ = write_socks5_reply(&mut socket, 0x08).await;
            return;
        }
    };

    let (reply_tx, reply_rx) = oneshot::channel();
    if cmd_tx
        .send(MuxCmd::OpenStream {
            rule_id: rule.id.clone(),
            target,
            port,
            reply_tx,
        })
        .is_err()
    {
        let _ = write_socks5_reply(&mut socket, 0x01).await;
        return;
    }

    match reply_rx.await {
        Ok(Ok(handle)) => {
            if write_socks5_reply(&mut socket, 0x00).await.is_err() {
                let _ = cmd_tx.send(MuxCmd::LocalRst {
                    stream_id: handle.stream_id,
                    code: 0,
                });
                return;
            }
            relay_stream(socket, rule.id, handle, cmd_tx).await;
        }
        Ok(Err(code)) => {
            let rep = map_open_error_to_socks5(code);
            let _ = write_socks5_reply(&mut socket, rep).await;
        }
        Err(_) => {
            let _ = write_socks5_reply(&mut socket, 0x01).await;
        }
    }
}

async fn write_socks5_reply(socket: &mut TcpStream, rep: u8) -> std::io::Result<()> {
    let reply = [0x05, rep, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
    socket.write_all(&reply).await
}

pub fn map_open_error_to_socks5(code: OpenErrorCode) -> u8 {
    match code {
        OpenErrorCode::PolicyDenied => 0x02,
        OpenErrorCode::DnsFailed => 0x04,
        OpenErrorCode::ConnectRefused => 0x05,
        OpenErrorCode::Timeout => 0x06,
        OpenErrorCode::Internal => 0x01,
    }
}

fn parse_target_addr(host: &str) -> TargetAddr {
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => TargetAddr::Ipv4(v4),
        Ok(IpAddr::V6(v6)) => TargetAddr::Ipv6(v6),
        Err(_) => TargetAddr::Domain(host.to_string()),
    }
}

async fn relay_stream(
    socket: TcpStream,
    rule_id: String,
    handle: OpenStreamHandle,
    cmd_tx: mpsc::UnboundedSender<MuxCmd>,
) {
    let stream_id = handle.stream_id;
    let mut downlink_rx = handle.downlink_rx;
    let (mut rd, mut wr) = socket.into_split();

    let cmd_tx_up = cmd_tx.clone();
    let rule_id_up = rule_id.clone();
    let uplink = tokio::spawn(async move {
        let mut buf = vec![0u8; proto::DEFAULT_MAX_DATA_CHUNK];
        loop {
            match rd.read(&mut buf).await {
                Ok(0) => {
                    let _ = cmd_tx_up.send(MuxCmd::LocalFin { stream_id });
                    break;
                }
                Ok(n) => {
                    if cmd_tx_up
                        .send(MuxCmd::LocalData {
                            stream_id,
                            rule_id: rule_id_up.clone(),
                            data: Bytes::copy_from_slice(&buf[..n]),
                        })
                        .is_err()
                    {
                        break;
                    }
                }
                Err(_) => {
                    let _ = cmd_tx_up.send(MuxCmd::LocalRst { stream_id, code: 1 });
                    break;
                }
            }
        }
    });

    let cmd_tx_down = cmd_tx.clone();
    let downlink = tokio::spawn(async move {
        while let Some(msg) = downlink_rx.recv().await {
            match msg {
                DownlinkMsg::Data(data) => {
                    let len = data.len() as u32;
                    if wr.write_all(&data).await.is_err() {
                        let _ = cmd_tx_down.send(MuxCmd::LocalRst { stream_id, code: 1 });
                        break;
                    }
                    let _ = cmd_tx_down.send(MuxCmd::LocalConsumed {
                        stream_id,
                        bytes: len,
                    });
                }
                DownlinkMsg::Fin => {
                    let _ = wr.shutdown().await;
                    break;
                }
                DownlinkMsg::Rst(_) => {
                    break;
                }
            }
        }
    });

    let _ = tokio::join!(uplink, downlink);
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn run_mock_agent(
        mut in_rx: mpsc::UnboundedReceiver<Vec<u8>>,
        out_tx: mpsc::UnboundedSender<Vec<u8>>,
        deny_port: Option<u16>,
    ) {
        let mut session = TunnelSession::new(Role::Agent, 42, SessionConfig::default(), Instant::now());
        let mut writers: HashMap<u32, mpsc::Sender<Bytes>> = HashMap::new();
        let (agent_ev_tx, mut agent_ev_rx) = mpsc::unbounded_channel::<(u32, Option<Bytes>)>();

        loop {
            tokio::select! {
                Some(bytes) = in_rx.recv() => {
                    let events = session.on_channel_bytes(&bytes, Instant::now());
                    for ev in events {
                        match ev {
                            SessionEvent::OpenRequested { stream_id, target, port } => {
                                let addr_str = match &target {
                                    TargetAddr::Ipv4(ip) => format!("{ip}:{port}"),
                                    TargetAddr::Ipv6(ip) => format!("[{ip}]:{port}"),
                                    TargetAddr::Domain(h) => format!("{h}:{port}"),
                                };
                                if deny_port == Some(port) {
                                    session.reject_stream(stream_id, OpenErrorCode::PolicyDenied, "denied");
                                    continue;
                                }
                                match TcpStream::connect(&addr_str).await {
                                    Ok(stream) => {
                                        session.accept_stream(stream_id);
                                        let (mut rd, mut wr) = stream.into_split();
                                        let (w_tx, mut w_rx) = mpsc::channel::<Bytes>(64);
                                        writers.insert(stream_id, w_tx);
                                        tokio::spawn(async move {
                                            while let Some(d) = w_rx.recv().await {
                                                if wr.write_all(&d).await.is_err() { break; }
                                            }
                                            let _ = wr.shutdown().await;
                                        });
                                        let ev_tx = agent_ev_tx.clone();
                                        tokio::spawn(async move {
                                            let mut buf = vec![0u8; 8192];
                                            loop {
                                                match rd.read(&mut buf).await {
                                                    Ok(0) | Err(_) => {
                                                        let _ = ev_tx.send((stream_id, None));
                                                        break;
                                                    }
                                                    Ok(n) => {
                                                        let _ = ev_tx.send((stream_id, Some(Bytes::copy_from_slice(&buf[..n]))));
                                                    }
                                                }
                                            }
                                        });
                                    }
                                    Err(_) => {
                                        session.reject_stream(stream_id, OpenErrorCode::ConnectRefused, "refused");
                                    }
                                }
                            }
                            SessionEvent::StreamData { stream_id, data } => {
                                let len = data.len() as u32;
                                if let Some(w) = writers.get(&stream_id) {
                                    let _ = w.send(data).await;
                                }
                                session.notify_consumed(stream_id, len);
                            }
                            SessionEvent::StreamFin { stream_id } | SessionEvent::StreamReset { stream_id, .. } => {
                                writers.remove(&stream_id);
                            }
                            _ => {}
                        }
                    }
                    let _ = flush_session(&mut session, &out_tx);
                }
                Some((sid, maybe_data)) = agent_ev_rx.recv() => {
                    match maybe_data {
                        Some(data) => {
                            let _ = session.send_data(sid, data);
                        }
                        None => {
                            session.send_fin(sid);
                        }
                    }
                    let _ = flush_session(&mut session, &out_tx);
                }
                else => break,
            }
        }
    }

    async fn start_echo_server() -> (u16, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 16384];
                    loop {
                        match s.read(&mut buf).await {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                if s.write_all(&buf[..n]).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                });
            }
        });
        (port, handle)
    }

    #[tokio::test]
    async fn tcp_forward_and_socks5_end_to_end_with_dynamic_rule_update() {
        let (echo_port, echo_task) = start_echo_server().await;

        let tcp_bind_port = {
            let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
            l.local_addr().unwrap().port()
        };
        let socks_bind_port = {
            let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
            l.local_addr().unwrap().port()
        };

        let (c2a_tx, c2a_rx) = mpsc::unbounded_channel();
        let (a2c_tx, a2c_rx) = mpsc::unbounded_channel();
        let agent_task = tokio::spawn(run_mock_agent(c2a_rx, a2c_tx, Some(9999)));

        let tcp_rule =
            ForwardRule::new_tcp("Echo", "127.0.0.1", tcp_bind_port, "127.0.0.1", echo_port);
        let socks_rule = ForwardRule::new_socks5("Socks", "127.0.0.1", socks_bind_port);

        let (tel_tx, tel_rx) = watch::channel(EngineTelemetrySnapshot::default());
        let (ctrl_tx, ctrl_rx) = oneshot::channel();

        let engine_task = tokio::spawn(run_tunnel_engine(
            vec![tcp_rule.clone()],
            SessionConfig::default(),
            a2c_rx,
            c2a_tx,
            tel_tx,
            Some(ctrl_tx),
        ));

        let control = ctrl_rx.await.unwrap();
        tokio::time::sleep(Duration::from_millis(80)).await;

        // 1. Test TCP port forwarding (50 KiB payload > 1 chunk)
        let mut client = TcpStream::connect(("127.0.0.1", tcp_bind_port))
            .await
            .unwrap();
        let payload: Vec<u8> = (0..50_000).map(|i| (i % 251) as u8).collect();
        client.write_all(&payload).await.unwrap();
        let mut echoed = vec![0u8; payload.len()];
        client.read_exact(&mut echoed).await.unwrap();
        assert_eq!(echoed, payload);
        drop(client);

        // 2. Dynamically add SOCKS5 rule at runtime without restarting engine
        control.update_rules(vec![tcp_rule, socks_rule]);
        tokio::time::sleep(Duration::from_millis(80)).await;

        // 3. Test SOCKS5 CONNECT to echo server via IPv4
        let mut s = TcpStream::connect(("127.0.0.1", socks_bind_port))
            .await
            .unwrap();
        s.write_all(&[0x05, 0x01, 0x00]).await.unwrap();
        let mut greet = [0u8; 2];
        s.read_exact(&mut greet).await.unwrap();
        assert_eq!(greet, [0x05, 0x00]);

        let port_be = echo_port.to_be_bytes();
        s.write_all(&[0x05, 0x01, 0x00, 0x01, 127, 0, 0, 1, port_be[0], port_be[1]])
            .await
            .unwrap();
        let mut rep = [0u8; 10];
        s.read_exact(&mut rep).await.unwrap();
        assert_eq!(rep[1], 0x00);

        s.write_all(b"hello socks5").await.unwrap();
        let mut buf = [0u8; 12];
        s.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"hello socks5");
        drop(s);

        // 4. Test SOCKS5 policy-denied reply (REP=0x02)
        let mut s2 = TcpStream::connect(("127.0.0.1", socks_bind_port))
            .await
            .unwrap();
        s2.write_all(&[0x05, 0x01, 0x00]).await.unwrap();
        let mut g2 = [0u8; 2];
        s2.read_exact(&mut g2).await.unwrap();
        let denied_be = 9999u16.to_be_bytes();
        s2.write_all(&[
            0x05,
            0x01,
            0x00,
            0x01,
            127,
            0,
            0,
            1,
            denied_be[0],
            denied_be[1],
        ])
        .await
        .unwrap();
        let mut rep2 = [0u8; 10];
        s2.read_exact(&mut rep2).await.unwrap();
        assert_eq!(rep2[1], 0x02);

        let snap = tel_rx.borrow().clone();
        assert!(snap.total_bytes_tx >= 50_012);
        assert!(snap.total_bytes_rx >= 50_012);

        control.shutdown();
        let _ = engine_task.await;
        agent_task.abort();
        echo_task.abort();
    }

    struct LogoffRig {
        control: EngineControl,
        telemetry: watch::Receiver<EngineTelemetrySnapshot>,
        to_engine: mpsc::UnboundedSender<Vec<u8>>,
        from_engine: mpsc::UnboundedReceiver<Vec<u8>>,
    }

    impl LogoffRig {
        /// Engine connected to a hand-driven agent that announces `capabilities`.
        async fn start(capabilities: u32) -> Self {
            let (to_engine, svc_in) = mpsc::unbounded_channel();
            let (svc_out, from_engine) = mpsc::unbounded_channel();
            let (tel_tx, telemetry) = watch::channel(EngineTelemetrySnapshot::default());
            let (ctrl_tx, ctrl_rx) = oneshot::channel();
            tokio::spawn(run_tunnel_engine(
                vec![],
                SessionConfig::default(),
                svc_in,
                svc_out,
                tel_tx,
                Some(ctrl_tx),
            ));
            let control = ctrl_rx.await.unwrap();
            let rig = Self { control, telemetry, to_engine, from_engine };
            rig.send(proto::Frame::Hello {
                generation_id: 7,
                initial_window: 65_536,
                capabilities,
            });
            rig
        }

        fn send(&self, frame: proto::Frame) {
            self.to_engine.send(frame.encode_to_bytes().unwrap().to_vec()).unwrap();
        }

        async fn wait_status(&mut self, want: LogoffStatus) {
            tokio::time::timeout(
                Duration::from_secs(60),
                self.telemetry.wait_for(|s| s.logoff == want),
            )
            .await
            .unwrap_or_else(|_| panic!("status never became {want:?}"))
            .unwrap();
        }

        fn sent_logoff(&mut self) -> bool {
            let mut decoder = proto::FrameDecoder::new();
            while let Ok(bytes) = self.from_engine.try_recv() {
                decoder.push(&bytes);
            }
            let mut found = false;
            while let Some(frame) = decoder.decode_next().unwrap() {
                found |= frame == proto::Frame::Logoff;
            }
            found
        }
    }

    #[tokio::test(start_paused = true)]
    async fn logoff_accepted_stays_pending_then_times_out_and_can_be_retried() {
        let mut rig = LogoffRig::start(proto::CAP_LOGOFF).await;
        rig.wait_status(LogoffStatus::Available).await;
        rig.control.request_logoff();
        rig.wait_status(LogoffStatus::Pending).await;
        assert!(rig.sent_logoff());

        rig.send(proto::Frame::LogoffResult { result: Ok(()) });
        tokio::time::sleep(Duration::from_secs(25)).await;
        assert_eq!(rig.telemetry.borrow().logoff, LogoffStatus::Pending);
        assert_eq!(rig.control.logoff_intent(), LogoffIntent::Pending);

        rig.wait_status(LogoffStatus::TimedOut).await;
        assert_eq!(rig.control.logoff_intent(), LogoffIntent::TimedOut);

        rig.control.request_logoff();
        rig.wait_status(LogoffStatus::Pending).await;
        assert_eq!(rig.control.logoff_intent(), LogoffIntent::Pending);
    }

    #[tokio::test(start_paused = true)]
    async fn logoff_refusal_clears_the_intent() {
        let mut rig = LogoffRig::start(proto::CAP_LOGOFF).await;
        rig.wait_status(LogoffStatus::Available).await;
        rig.control.request_logoff();
        rig.wait_status(LogoffStatus::Pending).await;
        rig.send(proto::Frame::LogoffResult { result: Err("denied".into()) });
        rig.wait_status(LogoffStatus::Failed { reason: "denied".into() }).await;
        assert_eq!(rig.control.logoff_intent(), LogoffIntent::None);
    }

    #[tokio::test(start_paused = true)]
    async fn logoff_is_never_sent_to_an_agent_without_support() {
        let mut rig = LogoffRig::start(0).await;
        rig.wait_status(LogoffStatus::Unsupported).await;
        rig.control.request_logoff();
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(!rig.sent_logoff());
        assert_eq!(rig.control.logoff_intent(), LogoffIntent::None);
    }

    #[tokio::test]
    async fn edited_rule_rebinds_same_port() {
        let probe = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let bind_port = probe.local_addr().unwrap().port();
        drop(probe);

        let rule = ForwardRule::new_tcp("before", "127.0.0.1", bind_port, "10.0.0.1", 80);
        let mut edited = rule.clone();
        edited.name = "after".into();
        let (cmd_tx, _cmd_rx) = mpsc::unbounded_channel::<MuxCmd>();
        let mut active = HashMap::new();
        let mut stats = HashMap::new();

        reconcile_listeners(&[rule], &mut active, &mut stats, &cmd_tx).await;
        assert!(stats[&edited.id].listening);

        reconcile_listeners(&[edited.clone()], &mut active, &mut stats, &cmd_tx).await;
        let st = &stats[&edited.id];
        assert!(st.listening, "edited rule must rebind: {:?}", st.last_error);
        assert_eq!(active[&edited.id].rule.name, "after");
        cleanup_listeners(&mut active).await;
    }

    #[tokio::test]
    async fn aborted_engine_releases_listener_ports_for_reconnect() {
        let probe = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let bind_port = probe.local_addr().unwrap().port();
        drop(probe);

        let rule = ForwardRule::new_tcp("rebind-test", "127.0.0.1", bind_port, "10.0.0.1", 80);
        let (_svc_in_tx, svc_in_rx) = mpsc::unbounded_channel::<Vec<u8>>();
        let (svc_out_tx, _svc_out_rx) = mpsc::unbounded_channel::<Vec<u8>>();
        let (tel_tx, _tel_rx) = watch::channel(EngineTelemetrySnapshot::default());

        let engine_task = tokio::spawn(run_tunnel_engine(
            vec![rule],
            SessionConfig::default(),
            svc_in_rx,
            svc_out_tx,
            tel_tx,
            None,
        ));

        // Wait until listener binds
        let mut bound = false;
        for _ in 0..20 {
            if TcpListener::bind(("127.0.0.1", bind_port)).await.is_err() {
                bound = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(bound, "engine should have bound test listener port");

        // Abort abruptly (same path as RDP disconnect/reconnect in rdp.rs) and ensure port is freed
        engine_task.abort();
        let _ = engine_task.await;
        tokio::time::sleep(Duration::from_millis(25)).await;

        TcpListener::bind(("127.0.0.1", bind_port))
            .await
            .expect("aborted engine must release its local TCP listener port immediately");
    }
}
