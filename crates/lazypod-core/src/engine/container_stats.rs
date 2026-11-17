// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Container live resource stats collection for Podman and Docker engines.

use anyhow::Result;
use serde::Deserialize;
use tokio::process::Command;

use super::budget::STATS;
use super::local::run_cmd_with_timeout;
use crate::models::ContainerStats;

/// Collect live container resource stats across all active engines concurrently.
pub async fn get_container_stats(engines: &[String]) -> Result<Vec<ContainerStats>> {
    let mut set = tokio::task::JoinSet::new();
    for engine in engines {
        let engine = engine.clone();
        set.spawn(async move {
            let mut cmd = Command::new(&engine);
            if engine == "podman" {
                cmd.args(["stats", "--no-stream", "--format", "json"]);
            } else {
                cmd.args(["stats", "--no-stream", "--format", "{{json .}}"]);
            }
            match run_cmd_with_timeout(cmd, STATS, "stats").await {
                Ok(output) if output.status.success() => {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    parse_stats_output(&engine, &stdout)
                }
                Ok(output) => {
                    tracing::warn!(
                        engine = %engine,
                        stderr = %String::from_utf8_lossy(&output.stderr).trim(),
                        "container stats command failed"
                    );
                    Vec::new()
                }
                Err(err) => {
                    tracing::warn!(engine = %engine, error = %err, "container stats timed out or failed");
                    Vec::new()
                }
            }
        });
    }

    let mut all = Vec::new();
    while let Some(res) = set.join_next().await {
        if let Ok(rows) = res {
            all.extend(rows);
        }
    }
    Ok(all)
}

#[derive(Debug, Deserialize)]
struct RawStatsRow {
    #[serde(alias = "ID", alias = "id", alias = "Container")]
    id: Option<String>,
    #[serde(alias = "Name", alias = "name")]
    name: Option<String>,
    #[serde(alias = "CPUPerc", alias = "CPU", alias = "cpu_percent")]
    cpu: Option<serde_json::Value>,
    #[serde(alias = "MemUsage", alias = "mem_usage")]
    mem_usage: Option<String>,
    #[serde(alias = "MemPerc", alias = "mem_percent")]
    mem_perc: Option<serde_json::Value>,
    #[serde(alias = "NetIO", alias = "net_io")]
    net_io: Option<String>,
    #[serde(alias = "BlockIO", alias = "block_io")]
    block_io: Option<String>,
    #[serde(alias = "PIDs", alias = "pids")]
    pids: Option<serde_json::Value>,
}

/// Parse either a JSON array (Podman) or NDJSON lines (Docker) into `ContainerStats`.
#[must_use]
pub fn parse_stats_output(engine: &str, raw: &str) -> Vec<ContainerStats> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let rows: Vec<RawStatsRow> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else {
        trimmed
            .lines()
            .filter_map(|line| serde_json::from_str::<RawStatsRow>(line.trim()).ok())
            .collect()
    };

    rows.into_iter()
        .map(|row| row_to_stats(engine, row))
        .collect()
}

fn row_to_stats(engine: &str, row: RawStatsRow) -> ContainerStats {
    let (mem_used_bytes, mem_limit_bytes) = row.mem_usage.as_deref().map_or((0, 0), parse_io_pair);
    let (net_rx_bytes, net_tx_bytes) = row.net_io.as_deref().map_or((0, 0), parse_io_pair);
    let (block_read_bytes, block_write_bytes) =
        row.block_io.as_deref().map_or((0, 0), parse_io_pair);

    let cpu_percent = row.cpu.as_ref().map_or(0.0, parse_json_pct);
    let mem_percent = row.mem_perc.as_ref().map_or_else(
        || {
            if mem_limit_bytes > 0 {
                (mem_used_bytes as f64 / mem_limit_bytes as f64) * 100.0
            } else {
                0.0
            }
        },
        parse_json_pct,
    );
    let pids = row.pids.as_ref().map_or(0, parse_json_u64);

    ContainerStats {
        engine: engine.to_owned(),
        id: row.id.unwrap_or_default(),
        name: row.name.unwrap_or_default(),
        cpu_percent,
        mem_used_bytes,
        mem_limit_bytes,
        mem_percent,
        net_rx_bytes,
        net_tx_bytes,
        block_read_bytes,
        block_write_bytes,
        pids,
        ..ContainerStats::default()
    }
}

fn parse_json_pct(val: &serde_json::Value) -> f64 {
    match val {
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
        serde_json::Value::String(s) => s
            .trim()
            .trim_end_matches('%')
            .trim()
            .parse::<f64>()
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

fn parse_json_u64(val: &serde_json::Value) -> u64 {
    match val {
        serde_json::Value::Number(n) => n.as_u64().unwrap_or(0),
        serde_json::Value::String(s) => s.trim().parse::<u64>().unwrap_or(0),
        _ => 0,
    }
}

fn parse_io_pair(s: &str) -> (u64, u64) {
    let Some((left, right)) = s.split_once('/') else {
        return (parse_human_bytes(s), 0);
    };
    (parse_human_bytes(left), parse_human_bytes(right))
}

/// Parse human-readable byte sizes such as `12.5MiB`, `1.2GB`, `400kB`, `0B`.
#[must_use]
pub fn parse_human_bytes(input: &str) -> u64 {
    let s = input.trim();
    if s.is_empty() || s == "--" {
        return 0;
    }
    let split_idx = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let num: f64 = s[..split_idx].trim().parse().unwrap_or(0.0);
    let unit = s[split_idx..].trim().to_ascii_lowercase();
    let mult: f64 = match unit.as_str() {
        "b" | "" => 1.0,
        "kb" | "k" => 1_000.0,
        "kib" | "ki" => 1_024.0,
        "mb" | "m" => 1_000_000.0,
        "mib" | "mi" => 1_048_576.0,
        "gb" | "g" => 1_000_000_000.0,
        "gib" | "gi" => 1_073_741_824.0,
        "tb" | "t" => 1_000_000_000_000.0,
        "tib" | "ti" => 1_099_511_627_776.0,
        _ => 1.0,
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        (num * mult).max(0.0) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_podman_json_array() {
        let json = r#"[{"id":"abc123","name":"api","cpu_percent":"12.50%","mem_usage":"64MiB / 1GiB","mem_percent":"6.25%","net_io":"1.5kB / 2.5kB","block_io":"0B / 4MiB","pids":"7"}]"#;
        let out = parse_stats_output("podman", json);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "abc123");
        assert!((out[0].cpu_percent - 12.5).abs() < f64::EPSILON);
        assert_eq!(out[0].mem_used_bytes, 64 * 1_048_576);
        assert_eq!(out[0].mem_limit_bytes, 1_073_741_824);
        assert_eq!(out[0].net_rx_bytes, 1500);
        assert_eq!(out[0].net_tx_bytes, 2500);
        assert_eq!(out[0].block_write_bytes, 4 * 1_048_576);
        assert_eq!(out[0].pids, 7);
    }

    #[test]
    fn parses_docker_ndjson() {
        let ndjson = "{\"ID\":\"d1\",\"Name\":\"db\",\"CPUPerc\":\"1.25%\",\"MemUsage\":\"100MiB / 2GiB\",\"MemPerc\":\"4.88%\",\"NetIO\":\"10kB / 20kB\",\"BlockIO\":\"1MB / 2MB\",\"PIDs\":\"12\"}\n";
        let out = parse_stats_output("docker", ndjson);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].engine, "docker");
        assert_eq!(out[0].name, "db");
        assert_eq!(out[0].pids, 12);
    }
}
