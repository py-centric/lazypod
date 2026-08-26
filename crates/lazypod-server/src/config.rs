// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Server configuration resolved from environment variables with CLI
//! overrides applied on top.

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

/// Default bind address when neither CLI nor environment provide one.
pub const DEFAULT_LISTEN_ADDR: &str = "127.0.0.1:8080";

/// Environment variable overriding the listen address.
pub const ENV_LISTEN_ADDR: &str = "LAZYPOD_LISTEN_ADDR";

/// Environment variable pointing at the persisted token hash file.
pub const ENV_TOKEN_FILE: &str = "LAZYPOD_API_TOKEN_FILE";

/// Environment variable overriding the address encoded in the pairing QR.
pub const ENV_PAIRING_BASE_URL: &str = "LAZYPOD_PAIRING_BASE_URL";

/// Fully resolved server configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    /// Address the HTTP listener binds to.
    pub listen_addr: String,
    /// Path of the file holding ONLY the Argon2id hash of the API token.
    pub token_file: PathBuf,
    /// Container engines to operate on, in priority order.
    pub engines: Vec<String>,
    /// Address encoded into the pairing QR when the credential is first
    /// displayed (defaults to the listen address).
    pub pairing_base_url: String,
}

/// Explicit CLI overrides layered above environment configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigOverrides {
    /// `--listen` value; wins over `LAZYPOD_LISTEN_ADDR`.
    pub listen_addr: Option<String>,
    /// `--token-file` value; wins over `LAZYPOD_API_TOKEN_FILE`.
    pub token_file: Option<PathBuf>,
}

impl ServerConfig {
    /// Resolve configuration from overrides, environment and defaults.
    ///
    /// Precedence per field: override > environment > default.
    #[must_use]
    pub fn from_env(overrides: ConfigOverrides) -> Self {
        let listen_addr = overrides
            .listen_addr
            .or_else(|| env::var(ENV_LISTEN_ADDR).ok())
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_LISTEN_ADDR.to_owned());

        let token_file = overrides
            .token_file
            .or_else(|| env::var(ENV_TOKEN_FILE).ok().map(PathBuf::from))
            .unwrap_or_else(default_token_file);

        let pairing_base_url = env::var(ENV_PAIRING_BASE_URL)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| format!("http://{listen_addr}"));

        Self {
            listen_addr,
            token_file,
            engines: detect_engines(),
            pairing_base_url,
        }
    }
}

/// Default credential location: `$XDG_CONFIG_HOME/lazypod/server-token.hash`
/// or `$HOME/.config/lazypod/server-token.hash` when XDG is unset.
#[must_use]
pub fn default_token_file() -> PathBuf {
    resolve_token_file(env::var_os("XDG_CONFIG_HOME"), env::var_os("HOME"))
}

fn resolve_token_file(xdg: Option<OsString>, home: Option<OsString>) -> PathBuf {
    let base = match xdg {
        Some(dir) if !dir.is_empty() && PathBuf::from(&dir).is_absolute() => PathBuf::from(dir),
        _ => home.map_or_else(|| PathBuf::from("."), |h| PathBuf::from(h).join(".config")),
    };
    base.join("lazypod").join("server-token.hash")
}

/// Detect installed container engines via PATH lookup.
///
/// Returns every engine found (podman first), or the conventional
/// `["podman", "docker"]` pair when neither binary is discoverable so that
/// downstream errors remain descriptive instead of silently listing nothing.
#[must_use]
pub fn detect_engines() -> Vec<String> {
    detect_engines_where(|binary| which::which(binary).is_ok())
}

fn detect_engines_where(probe: impl Fn(&str) -> bool) -> Vec<String> {
    let found: Vec<String> = ["podman", "docker"]
        .into_iter()
        .filter(|binary| probe(binary))
        .map(String::from)
        .collect();

    if found.is_empty() {
        vec!["podman".to_owned(), "docker".to_owned()]
    } else {
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_engines_prefers_podman_ordering() {
        let engines = detect_engines_where(|bin| bin == "podman" || bin == "docker");
        assert_eq!(engines, vec!["podman".to_owned(), "docker".to_owned()]);
    }

    #[test]
    fn test_detect_engines_only_docker() {
        let engines = detect_engines_where(|bin| bin == "docker");
        assert_eq!(engines, vec!["docker".to_owned()]);
    }

    #[test]
    fn test_detect_engines_falls_back_to_conventional_pair() {
        let engines = detect_engines_where(|_| false);
        assert_eq!(engines, vec!["podman".to_owned(), "docker".to_owned()]);
    }

    #[test]
    fn test_token_file_resolves_under_xdg_when_absolute() {
        let path = resolve_token_file(
            Some(OsString::from("/custom/cfg")),
            Some(OsString::from("/home/u")),
        );
        assert_eq!(path, PathBuf::from("/custom/cfg/lazypod/server-token.hash"));
    }

    #[test]
    fn test_token_file_falls_back_to_home_config() {
        let path = resolve_token_file(None, Some(OsString::from("/home/u")));
        assert_eq!(
            path,
            PathBuf::from("/home/u/.config/lazypod/server-token.hash")
        );
    }

    #[test]
    fn test_token_file_ignores_relative_or_empty_xdg() {
        let relative =
            resolve_token_file(Some(OsString::from("relative")), Some(OsString::from("/h")));
        let empty = resolve_token_file(Some(OsString::from("")), Some(OsString::from("/h")));
        let expected = PathBuf::from("/h/.config/lazypod/server-token.hash");
        assert_eq!(relative, expected);
        assert_eq!(empty, expected);
    }
}
