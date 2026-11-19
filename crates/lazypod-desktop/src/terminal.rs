// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Embedded PTY terminal session backed by `portable-pty` and `vt100`.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use gpui::KeyDownEvent;
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};

pub struct TerminalSession {
    pub title: String,
    pub cols: u16,
    pub rows: u16,
    pub parser: Arc<Mutex<vt100::Parser>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    pub alive: Arc<AtomicBool>,
}

impl TerminalSession {
    /// Spawn `<engine> exec -it <id> /bin/sh` attached to a pseudo-terminal.
    ///
    /// # Errors
    /// Returns an error if opening the PTY or spawning the engine exec command fails.
    pub fn spawn(engine: &str, id: &str, cols: u16, rows: u16) -> Result<Self> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("openpty")?;

        let mut cmd = CommandBuilder::new(engine);
        cmd.args([
            "exec",
            "-it",
            id,
            "/bin/sh",
            "-c",
            "if command -v bash >/dev/null 2>&1; then exec bash; else exec sh; fi",
        ]);

        let mut child = pair
            .slave
            .spawn_command(cmd)
            .context("spawn container exec shell")?;
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader().context("clone pty reader")?;
        let writer = pair.master.take_writer().context("take pty writer")?;
        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 1000)));
        let alive = Arc::new(AtomicBool::new(true));

        let parser_bg = Arc::clone(&parser);
        let alive_bg = Arc::clone(&alive);
        std::thread::spawn(move || {
            let mut buf = [0_u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                if let Ok(mut p) = parser_bg.lock() {
                    p.process(&buf[..n]);
                }
            }
            let _ = child.wait();
            alive_bg.store(false, Ordering::SeqCst);
        });

        let short_id = &id[..std::cmp::min(12, id.len())];
        Ok(Self {
            title: format!("{engine}: {short_id}"),
            cols,
            rows,
            parser,
            writer: Arc::new(Mutex::new(writer)),
            master: Arc::new(Mutex::new(pair.master)),
            alive,
        })
    }

    pub fn write_bytes(&self, bytes: &[u8]) {
        if let Ok(mut w) = self.writer.lock() {
            let _ = w.write_all(bytes);
            let _ = w.flush();
        }
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        if self.cols == cols && self.rows == rows {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        if let Ok(m) = self.master.lock() {
            let _ = m.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            });
        }
        if let Ok(mut p) = self.parser.lock() {
            p.set_size(rows, cols);
        }
    }

    #[must_use]
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }
}

/// Convert a GPUI `KeyDownEvent` into raw terminal input bytes.
#[must_use]
pub fn key_event_to_bytes(ev: &KeyDownEvent) -> Option<Vec<u8>> {
    let key = ev.keystroke.key.as_str();
    if ev.keystroke.modifiers.control {
        if let Some(ch) = ev.keystroke.key_char.as_deref().or(Some(key)) {
            if ch.len() == 1 {
                let byte = ch.as_bytes()[0].to_ascii_lowercase();
                if byte.is_ascii_lowercase() {
                    return Some(vec![byte - b'a' + 1]);
                }
            }
        }
    }

    let seq: &[u8] = match key {
        "enter" => b"\r",
        "backspace" => b"\x7f",
        "tab" => b"\t",
        "escape" => b"\x1b",
        "up" => b"\x1b[A",
        "down" => b"\x1b[B",
        "right" => b"\x1b[C",
        "left" => b"\x1b[D",
        "home" => b"\x1b[H",
        "end" => b"\x1b[F",
        "delete" => b"\x1b[3~",
        _ => {
            return ev
                .keystroke
                .key_char
                .as_ref()
                .filter(|s| !s.is_empty())
                .map(|s| s.as_bytes().to_vec());
        }
    };
    Some(seq.to_vec())
}
