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

/// Outcome of rendering the pairing symbol for a given terminal width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairingRender {
    /// Half-block QR symbol, ready for terminal display.
    Symbol(String),
    /// Terminal is too narrow; `required` columns are needed.
    TooNarrow { required: usize },
}

/// Render the payload as a half-block QR symbol sized against
/// `terminal_cols`. Falls back per FR-003 when the symbol would be wider
/// than the terminal.
#[must_use]
pub fn render_pairing_symbol(payload: &str, terminal_cols: usize) -> PairingRender {
    use qrcode::QrCode;

    let Ok(code) = QrCode::with_error_correction_level(payload.as_bytes(), qrcode::EcLevel::L)
    else {
        return PairingRender::TooNarrow {
            required: usize::MAX,
        };
    };
    let width = code.width();
    let required = width + 4; // two-module quiet zone per side
    if terminal_cols < required {
        return PairingRender::TooNarrow { required };
    }

    let colors = code.to_colors();
    let mut lines = Vec::with_capacity(width / 2 + 3);
    let pad = " ".repeat(2);
    let quiet = pad.clone();
    let blank_row = format!("{quiet}{}{quiet}", " ".repeat(width));
    let blank = blank_row.clone();
    lines.push(blank);
    for row_pair in colors.chunks(width * 2) {
        let mut line = quiet.clone();
        for col in 0..width {
            let top = matches!(row_pair.get(col), Some(qrcode::Color::Dark));
            let bottom = matches!(row_pair.get(col + width), Some(qrcode::Color::Dark));
            line.push(match (top, bottom) {
                (true, true) => '\u{2588}',
                (true, false) => '\u{2580}',
                (false, true) => '\u{2584}',
                (false, false) => ' ',
            });
        }
        line.push_str(&pad);
        lines.push(line);
    }
    lines.push(blank_row);
    PairingRender::Symbol(lines.join("\n"))
}

/// Print the one-time credential block plus the QR symbol (or fallback)
/// to the interactive terminal surface only. The caller owns the sink;
/// nothing here may touch tracing/log pipelines (FR-009).
///
/// # Errors
/// Propagates sink write failures.
pub fn print_pairing_display<W: std::io::Write>(
    sink: &mut W,
    payload: &str,
    token: &str,
    terminal_cols: usize,
) -> std::io::Result<()> {
    writeln!(
        sink,
        "\nPairing credential (one-time display, stored only as a hash):\n  {token}"
    )?;
    match render_pairing_symbol(payload, terminal_cols) {
        PairingRender::Symbol(symbol) => {
            writeln!(sink, "\nScan this QR with the LazyPod mobile app:\n")?;
            writeln!(sink, "{symbol}")?;
        }
        PairingRender::TooNarrow { required } => {
            writeln!(
                sink,
                "\nTerminal too narrow to render a scannable QR (need >= \
                 {required} columns)."
            )?;
            writeln!(
                sink,
                "Use the credential above with manual entry, or re-run \
                 `lazypod-server pairing-qr` from a wider terminal."
            )?;
        }
    }
    Ok(())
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

    #[test]
    fn renders_symbol_for_wide_terminals() {
        let payload =
            build_pairing_payload("http://192.168.1.50:8080", "secret-token").expect("valid");
        match render_pairing_symbol(&payload, 80) {
            PairingRender::Symbol(symbol) => {
                assert!(symbol.contains('\u{2588}'), "dense blocks expected");
                assert!(symbol.contains('\u{2580}') || symbol.contains('\u{2584}'));
            }
            other @ PairingRender::TooNarrow { .. } => {
                panic!("expected symbol, got {other:?}")
            }
        }
    }

    #[test]
    fn falls_back_too_narrow_terminals() {
        let payload =
            build_pairing_payload("http://192.168.1.50:8080", "secret-token").expect("valid");
        match render_pairing_symbol(&payload, 10) {
            PairingRender::TooNarrow { required } => {
                assert!(required > 10);
            }
            other @ PairingRender::Symbol(_) => {
                panic!("expected fallback, got {other:?}")
            }
        }
    }

    /// FR-009 regression guard: nothing about the credential or its QR may
    /// reach the tracing pipeline during the interactive display.
    #[test]
    fn fr009_no_secrets_in_log_pipeline() {
        use std::sync::{Arc, Mutex};

        #[derive(Clone, Default)]
        struct SharedBuf(Arc<Mutex<Vec<u8>>>);

        impl std::io::Write for SharedBuf {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0.lock().expect("no poison").extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for SharedBuf {
            type Writer = SharedBuf;
            fn make_writer(&'a self) -> Self::Writer {
                self.clone()
            }
        }

        let captured = SharedBuf::default();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(captured.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            let mut sink = Vec::new();
            let payload = build_pairing_payload("http://192.168.1.50:8080", "top-secret-token")
                .expect("valid");
            print_pairing_display(&mut sink, &payload, "top-secret-token", 80)
                .expect("display writes");
        });

        let raw = captured.0.lock().expect("no poison").clone();
        let logged = String::from_utf8_lossy(&raw);
        assert!(
            !logged.contains("top-secret-token") && !logged.contains('\u{2588}'),
            "credential or QR leaked into the log pipeline: {logged}"
        );
    }
}
