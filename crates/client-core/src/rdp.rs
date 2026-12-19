use ironrdp_connector::connection_activation::ConnectionActivationFactory;
use tokio::io::{AsyncRead, AsyncWrite};
use ironrdp_connector::{
    AudioPlaybackMode, ClientConnector, Config, Credentials, DesktopSize, ServerName,
};
use ironrdp_core::WriteBuf;
use ironrdp_graphics::image_processing::PixelFormat;
use ironrdp_pdu::gcc;
use ironrdp_pdu::rdp::capability_sets::{MajorPlatformType, RailSupportLevel};
use ironrdp_pdu::rdp::client_info::{PerformanceFlags, TimezoneInfo};
use ironrdp_session::image::DecodedImage;
use ironrdp_session::{ActiveStage, ActiveStageBuilder, ActiveStageOutput, GracefulDisconnectReason};
use ironrdp_svc::SvcMessage;
use ironrdp_tokio::{
    FramedWrite as _, TokioFramed, connect_begin, connect_finalize, mark_as_upgraded,
    single_sequence_step,
};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot, watch};
use tracing::{debug, info, warn};

use crate::config::{ForwardRule, TlsPolicy};
use crate::proxy::{EngineControl, EngineTelemetrySnapshot, run_tunnel_engine};
use crate::state::{DisconnectReason, classify_disconnect_description};
use crate::svc::RdpTunSvc;
use crate::tls::{TlsUpgradeError, upgrade_rdp_tls};

#[derive(Debug, Clone)]
pub struct RdpSessionParams {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub domain: Option<String>,
    pub tls_policy: TlsPolicy,
    pub pinned_cert_sha256: Option<String>,
    pub rules: Vec<ForwardRule>,
}

/// Minimal `NetworkClient` implementation for CredSSP/NLA (NTLM does not require KDC HTTP requests;
/// if a server demands Kerberos KDC proxy, we return a clear error).
struct NoopNetworkClient;

impl ironrdp_tokio::NetworkClient for NoopNetworkClient {
    async fn send(
        &mut self,
        _network_request: &ironrdp_connector::sspi::generator::NetworkRequest,
    ) -> ironrdp_connector::ConnectorResult<Vec<u8>> {
        Err(ironrdp_connector::general_err!(
            "Kerberos KDC network requests are not supported; use NTLM credentials"
        ))
    }
}

fn build_headless_config(params: &RdpSessionParams) -> Config {
    #[allow(deprecated)]
    Config {
        desktop_size: DesktopSize {
            width: 640,
            height: 480,
        },
        monitor_layout: None,
        desktop_scale_factor: 100,
        desktop_physical_size: None,
        desktop_orientation: None,
        device_scale_factor: None,
        monitor_extended_layout: None,
        relative_mouse_input: false,
        enable_tls: true,
        enable_credssp: true,
        enable_standard_rdp_security: false,
        credentials: Credentials::UsernamePassword {
            username: params.username.clone(),
            password: params.password.clone(),
        },
        domain: params.domain.clone(),
        client_build: 0,
        client_name: "rdp-tunnel".to_string(),
        keyboard_type: gcc::KeyboardType::IBM_ENHANCED,
        keyboard_subtype: 0,
        keyboard_functional_keys_count: 12,
        keyboard_layout: 0x0409,
        connection_type: gcc::ConnectionType::Lan,
        ime_file_name: String::new(),
        bitmap: None,
        dig_product_id: String::new(),
        client_dir: "C:\\Windows\\System32\\mstscax.dll".to_string(),
        alternate_shell: String::new(),
        work_dir: String::new(),
        remote_application_mode: false,
        rail_support_level: RailSupportLevel::empty(),
        platform: default_platform(),
        hardware_id: None,
        request_data: None,
        autologon: true,
        enable_audio_playback: false,
        enable_audio_capture: false,
        audio_playback_mode: Some(AudioPlaybackMode::Disabled),
        performance_flags: PerformanceFlags::DISABLE_WALLPAPER
            | PerformanceFlags::DISABLE_FULLWINDOWDRAG
            | PerformanceFlags::DISABLE_MENUANIMATIONS
            | PerformanceFlags::DISABLE_THEMING,
        license_cache: None,
        timezone_info: TimezoneInfo::default(),
        compression_type: None,
        enable_server_pointer: false,
        pointer_software_rendering: false,
        multitransport_flags: None,
        support_dyn_vc_gfx_protocol: false,
        rdp_version: gcc::RdpVersion::V10_12,
    }
}

fn default_platform() -> MajorPlatformType {
    #[cfg(target_os = "macos")]
    {
        MajorPlatformType::MACINTOSH
    }
    #[cfg(target_os = "windows")]
    {
        MajorPlatformType::WINDOWS
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        MajorPlatformType::UNIX
    }
}

/// Run a single headless IronRDP session with the `rdptun` Static Virtual Channel and local proxy engine.
///
/// Signals `connected_tx` once RDP activation + `SuppressOutputPdu` complete.
/// Returns the classified `DisconnectReason` when the session ends (or `UserStopped` on `stop_rx`).
pub async fn run_rdp_session(
    params: RdpSessionParams,
    mut stop_rx: watch::Receiver<bool>,
    connected_tx: Option<oneshot::Sender<String>>,
    telemetry_tx: watch::Sender<EngineTelemetrySnapshot>,
    control_tx: Option<oneshot::Sender<EngineControl>>,
) -> DisconnectReason {
    let endpoint = format!("{}:{}", params.host, params.port);
    let tcp_stream = match tokio::time::timeout(
        Duration::from_secs(15),
        TcpStream::connect(&endpoint),
    )
    .await
    {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => {
            warn!(%endpoint, %err, "TCP connect to RDP host failed");
            return DisconnectReason::NetworkDrop;
        }
        Err(_) => {
            warn!(%endpoint, "TCP connect to RDP host timed out");
            return DisconnectReason::NetworkDrop;
        }
    };
    let _ = tcp_stream.set_nodelay(true);
    let local_addr = tcp_stream
        .local_addr()
        .unwrap_or_else(|_| "127.0.0.1:0".parse().unwrap());

    let (svc_in_tx, svc_in_rx) = mpsc::unbounded_channel::<Vec<u8>>();
    let (svc_out_tx, mut svc_out_rx) = mpsc::unbounded_channel::<Vec<u8>>();

    let config = build_headless_config(&params);
    let mut connector =
        ClientConnector::new(config, local_addr).with_static_channel(RdpTunSvc::new(svc_in_tx));

    let mut framed = TokioFramed::new(tcp_stream);
    let should_upgrade = match connect_begin(&mut framed, &mut connector).await {
        Ok(su) => su,
        Err(err) => {
            warn!(%endpoint, %err, "RDP connect_begin failed");
            return classify_disconnect_description(&err.to_string());
        }
    };

    let (tcp_inner, leftover) = framed.into_inner();
    let tls_output = match upgrade_rdp_tls(
        tcp_inner,
        &params.host,
        &endpoint,
        params.tls_policy,
        params.pinned_cert_sha256.as_deref(),
    )
    .await
    {
        Ok(out) => out,
        Err(TlsUpgradeError::UntrustedCertificate {
            endpoint,
            sha256,
            detail,
        }) => {
            return DisconnectReason::CertUntrusted {
                endpoint,
                sha256,
                detail,
            };
        }
        Err(err) => {
            warn!(%endpoint, %err, "RDP TLS upgrade failed");
            return classify_disconnect_description(&err.to_string());
        }
    };

    let upgraded = mark_as_upgraded(should_upgrade, &mut connector);
    let mut tls_framed = TokioFramed::new_with_leftover(tls_output.stream, leftover);
    let mut network_client = NoopNetworkClient;
    let server_name = ServerName::new(params.host.clone());

    let outcome = match connect_finalize(
        upgraded,
        connector,
        &mut tls_framed,
        &mut network_client,
        server_name,
        tls_output.server_public_key,
        None,
    )
    .await
    {
        Ok(o) => o,
        Err(err) => {
            let msg = err.to_string();
            warn!(%endpoint, %msg, "RDP connect_finalize failed");
            return classify_disconnect_description(&msg);
        }
    };

    let conn_result = match outcome.into_connected() {
        Ok(r) => r,
        Err(err) => {
            warn!(%endpoint, %err, "RDP connection redirected or incomplete");
            return DisconnectReason::Other(err.to_string());
        }
    };

    let channel_name = RdpTunSvc::channel_name_static();
    let rdptun_joined = conn_result
        .static_channels
        .get_channel_id_by_channel_name(&channel_name)
        .is_some();
    if !rdptun_joined {
        warn!(%endpoint, "server did not join rdptun static virtual channel");
    } else {
        info!(%endpoint, "headless RDP session established with rdptun SVC joined");
    }

    let mut activation_factory = conn_result.activation_factory;
    let mut active_stage = ActiveStageBuilder {
        static_channels: conn_result.static_channels,
        user_channel_id: conn_result.user_channel_id,
        io_channel_id: conn_result.io_channel_id,
        message_channel_id: conn_result.message_channel_id,
        share_id: conn_result.share_id,
        compression_type: conn_result.compression_type,
        enable_server_pointer: false,
        pointer_software_rendering: false,
    }
    .build();

    let mut image = DecodedImage::new(
        PixelFormat::RgbA32,
        conn_result.desktop_size.width,
        conn_result.desktop_size.height,
    );

    // Immediately suppress server graphical rendering (headless tunnel mode)
    if let Ok(suppress_frame) = active_stage.encode_suppress_output(None) {
        if let Err(err) = tls_framed.write_all(&suppress_frame).await {
            warn!(%endpoint, %err, "failed to send SuppressOutputPdu");
            return DisconnectReason::NetworkDrop;
        }
    }

    if let Some(tx) = connected_tx {
        let _ = tx.send(tls_output.cert_sha256);
    }

    // Spawn transport-agnostic tunnel engine (proto mux + TCP/SOCKS5 listeners)
    let engine_rules = params.rules.clone();
    let engine_task = tokio::spawn(async move {
        run_tunnel_engine(
            engine_rules,
            proto::SessionConfig::default(),
            svc_in_rx,
            svc_out_tx,
            telemetry_tx,
            control_tx,
        )
        .await
    });

    let disconnect_reason = loop {
        tokio::select! {
            _ = stop_rx.changed() => {
                if *stop_rx.borrow() {
                    if let Ok(outputs) = active_stage.graceful_shutdown() {
                        for out in outputs {
                            if let ActiveStageOutput::ResponseFrame(frame) = out {
                                let _ = tls_framed.write_all(&frame).await;
                            }
                        }
                    }
                    break DisconnectReason::UserStopped;
                }
            }
            maybe_out = svc_out_rx.recv() => {
                let Some(payload) = maybe_out else {
                    // Tunnel engine exited (likely heartbeat timeout)
                    break DisconnectReason::HeartbeatTimeout;
                };
                match active_stage.process_svc_messages_by_name(&channel_name, vec![SvcMessage::from(payload)]) {
                    Ok(wire) if !wire.is_empty() => {
                        if let Err(err) = tls_framed.write_all(&wire).await {
                            warn!(%endpoint, %err, "failed to write SVC frame to RDP socket");
                            break DisconnectReason::NetworkDrop;
                        }
                    }
                    Ok(_) => {}
                    Err(err) => {
                        warn!(%endpoint, %err, "failed to encode rdptun SVC message");
                        break DisconnectReason::Other(err.to_string());
                    }
                }
            }
            pdu_res = tls_framed.read_pdu() => {
                match pdu_res {
                    Ok((action, payload)) => {
                        match active_stage.process(&mut image, action, &payload, None) {
                            Ok(outputs) => {
                                let mut terminate_reason = None;
                                let mut need_reactivate = false;
                                for out in outputs {
                                    match out {
                                        ActiveStageOutput::ResponseFrame(frame) if !frame.is_empty() => {
                                            if let Err(err) = tls_framed.write_all(&frame).await {
                                                warn!(%endpoint, %err, "failed writing RDP response frame");
                                                terminate_reason = Some(DisconnectReason::NetworkDrop);
                                                break;
                                            }
                                        }
                                        ActiveStageOutput::Terminate(reason) => {
                                            info!(%endpoint, reason = %reason, "RDP session terminated by server");
                                            terminate_reason = Some(match reason {
                                                GracefulDisconnectReason::UserInitiated => DisconnectReason::UserStopped,
                                                GracefulDisconnectReason::ServerInitiated => DisconnectReason::AdminDisconnect,
                                                GracefulDisconnectReason::Other(desc) => classify_disconnect_description(&desc),
                                            });
                                            break;
                                        }
                                        ActiveStageOutput::DeactivateAll => {
                                            need_reactivate = true;
                                        }
                                        ActiveStageOutput::SessionId(sid) => {
                                            debug!(%endpoint, session_id = sid, "RDP logon session ID reported");
                                        }
                                        _ => {}
                                    }
                                }
                                if let Some(reason) = terminate_reason {
                                    break reason;
                                }
                                if need_reactivate {
                                    if let Err(reason) = handle_reactivation(
                                        &mut tls_framed,
                                        &mut active_stage,
                                        &mut activation_factory,
                                    ).await {
                                        break reason;
                                    }
                                }
                            }
                            Err(err) => {
                                warn!(%endpoint, %err, "ActiveStage process error");
                                break classify_disconnect_description(&err.to_string());
                            }
                        }
                    }
                    Err(err) => {
                        warn!(%endpoint, %err, "RDP socket read error");
                        break classify_disconnect_description(&err.to_string());
                    }
                }
            }
        }
    };

    engine_task.abort();
    let _ = engine_task.await;
    disconnect_reason
}

async fn handle_reactivation<S>(
    framed: &mut TokioFramed<S>,
    active_stage: &mut ActiveStage,
    factory: &mut ConnectionActivationFactory,
) -> Result<(), DisconnectReason>
where
    S: AsyncRead + AsyncWrite + Send + Sync + Unpin + 'static,
{
    let mut seq = factory.create();
    let mut buf = WriteBuf::new();
    while !ironrdp_connector::State::is_terminal(ironrdp_connector::Sequence::state(&seq)) {
        single_sequence_step(framed, &mut seq, &mut buf)
            .await
            .map_err(|e| classify_disconnect_description(&e.to_string()))?;
    }
    if let ironrdp_connector::connection_activation::ConnectionActivationState::Finalized {
        share_id,
        static_channel_chunk_size,
        ..
    } = seq.connection_activation_state()
    {
        active_stage.reactivate(
            factory.io_channel_id(),
            factory.user_channel_id(),
            share_id,
            false,
            false,
            static_channel_chunk_size,
        );
        if let Ok(suppress) = active_stage.encode_suppress_output(None) {
            let _ = framed.write_all(&suppress).await;
        }
    }
    Ok(())
}
