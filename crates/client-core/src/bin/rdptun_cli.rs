use client_core::config::{ForwardRule, TlsPolicy};
use client_core::proxy::EngineTelemetrySnapshot;
use client_core::rdp::{RdpSessionParams, run_rdp_session};
use std::env;
use tokio::sync::{oneshot, watch};
use tracing::info;

fn print_usage() {
    eprintln!(
        "Usage: rdptun-cli --host <IP/DNS> [--port 3389] --user <USER> [--password <PW> | env RDPTUN_PASSWORD] \
[--domain <DOM>] [--tls strict|tofu|insecure] [--pin <SHA256>] \
[--forward 127.0.0.1:2222=10.0.0.2:22 ...] [--socks5 127.0.0.1:1080]"
    );
}

fn parse_forward(spec: &str) -> Result<ForwardRule, String> {
    let (left, right) = spec
        .split_once('=')
        .ok_or_else(|| format!("expected local_ip:port=remote_host:port, got '{spec}'"))?;
    let (bind_addr, bind_port) = split_host_port(left)?;
    let (target_host, target_port) = split_host_port(right)?;
    Ok(ForwardRule::new_tcp(
        spec,
        bind_addr,
        bind_port,
        target_host,
        target_port,
    ))
}

fn split_host_port(s: &str) -> Result<(String, u16), String> {
    let (host, port_str) = s
        .rsplit_once(':')
        .ok_or_else(|| format!("missing :port in '{s}'"))?;
    let port: u16 = port_str
        .parse()
        .map_err(|_| format!("invalid port '{port_str}'"))?;
    Ok((host.trim_matches(|c| c == '[' || c == ']').to_string(), port))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        print_usage();
        return;
    }

    let mut host = String::new();
    let mut port: u16 = 3389;
    let mut username = String::new();
    let mut password = env::var("RDPTUN_PASSWORD").unwrap_or_default();
    let mut domain: Option<String> = None;
    let mut tls_policy = TlsPolicy::Tofu;
    let mut pinned: Option<String> = None;
    let mut rules: Vec<ForwardRule> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let next = |idx: &mut usize| -> String {
            *idx += 1;
            args.get(*idx).cloned().unwrap_or_default()
        };
        match args[i].as_str() {
            "--host" => host = next(&mut i),
            "--port" => port = next(&mut i).parse().unwrap_or(3389),
            "--user" => username = next(&mut i),
            "--password" => password = next(&mut i),
            "--domain" => domain = Some(next(&mut i)),
            "--tls" => {
                tls_policy = match next(&mut i).as_str() {
                    "strict" => TlsPolicy::Strict,
                    "insecure" => TlsPolicy::Insecure,
                    _ => TlsPolicy::Tofu,
                };
            }
            "--pin" => pinned = Some(next(&mut i)),
            "--forward" => match parse_forward(&next(&mut i)) {
                Ok(r) => rules.push(r),
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(2);
                }
            },
            "--socks5" => match split_host_port(&next(&mut i)) {
                Ok((addr, p)) => rules.push(ForwardRule::new_socks5("cli-socks5", addr, p)),
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(2);
                }
            },
            other => {
                eprintln!("Unknown argument: {other}");
                print_usage();
                std::process::exit(2);
            }
        }
        i += 1;
    }

    if host.is_empty() || username.is_empty() {
        eprintln!("Error: --host and --user are required");
        print_usage();
        std::process::exit(2);
    }

    let (stop_tx, stop_rx) = watch::channel(false);
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            info!("Ctrl-C received; shutting down headless RDP session");
            let _ = stop_tx.send(true);
        }
    });

    let (conn_tx, conn_rx) = oneshot::channel();
    tokio::spawn(async move {
        if let Ok(fp) = conn_rx.await {
            info!(sha256 = %fp, "Headless RDP connected and SuppressOutputPdu sent");
        }
    });

    let (tel_tx, mut tel_rx) = watch::channel(EngineTelemetrySnapshot::default());
    tokio::spawn(async move {
        while tel_rx.changed().await.is_ok() {
            let snap = tel_rx.borrow().clone();
            if let Some(rtt) = snap.rtt_ms {
                info!(
                    rtt_ms = rtt,
                    streams = snap.active_streams,
                    tx = snap.total_bytes_tx,
                    rx = snap.total_bytes_rx,
                    gen = ?snap.remote_generation,
                    "rdptun telemetry"
                );
            }
        }
    });

    let reason = run_rdp_session(
        RdpSessionParams {
            host,
            port,
            username,
            password,
            domain,
            tls_policy,
            pinned_cert_sha256: pinned,
            rules,
        },
        stop_rx,
        Some(conn_tx),
        tel_tx,
        None,
    )
    .await;

    info!(?reason, "rdptun-cli exited");
}
