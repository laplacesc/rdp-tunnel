//! Controller self-update: find the newest stable GitHub release, download the platform asset and
//! verify it against the release's `rdp-tunnel_<version>_checksums.txt`. Installing (swapping files, relaunching) is
//! platform-specific and lives in each controller.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const LATEST_URL: &str = "https://api.github.com/repos/laplacesc/rdp-tunnel/releases/latest";
const PROGRESS_STEP: u64 = 256 * 1024;
const RETRY_DELAY: Duration = Duration::from_millis(if cfg!(test) { 0 } else { 1500 });

/// Suffix of the release asset this build installs from; `None` on platforms without a self-updating controller.
const PLATFORM_SUFFIX: Option<&str> = if cfg!(target_os = "macos") {
    Some("darwin_arm64.zip")
} else if cfg!(target_os = "windows") {
    Some("windows_amd64.exe")
} else {
    None
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseInfo {
    /// `major.minor.patch`, no leading `v`.
    pub version: String,
    pub published_at: String,
    /// Release body, Markdown.
    pub notes: String,
    pub html_url: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_size: u64,
    pub sums_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum UpdateError {
    #[error("network error: {0}")]
    Network(String),
    #[error("GitHub rate limit reached")]
    RateLimited,
    #[error("release has no {0} or no checksum for it")]
    AssetMissing(String),
    #[error("checksum mismatch")]
    Checksum,
    #[error("download cancelled")]
    Cancelled,
    #[error("application files are not writable")]
    NotWritable,
    #[error("{0}")]
    Io(String),
}

impl From<std::io::Error> for UpdateError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// `1.2.3` or `v1.2.3`; anything else (pre-release/build suffixes included) is not an update candidate.
fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let mut it = s.strip_prefix('v').unwrap_or(s).split('.');
    let mut next = || {
        it.next()
            .filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|p| p.parse().ok())
    };
    let v = (next()?, next()?, next()?);
    it.next().is_none().then_some(v)
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

/// `Ok(None)` when the release is not newer than `current`.
fn parse_release(json: &str, current: &str, suffix: &str) -> Result<Option<ReleaseInfo>, UpdateError> {
    let rel: GhRelease =
        serde_json::from_str(json).map_err(|e| UpdateError::Network(format!("bad release JSON: {e}")))?;
    let (Some(latest), Some(cur)) = (parse_version(&rel.tag_name), parse_version(current)) else {
        return Ok(None);
    };
    if rel.draft || rel.prerelease || latest <= cur {
        return Ok(None);
    }
    let version = format!("{}.{}.{}", latest.0, latest.1, latest.2);
    let asset = format!("rdp-tunnel_{version}_{suffix}");
    let find = |name: &str| rel.assets.iter().find(|a| a.name == name);
    let (Some(bin), Some(sums)) = (find(&asset), find(&format!("rdp-tunnel_{version}_checksums.txt"))) else {
        return Err(UpdateError::AssetMissing(asset));
    };
    let notes = rel.body.unwrap_or_default().replace("\r\n", "\n").trim().to_string();
    Ok(Some(ReleaseInfo {
        version,
        published_at: rel.published_at.unwrap_or_default(),
        notes,
        html_url: rel.html_url,
        asset_name: bin.name.clone(),
        asset_url: bin.browser_download_url.clone(),
        asset_size: bin.size,
        sums_url: sums.browser_download_url.clone(),
    }))
}

fn agent(global_timeout: Option<Duration>) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(global_timeout)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .user_agent(format!("rdptun/{}", current_version()))
        // System trust store: corporate TLS inspection proxies are trusted there, not in webpki-roots.
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent()
}

fn get(agent: &ureq::Agent, url: &str) -> Result<ureq::http::Response<ureq::Body>, UpdateError> {
    let resp = agent
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    match resp.status().as_u16() {
        200..=299 => Ok(resp),
        403 | 429 => Err(UpdateError::RateLimited),
        s => Err(UpdateError::Network(format!("HTTP {s}"))),
    }
}

/// Retries a network failure once after a short pause: VPN/proxy tunnels often drop the first
/// connection while they reconnect. Other errors are final.
fn retry_network<T>(mut f: impl FnMut() -> Result<T, UpdateError>) -> Result<T, UpdateError> {
    match f() {
        Err(UpdateError::Network(_)) => {
            std::thread::sleep(RETRY_DELAY);
            f()
        }
        r => r,
    }
}

fn latest_url() -> String {
    // Debug builds only: end-to-end tests point this at a local fixture release.
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("RDPTUN_UPDATE_URL") {
        return url;
    }
    LATEST_URL.to_string()
}

/// Blocking. `Ok(None)` = running the latest stable version.
pub fn check_latest() -> Result<Option<ReleaseInfo>, UpdateError> {
    let suffix = PLATFORM_SUFFIX.ok_or_else(|| UpdateError::AssetMissing("platform build".into()))?;
    let agent = agent(Some(Duration::from_secs(15)));
    let json = retry_network(|| {
        get(&agent, &latest_url())?
            .body_mut()
            .read_to_string()
            .map_err(|e| UpdateError::Network(e.to_string()))
    })?;
    parse_release(&json, current_version(), suffix)
}

/// Hash for `name` in `sha256sum` output (`<hex>  <name>` or `<hex> *<name>`).
fn expected_sha256(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.trim().split_once(char::is_whitespace)?;
        (file.trim_start().trim_start_matches('*') == name && hash.len() == 64)
            .then(|| hash.to_ascii_lowercase())
    })
}

pub fn staging_dir(version: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rdptun-update-{version}"))
}

/// Blocking. Downloads the release asset into [`staging_dir`] and returns its path once the
/// SHA-256 matches. `progress(downloaded, total)` is throttled; setting `cancel` aborts.
/// Any failure removes the staging directory.
pub fn download(
    info: &ReleaseInfo,
    mut progress: impl FnMut(u64, u64),
    cancel: &AtomicBool,
) -> Result<PathBuf, UpdateError> {
    let agent = agent(None);
    let sums = retry_network(|| {
        get(&agent, &info.sums_url)?
            .body_mut()
            .read_to_string()
            .map_err(|e| UpdateError::Network(e.to_string()))
    })?;
    let expected = expected_sha256(&sums, &info.asset_name)
        .ok_or_else(|| UpdateError::AssetMissing(info.asset_name.clone()))?;
    let resp = retry_network(|| get(&agent, &info.asset_url))?;
    let dir = staging_dir(&info.version);
    let result = (|| {
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)?;
        let reader = resp.into_body().into_reader();
        save_verified(reader, info.asset_size, &dir, &info.asset_name, &expected, &mut progress, cancel)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&dir);
    }
    result
}

fn save_verified(
    mut reader: impl Read,
    total: u64,
    dir: &Path,
    name: &str,
    expected: &str,
    progress: &mut impl FnMut(u64, u64),
    cancel: &AtomicBool,
) -> Result<PathBuf, UpdateError> {
    let part = dir.join(format!("{name}.part"));
    let mut file = File::create(&part)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let (mut done, mut reported) = (0u64, 0u64);
    progress(0, total);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(UpdateError::Cancelled);
        }
        let n = reader.read(&mut buf).map_err(|e| UpdateError::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n])?;
        done += n as u64;
        if done - reported >= PROGRESS_STEP {
            reported = done;
            progress(done, total);
        }
    }
    file.sync_all()?;
    drop(file);
    progress(done, total);
    let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if actual != expected {
        return Err(UpdateError::Checksum);
    }
    let out = dir.join(name);
    fs::rename(&part, &out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const RELEASE: &str = r##"{
        "tag_name": "v1.2.0", "html_url": "https://github.com/laplacesc/rdp-tunnel/releases/tag/v1.2.0",
        "published_at": "2026-12-20T08:00:00Z", "prerelease": false, "draft": false,
        "body": "# v1.2.0 — 2026-12-20\r\n\r\n## 修复\r\n- Fix log scrolling\r\n\r\n## 贡献者\r\n@laplacesc\r\n",
        "assets": [
          {"name": "rdp-tunnel_1.2.0_windows_amd64.exe", "browser_download_url": "https://x/exe", "size": 3},
          {"name": "rdp-tunnel_1.2.0_checksums.txt", "browser_download_url": "https://x/sums", "size": 100}
        ]
    }"##;

    #[test]
    fn versions_compare_numerically_and_reject_suffixes() {
        assert!(parse_version("1.10.0") > parse_version("1.9.0"));
        assert_eq!(parse_version("v1.1.1"), parse_version("1.1.1"));
        assert_eq!(parse_version("1.3.0-rc1"), None);
        for bad in ["", "1.2", "1.2.3.4", "a.b.c", "1..2", "v"] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
    }

    #[test]
    fn release_newer_is_offered_with_trimmed_notes() {
        let info = parse_release(RELEASE, "1.1.1", "windows_amd64.exe").unwrap().unwrap();
        assert_eq!(info.version, "1.2.0");
        assert_eq!(info.notes, "# v1.2.0 — 2026-12-20\n\n## 修复\n- Fix log scrolling\n\n## 贡献者\n@laplacesc");
        assert_eq!(info.asset_url, "https://x/exe");
        assert_eq!(info.sums_url, "https://x/sums");
    }

    #[test]
    fn release_not_newer_or_prerelease_is_ignored() {
        assert_eq!(parse_release(RELEASE, "1.2.0", "windows_amd64.exe").unwrap(), None);
        assert_eq!(parse_release(RELEASE, "1.10.0", "windows_amd64.exe").unwrap(), None);
        let pre = RELEASE.replace(r#""prerelease": false"#, r#""prerelease": true"#);
        assert_eq!(parse_release(&pre, "1.1.1", "windows_amd64.exe").unwrap(), None);
    }

    #[test]
    fn missing_platform_asset_is_an_error() {
        assert_eq!(
            parse_release(RELEASE, "1.1.1", "darwin_arm64.zip"),
            Err(UpdateError::AssetMissing("rdp-tunnel_1.2.0_darwin_arm64.zip".into()))
        );
    }

    #[test]
    fn sums_lookup_matches_exact_name() {
        let h = "a".repeat(64);
        let sums = format!("{h}  rdp-tunnel-windows-x64.zip\n{}  rdp-tunnel-windows.exe\n", "B".repeat(64));
        assert_eq!(expected_sha256(&sums, "rdp-tunnel-windows.exe"), Some("b".repeat(64)));
        assert_eq!(expected_sha256(&format!("{h} *x.zip"), "x.zip"), Some(h));
        assert_eq!(expected_sha256(&sums, "rdp-tunnel-windows"), None);
    }

    #[test]
    fn network_errors_retry_once_others_do_not() {
        let mut calls = 0;
        let r = retry_network(|| {
            calls += 1;
            if calls == 1 { Err(UpdateError::Network("eof".into())) } else { Ok(7) }
        });
        assert_eq!((r, calls), (Ok(7), 2));

        let mut calls = 0;
        let r: Result<(), _> = retry_network(|| {
            calls += 1;
            Err(UpdateError::Network("eof".into()))
        });
        assert_eq!((r, calls), (Err(UpdateError::Network("eof".into())), 2));

        let mut calls = 0;
        let r: Result<(), _> = retry_network(|| {
            calls += 1;
            Err(UpdateError::RateLimited)
        });
        assert_eq!((r, calls), (Err(UpdateError::RateLimited), 1));
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rdptun-update-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    // sha256("abc")
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn verified_download_lands_only_on_match() {
        let d = tmp("ok");
        let mut calls = Vec::new();
        let out = save_verified(Cursor::new(b"abc"), 3, &d, "a.exe", ABC, &mut |n, t| calls.push((n, t)), &AtomicBool::new(false)).unwrap();
        assert_eq!(fs::read(&out).unwrap(), b"abc");
        assert_eq!(calls.last(), Some(&(3, 3)));
        assert!(!d.join("a.exe.part").exists());

        let bad = save_verified(Cursor::new(b"abd"), 3, &d, "b.exe", ABC, &mut |_, _| {}, &AtomicBool::new(false));
        assert_eq!(bad, Err(UpdateError::Checksum));
        assert!(!d.join("b.exe").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn cancel_stops_before_install() {
        let d = tmp("cancel");
        let r = save_verified(Cursor::new(b"abc"), 3, &d, "a.exe", ABC, &mut |_, _| {}, &AtomicBool::new(true));
        assert_eq!(r, Err(UpdateError::Cancelled));
        assert!(!d.join("a.exe").exists());
        let _ = fs::remove_dir_all(&d);
    }
}
