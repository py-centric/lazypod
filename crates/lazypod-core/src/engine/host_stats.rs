// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Host resource metrics collection from Linux `/proc` and root filesystem.

use std::sync::Mutex;

use tokio::process::Command;

use crate::models::HostMetrics;

#[derive(Debug, Clone, Copy)]
struct CpuSample {
    total: u64,
    idle: u64,
}

static PREV_CPU: Mutex<Option<CpuSample>> = Mutex::new(None);
static PREV_CORES: Mutex<Vec<CpuSample>> = Mutex::new(Vec::new());

/// Collect a best-effort host resource snapshot. Missing `/proc` files on
/// non-Linux targets gracefully yield zeroes.
pub async fn collect_host_metrics() -> HostMetrics {
    let mut metrics = HostMetrics::default();

    if let Ok(stat) = tokio::fs::read_to_string("/proc/stat").await {
        let (sample, core_samples) = parse_proc_stat(&stat);
        metrics.cpu_cores = core_samples.len();
        if let Some(curr) = sample {
            metrics.cpu_percent = compute_cpu_delta(curr);
        }
        metrics.per_core_cpu = compute_per_core_deltas(&core_samples);
    }

    if let Ok(loadavg) = tokio::fs::read_to_string("/proc/loadavg").await {
        let (l1, l5, l15) = parse_proc_loadavg(&loadavg);
        metrics.load_avg_1m = l1;
        metrics.load_avg_5m = l5;
        metrics.load_avg_15m = l15;
    }

    if let Ok(meminfo) = tokio::fs::read_to_string("/proc/meminfo").await {
        let mem = parse_proc_meminfo(&meminfo);
        metrics.mem_total_bytes = mem.mem_total_bytes;
        metrics.mem_available_bytes = mem.mem_available_bytes;
        metrics.mem_used_bytes = mem.mem_used_bytes;
        metrics.swap_total_bytes = mem.swap_total_bytes;
        metrics.swap_used_bytes = mem.swap_used_bytes;
    }

    if let Ok(netdev) = tokio::fs::read_to_string("/proc/net/dev").await {
        let (rx, tx) = parse_proc_net_dev(&netdev);
        metrics.net_rx_bytes = rx;
        metrics.net_tx_bytes = tx;
    }

    if let Ok(output) = Command::new("df")
        .args(["-B1", "--output=size,used", "/"])
        .output()
        .await
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            let (total, used) = parse_df_output(&text);
            metrics.disk_total_bytes = total;
            metrics.disk_used_bytes = used;
        }
    }

    metrics
}

fn delta_pct(prev: Option<CpuSample>, curr: CpuSample) -> f64 {
    let pct = if let Some(prev) = prev {
        let total_diff = curr.total.saturating_sub(prev.total);
        let idle_diff = curr.idle.saturating_sub(prev.idle);
        if total_diff == 0 {
            0.0
        } else {
            ((total_diff.saturating_sub(idle_diff)) as f64 / total_diff as f64) * 100.0
        }
    } else if curr.total > 0 {
        ((curr.total.saturating_sub(curr.idle)) as f64 / curr.total as f64) * 100.0
    } else {
        0.0
    };
    pct.clamp(0.0, 100.0)
}

fn compute_cpu_delta(curr: CpuSample) -> f64 {
    let Ok(mut guard) = PREV_CPU.lock() else {
        return 0.0;
    };
    let pct = delta_pct(*guard, curr);
    *guard = Some(curr);
    pct
}

fn compute_per_core_deltas(curr_cores: &[CpuSample]) -> Vec<f64> {
    let Ok(mut guard) = PREV_CORES.lock() else {
        return Vec::new();
    };
    let out = curr_cores
        .iter()
        .enumerate()
        .map(|(i, &curr)| delta_pct(guard.get(i).copied(), curr))
        .collect();
    *guard = curr_cores.to_vec();
    out
}

fn parse_cpu_line_sample(rest: &str) -> Option<CpuSample> {
    let vals: Vec<u64> = rest
        .split_whitespace()
        .filter_map(|v| v.parse::<u64>().ok())
        .collect();
    if vals.len() >= 4 {
        let total: u64 = vals.iter().sum();
        let idle = vals[3].saturating_add(vals.get(4).copied().unwrap_or(0));
        Some(CpuSample { total, idle })
    } else {
        None
    }
}

fn parse_proc_stat(content: &str) -> (Option<CpuSample>, Vec<CpuSample>) {
    let mut aggregate = None;
    let mut cores = Vec::new();
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("cpu ") {
            aggregate = parse_cpu_line_sample(rest);
        } else if line.starts_with("cpu") && line.chars().nth(3).is_some_and(|c| c.is_ascii_digit())
        {
            if let Some((_, rest)) = line.split_once(' ') {
                if let Some(sample) = parse_cpu_line_sample(rest) {
                    cores.push(sample);
                }
            }
        }
    }
    (aggregate, cores)
}

fn parse_proc_loadavg(content: &str) -> (f64, f64, f64) {
    let mut parts = content.split_whitespace();
    let l1 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l5 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l15 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    (l1, l5, l15)
}

#[derive(Default)]
struct ParsedMem {
    mem_total_bytes: u64,
    mem_available_bytes: u64,
    mem_used_bytes: u64,
    swap_total_bytes: u64,
    swap_used_bytes: u64,
}

fn parse_proc_meminfo(content: &str) -> ParsedMem {
    let mut mem_total_kb = 0u64;
    let mut mem_avail_kb = 0u64;
    let mut mem_free_kb = 0u64;
    let mut swap_total_kb = 0u64;
    let mut swap_free_kb = 0u64;

    for line in content.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        let val = parts
            .next()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        match key {
            "MemTotal:" => mem_total_kb = val,
            "MemAvailable:" => mem_avail_kb = val,
            "MemFree:" => mem_free_kb = val,
            "SwapTotal:" => swap_total_kb = val,
            "SwapFree:" => swap_free_kb = val,
            _ => {}
        }
    }

    let avail_kb = if mem_avail_kb > 0 {
        mem_avail_kb
    } else {
        mem_free_kb
    };
    let used_kb = mem_total_kb.saturating_sub(avail_kb);
    let swap_used_kb = swap_total_kb.saturating_sub(swap_free_kb);

    ParsedMem {
        mem_total_bytes: mem_total_kb.saturating_mul(1024),
        mem_available_bytes: avail_kb.saturating_mul(1024),
        mem_used_bytes: used_kb.saturating_mul(1024),
        swap_total_bytes: swap_total_kb.saturating_mul(1024),
        swap_used_bytes: swap_used_kb.saturating_mul(1024),
    }
}

fn parse_proc_net_dev(content: &str) -> (u64, u64) {
    let mut rx_total = 0u64;
    let mut tx_total = 0u64;
    for line in content.lines().skip(2) {
        let Some((iface, stats)) = line.split_once(':') else {
            continue;
        };
        if iface.trim() == "lo" {
            continue;
        }
        let nums: Vec<u64> = stats
            .split_whitespace()
            .filter_map(|s| s.parse::<u64>().ok())
            .collect();
        if nums.len() >= 9 {
            rx_total = rx_total.saturating_add(nums[0]);
            tx_total = tx_total.saturating_add(nums[8]);
        }
    }
    (rx_total, tx_total)
}

fn parse_df_output(content: &str) -> (u64, u64) {
    let Some(data_line) = content.lines().nth(1) else {
        return (0, 0);
    };
    let mut parts = data_line.split_whitespace();
    let total = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let used = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (total, used)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_stat_and_cores() {
        let sample = "cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 50 0 25 400 25 0 0 0 0 0\ncpu1 50 0 25 400 25 0 0 0 0 0\n";
        let (agg, cores) = parse_proc_stat(sample);
        assert_eq!(cores.len(), 2);
        let agg = agg.expect("aggregate cpu sample");
        assert_eq!(agg.total, 1000);
        assert_eq!(agg.idle, 850);
    }

    #[test]
    fn parses_proc_meminfo_and_net() {
        let mem = "MemTotal:       16384000 kB\nMemFree:         2048000 kB\nMemAvailable:    8192000 kB\nSwapTotal:       2097152 kB\nSwapFree:        1048576 kB\n";
        let parsed = parse_proc_meminfo(mem);
        assert_eq!(parsed.mem_total_bytes, 16_384_000 * 1024);
        assert_eq!(parsed.mem_used_bytes, 8_192_000 * 1024);
        assert_eq!(parsed.swap_used_bytes, 1_048_576 * 1024);

        let net = "Inter-|\n face | bytes\n  lo: 1000 0 0 0 0 0 0 0 1000 0 0 0 0 0 0 0\neth0: 5000 0 0 0 0 0 0 0 3000 0 0 0 0 0 0 0\n";
        assert_eq!(parse_proc_net_dev(net), (5000, 3000));
    }

    #[test]
    fn parses_df_and_loadavg() {
        assert_eq!(
            parse_df_output("   Size    Used\n1000000  450000\n"),
            (1_000_000, 450_000)
        );
        assert_eq!(
            parse_proc_loadavg("0.42 0.35 0.28 1/234 5678\n"),
            (0.42, 0.35, 0.28)
        );
    }
}
