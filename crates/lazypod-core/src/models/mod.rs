//! Engine-agnostic resource models, split into single-purpose modules.
//!
//! All public types are re-exported here so existing paths
//! (e.g. `lazypod_core::models::Container`) compile unchanged.

pub mod container;
pub mod image;
pub mod inspect;
pub mod network;
pub mod pod;
pub mod pod_group;
pub mod search;
pub mod stats;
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
