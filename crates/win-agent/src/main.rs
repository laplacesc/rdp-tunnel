#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod i18n;
mod mux;
mod policy;
mod tray;
mod wts;

use arc_swap::ArcSwap;
use proto::SessionConfig;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;
use tracing::{error, info, warn};
use tracing_subscriber::fmt::MakeWriter;

const MAX_STARTUP_LOG_BYTES: u64 = 5 * 1024 * 1024;

#[cfg(windows)]
fn attach_parent_console() {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}

fn print_help() {
    println!(
        "rdp-tunnel win-agent (rdptun Windows session agent)\n\n\
         USAGE:\n\
           win-agent [OPTIONS]\n\n\
         OPTIONS:\n\
           --config <PATH>       Path to agent.toml (default: %APPDATA%\\rdp-tunnel\\agent.toml)\n\
           --log-file <PATH>     Path to log file (default: %APPDATA%\\rdp-tunnel\\win-agent.log)\n\
           --tray                Enable system tray icon (default; kept for compatibility)\n\
           --no-tray             Disable system tray icon and echo logs to stderr\n\
           --install-autostart   Register HKCU\\...\\Run autorun entry for current executable\n\
           --remove-autostart    Remove HKCU\\...\\Run autorun entry\n\
           --channel <NAME>      Override virtual channel name (default: rdptun)\n\
           --help                Show this message"
    );
}

#[derive(Clone)]
struct AgentLogMakeWriter {
    file: Option<Arc<Mutex<File>>>,
    tee_stderr: bool,
}

struct AgentLogWriter {
    file: Option<Arc<Mutex<File>>>,
    tee_stderr: bool,
}

impl Write for AgentLogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(f) = &self.file {
            if let Ok(mut guard) = f.lock() {
                let _ = guard.write_all(buf);
            }
        }
        if self.tee_stderr {
            let _ = io::stderr().write_all(buf);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(f) = &self.file {
            if let Ok(mut guard) = f.lock() {
                let _ = guard.flush();
            }
        }
        if self.tee_stderr {
            let _ = io::stderr().flush();
        }
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for AgentLogMakeWriter {
    type Writer = AgentLogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        AgentLogWriter {
            file: self.file.clone(),
            tee_stderr: self.tee_stderr,
        }
    }
}

fn open_log_file(path: &Path) -> Option<Arc<Mutex<File>>> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    let truncate = std::fs::metadata(path)
        .map(|m| m.len() > MAX_STARTUP_LOG_BYTES)
        .unwrap_or(false);
    let mut opts = OpenOptions::new();
    opts.create(true).write(true);
    if truncate {
        opts.truncate(true);
    } else {
        opts.append(true);
    }
    opts.open(path).ok().map(|f| Arc::new(Mutex::new(f)))
}

fn init_logging(log_path: &Path, default_level: &str, tee_stderr: bool) {
    let file = open_log_file(log_path);
    let writer = AgentLogMakeWriter {
        file,
        tee_stderr: tee_stderr || cfg!(not(windows)),
    };
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_level));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(writer)
        .init();
}

#[tokio::main]
async fn main() {
    let mut config_path: Option<PathBuf> = None;
    let mut log_file_path: Option<PathBuf> = None;
    let mut channel_override: Option<String> = None;
    let mut enable_tray = true;
    let mut install_autostart = false;
    let mut remove_autostart = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => config_path = args.next().map(PathBuf::from),
            "--log-file" => log_file_path = args.next().map(PathBuf::from),
            "--channel" => channel_override = args.next(),
            "--tray" => enable_tray = true,
            "--no-tray" => enable_tray = false,
            "--install-autostart" => install_autostart = true,
            "--remove-autostart" => remove_autostart = true,
            "--help" | "-h" => {
                attach_parent_console();
                print_help();
                return;
            }
            other => {
                attach_parent_console();
                eprintln!("Unknown argument: {other}");
                print_help();
                std::process::exit(2);
            }
        }
    }

    if install_autostart || remove_autostart {
        attach_parent_console();
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "win-agent.exe".to_string());
        match wts::set_hkcu_autorun(install_autostart, &exe) {
            Ok(()) => {
                println!(
                    "{} HKCU Run autostart for {exe}",
                    if install_autostart { "Installed" } else { "Removed" }
                );
                return;
            }
            Err(e) => {
                eprintln!("Autostart operation failed: {e}");
                std::process::exit(1);
            }
        }
    }

    if !enable_tray {
        attach_parent_console();
    }

    let cfg_path = config_path.unwrap_or_else(policy::default_config_path);
    let log_path = log_file_path.unwrap_or_else(policy::default_log_path);

    let (agent_cfg, compiled_policy) = match policy::load_agent_config(&cfg_path) {
        Ok(v) => v,
        Err(e) => {
            init_logging(&log_path, "info", !enable_tray);
            error!(config = %cfg_path.display(), error = %e, "failed to load agent config");
            std::process::exit(1);
        }
    };

    init_logging(&log_path, &agent_cfg.log_level, !enable_tray);

    let _instance_guard = match wts::acquire_single_instance() {
        Ok(g) => g,
        Err(e) => {
            error!("{e}");
            std::process::exit(1);
        }
    };

    let channel_name = channel_override.unwrap_or(agent_cfg.channel_name.clone());
    let policy_slot = Arc::new(ArcSwap::from_pointee(compiled_policy));
    let status = Arc::new(tray::AgentStatus::new());
    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

    let _watcher = policy::spawn_policy_watcher(
        cfg_path.clone(),
        policy_slot.clone(),
        shutdown_rx.clone(),
    );

    let (mut tray_handle, mut tray_reconnect_rx, mut tray_shutdown_rx) = if enable_tray {
        let ts = tray::spawn_tray_and_session_listener(tray::TrayConfig {
            config_path: cfg_path.clone(),
            log_path: log_path.clone(),
            status: Arc::clone(&status),
        });
        (Some(ts.handle), Some(ts.reconnect_rx), Some(ts.shutdown_rx))
    } else {
        (None, None, None)
    };

    info!(
        channel = %channel_name,
        config = %cfg_path.display(),
        log = %log_path.display(),
        tray = enable_tray,
        max_streams = agent_cfg.max_streams,
        connect_timeout_ms = agent_cfg.connect_timeout_ms,
        "win-agent started; waiting for RDP virtual channel"
    );

    let connect_timeout = Duration::from_millis(agent_cfg.connect_timeout_ms);

    loop {
        if *shutdown_rx.borrow() {
            break;
        }
        if let Some(rx) = &tray_shutdown_rx {
            if *rx.borrow() {
                break;
            }
        }

        match wts::open_wts_channel(&channel_name) {
            Ok((ch_in_rx, ch_out_tx, _guard)) => {
                let session_fut = mux::run_agent_session(
                    policy_slot.clone(),
                    Arc::clone(&status),
                    SessionConfig::default(),
                    connect_timeout,
                    agent_cfg.max_streams,
                    ch_in_rx,
                    ch_out_tx,
                    wts::logoff_current_session,
                );

                tokio::select! {
                    res = session_fut => {
                        match res {
                            Ok(()) => info!("WTS channel closed; waiting to reopen"),
                            Err(e) => warn!(%e, "rdptun session ended with error; will reopen channel"),
                        }
                    }
                    _ = tokio::signal::ctrl_c() => {
                        info!("received Ctrl+C; shutting down win-agent");
                        let _ = shutdown_tx.send(true);
                        break;
                    }
                    _ = async {
                        if let Some(rx) = &mut tray_reconnect_rx {
                            let _ = rx.changed().await;
                        } else {
                            std::future::pending::<()>().await;
                        }
                    } => {
                        info!("reconnect requested (WTS session change or tray menu); reopening virtual channel");
                    }
                    _ = async {
                        if let Some(rx) = &mut tray_shutdown_rx {
                            let _ = rx.changed().await;
                        } else {
                            std::future::pending::<()>().await;
                        }
                    } => {
                        info!("tray exit requested; shutting down win-agent");
                        let _ = shutdown_tx.send(true);
                        break;
                    }
                }
            }
            Err(err) => {
                warn!(%err, "WTS channel not ready; retrying in 2s");
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                    _ = tokio::signal::ctrl_c() => {
                        let _ = shutdown_tx.send(true);
                        break;
                    }
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    _ = async {
                        if let Some(rx) = &mut tray_reconnect_rx {
                            let _ = rx.changed().await;
                        } else {
                            std::future::pending::<()>().await;
                        }
                    } => {
                        info!("reconnect requested while waiting; retrying virtual channel immediately");
                    }
                    _ = async {
                        if let Some(rx) = &mut tray_shutdown_rx {
                            let _ = rx.changed().await;
                        } else {
                            std::future::pending::<()>().await;
                        }
                    } => {
                        info!("tray exit requested while waiting; shutting down win-agent");
                        let _ = shutdown_tx.send(true);
                        break;
                    }
                }
            }
        }
    }

    if let Some(handle) = &mut tray_handle {
        handle.close();
    }
}
