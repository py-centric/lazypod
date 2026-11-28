//! Engine-agnostic resource models, split into single-purpose modules.
//!
//! All public types are re-exported here so existing paths
//! (e.g. `lazypod_core::models::Container`) compile unchanged.

/// Container model and port mapping helpers.
pub mod container;
/// Container image model and tag/size helpers.
pub mod image;
/// Parsed `inspect` metadata and mount descriptors.
pub mod inspect;
/// Container network model.
pub mod network;
/// Podman pod and pod-container models.
pub mod pod;
/// Pod grouping and aggregate status helpers.
pub mod pod_group;
/// Registry image search result model.
pub mod search;
/// Container and host resource usage statistics models.
pub mod stats;
/// Storage volume model.
pub mod volume;

pub use container::{Container, PortMapping};
pub use image::Image;
pub use inspect::{InspectInfo, InspectMount};
pub use network::Network;
pub use pod::{Pod, PodContainer};
pub use pod_group::{build_pod_groups, AggregateStatus, PodGroup};
pub use search::SearchResult;
pub use stats::{
    build_resource_stats_snapshot, ContainerStats, HostMetrics, PodStats, ResourceStatsSnapshot,
};
pub use volume::Volume;
