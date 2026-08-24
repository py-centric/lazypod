//! List operations for `LocalEngines`: containers, images, volumes,
//! networks, and pods. Extracted verbatim from the original implementation;
//! `local.rs` delegates to these free functions so each module stays small.

use anyhow::Result;
use tokio::process::Command;

use super::budget::{LIST, LIST_IMAGES};
use super::parse::parse_json_output;
use crate::models::{Container, Image, Network, Pod, Volume};

pub(super) async fn get_containers(engines: &[String]) -> Result<Vec<Container>> {
    let mut handles = Vec::new();
    for engine in engines {
        let engine = engine.clone();
        handles.push(tokio::spawn(async move {
            let mut cmd = Command::new(&engine);
            cmd.args(["ps", "-a", "--format", "json"]);
            // Podman: include --pod flag so PodID field is populated
            if engine == "podman" {
                cmd.arg("--pod");
            }
            let output = super::local::run_cmd_with_timeout(cmd, LIST, "list resources").await;
            (engine, output)
        }));
    }

    let mut results = Vec::new();
    for handle in handles {
        if let Ok(res) = handle.await {
            results.push(res);
        }
    }

    let mut all_containers = Vec::new();
    let mut errors = Vec::new();

    for (engine, output) in results {
        match output {
            Ok(out) => {
                if out.status.success() {
                    let mut parsed: Vec<Container> = parse_json_output(&out.stdout);
                    tracing::debug!("{engine} ps returned {} containers", parsed.len());
                    for item in &mut parsed {
                        item.engine.clone_from(&engine);
                    }
                    all_containers.extend(parsed);
                } else {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if !stderr.trim().is_empty() {
                        tracing::warn!("{engine} ps error: {}", stderr.trim());
                        errors.push(format!("{engine}: {}", stderr.trim()));
                    }
                }
            }
            Err(e) => {
                tracing::warn!("Failed to execute {engine}: {e}");
                errors.push(format!("{engine}: {e}"));
            }
        }
    }

    if all_containers.is_empty() && !errors.is_empty() && errors.len() == engines.len() {
        return Err(anyhow::anyhow!("{}", errors.join("; ")));
    }

    Ok(all_containers)
}

pub(super) async fn get_images(engines: &[String]) -> Result<Vec<Image>> {
    let mut handles = Vec::new();
    for engine in engines {
        let engine = engine.clone();
        handles.push(tokio::spawn(async move {
            let mut cmd = Command::new(&engine);
            cmd.args(["images", "-a", "--format", "{{json .}}"]);
            let output = super::local::run_cmd_with_timeout(cmd, LIST_IMAGES, "list images").await;
            (engine, output)
        }));
    }

    let mut results = Vec::new();
    for handle in handles {
        if let Ok(res) = handle.await {
            results.push(res);
        }
    }

    let mut all_images = Vec::new();
    let mut errors = Vec::new();

    for (engine, output) in results {
        match output {
            Ok(out) => {
                if out.status.success() {
                    let mut parsed: Vec<Image> = parse_json_output(&out.stdout);
                    tracing::debug!("{engine} images returned {} images", parsed.len());
                    for item in &mut parsed {
                        item.engine.clone_from(&engine);
                    }
                    all_images.extend(parsed);
                } else {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if !stderr.trim().is_empty() {
                        tracing::warn!("{engine} images error: {}", stderr.trim());
                        errors.push(format!("{engine}: {}", stderr.trim()));
                    }
                }
            }
            Err(e) => {
                tracing::warn!("Failed to execute {engine}: {e}");
                errors.push(format!("{engine}: {e}"));
            }
        }
    }

    if all_images.is_empty() && !errors.is_empty() && errors.len() == engines.len() {
        return Err(anyhow::anyhow!("{}", errors.join("; ")));
    }

    Ok(all_images)
}

pub(super) async fn get_volumes(engines: &[String]) -> Result<Vec<Volume>> {
    let mut handles = Vec::new();
    for engine in engines {
        let engine = engine.clone();
        handles.push(tokio::spawn(async move {
            let mut cmd = Command::new(&engine);
            cmd.args(["volume", "ls", "--format", "json"]);
            let output = super::local::run_cmd_with_timeout(cmd, LIST, "list resources").await;
            (engine, output)
        }));
    }

    let mut results = Vec::new();
    for handle in handles {
        if let Ok(res) = handle.await {
            results.push(res);
        }
    }

    let mut all_volumes = Vec::new();
    let mut errors = Vec::new();

    for (engine, output) in results {
        match output {
            Ok(out) => {
                if out.status.success() {
                    let mut parsed: Vec<Volume> = parse_json_output(&out.stdout);
                    tracing::debug!("{engine} volume ls returned {} volumes", parsed.len());
                    for item in &mut parsed {
                        item.engine.clone_from(&engine);
                    }
                    all_volumes.extend(parsed);
                } else {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if !stderr.trim().is_empty() {
                        tracing::warn!("{engine} volume ls error: {}", stderr.trim());
                        errors.push(format!("{engine}: {}", stderr.trim()));
                    }
                }
            }
            Err(e) => {
                tracing::warn!("Failed to execute {engine}: {e}");
                errors.push(format!("{engine}: {e}"));
            }
        }
    }

    if all_volumes.is_empty() && !errors.is_empty() && errors.len() == engines.len() {
        return Err(anyhow::anyhow!("{}", errors.join("; ")));
    }

    Ok(all_volumes)
}

pub(super) async fn get_networks(engines: &[String]) -> Result<Vec<Network>> {
    let mut handles = Vec::new();
    for engine in engines {
        let engine = engine.clone();
        handles.push(tokio::spawn(async move {
            let mut cmd = Command::new(&engine);
            cmd.args(["network", "ls", "--format", "json"]);
            let output = super::local::run_cmd_with_timeout(cmd, LIST, "list resources").await;
            (engine, output)
        }));
    }

    let mut results = Vec::new();
    for handle in handles {
        if let Ok(res) = handle.await {
            results.push(res);
        }
    }

    let mut all_networks = Vec::new();
    let mut errors = Vec::new();

    for (engine, output) in results {
        match output {
            Ok(out) => {
                if out.status.success() {
                    let mut parsed: Vec<Network> = parse_json_output(&out.stdout);
                    tracing::debug!("{engine} network ls returned {} networks", parsed.len());
                    for item in &mut parsed {
                        item.engine.clone_from(&engine);
                    }
                    all_networks.extend(parsed);
                } else {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if !stderr.trim().is_empty() {
                        tracing::warn!("{engine} network ls error: {}", stderr.trim());
                        errors.push(format!("{engine}: {}", stderr.trim()));
                    }
                }
            }
            Err(e) => {
                tracing::warn!("Failed to execute {engine}: {e}");
                errors.push(format!("{engine}: {e}"));
            }
        }
    }

    if all_networks.is_empty() && !errors.is_empty() && errors.len() == engines.len() {
        return Err(anyhow::anyhow!("{}", errors.join("; ")));
    }

    Ok(all_networks)
}

pub(super) async fn get_pods(engines: &[String]) -> Result<Vec<Pod>> {
    let mut handles = Vec::new();
    for engine in engines {
        let engine = engine.clone();
        handles.push(tokio::spawn(async move {
            if engine == "docker" {
                return (
                    engine,
                    Ok(std::process::Output {
                        status: std::os::unix::process::ExitStatusExt::from_raw(0),
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                    }),
                );
            }
            let mut cmd = Command::new(&engine);
            cmd.args(["pod", "ps", "--format", "json"]);
            let output = super::local::run_cmd_with_timeout(cmd, LIST, "list resources").await;
            (engine, output)
        }));
    }

    let mut results = Vec::new();
    for handle in handles {
        if let Ok(res) = handle.await {
            results.push(res);
        }
    }

    let mut all_pods = Vec::new();
    let mut errors = Vec::new();

    for (engine, output) in results {
        if engine == "docker" {
            continue;
        }
        match output {
            Ok(out) => {
                if out.status.success() {
                    let mut parsed: Vec<Pod> = parse_json_output(&out.stdout);
                    tracing::debug!("{engine} pod ps returned {} pods", parsed.len());
                    for item in &mut parsed {
                        item.engine.clone_from(&engine);
                    }
                    all_pods.extend(parsed);
                } else {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if !stderr.trim().is_empty() {
                        tracing::warn!("{engine} pod ps error: {}", stderr.trim());
                        errors.push(format!("{engine}: {}", stderr.trim()));
                    }
                }
            }
            Err(e) => {
                tracing::warn!("Failed to execute {engine}: {e}");
                errors.push(format!("{engine}: {e}"));
            }
        }
    }

    if all_pods.is_empty() && !errors.is_empty() && engines.contains(&"podman".to_string()) {
        return Err(anyhow::anyhow!("{}", errors.join("; ")));
    }

    Ok(all_pods)
}
