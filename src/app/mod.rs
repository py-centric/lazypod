pub mod dispatcher;
pub mod forms;
pub mod input;
pub mod mouse;
mod reducer;
mod runner;
pub mod state;
pub mod stats_dispatcher;
#[cfg(test)]
mod tests;

use ratatui::widgets::ListState;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::mpsc;

use crate::action::Action;
pub use forms::*;
use lazypod_core::engine::{EngineClient, LocalEngines};
use lazypod_core::models::ResourceStatsSnapshot;
use lazypod_core::{Container, Image, Network, Pod, Volume};
pub use state::{DashboardSort, EngineView, PendingAction, Tab};

/// Central application state holding resource inventories, form states, and UI navigation indices.
#[allow(clippy::struct_excessive_bools)]
pub struct App {
    pub should_quit: bool,
    pub active_tab: Tab,
    pub running: Vec<Container>,
    pub stopped: Vec<Container>,
    pub images: Vec<Image>,
    pub volumes: Vec<Volume>,
    pub networks: Vec<Network>,
    pub pods: Vec<Pod>,
    pub selected_index: usize,
    pub running_index: usize,
    pub stopped_index: usize,
    pub images_index: usize,
    pub volumes_index: usize,
    pub networks_index: usize,
    pub pods_index: usize,
    pub show_confirmation: bool,
    pub create_container_form: Option<CreateContainerForm>,
    pub search_image_form: Option<SearchImageForm>,
    pub is_pulling: bool,
    pub container_logs: Vec<String>,
    pub logs_focused: bool,
    pub logs_state: ListState,
    pub pending_exec: Option<(String, String)>, // (engine, id)
    pub engine_view: EngineView,
    pub engine_client: Arc<dyn EngineClient>,
    pub show_help_tooltip: bool,
    pub direct_pull_form: Option<DirectPullForm>,
    pub configure_registries_form: Option<ConfigureRegistriesForm>,
    pub exec_form: Option<ExecForm>,
    pub pending_action: Option<(Tab, String, String, PendingAction)>,
    pub available_engines: Vec<String>,
    pub action_tx: Option<mpsc::UnboundedSender<Action>>,
    pub status_message: Option<String>,
    pub inspect_popup: Option<String>,
    pub inspect_scroll: u16,
    pub create_pod_form: Option<CreatePodForm>,
    pub filter_dangling_images: bool,
    pub tag_image_form: Option<TagImageForm>,
    pub image_history: Vec<String>,
    pub show_dashboard: bool,
    pub stats_snapshot: ResourceStatsSnapshot,
    pub host_cpu_history: Vec<u64>,
    pub dashboard_scroll: usize,
    pub collapsed_pods: HashSet<String>,
    pub stats_tick_counter: u8,
    pub is_filtering: bool,
    pub filter_query: String,
    pub dashboard_sort: DashboardSort,
    pub dashboard_sort_desc: bool,
    pub filter_orphaned: bool,
    pub volume_sizes: HashMap<String, u64>,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    /// Initialize a new App detecting available local container engines.
    #[must_use]
    pub fn new() -> Self {
        let mut available_engines = Vec::new();
        if std::process::Command::new("podman")
            .arg("--version")
            .output()
            .is_ok()
        {
            available_engines.push("podman".to_string());
        }
        if std::process::Command::new("docker")
            .arg("--version")
            .output()
            .is_ok()
        {
            available_engines.push("docker".to_string());
        }
        if available_engines.is_empty() {
            available_engines = vec!["podman".to_string(), "docker".to_string()];
        }

        Self {
            should_quit: false,
            active_tab: Tab::Running,
            running: Vec::new(),
            stopped: Vec::new(),
            images: Vec::new(),
            volumes: Vec::new(),
            networks: Vec::new(),
            pods: Vec::new(),
            selected_index: 0,
            running_index: 0,
            stopped_index: 0,
            images_index: 0,
            volumes_index: 0,
            networks_index: 0,
            pods_index: 0,
            show_confirmation: false,
            create_container_form: None,
            search_image_form: None,
            is_pulling: false,
            container_logs: Vec::new(),
            logs_focused: false,
            logs_state: ListState::default(),
            pending_exec: None,
            engine_view: EngineView::Both,
            engine_client: Arc::new(LocalEngines),
            show_help_tooltip: false,
            direct_pull_form: None,
            configure_registries_form: None,
            exec_form: None,
            pending_action: None,
            available_engines,
            action_tx: None,
            status_message: None,
            inspect_popup: None,
            inspect_scroll: 0,
            create_pod_form: None,
            filter_dangling_images: false,
            tag_image_form: None,
            image_history: Vec::new(),
            show_dashboard: false,
            stats_snapshot: ResourceStatsSnapshot::default(),
            host_cpu_history: Vec::new(),
            dashboard_scroll: 0,
            collapsed_pods: HashSet::new(),
            stats_tick_counter: 0,
            is_filtering: false,
            filter_query: String::new(),
            dashboard_sort: DashboardSort::default(),
            dashboard_sort_desc: true,
            filter_orphaned: false,
            volume_sizes: HashMap::new(),
        }
    }

    /// Select a dashboard sort column, or reverse direction if already active.
    pub fn set_or_toggle_dashboard_sort(&mut self, col: DashboardSort) {
        if self.dashboard_sort == col {
            self.dashboard_sort_desc = !self.dashboard_sort_desc;
        } else {
            self.dashboard_sort = col;
            self.dashboard_sort_desc = col.default_desc();
        }
        self.dashboard_scroll = 0;
    }

    /// Resolve `"Pod: <pod> / Container: <name>"` or `"Container: <name>"` users of a volume.
    #[must_use]
    pub fn volume_users(&self, vol_name: &str) -> Vec<String> {
        self.resource_users(|c| c.get_mounts().iter().any(|m| m == vol_name))
    }

    /// Resolve `"Pod: <pod> / Container: <name>"` or `"Container: <name>"` users of a network.
    #[must_use]
    pub fn network_users(&self, net_name: &str) -> Vec<String> {
        self.resource_users(|c| c.get_networks().iter().any(|n| n == net_name))
    }

    fn resource_users<F>(&self, matches: F) -> Vec<String>
    where
        F: Fn(&Container) -> bool,
    {
        let mut users = Vec::new();
        for c in self.running.iter().chain(self.stopped.iter()) {
            if matches(c) {
                let cname = c
                    .get_names()
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| c.id[..std::cmp::min(12, c.id.len())].to_string());
                let pod_label = c
                    .pod_name
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .or_else(|| {
                        c.pod_id.as_ref().and_then(|pid| {
                            self.pods
                                .iter()
                                .find(|p| &p.id == pid)
                                .map(|p| p.name.clone())
                        })
                    });
                if let Some(pod) = pod_label {
                    users.push(format!("Pod: {pod} / Container: {cname}"));
                } else {
                    users.push(format!("Container: {cname}"));
                }
            }
        }
        users
    }

    /// True if a volume has no referencing containers/pods.
    #[must_use]
    pub fn is_volume_orphaned(&self, v: &Volume) -> bool {
        self.volume_users(&v.name).is_empty()
    }

    /// True if a non-builtin network has no referencing containers/pods.
    #[must_use]
    pub fn is_network_orphaned(&self, n: &Network) -> bool {
        !matches!(n.name.as_str(), "podman" | "bridge" | "host" | "none")
            && self.network_users(&n.name).is_empty()
    }

    /// Get filtered list of images based on `filter_dangling_images` / `filter_orphaned` toggles.
    #[must_use]
    pub fn get_filtered_images(&self) -> Vec<&Image> {
        if self.filter_dangling_images || self.filter_orphaned {
            self.images.iter().filter(|i| i.is_dangling()).collect()
        } else {
            self.images.iter().collect()
        }
    }

    /// Construct an App with a custom or mock `EngineClient` (for testing).
    #[must_use]
    pub fn with_client(client: Box<dyn EngineClient>) -> Self {
        let mut app = Self::new();
        app.engine_client = Arc::from(client);
        app
    }

    /// Get active engines filtered by current `EngineView` and system availability.
    #[must_use]
    pub fn get_active_engines(&self) -> Vec<String> {
        let desired = match self.engine_view {
            EngineView::Both => vec!["docker".to_string(), "podman".to_string()],
            EngineView::Docker => vec!["docker".to_string()],
            EngineView::Podman => vec!["podman".to_string()],
        };
        desired
            .into_iter()
            .filter(|e| self.available_engines.contains(e))
            .collect()
    }

    /// Get the default engine for actions (prefers first active engine, fallback to docker).
    #[must_use]
    pub fn get_default_target_engine(&self) -> String {
        self.get_active_engines()
            .into_iter()
            .next()
            .unwrap_or_else(|| "docker".into())
    }

    /// Switch active tab, preserving selection indices.
    pub fn switch_to_tab(&mut self, new_tab: Tab) {
        self.save_current_index();
        self.active_tab = new_tab;
        self.load_current_index();
        self.logs_focused = false;
        self.logs_state.select(None);
    }

    /// Save the selected index for the current tab.
    pub fn save_current_index(&mut self) {
        match self.active_tab {
            Tab::Running => self.running_index = self.selected_index,
            Tab::Stopped => self.stopped_index = self.selected_index,
            Tab::Images => self.images_index = self.selected_index,
            Tab::Volumes => self.volumes_index = self.selected_index,
            Tab::Networks => self.networks_index = self.selected_index,
            Tab::Pods => self.pods_index = self.selected_index,
        }
    }

    /// Restore the selected index for the current tab.
    pub fn load_current_index(&mut self) {
        self.selected_index = match self.active_tab {
            Tab::Running => self.running_index,
            Tab::Stopped => self.stopped_index,
            Tab::Images => self.images_index,
            Tab::Volumes => self.volumes_index,
            Tab::Networks => self.networks_index,
            Tab::Pods => self.pods_index,
        };
    }

    /// Get count of items in the given tab.
    #[must_use]
    pub fn get_list_len_for_tab(&self, tab: &Tab) -> usize {
        match tab {
            Tab::Running => self.running.len(),
            Tab::Stopped => self.stopped.len(),
            Tab::Images => self.get_filtered_images().len(),
            Tab::Volumes => self.volumes.len(),
            Tab::Networks => self.networks.len(),
            Tab::Pods => self.pods.len(),
        }
    }

    /// Get the currently selected resource identifier tuple (Tab, engine, ID/Name).
    #[must_use]
    pub fn get_selected_resource(&self) -> Option<(Tab, String, String)> {
        match self.active_tab {
            Tab::Running | Tab::Stopped => {
                let list = if self.active_tab == Tab::Running {
                    &self.running
                } else {
                    &self.stopped
                };
                list.get(self.selected_index)
                    .map(|c| (self.active_tab.clone(), c.engine.clone(), c.id.clone()))
            }
            Tab::Images => self
                .get_filtered_images()
                .get(self.selected_index)
                .map(|i| (Tab::Images, i.engine.clone(), i.id.clone())),
            Tab::Volumes => self
                .volumes
                .get(self.selected_index)
                .map(|v| (Tab::Volumes, v.engine.clone(), v.name.clone())),
            Tab::Networks => self
                .networks
                .get(self.selected_index)
                .map(|n| (Tab::Networks, n.engine.clone(), n.id.clone())),
            Tab::Pods => self
                .pods
                .get(self.selected_index)
                .map(|p| (Tab::Pods, p.engine.clone(), p.id.clone())),
        }
    }

    /// Find related resources (e.g. running/stopped containers dependent on an image).
    pub fn get_related_resources(
        &self,
        resource_type: &Tab,
        id: &str,
    ) -> Vec<(Tab, String, String)> {
        let mut related = Vec::new();
        if resource_type == &Tab::Images {
            let image_names = self
                .images
                .iter()
                .find(|i| i.id == id)
                .map_or_else(Vec::new, lazypod_core::models::Image::get_names);

            for c in &self.running {
                if c.image == id || c.id == id || image_names.contains(&c.image) {
                    related.push((Tab::Running, c.engine.clone(), c.id.clone()));
                }
            }
            for c in &self.stopped {
                if c.image == id || c.id == id || image_names.contains(&c.image) {
                    related.push((Tab::Stopped, c.engine.clone(), c.id.clone()));
                }
            }
        }
        related
    }

    /// Propagate error message to UI status bar and tracing log.
    pub fn propagate_error(&mut self, message: String) {
        tracing::warn!("Runtime error: {message}");
        self.status_message = Some(message);
    }
}
