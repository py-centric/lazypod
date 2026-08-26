// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! API-token provisioning and verification.
//!
//! On first boot a 32-byte random token is generated, its plaintext is
//! handed to the operator exactly once (stdout plus a one-time sibling
//! file), and ONLY the Argon2id PHC hash is persisted. Subsequent boots
//! load the hash alone. Verification always pays the full Argon2id cost:
//! there are no early exits based on input length or shape, and the final
//! acceptance decision is made through constant-time primitives.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use rand::rand_core::TryRng;
use rand::rngs::SysRng;
use subtle::{Choice, ConstantTimeEq};

/// Entropy size of a freshly minted API token, in bytes.
pub const TOKEN_BYTES: usize = 32;

/// Entropy size of per-hash Argon2 salts, in bytes.
const SALT_BYTES: usize = 16;

/// Argon2id memory cost, in KiB (64 MiB).
const ARGON_MEMORY_KIB: u32 = 65_536;
/// Argon2id time cost (iterations).
const ARGON_ITERATIONS: u32 = 3;
/// Argon2id parallelism (lanes).
const ARGON_PARALLELISM: u32 = 4;

/// Unix permission bits for every credential file written by this module.
const PRIVATE_FILE_MODE: u32 = 0o600;

/// Hardened Argon2id instance used for both hashing and verification.
fn hasher() -> Argon2<'static> {
    // Parameters are compile-time constants; construction cannot fail.
    let params = Params::new(ARGON_MEMORY_KIB, ARGON_ITERATIONS, ARGON_PARALLELISM, None)
        .expect("static Argon2 parameters (m=65536 KiB, t=3, p=4) satisfy all library bounds");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

/// Fresh OS-entropy salt encoded for the PHC string format.
///
/// # Errors
/// Fails when the operating system entropy source is unavailable.
fn fresh_salt() -> Result<SaltString> {
    let mut bytes = [0_u8; SALT_BYTES];
    fill_from_os(&mut bytes)?;
    SaltString::encode_b64(&bytes).map_err(|e| anyhow::anyhow!("salt encoding failed: {e}"))
}

fn fill_from_os(dest: &mut [u8]) -> Result<()> {
    SysRng
        .try_fill_bytes(dest)
        .map_err(|e| anyhow::anyhow!("OS entropy source failed: {e}"))
}

/// Verifier backed exclusively by the persisted PHC hash string.
#[derive(Clone)]
pub struct AuthVerifier {
    phc_hash: String,
}

impl AuthVerifier {
    /// Load the persisted hash, or perform first-boot provisioning.
    ///
    /// When the hash file already exists it is loaded verbatim; nothing else
    /// is read or written. Otherwise a fresh token is minted, the plaintext
    /// is surfaced to the operator exactly once, and only the hash lands on
    /// disk (mode 0600).
    ///
    /// # Errors
    /// Fails when the hash file exists but is unreadable or empty, or when
    /// provisioning cannot write the credential files.
    pub fn load_or_initialize(token_file: &Path) -> Result<Self> {
        Ok(Self::load_or_initialize_with_token(token_file)?.0)
    }

    /// Like [`Self::load_or_initialize`], additionally returning the
    /// plaintext token when this call provisioned it (first boot) so the
    /// caller can render the pairing display. Existing boots return None.
    ///
    /// # Errors
    /// Same failure modes as [`Self::load_or_initialize`].
    pub fn load_or_initialize_with_token(token_file: &Path) -> Result<(Self, Option<String>)> {
        if token_file.exists() {
            let stored = fs::read_to_string(token_file)
                .with_context(|| format!("reading token hash file {}", token_file.display()))?;
            let stored = stored.trim().to_owned();
            anyhow::ensure!(
                !stored.is_empty(),
                "token hash file {} is empty",
                token_file.display()
            );
            return Ok((Self { phc_hash: stored }, None));
        }

        let (verifier, token) = Self::initialize_at(token_file)?;
        announce_token(&token, &plaintext_sibling_path(token_file));
        Ok((verifier, Some(token)))
    }

    /// Construct a verifier around an externally supplied PHC string.
    ///
    /// Used by embedders and tests that manage provisioning themselves.
    #[must_use]
    pub fn clone_handle(&self) -> Self {
        self.clone()
    }

    /// Construct a verifier around an externally supplied PHC string.
    ///
    /// Used by embedders and tests that manage provisioning themselves.
    #[must_use]
    pub fn from_stored_hash(phc_hash: impl Into<String>) -> Self {
        Self {
            phc_hash: phc_hash.into(),
        }
    }

    /// First-boot provisioning: mint, hash, persist (hash only), return the
    /// plaintext so the caller can surface it once.
    ///
    /// # Errors
    /// Propagates filesystem failures while writing credential files.
    pub fn initialize_at(token_file: &Path) -> Result<(Self, String)> {
        let token = generate_token()?;
        let phc_hash = hash_secret(&token)?;

        write_private_file(token_file, &phc_hash)
            .with_context(|| format!("persisting token hash to {}", token_file.display()))?;
        let sibling = plaintext_sibling_path(token_file);
        write_private_file(&sibling, &token)
            .with_context(|| format!("writing one-time plaintext copy to {}", sibling.display()))?;

        Ok((Self { phc_hash }, token))
    }

    /// Constant-time-ish bearer token verification.
    ///
    /// Every attempt executes a full Argon2id computation: correct-length
    /// and wrong-length inputs are indistinguishable by timing, unusable
    /// stored material falls back to an equally expensive decoy check, and
    /// the acceptance bit is selected via [`subtle`] primitives.
    #[must_use]
    pub fn verify(&self, presented: &str) -> bool {
        let outcome = match PasswordHash::new(&self.phc_hash) {
            Ok(parsed) => hasher().verify_password(presented.as_bytes(), &parsed),
            // Stored hash unreadable: burn an equivalent computation against
            // a lazily built decoy so failure timing matches success timing.
            Err(_) => match Self::decoy_hash() {
                Some(decoy) => PasswordHash::new(&decoy).map_or_else(
                    |_| burn_and_fail(presented.as_bytes()),
                    |parsed| hasher().verify_password(presented.as_bytes(), &parsed),
                ),
                None => burn_and_fail(presented.as_bytes()),
            },
        };

        // Constant-time selection of the final decision bit.
        let accepted = Choice::from(u8::from(outcome.is_ok()));
        bool::from(accepted.ct_eq(&Choice::from(1_u8)))
    }

    /// Lazily computed decoy PHC string used when persisted material is
    /// malformed. `None` means decoy construction failed and callers must
    /// burn cost inline instead.
    fn decoy_hash() -> Option<String> {
        static DECOY: OnceLock<Option<String>> = OnceLock::new();
        DECOY
            .get_or_init(|| {
                let salt = fresh_salt().ok()?;
                hasher()
                    .hash_password(b"lazypod-decoy-timing-equalizer", &salt)
                    .ok()
                    .map(|hash| hash.to_string())
            })
            .clone()
    }
}

/// Derive the Argon2id PHC string for an arbitrary secret.
///
/// # Errors
/// Fails when the Argon2 implementation rejects the operation.
pub fn hash_secret(secret: &str) -> Result<String> {
    let salt = fresh_salt()?;
    let phc = hasher()
        .hash_password(secret.as_bytes(), &salt)
        .map_err(anyhow::Error::msg)
        .context("hashing secret with Argon2id")?;
    Ok(phc.to_string())
}

/// Mint a fresh 32-byte URL-safe token.
///
/// # Errors
/// Fails when the operating system entropy source is unavailable.
pub fn generate_token() -> Result<String> {
    let mut bytes = [0_u8; TOKEN_BYTES];
    fill_from_os(&mut bytes)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// Sibling path receiving the one-time plaintext copy (`x.hash` becomes
/// `x.token`).
#[must_use]
pub fn plaintext_sibling_path(hash_path: &Path) -> PathBuf {
    hash_path.with_extension("token")
}

fn burn_and_fail(presented: &[u8]) -> argon2::password_hash::errors::Result<()> {
    // Full Argon2id computation over the attacker-supplied bytes purely to
    // keep timing uniform, then reject.
    let salt = fresh_salt().map_err(|_| argon2::password_hash::Error::Password)?;
    let _ = hasher().hash_password(presented, &salt);
    Err(argon2::password_hash::Error::Password)
}

fn write_private_file(path: &Path, contents: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("creating directory {}", parent.display()))?;
    }

    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;

        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(PRIVATE_FILE_MODE)
            .open(path)
            .with_context(|| format!("opening {} for writing", path.display()))?;
        file.write_all(contents.as_bytes())
            .with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }

    #[cfg(not(unix))]
    {
        fs::write(path, contents).with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }
}

#[allow(clippy::print_stdout)]
fn announce_token(token: &str, sibling: &Path) {
    println!("Lazypod server first boot: generated a new API token.");
    println!("store this token now; it is displayed only once:");
    println!("{token}");
    println!(
        "A plaintext copy was written once to {} (mode {PRIVATE_FILE_MODE:o}); delete it after storing.",
        sibling.display()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock before epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "lazypod-server-auth-{tag}-{}-{nanos}",
            std::process::id()
        ))
    }

    fn cleanup(dir: &Path) {
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn test_roundtrip_accepts_original_token() {
        let dir = scratch_dir("roundtrip");
        let hash_path = dir.join("server-token.hash");
        let (verifier, token) =
            AuthVerifier::initialize_at(&hash_path).expect("first boot provisioning");
        assert!(verifier.verify(&token), "original token must verify");
        cleanup(&dir);
    }

    #[test]
    fn test_wrong_token_is_rejected() {
        let dir = scratch_dir("wrong-token");
        let hash_path = dir.join("server-token.hash");
        let (verifier, token) =
            AuthVerifier::initialize_at(&hash_path).expect("first boot provisioning");
        assert_ne!(token, "");
        assert!(!verifier.verify("totally-wrong-value"));
        assert!(!verifier.verify(""));
        assert!(
            !verifier.verify(&format!("{token}x")),
            "suffix tamper rejected"
        );
        cleanup(&dir);
    }

    #[test]
    fn test_reload_from_disk_loads_hash_only() {
        let dir = scratch_dir("reload");
        let hash_path = dir.join("nested").join("server-token.hash");
        let (_boot, token) = {
            let (verifier, token) =
                AuthVerifier::initialize_at(&hash_path).expect("first boot provisioning");
            (verifier, token)
        };

        let stored = fs::read_to_string(&hash_path).expect("hash file readable");
        assert!(stored.starts_with("$argon2id$"), "only PHC hash persisted");
        assert!(!stored.contains(&token), "plaintext must never reach disk");

        let reloaded = AuthVerifier::from_stored_hash(stored.trim());
        assert!(reloaded.verify(&token));
        assert!(!reloaded.verify("not-the-token"));
        cleanup(&dir);
    }

    #[test]
    fn test_plaintext_sibling_written_with_token() {
        let dir = scratch_dir("sibling");
        let hash_path = dir.join("server-token.hash");
        let (_verifier, token) =
            AuthVerifier::initialize_at(&hash_path).expect("first boot provisioning");

        let sibling = plaintext_sibling_path(&hash_path);
        assert_eq!(sibling, dir.join("server-token.token"));
        let plaintext = fs::read_to_string(&sibling).expect("one-time plaintext present");
        assert_eq!(plaintext.trim(), token);

        // Hash file itself must not contain the plaintext.
        let stored = fs::read_to_string(&hash_path).expect("hash readable");
        assert!(!stored.contains(&token));
        cleanup(&dir);
    }

    #[test]
    fn test_malformed_stored_hash_still_rejects_after_full_cost() {
        let verifier = AuthVerifier::from_stored_hash("definitely-not-a-phc-string");
        assert!(!verifier.verify("anything"));
        assert!(!verifier.verify(""));
    }

    #[test]
    fn test_generated_tokens_are_unique_and_url_safe() {
        let a = generate_token().expect("entropy available");
        let b = generate_token().expect("entropy available");
        assert_ne!(a, b);
        assert!(a
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }
}
