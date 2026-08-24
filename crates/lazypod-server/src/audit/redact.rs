// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Secret redaction for payloads surfaced by inspection endpoints and
//! engine log streams.
//!
//! [`DenyList`] compiles key-name patterns (any object whose key smells
//! like a credential has its whole value replaced) and value patterns
//! (JWTs, PEM private-key banners, credentialed URLs, cloud API tokens,
//! SCM/Slack tokens) into reusable matchers. [`scrub_payload`] walks a
//! [`serde_json::Value`] with bounded depth and bounded string scans so a
//! hostile payload cannot turn redaction into a denial-of-service
//! amplifier.
//!
//! TODO(redaction): a `tracing::Layer` that scrubs structured log fields
//! before emission would complete coverage of the tracing pipeline; the
//! current scope limits redaction to HTTP response payloads.

use std::borrow::Cow;
use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

/// Marker substituted for every detected secret.
pub const REDACTED: &str = "[REDACTED]";

/// Strings longer than this are not pattern-scanned.
pub const MAX_STRING_SCAN_BYTES: usize = 4_096;

/// Maximum nesting depth the scrubber will traverse.
pub const MAX_REDACTION_DEPTH: u8 = 32;

/// Key names whose values are always considered sensitive.
const DEFAULT_KEY_PATTERNS: [&str; 9] = [
    r"(?i)password",
    r"(?i)secret",
    r"(?i)token",
    r"(?i)authorization",
    r"(?i)credential",
    r"(?i)api[-_]?key",
    r"(?i)env",
    r"(?i)environment",
    r"(?i)private[-_]?key",
];

/// Value shapes that leak credentials regardless of key name.
const DEFAULT_VALUE_PATTERNS: [&str; 8] = [
    // Credential assignments inside free-form log lines:
    // "password=hunter2", "deploy token abc123", "api_key: xyz".
    r"(?i)\b(api[-_]?key|token|secret|passw(?:or)?d|authorization|credential)s?\s*[=:]\s*[^;,\s]+",
    // Prose variants without a separator: "user password set to hunter2".
    r"(?i)\b(api[-_]?key|token|secret|passw(?:or)?d|credential)s?\s+(?:is\s+|was\s+|set\s+to\s+)\S+",
    // JWT triples (header.payload.signature).
    r"eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+",
    // PEM private key banners.
    r"-----BEGIN [A-Z ]*PRIVATE KEY-----",
    // scheme://user:pass@host URLs.
    r"[A-Za-z][A-Za-z0-9+.-]*://[^/\s:@]+:[^/\s:@]+@",
    // AWS access key ids.
    r"AKIA[0-9A-Z]{16}",
    // GitHub personal access tokens.
    r"ghp_[A-Za-z0-9]{36}",
    // Slack tokens.
    r"xox[baprs]-",
];

/// Compiled set of sensitive key and value matchers.
#[derive(Debug)]
pub struct DenyList {
    keys: Vec<Regex>,
    values: Vec<Regex>,
}

impl DenyList {
    /// Compile a custom deny list from raw patterns.
    ///
    /// # Panics
    /// Panics when any pattern fails to compile; only reachable with
    /// caller-supplied expressions.
    #[must_use]
    pub fn from_patterns(key_patterns: &[&str], value_patterns: &[&str]) -> Self {
        Self {
            keys: compile(key_patterns),
            values: compile(value_patterns),
        }
    }

    /// The compiled default policy; built exactly once per process.
    #[must_use]
    pub fn default_list() -> &'static DenyList {
        static DENY_LIST: OnceLock<DenyList> = OnceLock::new();
        DENY_LIST
            .get_or_init(|| DenyList::from_patterns(&DEFAULT_KEY_PATTERNS, &DEFAULT_VALUE_PATTERNS))
    }

    /// True when an object key names something sensitive.
    #[must_use]
    pub fn key_is_denied(&self, key: &str) -> bool {
        self.keys.iter().any(|regex| regex.is_match(key))
    }

    /// Replace every credential-shaped substring in `input`.
    ///
    /// Inputs beyond [`MAX_STRING_SCAN_BYTES`] are returned untouched:
    /// the cap bounds worst-case scan cost on hostile payloads.
    #[must_use]
    pub fn scrub_string<'a>(&self, input: &'a str) -> Cow<'a, str> {
        if input.len() > MAX_STRING_SCAN_BYTES {
            return Cow::Borrowed(input);
        }
        let mut current = Cow::Borrowed(input);
        for regex in &self.values {
            if !regex.is_match(&current) {
                continue;
            }
            current = Cow::Owned(regex.replace_all(&current, REDACTED).into_owned());
        }
        current
    }
}

fn compile(patterns: &[&str]) -> Vec<Regex> {
    patterns
        .iter()
        .map(|pattern| Regex::new(pattern).expect("static deny-list pattern compiles"))
        .collect()
}

/// Recursively redact a payload in place using the default policy.
pub fn scrub_payload(payload: &mut Value, deny: &DenyList) {
    scrub_value(payload, deny, 0);
}

fn scrub_value(value: &mut Value, deny: &DenyList, depth: u8) {
    if depth >= MAX_REDACTION_DEPTH {
        // Depth ceiling hit: leave the remainder untouched rather than
        // blowing the stack on adversarial nesting.
        return;
    }
    match value {
        Value::Object(map) => {
            for (key, entry) in map.iter_mut() {
                if deny.key_is_denied(key) {
                    *entry = Value::String(REDACTED.to_owned());
                } else {
                    scrub_value(entry, deny, depth + 1);
                }
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                scrub_value(item, deny, depth + 1);
            }
        }
        Value::String(text) => {
            if let Cow::Owned(scrubbed) = deny.scrub_string(text) {
                *text = scrubbed;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scrubbed(json: serde_json::Value) -> String {
        let mut payload = json;
        scrub_payload(&mut payload, DenyList::default_list());
        payload.to_string()
    }

    fn assert_clean(output: &str, secrets: &[&str]) {
        for secret in secrets {
            assert!(
                !output.contains(secret),
                "output must not contain {secret:?}: {output}"
            );
        }
    }

    #[test]
    fn test_sensitive_keys_are_fully_redacted_at_any_nesting() {
        let output = scrubbed(json!({
            "Id": "c1",
            "Config": {
                "Env": ["DATABASE_PASSWORD=hunter2"],
                "Image": "alpine"
            },
            "Mounts": [],
            "auth_config": {
                "username": "admin",
                "password": "super-secret-value"
            },
            "registry_token": "ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqr",
            "X-Authorization": "Bearer abc.def.ghi"
        }));

        assert_clean(
            &output,
            &[
                "hunter2",
                "super-secret-value",
                "ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqr",
            ],
        );
        assert!(output.contains(REDACTED));
    }

    #[test]
    fn test_value_pattern_secrets_inside_innocent_strings() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJVadQssw5c";
        let aws_key = format!("AKIA{}", "ABCDEFGHIJKLMNOP");
        let gh_token = format!("ghp_{}", "a".repeat(36));
        let slack = "xoxb-123456789-abcdef";
        let url = "postgres://admin:p4ssw0rd@db.internal:5432/prod";
        let pem = "-----BEGIN RSA PRIVATE KEY-----MIIEowIB";

        let output = scrubbed(json!({
            "note": format!("connect using {url}"),
            "config_blob": format!("token={jwt};aws={aws_key};gh={gh_token};slack={slack}"),
            "cert_head": pem,
        }));

        assert_clean(&output, &[jwt, &aws_key, &gh_token, slack, "p4ssw0rd", pem]);
    }

    #[test]
    fn test_arrays_and_mixed_structures_are_traversed() {
        let slack_token = "xoxp-abcdef0123456789";
        let output = scrubbed(json!([
            {"secret": "top-secret"},
            ["plain", format!("relay {slack_token} ok")],
            {"nested": {"api_key": "k-embedded-secret"}}
        ]));
        assert_clean(&output, &["top-secret", slack_token, "k-embedded-secret"]);
    }

    #[test]
    fn test_oversized_strings_skip_scanning() {
        let big = format!(
            "{}{}",
            "x".repeat(MAX_STRING_SCAN_BYTES + 1),
            "xoxb-tail-secret"
        );
        let output = scrubbed(json!({ "blob": big }));
        assert!(
            output.contains("xoxb-tail-secret"),
            "scan cap must skip oversized strings: {} bytes",
            big.len()
        );
    }

    #[test]
    fn test_depth_ceiling_stops_recursion() {
        let build = |wraps: usize| {
            let mut node = json!({ "password": "deep-secret" });
            for _ in 0..wraps {
                node = json!({ "wrap": node });
            }
            node
        };

        // Within the depth budget: the denied key is redacted.
        let mut shallow = build(10);
        scrub_payload(&mut shallow, DenyList::default_list());
        assert_eq!(shallow.to_string().matches(REDACTED).count(), 1);

        // Beyond [`MAX_REDACTION_DEPTH`]: traversal stops, content is
        // left untouched rather than risking stack exhaustion.
        let mut deep = build(40);
        scrub_payload(&mut deep, DenyList::default_list());
        let output = deep.to_string();
        assert_eq!(
            output.matches(REDACTED).count(),
            0,
            "no redaction may occur past the ceiling"
        );
        assert!(output.contains("deep-secret"), "{output}");
    }

    #[test]
    fn test_custom_deny_list_compiles_and_matches() {
        let custom = DenyList::from_patterns(&[r"(?i)wizard"], &[r"WIZ-[0-9]{4}"]);
        assert!(custom.key_is_denied("MyWizardConfig"));
        assert_eq!(
            custom.scrub_string("code WIZ-1234 end"),
            "code [REDACTED] end"
        );
        assert!(!custom.key_is_denied("password"));
    }

    #[test]
    fn test_scalars_pass_through_unmodified() {
        let mut payload = json!({"n": 42, "b": true, "z": null, "s": "safe"});
        let before = payload.clone();
        scrub_payload(&mut payload, DenyList::default_list());
        assert_eq!(payload, before);
    }
}
