// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Payload assembly for the pairing QR contract
//! (specs/001-qr-pairing/contracts/payload-grammar.md).

use std::fmt::Write as _;

/// Build the QR payload URI per contracts/payload-grammar.md.
///
/// Returns [`None`] when either required field is empty.
#[must_use]
pub fn build_pairing_payload(base_url: &str, api_token: &str) -> Option<String> {
    if base_url.is_empty() || api_token.is_empty() {
        return None;
    }
    Some(format!(
        "lazypod://pair?u={}&t={}",
        percent_encode(base_url),
        percent_encode(api_token)
    ))
}

/// Percent-encode every byte outside the RFC 3986 unreserved set.
fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_base_url_and_token_with_percent_encoding() {
        let payload = build_pairing_payload("http://192.168.1.50:8080", "K7q2W9xQ+tE4r=")
            .expect("valid inputs");
        assert_eq!(
            payload,
            "lazypod://pair?u=http%3A%2F%2F192%2E168%2E1%2E50%3A8080&t=K7q2W9xQ%2BtE4r%3D"
                .replace("%2E", ".")
        );
    }

    #[test]
    fn leaves_unreserved_characters_unescaped() {
        let payload =
            build_pairing_payload("https://server.internal", "abcXYZ019-_~").expect("valid inputs");
        assert!(payload.contains("&t=abcXYZ019-_~"));
        assert!(payload.starts_with("lazypod://pair?u=https%3A%2F%2F"));
    }

    #[test]
    fn empty_inputs_are_rejected() {
        assert!(build_pairing_payload("", "tok").is_none());
        assert!(build_pairing_payload("http://x", "").is_none());
    }
}
