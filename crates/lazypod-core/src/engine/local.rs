use anyhow::Result;
use tokio::process::Command;

use super::budget::{ACTION, INSPECT, LOGS_SNAPSHOT, PULL, RUN_OR_CREATE, SEARCH};
use super::client::EngineClient;
use super::parse::parse_json_output;
use crate::models::{Container, Image, Network, Pod, SearchResult, Volume};
use crate::resource_action::ResourceAction;

/// Local [`EngineClient`] adapter executing `podman` and `docker` CLI subprocesses.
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

#[allow(clippy::double_must_use)]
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

    async fn get_container_stats(
        &self,
        engines: &[String],
    ) -> Result<Vec<crate::models::ContainerStats>> {
        super::container_stats::get_container_stats(engines).await
    }

    async fn get_host_metrics(&self) -> crate::models::HostMetrics {
        super::host_stats::collect_host_metrics().await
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
        super::local_images::configure_registries(registries_csv).await
    }

    async fn prune_images(&self, engines: &[String], all: bool) -> Result<String> {
        super::local_images::prune_images(engines, all).await
    }

    async fn prune_volumes(&self, engines: &[String]) -> Result<String> {
        super::local_images::prune_volumes(engines).await
    }

    async fn prune_networks(&self, engines: &[String]) -> Result<String> {
        super::local_images::prune_networks(engines).await
    }

    async fn tag_image(&self, engine: &str, image_id: &str, target_tag: &str) -> Result<()> {
        super::local_images::tag_image(engine, image_id, target_tag).await
    }

    async fn get_image_history(&self, engine: &str, image_id: &str) -> Result<Vec<String>> {
        super::local_images::get_image_history(engine, image_id).await
    }
}
