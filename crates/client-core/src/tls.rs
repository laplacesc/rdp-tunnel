use sha2::{Digest, Sha256};
use std::io;
use std::sync::{Arc, Mutex};
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncWrite};

use crate::config::TlsPolicy;

#[derive(Debug, Error)]
pub enum TlsUpgradeError {
    #[error("untrusted TLS certificate for {endpoint} (SHA-256: {sha256}): {detail}")]
    UntrustedCertificate {
        endpoint: String,
        sha256: String,
        detail: String,
    },
    #[error("TLS handshake failed: {0}")]
    Handshake(#[from] io::Error),
    #[error("missing server TLS public key")]
    MissingPublicKey,
}

pub struct TlsUpgradeOutput<S> {
    pub stream: ironrdp_tls::TlsStream<S>,
    pub server_public_key: Vec<u8>,
    pub cert_sha256: String,
}

/// Format raw X.509 DER bytes as an uppercase colon-separated SHA-256 fingerprint.
pub fn format_sha256_fingerprint(der: &[u8]) -> String {
    let digest = Sha256::digest(der);
    digest
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

pub fn normalize_fingerprint(fp: &str) -> String {
    fp.chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

pub fn fingerprints_match(a: &str, b: &str) -> bool {
    let na = normalize_fingerprint(a);
    let nb = normalize_fingerprint(b);
    !na.is_empty() && na == nb
}

/// Upgrade an RDP TCP stream to TLS enforcing `policy` (`Strict`, `Tofu` with optional pinned SHA-256, or `Insecure`).
pub async fn upgrade_rdp_tls<S>(
    stream: S,
    server_name: &str,
    endpoint: &str,
    policy: TlsPolicy,
    pinned_sha256: Option<&str>,
) -> Result<TlsUpgradeOutput<S>, TlsUpgradeError>
where
    S: Unpin + AsyncRead + AsyncWrite,
{
    let (tls_stream, cert) = match policy {
        TlsPolicy::Strict => ironrdp_tls::upgrade_with_certificate_validation(
            stream,
            server_name,
            ironrdp_tls::CertificateValidation::Strict,
        )
        .await
        .map_err(TlsUpgradeError::Handshake)?,

        TlsPolicy::Insecure => ironrdp_tls::upgrade_with_certificate_validation(
            stream,
            server_name,
            ironrdp_tls::CertificateValidation::DangerouslyAcceptInvalidCertificate,
        )
        .await
        .map_err(TlsUpgradeError::Handshake)?,

        TlsPolicy::Tofu => {
            let pinned = pinned_sha256.map(|s| s.to_string());
            let rejected: Arc<Mutex<Option<(String, String, String)>>> =
                Arc::new(Mutex::new(None));
            let rejected_cb = Arc::clone(&rejected);

            let cb: ironrdp_tls::CertificateValidationCallback =
                Arc::new(move |leaf_der, ep, err_desc| {
                    let fp = format_sha256_fingerprint(leaf_der);
                    if let Some(expected) = &pinned
                        && fingerprints_match(&fp, expected)
                    {
                        return true;
                    }
                    *rejected_cb.lock().unwrap() =
                        Some((ep.to_string(), fp, err_desc.to_string()));
                    false
                });

            match ironrdp_tls::upgrade_with_certificate_validation_callback_for_endpoint(
                stream,
                server_name,
                endpoint,
                cb,
            )
            .await
            {
                Ok(pair) => pair,
                Err(io_err) => {
                    if let Some((ep, sha256, detail)) = rejected.lock().unwrap().take() {
                        return Err(TlsUpgradeError::UntrustedCertificate {
                            endpoint: ep,
                            sha256,
                            detail,
                        });
                    }
                    return Err(TlsUpgradeError::Handshake(io_err));
                }
            }
        }
    };

    let server_public_key = ironrdp_tls::extract_tls_server_public_key(&cert)
        .ok_or(TlsUpgradeError::MissingPublicKey)?
        .to_vec();

    let cert_der = tls_stream
        .get_ref()
        .1
        .peer_certificates()
        .and_then(|c| c.first())
        .map(|c| c.as_ref().to_vec())
        .unwrap_or_default();
    let cert_sha256 = format_sha256_fingerprint(&cert_der);

    Ok(TlsUpgradeOutput {
        stream: tls_stream,
        server_public_key,
        cert_sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_formatting_and_matching() {
        let fp = format_sha256_fingerprint(b"hello");
        assert_eq!(
            fp,
            "2C:F2:4D:BA:5F:B0:A3:0E:26:E8:3B:2A:C5:B9:E2:9E:1B:16:1E:5C:1F:A7:42:5E:73:04:33:62:93:8B:98:24"
        );
        assert!(fingerprints_match(
            &fp,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        ));
        assert!(!fingerprints_match(&fp, "00:11"));
    }
}
