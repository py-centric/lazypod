// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Hash-chain primitives for the audit log.
//!
//! Each record's digest is `sha256(prev_hash_bytes || canonical_json(record
//! with blank hash))`. Verification replays a JSONL file, recomputing every
//! digest and checking sequence continuity so tampering surfaces as either
//! a hash mismatch or a gap.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::types::AuditRecord;
/// Outcome of replaying an audit file to resume its chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainResume {
    /// Sequence number of the last complete record (0 when absent).
    pub last_seq: u64,
    /// Digest of the last complete record (genesis when absent).
    pub last_hash: String,
}

/// Result of scanning a file for [`ChainResume`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeScan {
    /// Resume point; `None` for new or empty files.
    pub resume: Option<ChainResume>,
    /// Byte offset just past the last complete, parseable line.
    pub good_offset: u64,
    /// True when trailing bytes did not form a complete record.
    pub truncated_tail: bool,
}

/// Compute the digest binding `record` to its predecessor.
///
/// The record's own `hash` slot is treated as empty during hashing so the
/// digest never covers itself. Callers must set `record.prev_hash` before
/// invoking this: the predecessor bytes are the hex string encoded ASCII.
#[must_use]
pub fn compute_record_hash(record_with_prev: &AuditRecord) -> String {
    let mut blanked = record_with_prev.clone();
    blanked.hash = String::new();
    let payload = super::types::canonical_json(&blanked);

    let mut hasher = Sha256::new();
    hasher.update(record_with_prev.prev_hash.as_bytes());
    hasher.update(payload.as_bytes());
    encode_hex(&hasher.finalize())
}

/// Lowercase hexadecimal encoding of raw digest bytes.
#[must_use]
pub fn encode_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Scan an existing audit file to find where a fresh writer must resume.
///
/// Tolerates a truncated final line (crash mid-write): the partial bytes
/// are reported through [`ResumeScan::truncated_tail`] and
/// [`ResumeScan::good_offset`] so the caller can repair the file.
///
/// # Errors
/// Returns I/O failures encountered while reading.
pub fn scan_resume<R: Read>(reader: R) -> std::io::Result<ResumeScan> {
    let mut buffered = BufReader::new(reader);
    let mut offset = 0_u64;
    let mut good_offset = 0_u64;
    let mut truncated_tail = false;
    let mut last: Option<ChainResume> = None;
    let mut buffer: Vec<u8> = Vec::with_capacity(512);

    loop {
        buffer.clear();
        let read = buffered.read_until(b'\n', &mut buffer)?;
        if read == 0 {
            break;
        }
        let ends_newline = buffer.last().is_some_and(|byte| *byte == b'\n');
        match serde_json::from_slice::<AuditRecord>(&buffer) {
            Ok(record) => {
                offset += read as u64;
                good_offset = offset;
                last = Some(ChainResume {
                    last_seq: record.seq,
                    last_hash: record.hash,
                });
            }
            Err(_) => {
                if ends_newline {
                    // Malformed but fully written line: skip past it and
                    // keep looking for later records.
                    offset += read as u64;
                } else {
                    truncated_tail = true;
                    break;
                }
            }
        }
    }

    Ok(ResumeScan {
        resume: last,
        good_offset,
        truncated_tail,
    })
}

/// Convenience wrapper reading the resume state directly from a path.
///
/// # Errors
/// Propagates filesystem errors; a missing file yields a genesis scan.
pub fn scan_resume_path(path: &Path) -> std::io::Result<ResumeScan> {
    match std::fs::File::open(path) {
        Ok(file) => scan_resume(BufReader::new(file)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(ResumeScan {
            resume: None,
            good_offset: 0,
            truncated_tail: false,
        }),
        Err(err) => Err(err),
    }
}

/// Verifier output describing the integrity of one audit file.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct ChainReport {
    /// Number of complete, parseable records.
    pub records: u64,
    /// Sequence of the first record seen.
    pub first_seq: Option<u64>,
    /// Sequence of the last record seen.
    pub last_seq: Option<u64>,
    /// Missing sequence numbers between records that were present.
    pub gaps: Vec<u64>,
    /// Sequences whose recomputed digest or lineage link failed.
    pub hash_mismatches: Vec<u64>,
    /// Complete lines that could not be parsed at all.
    pub malformed_lines: u64,
    /// True when trailing bytes were cut mid-record.
    pub truncated_tail: bool,
}

impl ChainReport {
    /// True when the chain shows no tampering indicators.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.gaps.is_empty()
            && self.hash_mismatches.is_empty()
            && self.malformed_lines == 0
            && !self.truncated_tail
    }
}

/// Replay a JSONL audit stream and report integrity findings.
///
/// A pristine stream produced by [`super::sink::JsonlSink`] reports zero
/// gaps and zero mismatches. Flipping any recorded bit, deleting a line,
/// or truncating the tail is detected.
///
/// # Errors
/// Returns I/O failures encountered while reading.
pub fn verify_chain<R: BufRead>(mut reader: R) -> std::io::Result<ChainReport> {
    let mut report = ChainReport::default();
    let mut expected_next: Option<u64> = None;
    let mut prev_stored_hash: Option<String> = None;
    let mut buffer: Vec<u8> = Vec::with_capacity(512);

    loop {
        buffer.clear();
        let read = reader.read_until(b'\n', &mut buffer)?;
        if read == 0 {
            break;
        }
        let ends_newline = buffer.last().is_some_and(|byte| *byte == b'\n');

        match serde_json::from_slice::<AuditRecord>(&buffer) {
            Ok(record) => {
                ingest(
                    &mut report,
                    &mut expected_next,
                    &mut prev_stored_hash,
                    &record,
                );
            }
            Err(_) => {
                if ends_newline {
                    report.malformed_lines += 1;
                } else {
                    report.truncated_tail = true;
                    break;
                }
            }
        }
    }

    Ok(report)
}

fn ingest(
    report: &mut ChainReport,
    expected_next: &mut Option<u64>,
    prev_stored_hash: &mut Option<String>,
    record: &AuditRecord,
) {
    // Sequence continuity: fill gaps, flag regressions/duplicates.
    match (*expected_next, record.seq) {
        (Some(expected), seq) if seq > expected => {
            let mut missing = expected;
            while missing < seq {
                report.gaps.push(missing);
                missing += 1;
            }
        }
        (Some(expected), seq) if seq <= expected.saturating_sub(1) => {
            // Rewound or duplicated sequence number.
            report.hash_mismatches.push(seq);
        }
        _ => {}
    }

    // Lineage link: this record must name its immediate predecessor.
    if let Some(prev_hash) = prev_stored_hash {
        if &record.prev_hash != prev_hash {
            report.hash_mismatches.push(record.seq);
        }
    }

    // Self-consistency: recomputed digest must equal the stored digest.
    if compute_record_hash(record) != record.hash {
        report.hash_mismatches.push(record.seq);
    }

    if report.first_seq.is_none() {
        report.first_seq = Some(record.seq);
    }
    report.last_seq = Some(record.seq);
    *expected_next = Some(record.seq + 1);
    *prev_stored_hash = Some(record.hash.clone());
    report.records += 1;
}

/// Verify the audit file at `path`.
///
/// # Errors
/// Returns filesystem errors while opening or reading.
pub fn verify_file(path: &Path) -> std::io::Result<ChainReport> {
    verify_chain(BufReader::new(std::fs::File::open(path)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::sink::AuditSink as _;
    use crate::audit::types::{AuditEvent, AUDIT_SCHEMA_VERSION, GENESIS_HASH};
    use uuid::Uuid;

    fn sample(event: AuditEvent) -> AuditRecord {
        AuditRecord::pending(Uuid::nil(), "tester", "127.0.0.1", "ok", event)
    }

    #[test]
    fn test_compute_hash_is_deterministic_and_covers_content() {
        let mut first = sample(AuditEvent::ConfigLoaded {
            config_hash: "h".to_owned(),
        });
        first.prev_hash = GENESIS_HASH.to_owned();
        let hash_a = compute_record_hash(&first);
        let hash_b = compute_record_hash(&first);
        assert_eq!(hash_a, hash_b);
        assert_eq!(hash_a.len(), 64, "sha256 hex length");

        let mut mutated = sample(AuditEvent::ConfigLoaded {
            config_hash: "different".to_owned(),
        });
        mutated.prev_hash = GENESIS_HASH.to_owned();
        assert_ne!(compute_record_hash(&mutated), hash_a, "content matters");

        let shortened = format!("{}1", &GENESIS_HASH[..63]);
        first.prev_hash = shortened;
        assert_ne!(
            compute_record_hash(&first),
            hash_a,
            "predecessor hash matters"
        );
    }

    #[test]
    fn test_scan_resume_on_missing_file_is_genesis() {
        let scan = scan_resume_path(Path::new("/nonexistent/audit.jsonl")).expect("scan");
        assert!(scan.resume.is_none());
        assert!(!scan.truncated_tail);
    }

    #[tokio::test]
    async fn test_scan_resume_reads_last_complete_record() {
        let dir = tempfile_dir("resume-scan");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("audit.jsonl");
        let sink = crate::audit::sink::JsonlSink::open(
            path.clone(),
            crate::audit::sink::JsonlPolicy::testing(),
        )
        .expect("open");
        for i in 0..3 {
            sink.record(sample(AuditEvent::Lifecycle {
                phase: format!("phase-{i}"),
                detail: None,
            }))
            .await
            .expect("record");
        }
        drop(sink);

        let scan = scan_resume_path(&path).expect("scan");
        let resume = scan.resume.expect("resume present");
        assert_eq!(resume.last_seq, 3);
        assert!(!scan.truncated_tail);

        let file_len = std::fs::metadata(&path).expect("meta").len();
        assert_eq!(scan.good_offset, file_len);
        cleanup(&dir);
    }

    #[test]
    fn test_verify_empty_stream_is_clean() {
        let report = verify_chain(&b""[..]).expect("verify");
        assert!(report.is_clean());
        assert_eq!(report.records, 0);
        assert_eq!(report.first_seq, None);
    }

    fn tempfile_dir(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "lazypod-audit-chain-{tag}-{}-{nanos}",
            std::process::id()
        ))
    }

    fn cleanup(dir: &Path) {
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_schema_version_constant_shape() {
        // Guards against accidental schema bumps breaking roundtrips.
        assert_eq!(AUDIT_SCHEMA_VERSION, 1);
    }
}
