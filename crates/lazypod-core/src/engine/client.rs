use anyhow::Result;

use crate::models::{
    Container, ContainerStats, HostMetrics, Image, Network, Pod, SearchResult, Volume,
};
use crate::resource_action::ResourceAction;

/// Async port abstracting local or remote container engine backends (`podman`, `docker`).
#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
pub trait EngineClient: Send + Sync {
    /// Lists all containers across the configured `engines`.
    async fn get_containers(&self, engines: &[String]) -> Result<Vec<Container>>;
    /// Lists all images across the configured `engines`.
    async fn get_images(&self, engines: &[String]) -> Result<Vec<Image>>;
    /// Lists all volumes across the configured `engines`.
    async fn get_volumes(&self, engines: &[String]) -> Result<Vec<Volume>>;
    /// Lists all networks across the configured `engines`.
    async fn get_networks(&self, engines: &[String]) -> Result<Vec<Network>>;
    /// Lists all pods across the configured `engines`.
    async fn get_pods(&self, engines: &[String]) -> Result<Vec<Pod>>;
    /// Collects live CPU/memory/I/O stats for running containers.
    async fn get_container_stats(&self, _engines: &[String]) -> Result<Vec<ContainerStats>> {
        Ok(Vec::new())
    }
    /// Collects host-level CPU, memory, and disk metrics.
    async fn get_host_metrics(&self) -> HostMetrics {
        HostMetrics::default()
    }
    /// Executes a lifecycle [`ResourceAction`] against a container.
    async fn action_container(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()>;
    /// Executes a [`ResourceAction`] against an image.
    async fn action_image(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()>;
    /// Executes a [`ResourceAction`] against a volume.
    async fn action_volume(&self, engine: &str, name: &str, action: ResourceAction) -> Result<()>;
    /// Executes a [`ResourceAction`] against a network.
    async fn action_network(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()>;
    /// Executes a lifecycle [`ResourceAction`] against a pod.
    async fn action_pod(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()>;
    /// Launches a new container on `engine` with optional ports, environment, and command.
    async fn run_container(
        &self,
        engine: &str,
        image: &str,
        name: &str,
        ports: &str,
        env: &str,
        command: &str,
    ) -> Result<()>;
    /// Creates a new pod on `engine` with the specified network and namespace sharing mode.
    async fn create_pod(&self, engine: &str, name: &str, network: &str, share: &str) -> Result<()>;
    /// Searches remote registries via `engines` for images matching `term`.
    async fn search_images(&self, engines: &[String], term: &str) -> Result<Vec<SearchResult>>;
    /// Pulls `image` from a registry using `engine`.
    async fn pull_image(&self, engine: &str, image: &str) -> Result<()>;
    /// Fetches up to `tail` log lines for container `id`.
    async fn get_container_logs(&self, engine: &str, id: &str, tail: usize) -> Result<Vec<String>>;
    /// Fetches up to `tail` log lines for pod `pod_id`.
    async fn get_pod_logs(&self, engine: &str, pod_id: &str, tail: usize) -> Result<Vec<String>>;
    /// Returns raw JSON inspect output for container `id`.
    async fn get_container_inspect(&self, engine: &str, id: &str) -> Result<String>;
    /// Writes unqualified-search registries configuration from a comma-separated list.
    async fn configure_registries(&self, registries_csv: &str) -> Result<()>;
    /// Prunes unused images across `engines`, optionally including all unreferenced images.
    async fn prune_images(&self, engines: &[String], all: bool) -> Result<String>;
    /// Prunes unused volumes across `engines`.
    async fn prune_volumes(&self, _engines: &[String]) -> Result<String> {
        Ok(String::new())
    }
    /// Prunes unused networks across `engines`.
    async fn prune_networks(&self, _engines: &[String]) -> Result<String> {
        Ok(String::new())
    }
    /// Adds `target_tag` to `image_id` on `engine`.
    async fn tag_image(&self, engine: &str, image_id: &str, target_tag: &str) -> Result<()>;
    /// Returns layer history lines for `image_id` on `engine`.
    async fn get_image_history(&self, engine: &str, image_id: &str) -> Result<Vec<String>>;
}
