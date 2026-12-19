use arc_swap::ArcSwap;
use ipnet::IpNet;
use serde::Deserialize;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tracing::{info, warn};

use proto::TargetAddr;

#[derive(Debug, Clone, Deserialize)]
pub struct AgentConfig {
    #[serde(default = "default_channel_name")]
    pub channel_name: String,
    #[serde(default = "default_connect_timeout_ms")]
    pub connect_timeout_ms: u64,
    #[serde(default = "default_max_streams")]
    pub max_streams: usize,
    #[serde(default = "default_log_level")]
    pub log_level: String,
    #[serde(default)]
    pub policy: PolicyConfig,
}

fn default_channel_name() -> String {
    proto::SVC_CHANNEL_NAME.to_string()
}

fn default_connect_timeout_ms() -> u64 {
    10_000
}

fn default_max_streams() -> usize {
    256
}

fn default_log_level() -> String {
    "info".to_string()
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            channel_name: default_channel_name(),
            connect_timeout_ms: default_connect_timeout_ms(),
            max_streams: default_max_streams(),
            log_level: default_log_level(),
            policy: PolicyConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PolicyConfig {
    /// Allowed target CIDRs. Empty = deny all unless `allow_all` is true.
    #[serde(default = "default_allowed_cidrs")]
    pub allowed_cidrs: Vec<String>,
    /// Allowed domain suffixes (e.g. ".corp.local" or exact "db.internal").
    #[serde(default)]
    pub allowed_domains: Vec<String>,
    /// Allowed destination ports. Empty = all ports (1..=65535) allowed.
    #[serde(default)]
    pub allowed_ports: Vec<u16>,
    /// Explicitly denied CIDRs (evaluated before allowlist).
    #[serde(default = "default_denied_cidrs")]
    pub denied_cidrs: Vec<String>,
    /// Explicitly allow loopback (127.0.0.0/8, ::1). Defaults to false.
    #[serde(default)]
    pub allow_loopback: bool,
    /// Explicitly allow cloud metadata IPs (169.254.169.254, fd00:ec2::254). Defaults to false.
    #[serde(default)]
    pub allow_metadata: bool,
    /// Danger: allow any non-denied target when true. Defaults to false.
    #[serde(default)]
    pub allow_all: bool,
}

fn default_allowed_cidrs() -> Vec<String> {
    vec![
        "10.0.0.0/8".into(),
        "172.16.0.0/12".into(),
        "192.168.0.0/16".into(),
        "fc00::/7".into(),
    ]
}

fn default_denied_cidrs() -> Vec<String> {
    vec!["169.254.0.0/16".into(), "fe80::/10".into()]
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            allowed_cidrs: default_allowed_cidrs(),
            allowed_domains: Vec::new(),
            allowed_ports: Vec::new(),
            denied_cidrs: default_denied_cidrs(),
            allow_loopback: false,
            allow_metadata: false,
            allow_all: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompiledPolicy {
    allowed_cidrs: Vec<IpNet>,
    denied_cidrs: Vec<IpNet>,
    allowed_domains: Vec<String>,
    allowed_ports: Vec<u16>,
    allow_loopback: bool,
    allow_metadata: bool,
    allow_all: bool,
}

impl CompiledPolicy {
    pub fn compile(cfg: &PolicyConfig) -> Result<Self, String> {
        let mut allowed_cidrs = Vec::with_capacity(cfg.allowed_cidrs.len());
        for raw in &cfg.allowed_cidrs {
            let net: IpNet = raw
                .parse()
                .map_err(|e| format!("invalid allowed_cidr '{raw}': {e}"))?;
            allowed_cidrs.push(net);
        }

        let mut denied_cidrs = Vec::with_capacity(cfg.denied_cidrs.len());
        for raw in &cfg.denied_cidrs {
            let net: IpNet = raw
                .parse()
                .map_err(|e| format!("invalid denied_cidr '{raw}': {e}"))?;
            denied_cidrs.push(net);
        }

        let allowed_domains = cfg
            .allowed_domains
            .iter()
            .map(|d| d.trim().to_ascii_lowercase())
            .filter(|d| !d.is_empty())
            .collect();

        Ok(Self {
            allowed_cidrs,
            denied_cidrs,
            allowed_domains,
            allowed_ports: cfg.allowed_ports.clone(),
            allow_loopback: cfg.allow_loopback,
            allow_metadata: cfg.allow_metadata,
            allow_all: cfg.allow_all,
        })
    }

    pub fn check_port(&self, port: u16) -> Result<(), String> {
        if port == 0 {
            return Err("port 0 is forbidden".to_string());
        }
        if !self.allowed_ports.is_empty() && !self.allowed_ports.contains(&port) {
            return Err(format!("port {port} is not in allowed_ports"));
        }
        Ok(())
    }

    /// Pre-DNS target check (handles domain allowlist & literal IP rules).
    pub fn check_target(&self, target: &TargetAddr, port: u16) -> Result<(), String> {
        self.check_port(port)?;
        match target {
            TargetAddr::Ipv4(v4) => self.check_resolved_ip(IpAddr::V4(*v4)),
            TargetAddr::Ipv6(v6) => self.check_resolved_ip(IpAddr::V6(*v6)),
            TargetAddr::Domain(domain) => {
                let norm = domain.trim().to_ascii_lowercase();
                if norm.is_empty() {
                    return Err("empty domain".to_string());
                }
                if !self.allow_loopback
                    && (norm == "localhost" || norm.ends_with(".localhost"))
                {
                    return Err(format!("loopback domain '{norm}' denied by policy"));
                }
                if self.allow_all {
                    return Ok(());
                }
                if self.allowed_domains.is_empty() {
                    // Allow DNS resolution and enforce IP allowlist post-DNS when no domain allowlist is specified.
                    return Ok(());
                }
                let matched = self.allowed_domains.iter().any(|rule| {
                    if let Some(suffix) = rule.strip_prefix('.') {
                        norm == suffix || norm.ends_with(rule)
                    } else if let Some(suffix) = rule.strip_prefix("*.") {
                        norm.ends_with(&format!(".{suffix}"))
                    } else {
                        norm == *rule
                    }
                });
                if !matched {
                    return Err(format!("domain '{norm}' is not in allowed_domains"));
                }
                Ok(())
            }
        }
    }

    /// Post-DNS IP enforcement (guards against DNS rebinding to loopback / metadata / denied CIDRs).
    pub fn check_resolved_ip(&self, ip: IpAddr) -> Result<(), String> {
        let canonical = normalize_ip(ip);

        if !self.allow_loopback && canonical.is_loopback() {
            return Err(format!("loopback IP {canonical} denied by policy"));
        }
        if !self.allow_metadata && is_metadata_ip(canonical) {
            return Err(format!("metadata IP {canonical} denied by policy"));
        }
        if canonical.is_unspecified() || canonical.is_multicast() {
            return Err(format!("non-unicast IP {canonical} denied by policy"));
        }
        for net in &self.denied_cidrs {
            if net.contains(&canonical) {
                return Err(format!("IP {canonical} matched denied_cidr {net}"));
            }
        }
        if self.allow_all {
            return Ok(());
        }
        if self.allowed_cidrs.iter().any(|net| net.contains(&canonical)) {
            return Ok(());
        }
        Err(format!("IP {canonical} is not in allowed_cidrs"))
    }
}

fn normalize_ip(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6(v6),
        },
        v4 => v4,
    }
}

fn is_metadata_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4 == Ipv4Addr::new(169, 254, 169, 254)
                || v4 == Ipv4Addr::new(100, 100, 100, 200)
        }
        IpAddr::V6(v6) => {
            v6 == Ipv6Addr::new(0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0x0254)
        }
    }
}

pub fn load_agent_config(path: &Path) -> Result<(AgentConfig, CompiledPolicy), String> {
    if !path.exists() {
        let cfg = AgentConfig::default();
        let policy = CompiledPolicy::compile(&cfg.policy)?;
        return Ok((cfg, policy));
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let cfg: AgentConfig =
        toml::from_str(&raw).map_err(|e| format!("failed to parse {}: {e}", path.display()))?;
    let policy = CompiledPolicy::compile(&cfg.policy)?;
    Ok((cfg, policy))
}

fn default_data_dir() -> Option<PathBuf> {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return Some(PathBuf::from(appdata).join("rdp-tunnel"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        return Some(PathBuf::from(home).join(".config").join("rdp-tunnel"));
    }
    None
}

pub fn default_config_path() -> PathBuf {
    match default_data_dir() {
        Some(dir) => dir.join("agent.toml"),
        None => PathBuf::from("agent.toml"),
    }
}

pub fn default_log_path() -> PathBuf {
    match default_data_dir() {
        Some(dir) => dir.join("win-agent.log"),
        None => PathBuf::from("win-agent.log"),
    }
}

const DEFAULT_CONFIG_TEMPLATE: &str = r#"# RDP Tunnel Windows Agent Configuration
# Changes are hot-reloaded automatically every 3 seconds.

channel_name = "rdptun"
connect_timeout_ms = 10000
max_streams = 256
log_level = "info"

[policy]
# Allowed target IP ranges (RFC1918 private networks by default)
allowed_cidrs = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "fc00::/7"]
# Allowed domain suffixes (e.g. ".corp.internal") or exact hostnames
allowed_domains = []
# Allowed destination ports (empty = all ports allowed)
allowed_ports = []
# Explicitly denied CIDRs (evaluated before allowlist)
denied_cidrs = ["169.254.0.0/16", "fe80::/10"]
# Set true to allow 127.0.0.0/8 and ::1
allow_loopback = false
# Set true to allow cloud metadata IPs
allow_metadata = false
# Danger: allow any non-denied target
allow_all = false
"#;

/// Ensures a valid default `agent.toml` exists at `path`, creating parent directories as needed.
/// Existing files are left untouched.
pub fn ensure_default_config_file(path: &Path) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create config dir {}: {e}", parent.display()))?;
        }
    }
    std::fs::write(path, DEFAULT_CONFIG_TEMPLATE)
        .map_err(|e| format!("failed to write default config {}: {e}", path.display()))
}

/// Polls `agent.toml` modification time every 3 seconds and atomically swaps `CompiledPolicy`.
pub fn spawn_policy_watcher(
    path: PathBuf,
    policy_slot: Arc<ArcSwap<CompiledPolicy>>,
    mut shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut last_mtime: Option<SystemTime> = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let mut ticker = tokio::time::interval(Duration::from_secs(3));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
                _ = ticker.tick() => {
                    let current_mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                    if current_mtime != last_mtime {
                        last_mtime = current_mtime;
                        match load_agent_config(&path) {
                            Ok((_, new_policy)) => {
                                policy_slot.store(Arc::new(new_policy));
                                info!(path = %path.display(), "hot-reloaded win-agent egress policy");
                            }
                            Err(err) => {
                                warn!(path = %path.display(), %err, "failed to hot-reload agent.toml; keeping previous policy");
                            }
                        }
                    }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_policy_allows_rfc1918_and_blocks_loopback_metadata_public() {
        let policy = CompiledPolicy::compile(&PolicyConfig::default()).unwrap();
        assert!(policy.check_resolved_ip("10.1.2.3".parse().unwrap()).is_ok());
        assert!(policy.check_resolved_ip("192.168.10.5".parse().unwrap()).is_ok());
        assert!(policy.check_resolved_ip("172.20.0.1".parse().unwrap()).is_ok());

        // Loopback denied by default (including IPv4-mapped IPv6)
        assert!(policy.check_resolved_ip("127.0.0.1".parse().unwrap()).is_err());
        assert!(policy.check_resolved_ip("::1".parse().unwrap()).is_err());
        assert!(policy.check_resolved_ip("::ffff:127.0.0.1".parse().unwrap()).is_err());

        // Metadata denied by default
        assert!(policy.check_resolved_ip("169.254.169.254".parse().unwrap()).is_err());
        assert!(policy.check_resolved_ip("fd00:ec2::254".parse().unwrap()).is_err());

        // Public IP denied by default
        assert!(policy.check_resolved_ip("8.8.8.8".parse().unwrap()).is_err());
    }

    #[test]
    fn domain_and_port_allowlist_rules() {
        let cfg = PolicyConfig {
            allowed_cidrs: vec!["10.0.0.0/8".into()],
            allowed_domains: vec![".corp.internal".into(), "exact.lan".into()],
            allowed_ports: vec![22, 443, 5432],
            denied_cidrs: vec!["10.99.0.0/16".into()],
            allow_loopback: false,
            allow_metadata: false,
            allow_all: false,
        };
        let policy = CompiledPolicy::compile(&cfg).unwrap();

        assert!(policy
            .check_target(&TargetAddr::Domain("db.corp.internal".into()), 5432)
            .is_ok());
        assert!(policy
            .check_target(&TargetAddr::Domain("exact.lan".into()), 22)
            .is_ok());
        assert!(policy
            .check_target(&TargetAddr::Domain("evil.com".into()), 443)
            .is_err());
        assert!(policy
            .check_target(&TargetAddr::Domain("db.corp.internal".into()), 3306)
            .is_err());
        // Denied CIDR overrides allowed CIDR
        assert!(policy.check_resolved_ip("10.99.1.1".parse().unwrap()).is_err());
        assert!(policy.check_resolved_ip("10.1.1.1".parse().unwrap()).is_ok());
    }

    #[test]
    fn default_log_path_ends_with_log_filename() {
        let p = default_log_path();
        assert_eq!(p.file_name().and_then(|n| n.to_str()), Some("win-agent.log"));
    }

    #[test]
    fn ensure_default_config_file_creates_parseable_template_and_is_idempotent() {
        let unique = format!(
            "rdp-tunnel-test-{}-{}",
            std::process::id(),
            rand::random::<u64>()
        );
        let dir = std::env::temp_dir().join(unique);
        let path = dir.join("nested").join("agent.toml");

        ensure_default_config_file(&path).unwrap();
        let (cfg, policy) = load_agent_config(&path).unwrap();
        assert_eq!(cfg.channel_name, "rdptun");
        assert!(policy.check_resolved_ip("10.1.2.3".parse().unwrap()).is_ok());
        assert!(policy.check_resolved_ip("127.0.0.1".parse().unwrap()).is_err());

        // Must not overwrite existing user edits
        let custom = "channel_name = \"custom\"\n";
        std::fs::write(&path, custom).unwrap();
        ensure_default_config_file(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), custom);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
