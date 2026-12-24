use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("TOML parse error: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("TOML serialize error: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("port conflict on {bind_addr}:{bind_port} between '{first_owner}' and '{second_owner}'")]
    PortConflict {
        bind_addr: String,
        bind_port: u16,
        first_owner: String,
        second_owner: String,
    },
    #[error("invalid rule '{name}': {reason}")]
    InvalidRule { name: String, reason: String },
    #[error("host not found: {0}")]
    HostNotFound(String),
    #[error("credential store error: {0}")]
    Credential(String),
    #[error("sign-out is not available: the host is not connected, its agent does not support it, or it is already in progress")]
    LogoffUnavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TlsPolicy {
    Strict,
    #[default]
    Tofu,
    Insecure,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum YieldPolicy {
    WaitManual,
    AutoReclaim { delay_secs: u64 },
}

impl Default for YieldPolicy {
    fn default() -> Self {
        Self::WaitManual
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    Tcp,
    Socks5,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForwardRule {
    pub id: String,
    pub name: String,
    pub kind: RuleKind,
    #[serde(default = "default_loopback")]
    pub bind_addr: String,
    pub bind_port: u16,
    #[serde(default)]
    pub target_host: String,
    #[serde(default)]
    pub target_port: u16,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub allow_non_loopback: bool,
}

impl ForwardRule {
    pub fn new_tcp(
        name: impl Into<String>,
        bind_addr: impl Into<String>,
        bind_port: u16,
        target_host: impl Into<String>,
        target_port: u16,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            kind: RuleKind::Tcp,
            bind_addr: bind_addr.into(),
            bind_port,
            target_host: target_host.into(),
            target_port,
            enabled: true,
            allow_non_loopback: false,
        }
    }

    pub fn new_socks5(
        name: impl Into<String>,
        bind_addr: impl Into<String>,
        bind_port: u16,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            kind: RuleKind::Socks5,
            bind_addr: bind_addr.into(),
            bind_port,
            target_host: String::new(),
            target_port: 0,
            enabled: true,
            allow_non_loopback: false,
        }
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.bind_port == 0 {
            return Err(ConfigError::InvalidRule {
                name: self.name.clone(),
                reason: "bind_port must be 1..=65535".to_string(),
            });
        }
        let ip: IpAddr = self
            .bind_addr
            .parse()
            .map_err(|_| ConfigError::InvalidRule {
                name: self.name.clone(),
                reason: format!("bind_addr '{}' is not a valid IP address", self.bind_addr),
            })?;
        if !ip.is_loopback() && !self.allow_non_loopback {
            return Err(ConfigError::InvalidRule {
                name: self.name.clone(),
                reason: format!(
                    "non-loopback bind_addr '{}' requires allow_non_loopback = true",
                    self.bind_addr
                ),
            });
        }
        if self.kind == RuleKind::Tcp {
            if self.target_host.trim().is_empty() {
                return Err(ConfigError::InvalidRule {
                    name: self.name.clone(),
                    reason: "TCP rule requires non-empty target_host".to_string(),
                });
            }
            if self.target_port == 0 {
                return Err(ConfigError::InvalidRule {
                    name: self.name.clone(),
                    reason: "TCP rule requires target_port 1..=65535".to_string(),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostProfile {
    pub id: String,
    pub name: String,
    pub host: String,
    #[serde(default = "default_rdp_port")]
    pub port: u16,
    pub username: String,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub tls_policy: TlsPolicy,
    #[serde(default)]
    pub pinned_cert_sha256: Option<String>,
    #[serde(default)]
    pub yield_policy: YieldPolicy,
    #[serde(default)]
    pub auto_connect: bool,
    #[serde(default)]
    pub rules: Vec<ForwardRule>,
}

impl HostProfile {
    pub fn new(
        name: impl Into<String>,
        host: impl Into<String>,
        port: u16,
        username: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            host: host.into(),
            port,
            username: username.into(),
            domain: None,
            tls_policy: TlsPolicy::Tofu,
            pinned_cert_sha256: None,
            yield_policy: YieldPolicy::WaitManual,
            auto_connect: false,
            rules: Vec::new(),
        }
    }

    pub fn endpoint(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub launch_at_login: bool,
    #[serde(default)]
    pub ui_language: UiLanguage,
    #[serde(default)]
    pub ui_theme: UiTheme,
    #[serde(default)]
    pub hosts: Vec<HostProfile>,
}

/// UI language preference. `System` resolves from the OS preferred language via [`resolve_language`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UiLanguage {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "zh-Hans")]
    ZhHans,
    #[serde(rename = "en")]
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UiTheme {
    #[default]
    System,
    Light,
    Dark,
}

/// Resolves a language preference to a concrete language (never `System`):
/// an explicit choice wins; otherwise any `zh*` OS tag maps to Simplified Chinese, everything else to English.
pub fn resolve_language(pref: UiLanguage, os_tag: Option<&str>) -> UiLanguage {
    match pref {
        UiLanguage::System => match os_tag {
            Some(tag) if tag.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("zh")) => UiLanguage::ZhHans,
            _ => UiLanguage::En,
        },
        explicit => explicit,
    }
}

impl AppConfig {
    /// Validate all rules and ensure no two enabled rules across all hosts collide on the same local bind address/port.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let mut occupied: HashMap<(String, u16), String> = HashMap::new();
        for host in &self.hosts {
            for rule in &host.rules {
                rule.validate()?;
                if !rule.enabled {
                    continue;
                }
                let owner = format!("{}/{}", host.name, rule.name);
                let normalized = normalize_bind_addr(&rule.bind_addr);
                // Check exact match and wildcard conflicts (0.0.0.0 or :: collides with any specific IP of same family)
                for ((existing_addr, existing_port), existing_owner) in &occupied {
                    if *existing_port == rule.bind_port
                        && addrs_conflict(existing_addr, &normalized)
                    {
                        return Err(ConfigError::PortConflict {
                            bind_addr: rule.bind_addr.clone(),
                            bind_port: rule.bind_port,
                            first_owner: existing_owner.clone(),
                            second_owner: owner,
                        });
                    }
                }
                occupied.insert((normalized, rule.bind_port), owner);
            }
        }
        Ok(())
    }

    pub fn find_host(&self, host_id: &str) -> Option<&HostProfile> {
        self.hosts.iter().find(|h| h.id == host_id)
    }

    pub fn find_host_mut(&mut self, host_id: &str) -> Option<&mut HostProfile> {
        self.hosts.iter_mut().find(|h| h.id == host_id)
    }
}

fn normalize_bind_addr(addr: &str) -> String {
    addr.parse::<IpAddr>()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|_| addr.to_string())
}

fn addrs_conflict(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (a.parse::<IpAddr>(), b.parse::<IpAddr>()) {
        (Ok(IpAddr::V4(ia)), Ok(IpAddr::V4(ib))) => ia.is_unspecified() || ib.is_unspecified(),
        (Ok(IpAddr::V6(ia)), Ok(IpAddr::V6(ib))) => ia.is_unspecified() || ib.is_unspecified(),
        _ => false,
    }
}

fn default_loopback() -> String {
    "127.0.0.1".to_string()
}

fn default_rdp_port() -> u16 {
    3389
}

fn default_true() -> bool {
    true
}

fn default_schema_version() -> u32 {
    1
}

/// Platform-native default config file path.
pub fn default_config_path() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("rdp-tunnel")
                .join("config.toml");
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata)
                .join("rdp-tunnel")
                .join("config.toml");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("rdp-tunnel").join("config.toml");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("rdp-tunnel")
            .join("config.toml");
    }
    PathBuf::from("rdp-tunnel-config.toml")
}

pub fn load_config(path: &Path) -> Result<AppConfig, ConfigError> {
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let raw = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let cfg: AppConfig = toml::from_str(&raw)?;
    cfg.validate()?;
    Ok(cfg)
}

/// Atomically persist configuration to `path` with restricted file permissions (`0600` on Unix).
pub fn save_config(path: &Path, config: &AppConfig) -> Result<(), ConfigError> {
    config.validate()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| ConfigError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let serialized = toml::to_string_pretty(config)?;
    let tmp_path = path.with_extension(format!("toml.tmp.{}", Uuid::new_v4()));
    std::fs::write(&tmp_path, serialized.as_bytes()).map_err(|source| ConfigError::Io {
        path: tmp_path.clone(),
        source,
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(&tmp_path, perms).map_err(|source| ConfigError::Io {
            path: tmp_path.clone(),
            source,
        })?;
    }

    std::fs::rename(&tmp_path, path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trip_and_unix_permissions() {
        let dir = std::env::temp_dir().join(format!("rdptun-cfg-{}", Uuid::new_v4()));
        let path = dir.join("config.toml");

        let mut cfg = AppConfig::default();
        let mut host = HostProfile::new("JumpBox", "10.0.0.5", 3389, "alice");
        host.domain = Some("CORP".into());
        host.pinned_cert_sha256 = Some("AA:BB:CC".into());
        host.rules
            .push(ForwardRule::new_tcp("SSH", "127.0.0.1", 2222, "10.1.0.2", 22));
        host.rules
            .push(ForwardRule::new_socks5("SOCKS5", "127.0.0.1", 1080));
        cfg.hosts.push(host);

        save_config(&path, &cfg).expect("save");
        let loaded = load_config(&path).expect("load");
        assert_eq!(loaded, cfg);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_cross_host_port_conflicts_and_non_loopback_guard() {
        let mut cfg = AppConfig::default();
        let mut h1 = HostProfile::new("H1", "10.0.0.1", 3389, "u1");
        h1.rules
            .push(ForwardRule::new_tcp("R1", "127.0.0.1", 1080, "10.0.0.2", 80));
        let mut h2 = HostProfile::new("H2", "10.0.0.2", 3389, "u2");
        h2.rules
            .push(ForwardRule::new_socks5("R2", "127.0.0.1", 1080));
        cfg.hosts.push(h1);
        cfg.hosts.push(h2);

        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::PortConflict {
                bind_port: 1080,
                ..
            })
        ));

        // Disabling one resolves conflict
        cfg.hosts[1].rules[0].enabled = false;
        assert!(cfg.validate().is_ok());

        // Non-loopback without explicit opt-in fails
        cfg.hosts[0].rules[0].bind_addr = "0.0.0.0".into();
        assert!(matches!(cfg.validate(), Err(ConfigError::InvalidRule { .. })));

        cfg.hosts[0].rules[0].allow_non_loopback = true;
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn ui_prefs_default_when_absent_and_round_trip() {
        let legacy: AppConfig = toml::from_str("schema_version = 1\nlaunch_at_login = true\n").unwrap();
        assert_eq!(legacy.ui_language, UiLanguage::System);
        assert_eq!(legacy.ui_theme, UiTheme::System);

        for (lang, theme) in [
            (UiLanguage::System, UiTheme::System),
            (UiLanguage::ZhHans, UiTheme::Light),
            (UiLanguage::En, UiTheme::Dark),
        ] {
            let cfg = AppConfig { ui_language: lang, ui_theme: theme, ..AppConfig::default() };
            let raw = toml::to_string_pretty(&cfg).unwrap();
            let back: AppConfig = toml::from_str(&raw).unwrap();
            assert_eq!((back.ui_language, back.ui_theme), (lang, theme), "{raw}");
        }
        let raw = toml::to_string_pretty(&AppConfig { ui_language: UiLanguage::ZhHans, ..AppConfig::default() }).unwrap();
        assert!(raw.contains("ui_language = \"zh-Hans\""), "{raw}");
    }

    #[test]
    fn resolve_language_follows_zh_prefix() {
        use UiLanguage::*;
        for tag in ["zh-Hans-CN", "zh-TW", "ZH-hk", "zh"] {
            assert_eq!(resolve_language(System, Some(tag)), ZhHans, "{tag}");
        }
        for tag in ["ja-JP", "en-US", "z", ""] {
            assert_eq!(resolve_language(System, Some(tag)), En, "{tag}");
        }
        assert_eq!(resolve_language(System, None), En);
        assert_eq!(resolve_language(En, Some("zh-Hans")), En);
        assert_eq!(resolve_language(ZhHans, Some("en-US")), ZhHans);
    }
}
