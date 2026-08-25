// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Optional in-process TLS termination (rustls).
//!
//! Opt-in only: when BOTH `LAZYPOD_TLS_CERT` (certificate chain, PEM) and
//! `LAZYPOD_TLS_KEY` (private key, PEM) are set the main API listener
//! speaks TLS; when neither is set the loopback plain-HTTP default is
//! unchanged. Setting exactly one variable is a misconfiguration and fails
//! startup rather than silently downgrading.
//!
//! Intended usage: certificates issued by an operator-provisioned internal
//! CA (self-signed roots included) for host-local or VPN-reachable
//! deployments. Public internet exposure should still terminate at a
//! managed gateway; see
//! `docs/architecture/decisions/adr-0010-transport-and-at-rest-encryption.md`.
//! The metrics listener stays plain HTTP on loopback regardless.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use tokio_rustls::TlsAcceptor;

/// Environment variable pointing at the TLS certificate chain (PEM).
pub const ENV_TLS_CERT: &str = "LAZYPOD_TLS_CERT";

/// Environment variable pointing at the TLS private key (PEM).
pub const ENV_TLS_KEY: &str = "LAZYPOD_TLS_KEY";

/// Resolved opt-in TLS material: PEM paths for the certificate chain and
/// private key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsConfig {
    cert_path: PathBuf,
    key_path: PathBuf,
}

impl TlsConfig {
    /// Resolve opt-in TLS configuration from the environment.
    ///
    /// Returns `None` when neither variable is set (plain HTTP default);
    /// blank values count as unset.
    ///
    /// # Errors
    /// Fails when exactly one of [`ENV_TLS_CERT`], [`ENV_TLS_KEY`] is set:
    /// a half-configured TLS deployment must never silently downgrade to
    /// plaintext.
    pub fn from_env() -> Result<Option<Self>> {
        resolve_tls(
            std::env::var(ENV_TLS_CERT).ok(),
            std::env::var(ENV_TLS_KEY).ok(),
        )
        .map(|resolved| {
            resolved.map(|(cert_path, key_path)| Self {
                cert_path,
                key_path,
            })
        })
        .map_err(anyhow::Error::msg)
    }

    /// Certificate chain path (PEM), for diagnostics.
    #[must_use]
    pub fn cert_path(&self) -> &Path {
        &self.cert_path
    }

    /// Private key path (PEM), for diagnostics.
    #[must_use]
    pub fn key_path(&self) -> &Path {
        &self.key_path
    }

    /// Load the PEM files and build the rustls acceptor.
    ///
    /// # Errors
    /// Fails on unreadable/unparseable PEM material or when the key does
    /// not match the certificate; startup aborts instead of serving.
    pub fn build_acceptor(&self) -> Result<TlsAcceptor> {
        build_acceptor(&self.cert_path, &self.key_path)
    }
}

/// Pure both-or-neither resolution so policy stays unit-testable without
/// mutating process environment state. Blank/whitespace-only values count
/// as absent.
fn resolve_tls(
    cert: Option<String>,
    key: Option<String>,
) -> std::result::Result<Option<(PathBuf, PathBuf)>, String> {
    let cert = cert.filter(|value| !value.trim().is_empty());
    let key = key.filter(|value| !value.trim().is_empty());
    match (cert, key) {
        (None, None) => Ok(None),
        (Some(cert_path), Some(key_path)) => {
            Ok(Some((PathBuf::from(cert_path), PathBuf::from(key_path))))
        }
        (Some(_), None) => Err(format!(
            "{ENV_TLS_CERT} is set but {ENV_TLS_KEY} is missing: configure both or neither"
        )),
        (None, Some(_)) => Err(format!(
            "{ENV_TLS_KEY} is set but {ENV_TLS_CERT} is missing: configure both or neither"
        )),
    }
}

fn build_acceptor(cert_path: &Path, key_path: &Path) -> Result<TlsAcceptor> {
    use rustls::pki_types::pem::PemObject;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};

    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(cert_path)
        .with_context(|| format!("reading TLS certificate {}", cert_path.display()))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .with_context(|| format!("parsing TLS certificate {}", cert_path.display()))?;
    let key: PrivateKeyDer<'static> = PrivateKeyDer::from_pem_file(key_path)
        .with_context(|| format!("reading TLS key {}", key_path.display()))?;

    let mut server_config = rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .context("assembling rustls server configuration")?;
    // Advertise HTTP/1.1 over ALPN; clients that skip ALPN stay welcome.
    server_config.alpn_protocols = vec![b"http/1.1".to_vec()];

    Ok(TlsAcceptor::from(Arc::new(server_config)))
}

#[cfg(test)]
mod tests {
    use super::*;

    use rustls::pki_types::{pem::PemObject, CertificateDer, ServerName};

    /// Server leaf certificate (CN=lazypod.internal, SAN DNS:localhost /
    /// IP:127.0.0.1, serverAuth EKU) signed by the internal CA below.
    /// Generated once with openssl; test-only fixture, never shipped as
    /// runtime material.
    const CERT_PEM: &str = "\
-----BEGIN CERTIFICATE-----
MIIB7zCCAZWgAwIBAgIUK8cdbPJNFEtfgHleAWg1zXXgtWIwCgYIKoZIzj0EAwIw
MDEcMBoGA1UEAwwTTGF6eXBvZCBJbnRlcm5hbCBDQTEQMA4GA1UECgwHTGF6eXBv
ZDAeFw0yNjA4MjUyMTA4MTFaFw00NjA4MjAyMTA4MTFaMC0xGTAXBgNVBAMMEGxh
enlwb2QuaW50ZXJuYWwxEDAOBgNVBAoMB0xhenlwb2QwWTATBgcqhkjOPQIBBggq
hkjOPQMBBwNCAAQebN6goUu2cJVI4R5/WvKUXta44rHZqWA01NZUOO2BCrIn9Igt
gSehLHBpjTILvKtEYhPIe+CEQDUjjCXiAg21o4GPMIGMMBoGA1UdEQQTMBGCCWxv
Y2FsaG9zdIcEfwAAATAMBgNVHRMBAf8EAjAAMBMGA1UdJQQMMAoGCCsGAQUFBwMB
MAsGA1UdDwQEAwIFoDAdBgNVHQ4EFgQUkRXIJUUMe5mlTzrFnYXlSUif/AEwHwYD
VR0jBBgwFoAU8w3k/tPB6hTOFlFuE9C6SMyidS0wCgYIKoZIzj0EAwIDSAAwRQIg
RsnJjk+YBCP7/N2cM2bPY/wbTFTQeERP2Z2KBrDq6o4CIQClDsBDT2izZ1C3L4kI
0Gw79s8palo1m8t7Rp57adBlcQ==
-----END CERTIFICATE-----
";

    /// PKCS#8 key matching `CERT_PEM`.
    const KEY_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgi/QuHaGf0x9PNuua
YHui+kNtlsY+g6mY/qZyPig0wn+hRANCAAQebN6goUu2cJVI4R5/WvKUXta44rHZ
qWA01NZUOO2BCrIn9IgtgSehLHBpjTILvKtEYhPIe+CEQDUjjCXiAg21
-----END PRIVATE KEY-----
";

    /// Self-signed root of the internal CA that issued `CERT_PEM`.
    const CA_CERT_PEM: &str = "\
-----BEGIN CERTIFICATE-----
MIIBxTCCAWugAwIBAgIUCgJAYk5MblUIcLFM7N+mh3HbhzMwCgYIKoZIzj0EAwIw
MDEcMBoGA1UEAwwTTGF6eXBvZCBJbnRlcm5hbCBDQTEQMA4GA1UECgwHTGF6eXBv
ZDAeFw0yNjA4MjUyMTA4MTFaFw00NjA4MjAyMTA4MTFaMDAxHDAaBgNVBAMME0xh
enlwb2QgSW50ZXJuYWwgQ0ExEDAOBgNVBAoMB0xhenlwb2QwWTATBgcqhkjOPQIB
BggqhkjOPQMBBwNCAASpRGlqaFR++14xbL6bGe0yTowX8EAzMtx6ECfMXxfRy8Wq
tFskRbe95nBTgEpUb2UBGJoXaaQysblth4837Z+Zo2MwYTAdBgNVHQ4EFgQU8w3k
/tPB6hTOFlFuE9C6SMyidS0wHwYDVR0jBBgwFoAU8w3k/tPB6hTOFlFuE9C6SMyi
dS0wDwYDVR0TAQH/BAUwAwEB/zAOBgNVHQ8BAf8EBAMCAQYwCgYIKoZIzj0EAwID
SAAwRQIgZha+rTH/P7TQrhoUjSWBnr2eKi1D1/niS4LekmuAyJ0CIQCMnla6cLMV
cXJ8yfIA6Ik+mf0s7dK8mI6bFFwO7kWI3g==
-----END CERTIFICATE-----
";

    /// Deliberately mismatched key (same curve, different key pair).
    const WRONG_KEY_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgxB+6K3M5ootPb6y6
aTYMwnPlTnvCZSBfMSCd9OkMYzKhRANCAAQOm3N8W5/G8z0K9G4ROMuexE5hliPT
2RAnfAig72KLGi8si2pxWuGGLw+4U+CJyK9VcbopulHZfGYYv6RR9eHJ
-----END PRIVATE KEY-----
";

    /// Fixture material written to a fresh temp directory: (dir, cert,
    /// matching key, mismatched key). Cleanup is best-effort: tests tolerate
    /// leftover temp dirs.
    fn write_fixtures(tag: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let dir = std::env::temp_dir()
            .join("lazypod-tls-tests")
            .join(format!("{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp tls dir");
        let cert = dir.join("cert.pem");
        let key = dir.join("key.pem");
        let wrong_key = dir.join("wrong-key.pem");
        std::fs::write(&cert, CERT_PEM).expect("write cert fixture");
        std::fs::write(&key, KEY_PEM).expect("write key fixture");
        std::fs::write(&wrong_key, WRONG_KEY_PEM).expect("write wrong key fixture");
        (dir, cert, key, wrong_key)
    }

    #[test]
    fn test_resolve_tls_none_when_both_absent() {
        assert_eq!(resolve_tls(None, None), Ok(None));
        assert_eq!(resolve_tls(Some(String::new()), Some(" ".into())), Ok(None));
    }

    #[test]
    fn test_resolve_tls_pairs_paths_when_both_set() {
        let resolved = resolve_tls(
            Some("/etc/tls/cert.pem".into()),
            Some("/etc/tls/key.pem".into()),
        )
        .expect("both set resolves");
        let (cert, key) = resolved.expect("some configuration");
        assert_eq!(cert, PathBuf::from("/etc/tls/cert.pem"));
        assert_eq!(key, PathBuf::from("/etc/tls/key.pem"));
    }

    #[test]
    fn test_resolve_tls_rejects_half_configuration() {
        let cert_only = resolve_tls(Some("/cert.pem".into()), None);
        assert!(cert_only.is_err(), "cert without key must fail closed");

        let key_only = resolve_tls(None, Some("/key.pem".into()));
        assert!(key_only.is_err(), "key without cert must fail closed");

        let message = cert_only.unwrap_err();
        assert!(message.contains(ENV_TLS_CERT));
        assert!(message.contains(ENV_TLS_KEY));
    }

    #[test]
    fn test_build_acceptor_loads_fixture_material() {
        let (_dir, cert, key, _wrong_key) = write_fixtures("acceptor-ok");
        let config = TlsConfig {
            cert_path: cert.clone(),
            key_path: key,
        };
        assert!(config.build_acceptor().is_ok());
        assert_eq!(config.cert_path(), cert);
    }

    #[test]
    fn test_build_acceptor_missing_cert_errors() {
        let config = TlsConfig {
            cert_path: PathBuf::from("/nonexistent/lazypod/cert.pem"),
            key_path: PathBuf::from("/nonexistent/lazypod/key.pem"),
        };
        let error = config
            .build_acceptor()
            .err()
            .expect("missing material must fail");
        assert!(error.to_string().contains("reading TLS certificate"));
    }

    #[test]
    fn test_build_acceptor_mismatched_key_errors() {
        let (_dir, cert, _key, wrong_key) = write_fixtures("acceptor-mismatch");
        let config = TlsConfig {
            cert_path: cert,
            key_path: wrong_key,
        };
        let error = config
            .build_acceptor()
            .err()
            .expect("mismatched pair must fail");
        assert!(
            error.to_string().contains("rustls server configuration"),
            "unexpected error: {error:#}"
        );
    }

    /// End-to-end proof over in-memory duplex pipes: a rustls client pinned
    /// to the fixture internal CA completes a handshake with our acceptor
    /// and both sides exchange application bytes.
    #[tokio::test]
    async fn test_tls_handshake_roundtrip_over_duplex() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let (_dir, cert, key, _wrong_key) = write_fixtures("handshake");
        let config = TlsConfig {
            cert_path: cert.clone(),
            key_path: key,
        };
        let acceptor = config.build_acceptor().expect("acceptor");

        let mut roots = rustls::RootCertStore::empty();
        for received in CertificateDer::pem_slice_iter(CA_CERT_PEM.as_bytes()) {
            roots
                .add(received.expect("ca certificate"))
                .expect("root added");
        }
        let client_config = Arc::new(
            rustls::ClientConfig::builder()
                .with_root_certificates(roots)
                .with_no_client_auth(),
        );
        let connector = tokio_rustls::TlsConnector::from(client_config);

        let (client_io, server_io) = tokio::io::duplex(4096);
        let server_name = ServerName::try_from("localhost".to_owned()).expect("dns name");

        let server_task = tokio::spawn(async move {
            let mut stream = acceptor
                .accept(server_io)
                .await
                .expect("server handshake succeeds");
            tokio::io::AsyncWriteExt::write_all(&mut stream, b"pong")
                .await
                .expect("send pong");
        });

        let mut client_stream = connector
            .connect(server_name, client_io)
            .await
            .expect("client handshake succeeds");
        client_stream.write_all(b"ping").await.expect("send ping");
        let mut buffer = [0_u8; 4];
        client_stream
            .read_exact(&mut buffer)
            .await
            .expect("read pong");
        assert_eq!(&buffer, b"pong");

        server_task.await.expect("server task joins");
    }
}
