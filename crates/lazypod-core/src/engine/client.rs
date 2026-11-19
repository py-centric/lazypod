use anyhow::Result;

use crate::models::{
    Container, ContainerStats, HostMetrics, Image, Network, Pod, SearchResult, Volume,
};
use crate::resource_action::ResourceAction;

#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
pub trait EngineClient: Send + Sync {
    async fn get_containers(&self, engines: &[String]) -> Result<Vec<Container>>;
    async fn get_images(&self, engines: &[String]) -> Result<Vec<Image>>;
    async fn get_volumes(&self, engines: &[String]) -> Result<Vec<Volume>>;
    async fn get_networks(&self, engines: &[String]) -> Result<Vec<Network>>;
    async fn get_pods(&self, engines: &[String]) -> Result<Vec<Pod>>;
    async fn get_container_stats(&self, _engines: &[String]) -> Result<Vec<ContainerStats>> {
        Ok(Vec::new())
    }
    async fn get_host_metrics(&self) -> HostMetrics {
        HostMetrics::default()
    }
    async fn action_container(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()>;
    async fn action_image(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()>;
    async fn action_volume(&self, engine: &str, name: &str, action: ResourceAction) -> Result<()>;
    async fn action_network(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()>;
    async fn action_pod(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()>;
    async fn run_container(
        &self,
        engine: &str,
        image: &str,
        name: &str,
        ports: &str,
        env: &str,
        command: &str,
    ) -> Result<()>;
    async fn create_pod(&self, engine: &str, name: &str, network: &str, share: &str) -> Result<()>;
    async fn search_images(&self, engines: &[String], term: &str) -> Result<Vec<SearchResult>>;
    async fn pull_image(&self, engine: &str, image: &str) -> Result<()>;
    async fn get_container_logs(&self, engine: &str, id: &str, tail: usize) -> Result<Vec<String>>;
    async fn get_pod_logs(&self, engine: &str, pod_id: &str, tail: usize) -> Result<Vec<String>>;
    async fn get_container_inspect(&self, engine: &str, id: &str) -> Result<String>;
    async fn configure_registries(&self, registries_csv: &str) -> Result<()>;
    async fn prune_images(&self, engines: &[String], all: bool) -> Result<String>;
    async fn prune_volumes(&self, _engines: &[String]) -> Result<String> {
        Ok(String::new())
    }
    async fn prune_networks(&self, _engines: &[String]) -> Result<String> {
        Ok(String::new())
    }
    async fn tag_image(&self, engine: &str, image_id: &str, target_tag: &str) -> Result<()>;
    async fn get_image_history(&self, engine: &str, image_id: &str) -> Result<Vec<String>>;
}
