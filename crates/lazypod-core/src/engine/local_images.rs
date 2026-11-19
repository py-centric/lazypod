// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

use anyhow::Result;
use tokio::process::Command;

use super::budget::{PRUNE, REGISTRIES_WRITE, TAG_HISTORY};
use super::local::run_cmd_with_timeout;

pub(super) async fn configure_registries(registries_csv: &str) -> Result<()> {
    let registries_csv = registries_csv.to_string();
    let write_op = tokio::task::spawn_blocking(move || {
        let registry_list: Vec<&str> = registries_csv
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let formatted = registry_list
            .iter()
            .map(|s| format!("\"{s}\""))
            .collect::<Vec<String>>()
            .join(", ");

        let home = std::env::var("HOME").unwrap_or_else(|_| String::from("~"));
        let containers_dir = std::path::PathBuf::from(home).join(".config/containers");
        std::fs::create_dir_all(&containers_dir).ok();

        let conf_path = containers_dir.join("registries.conf");
        let new_line = format!("unqualified-search-registries = [{formatted}]");

        let existing_content = std::fs::read_to_string(&conf_path).unwrap_or_default();
        let mut new_lines = Vec::new();
        let mut replaced = false;

        for line in existing_content.lines() {
            if line.trim().starts_with("unqualified-search-registries") {
                new_lines.push(new_line.clone());
                replaced = true;
            } else {
                new_lines.push(line.to_string());
            }
        }

        if !replaced {
            if let Some(line) = new_lines.last() {
                if !line.is_empty() {
                    new_lines.push(String::new());
                }
            }
            new_lines.push(new_line);
        }

        new_lines.push(String::new());

        std::fs::write(conf_path, new_lines.join("\n"))
    });
    match tokio::time::timeout(std::time::Duration::from_millis(REGISTRIES_WRITE), write_op).await {
        Ok(Ok(Ok(()))) => Ok(()),
        Ok(Ok(Err(e))) => Err(e.into()),
        Ok(Err(e)) => Err(e.into()),
        Err(_) => Err(anyhow::anyhow!(
            "configure registries timed out after {REGISTRIES_WRITE}ms"
        )),
    }
}

pub(super) async fn prune_images(engines: &[String], all: bool) -> Result<String> {
    let args: &[&str] = if all {
        &["image", "prune", "-f", "-a"]
    } else {
        &["image", "prune", "-f"]
    };
    prune_resource(engines, args, "prune images").await
}

pub(super) async fn prune_volumes(engines: &[String]) -> Result<String> {
    prune_resource(engines, &["volume", "prune", "-f"], "prune volumes").await
}

pub(super) async fn prune_networks(engines: &[String]) -> Result<String> {
    prune_resource(engines, &["network", "prune", "-f"], "prune networks").await
}

async fn prune_resource(engines: &[String], args: &[&str], op: &str) -> Result<String> {
    let mut messages = Vec::new();
    let mut errors = Vec::new();

    for engine in engines {
        let mut cmd = Command::new(engine);
        cmd.args(args);
        match run_cmd_with_timeout(cmd, PRUNE, op).await {
            Ok(out) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let trimmed = stdout.trim();
                if trimmed.is_empty() {
                    messages.push(format!("{engine}: Pruned successfully"));
                } else {
                    messages.push(format!("{engine}: {trimmed}"));
                }
            }
            Ok(out) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                errors.push(format!("{engine}: {}", stderr.trim()));
            }
            Err(e) => errors.push(format!("{engine}: {e}")),
        }
    }

    if messages.is_empty() && !errors.is_empty() {
        return Err(anyhow::anyhow!("{}", errors.join("; ")));
    }

    Ok(messages.join("\n"))
}

pub(super) async fn tag_image(engine: &str, image_id: &str, target_tag: &str) -> Result<()> {
    let mut cmd = Command::new(engine);
    cmd.args(["tag", image_id, target_tag]);
    let output = run_cmd_with_timeout(cmd, TAG_HISTORY, "tag image").await?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow::anyhow!(
            "Failed to tag image {image_id} as {target_tag}: {}",
            stderr.trim()
        ));
    }
    Ok(())
}

pub(super) async fn get_image_history(engine: &str, image_id: &str) -> Result<Vec<String>> {
    let mut cmd = Command::new(engine);
    cmd.args(["history", "--no-trunc", image_id]);
    let output = run_cmd_with_timeout(cmd, TAG_HISTORY, "image history").await?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = Vec::new();
    for line in stdout.lines() {
        lines.push(line.to_string());
    }
    Ok(lines)
}
