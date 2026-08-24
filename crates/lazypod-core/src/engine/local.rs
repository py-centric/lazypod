use anyhow::Result;
use tokio::process::Command;

use super::budget::{
    ACTION, INSPECT, LOGS_SNAPSHOT, PRUNE, PULL, REGISTRIES_WRITE, RUN_OR_CREATE, SEARCH,
    TAG_HISTORY,
};
use super::client::EngineClient;
use super::parse::parse_json_output;
use crate::models::{Container, Image, Network, Pod, SearchResult, Volume};
use crate::resource_action::ResourceAction;

pub struct LocalEngines;

pub(super) async fn run_cmd_with_timeout(
    mut cmd: Command,
    timeout_ms: u64,
    operation: &str,
) -> std::io::Result<std::process::Output> {
    match tokio::time::timeout(std::time::Duration::from_millis(timeout_ms), cmd.output()).await {
        Ok(res) => res,
        Err(_) => Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            format!("{operation} timed out after {timeout_ms}ms"),
        )),
    }
}

#[async_trait::async_trait]
impl EngineClient for LocalEngines {
    async fn get_containers(&self, engines: &[String]) -> Result<Vec<Container>> {
        super::list::get_containers(engines).await
    }

    async fn get_images(&self, engines: &[String]) -> Result<Vec<Image>> {
        super::list::get_images(engines).await
    }

    async fn get_volumes(&self, engines: &[String]) -> Result<Vec<Volume>> {
        super::list::get_volumes(engines).await
    }

    async fn get_networks(&self, engines: &[String]) -> Result<Vec<Network>> {
        super::list::get_networks(engines).await
    }

    async fn get_pods(&self, engines: &[String]) -> Result<Vec<Pod>> {
        super::list::get_pods(engines).await
    }

    async fn action_container(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()> {
        let verb = action.cli_verb();
        let mut cmd = Command::new(engine);
        cmd.args([verb, id]);
        let output = run_cmd_with_timeout(cmd, ACTION, &format!("container {verb}")).await?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!(
                "Failed to {} container {}: {}",
                verb,
                id,
                stderr.trim()
            ));
        }
        Ok(())
    }

    async fn action_image(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()> {
        let verb = action.cli_verb();
        let mut cmd = Command::new(engine);
        cmd.args(["image", verb, id]);
        let output = run_cmd_with_timeout(cmd, ACTION, &format!("image {verb}")).await?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!(
                "Failed to {} image {}: {}",
                verb,
                id,
                stderr.trim()
            ));
        }
        Ok(())
    }

    async fn action_volume(&self, engine: &str, name: &str, action: ResourceAction) -> Result<()> {
        let verb = action.cli_verb();
        let mut cmd = Command::new(engine);
        cmd.args(["volume", verb, name]);
        let output = run_cmd_with_timeout(cmd, ACTION, &format!("volume {verb}")).await?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!(
                "Failed to {} volume {}: {}",
                verb,
                name,
                stderr.trim()
            ));
        }
        Ok(())
    }

    async fn action_network(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()> {
        let verb = action.cli_verb();
        let mut cmd = Command::new(engine);
        cmd.args(["network", verb, id]);
        let output = run_cmd_with_timeout(cmd, ACTION, &format!("network {verb}")).await?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!(
                "Failed to {} network {}: {}",
                verb,
                id,
                stderr.trim()
            ));
        }
        Ok(())
    }

    async fn action_pod(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()> {
        let verb = action.cli_verb();
        let mut cmd = Command::new(engine);
        cmd.args(["pod", verb, id]);
        let output = run_cmd_with_timeout(cmd, ACTION, &format!("pod {verb}")).await?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!(
                "Failed to {} pod {}: {}",
                verb,
                id,
                stderr.trim()
            ));
        }
        Ok(())
    }

    async fn run_container(
        &self,
        engine: &str,
        image: &str,
        name: &str,
        ports: &str,
        env: &str,
        command: &str,
    ) -> Result<()> {
        let mut cmd = Command::new(engine);
        cmd.arg("run").arg("-d");

        let name = name.trim();
        if !name.is_empty() {
            cmd.arg("--name").arg(name);
        }

        let ports = ports.trim();
        if !ports.is_empty() {
            cmd.arg("-p").arg(ports);
        }

        let env = env.trim();
        if !env.is_empty() {
            if let Some(words) = shlex::split(env) {
                for e in words {
                    cmd.arg("-e").arg(e);
                }
            } else {
                for e in env.split_whitespace() {
                    cmd.arg("-e").arg(e);
                }
            }
        }

        cmd.arg(image);

        let command = command.trim();
        if !command.is_empty() {
            if let Some(words) = shlex::split(command) {
                for arg in words {
                    cmd.arg(arg);
                }
            } else {
                for arg in command.split_whitespace() {
                    cmd.arg(arg);
                }
            }
        }

        let output = run_cmd_with_timeout(cmd, RUN_OR_CREATE, "run container").await?;
        if !output.status.success() {
            return Err(anyhow::anyhow!("Failed to run container: {output:?}"));
        }
        Ok(())
    }

    async fn create_pod(&self, engine: &str, name: &str, network: &str, share: &str) -> Result<()> {
        let mut cmd = Command::new(engine);
        cmd.arg("pod").arg("create");

        let name = name.trim();
        if !name.is_empty() {
            cmd.arg("--name").arg(name);
        }

        let network = network.trim();
        if !network.is_empty() {
            cmd.arg("--network").arg(network);
        }

        let share = share.trim();
        if !share.is_empty() {
            cmd.arg("--share").arg(share);
        }

        let output = run_cmd_with_timeout(cmd, RUN_OR_CREATE, "create pod").await?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!("Failed to create pod: {}", stderr.trim()));
        }
        Ok(())
    }

    async fn search_images(&self, engines: &[String], term: &str) -> Result<Vec<SearchResult>> {
        let mut all_results = Vec::new();
        for engine in engines {
            let mut cmd = Command::new(engine);
            cmd.args(["search", term, "--format", "json"]);
            let output = run_cmd_with_timeout(cmd, SEARCH, "search images").await;

            if let Ok(out) = output {
                if out.status.success() {
                    let parsed: Vec<SearchResult> = parse_json_output(&out.stdout);
                    all_results.extend(parsed);
                }
            }
        }
        Ok(all_results)
    }

    async fn pull_image(&self, engine: &str, image: &str) -> Result<()> {
        let mut cmd = Command::new(engine);
        cmd.args(["pull", image]);
        let output = run_cmd_with_timeout(cmd, PULL, "pull image").await?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!(
                "Failed to pull image {image}: {}",
                stderr.trim()
            ));
        }
        Ok(())
    }

    async fn get_container_logs(&self, engine: &str, id: &str, tail: usize) -> Result<Vec<String>> {
        let mut cmd = Command::new(engine);
        cmd.args(["logs", "--tail", &tail.to_string(), id]);
        let output = run_cmd_with_timeout(cmd, LOGS_SNAPSHOT, "container logs").await?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        let mut logs = Vec::new();
        for line in stdout.lines() {
            logs.push(line.to_string());
        }
        for line in stderr.lines() {
            logs.push(line.to_string());
        }
        Ok(logs)
    }

    async fn get_pod_logs(&self, engine: &str, pod_id: &str, tail: usize) -> Result<Vec<String>> {
        let mut cmd = Command::new(engine);
        cmd.args(["pod", "logs", "--tail", &tail.to_string(), pod_id]);
        let output = run_cmd_with_timeout(cmd, LOGS_SNAPSHOT, "pod logs").await?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        let mut logs = Vec::new();
        for line in stdout.lines() {
            logs.push(line.to_string());
        }
        for line in stderr.lines() {
            logs.push(line.to_string());
        }
        Ok(logs)
    }

    async fn get_container_inspect(&self, engine: &str, id: &str) -> Result<String> {
        let mut cmd = Command::new(engine);
        cmd.args(["inspect", id]);
        let output = run_cmd_with_timeout(cmd, INSPECT, "inspect resource").await?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!(
                "Failed to inspect {}: {}",
                id,
                stderr.trim()
            ));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        // Try to pretty-print the JSON
        match serde_json::from_str::<serde_json::Value>(&stdout) {
            Ok(val) => {
                Ok(serde_json::to_string_pretty(&val).unwrap_or_else(|_| stdout.to_string()))
            }
            Err(_) => Ok(stdout.to_string()),
        }
    }

    async fn configure_registries(&self, registries_csv: &str) -> Result<()> {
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
        match tokio::time::timeout(std::time::Duration::from_millis(REGISTRIES_WRITE), write_op)
            .await
        {
            Ok(Ok(Ok(()))) => Ok(()),
            Ok(Ok(Err(e))) => Err(e.into()),
            Ok(Err(e)) => Err(e.into()),
            Err(_) => Err(anyhow::anyhow!(
                "configure registries timed out after {REGISTRIES_WRITE}ms"
            )),
        }
    }

    async fn prune_images(&self, engines: &[String], all: bool) -> Result<String> {
        let mut messages = Vec::new();
        let mut errors = Vec::new();

        for engine in engines {
            let mut cmd = Command::new(engine);
            cmd.args(["image", "prune", "-f"]);
            if all {
                cmd.arg("-a");
            }
            let output = run_cmd_with_timeout(cmd, PRUNE, "prune images").await;
            match output {
                Ok(out) => {
                    if out.status.success() {
                        let stdout = String::from_utf8_lossy(&out.stdout);
                        let trimmed = stdout.trim();
                        if trimmed.is_empty() {
                            messages.push(format!("{engine}: Pruned successfully"));
                        } else {
                            messages.push(format!("{engine}: {trimmed}"));
                        }
                    } else {
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        errors.push(format!("{engine}: {}", stderr.trim()));
                    }
                }
                Err(e) => {
                    errors.push(format!("{engine}: {e}"));
                }
            }
        }

        if messages.is_empty() && !errors.is_empty() {
            return Err(anyhow::anyhow!("{}", errors.join("; ")));
        }

        Ok(messages.join("\n"))
    }

    async fn tag_image(&self, engine: &str, image_id: &str, target_tag: &str) -> Result<()> {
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

    async fn get_image_history(&self, engine: &str, image_id: &str) -> Result<Vec<String>> {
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
}
