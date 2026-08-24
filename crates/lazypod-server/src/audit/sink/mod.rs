// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Audit sink abstraction plus the append-only JSONL implementation.
//!
//! [`JsonlSink`](jsonl::JsonlSink) writes one hash-chained
//! [`AuditRecord`](super::types::AuditRecord) per line with `O_APPEND`
//! semantics, optional fsync policies, size/time based rotation, and
//! crash-tolerant chain resume.

pub mod jsonl;
pub mod policy;
pub mod traits;

pub use jsonl::{JsonlSink, FIRST_SEQ};
pub use policy::{FsyncPolicy, JsonlPolicy, RotationPolicy, DEFAULT_MAX_FILE_BYTES};
pub use traits::{AuditError, AuditSink, SinkHealth};

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::audit::types::{AuditEvent, AuditRecord, GENESIS_HASH};
    use uuid::Uuid;

    fn sample(event: AuditEvent) -> AuditRecord {
        AuditRecord::pending(Uuid::nil(), "tester", "127.0.0.1", "ok", event)
    }

    fn scratch(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "lazypod-audit-sink-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[tokio::test]
    async fn test_records_form_verifiable_chain() {
        let dir = scratch("chain");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");

        for i in 0..5 {
            sink.record(sample(AuditEvent::Lifecycle {
                phase: format!("step-{i}"),
                detail: None,
            }))
            .await
            .expect("record");
        }
        assert_eq!(sink.health(), SinkHealth::Healthy);
        sink.flush().await;
        assert_eq!(sink.tail().len(), 64);
        drop(sink);

        let report = crate::audit::chain::verify_file(&path).expect("verify");
        assert!(report.is_clean(), "report: {report:?}");
        assert_eq!(report.records, 5);
        assert_eq!(report.first_seq, Some(1));
        assert_eq!(report.last_seq, Some(5));
        cleanup(&dir);
    }

    #[tokio::test]
    async fn test_genesis_prev_hash_on_first_record() {
        let dir = scratch("genesis");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");
        sink.record(sample(AuditEvent::ConfigLoaded {
            config_hash: "h".to_owned(),
        }))
        .await
        .expect("record");
        drop(sink);

        let raw = std::fs::read_to_string(&path).expect("read");
        assert_eq!(raw.lines().count(), 1);
        let parsed: AuditRecord = serde_json::from_str(raw.trim()).expect("parse");
        assert_eq!(parsed.prev_hash, GENESIS_HASH);
        assert_eq!(parsed.seq, 1);
        cleanup(&dir);
    }

    #[tokio::test]
    async fn test_flipped_content_byte_is_detected_as_mismatch() {
        let dir = scratch("flip");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");
        for i in 0..4 {
            sink.record(sample(AuditEvent::Lifecycle {
                phase: format!("phase-{i}"),
                detail: None,
            }))
            .await
            .expect("record");
        }
        drop(sink);

        tamper_line_value(&path, 2, "\"phase-1\"", "\"phase-X\"");
        let report = crate::audit::chain::verify_file(&path).expect("verify");
        assert_eq!(
            report.hash_mismatches,
            vec![2],
            "only the edited record may mismatch"
        );
        assert_eq!(report.records, 4);
        cleanup(&dir);
    }

    #[tokio::test]
    async fn test_deleted_line_produces_gap_and_broken_link() {
        let dir = scratch("delete");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");
        for i in 0..4 {
            sink.record(sample(AuditEvent::Lifecycle {
                phase: format!("phase-{i}"),
                detail: None,
            }))
            .await
            .expect("record");
        }
        drop(sink);

        delete_line(&path, 2);
        let report = crate::audit::chain::verify_file(&path).expect("verify");
        assert_eq!(report.gaps, vec![2], "missing seq reported");
        assert!(
            report.hash_mismatches.contains(&3),
            "successor lineage must break: {report:?}"
        );
        cleanup(&dir);
    }

    #[tokio::test]
    async fn test_truncated_tail_is_detected_on_verify_and_repaired_on_open() {
        let dir = scratch("trunc");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");
        for i in 0..3 {
            sink.record(sample(AuditEvent::Lifecycle {
                phase: format!("phase-{i}"),
                detail: None,
            }))
            .await
            .expect("record");
        }
        drop(sink);

        let original = std::fs::read_to_string(&path).expect("read");
        // Cut bytes off the tail so the final line is incomplete JSON
        // without its newline: a true crash-style truncation.
        let cut_at = original.len() - 20;
        std::fs::write(&path, &original[..cut_at]).expect("rewrite");

        let report = crate::audit::chain::verify_file(&path).expect("verify");
        assert!(report.truncated_tail, "truncation must be flagged");
        assert_eq!(report.records, 2);

        // Reopening repairs the file and resumes cleanly at seq 3.
        let resumed = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("reopen");
        resumed
            .record(sample(AuditEvent::Lifecycle {
                phase: "post-crash".to_owned(),
                detail: None,
            }))
            .await
            .expect("record");
        drop(resumed);

        let report = crate::audit::chain::verify_file(&path).expect("verify after repair");
        assert!(report.is_clean(), "{report:?}");
        assert_eq!((report.records, report.last_seq), (3, Some(3)));
        cleanup(&dir);
    }

    #[tokio::test]
    async fn test_size_rotation_seals_and_continues_chain() {
        let dir = scratch("rotate");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");

        // Probe record establishes the real encoded line length so the
        // rotation threshold is deterministic regardless of encoding size.
        sink.record(sample(AuditEvent::Lifecycle {
            phase: "probe".to_owned(),
            detail: None,
        }))
        .await
        .expect("probe record");
        let line_len = std::fs::metadata(&path).expect("meta").len();

        // A ceiling just above two lines fires exactly one rotation, on
        // the third record: sealed segment holds seqs 1..=3 and the
        // active file continues at 4.
        sink.set_rotation(RotationPolicy {
            max_bytes: (line_len * 2) + 1,
            daily: false,
        });

        for i in 0..4 {
            sink.record(sample(AuditEvent::Lifecycle {
                phase: format!("run-{i}"),
                detail: None,
            }))
            .await
            .expect("record");
        }
        assert_eq!(sink.health(), SinkHealth::Healthy);
        drop(sink);

        let entries: Vec<PathBuf> = std::fs::read_dir(&dir)
            .expect("dir")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect();
        let sealed: Vec<&PathBuf> = entries.iter().filter(|p| *p != &path).collect();
        assert!(!sealed.is_empty(), "at least one sealed segment expected");

        let active_report = crate::audit::chain::verify_file(&path).expect("verify active");
        assert!(
            active_report.hash_mismatches.is_empty(),
            "{active_report:?}"
        );
        assert!(active_report.gaps.is_empty());
        assert_eq!(
            (active_report.first_seq, active_report.last_seq),
            (Some(4), Some(5))
        );

        let sealed_path = sealed[0];
        let sealed_report = crate::audit::chain::verify_file(sealed_path).expect("verify sealed");
        assert!(sealed_report.is_clean(), "{sealed_report:?}");
        assert_eq!(
            (sealed_report.records, sealed_report.last_seq),
            (3, Some(3))
        );
        assert_eq!(
            active_report.first_seq,
            sealed_report.last_seq.map(|s| s + 1)
        );
        cleanup(&dir);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_rotation_failure_marks_sink_down_then_recovers() {
        use std::os::unix::fs::PermissionsExt;

        let dir = scratch("down");
        let path = dir.join("audit.jsonl");
        let policy = JsonlPolicy {
            fsync: FsyncPolicy::Always,
            rotation: RotationPolicy {
                max_bytes: 200,
                daily: false,
            },
        };
        let sink = JsonlSink::open(path.clone(), policy).expect("open");

        sink.record(sample(AuditEvent::Lifecycle {
            phase: "before".to_owned(),
            detail: None,
        }))
        .await
        .expect("first record (rotation on writable dir succeeds)");
        assert_eq!(sink.health(), SinkHealth::Healthy);

        // A read-only directory makes the NEXT rename-based rotation fail
        // even though the append itself still works.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555))
            .expect("chmod dir read-only");
        let refused = sink
            .record(sample(AuditEvent::Lifecycle {
                phase: "during".to_owned(),
                detail: None,
            }))
            .await;
        assert!(refused.is_err(), "rotation against read-only dir must fail");
        assert_eq!(sink.health(), SinkHealth::Down);

        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755))
            .expect("restore dir perms");
        sink.record(sample(AuditEvent::Lifecycle {
            phase: "after".to_owned(),
            detail: None,
        }))
        .await
        .expect("record after recovery");
        assert_eq!(sink.health(), SinkHealth::Healthy);
        drop(sink);

        // Every persisted segment must remain verifiable.
        for entry in std::fs::read_dir(&dir).expect("dir") {
            let entry = entry.expect("entry");
            if entry.path().is_file() {
                let report = crate::audit::chain::verify_file(&entry.path()).expect("verify");
                assert!(
                    report.hash_mismatches.is_empty(),
                    "{}: {report:?}",
                    entry.path().display()
                );
            }
        }
        cleanup(&dir);
    }

    /// Replace character `from` with `to` inside the string VALUE of the
    /// nth (1-based) line without touching structural JSON bytes.
    /// Replace `needle` with `replacement` inside the nth (1-based) line,
    /// keeping the JSON structure intact so only the digest breaks.
    fn tamper_line_value(path: &Path, n: usize, needle: &str, replacement: &str) {
        let content = std::fs::read_to_string(path).expect("read");
        let mut lines: Vec<String> = content
            .lines()
            .map(std::string::ToString::to_string)
            .collect();
        let target = &mut lines[n - 1];
        *target = target.replacen(needle, replacement, 1);
        std::fs::write(path, lines.join("\n") + "\n").expect("write");
    }

    fn delete_line(path: &Path, n: usize) {
        let content = std::fs::read_to_string(path).expect("read");
        let lines: Vec<&str> = content.lines().collect();
        let kept: Vec<&str> = lines
            .iter()
            .enumerate()
            .filter(|(idx, _)| idx + 1 != n)
            .map(|(_, line)| *line)
            .collect();
        std::fs::write(path, kept.join("\n") + "\n").expect("write");
    }

    fn cleanup(dir: &Path) {
        let _ = std::fs::remove_dir_all(dir);
    }
}
