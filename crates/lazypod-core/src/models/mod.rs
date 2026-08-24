//! Engine-agnostic resource models, split into single-purpose modules.
//!
//! All public types are re-exported here so existing paths
//! (e.g. `lazypod_core::models::Container`) compile unchanged.

pub mod container;
pub mod image;
pub mod inspect;
pub mod network;
pub mod pod;
pub mod search;
pub mod volume;

pub use container::{Container, PortMapping};
pub use image::Image;
pub use inspect::{InspectInfo, InspectMount};
pub use network::Network;
pub use pod::{Pod, PodContainer};
pub use search::SearchResult;
pub use volume::Volume;
