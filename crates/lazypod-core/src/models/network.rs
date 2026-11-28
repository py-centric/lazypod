use serde::{Deserialize, Serialize};

/// Container network descriptor returned by `podman` or `docker` network listings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Network {
    /// Human-readable network name.
    #[serde(rename = "name", alias = "Name", default)]
    pub name: String,
    /// Engine-assigned network ID.
    #[serde(rename = "id", alias = "Id", alias = "ID", default)]
    pub id: String,
    /// Network driver (for example `bridge` or `macvlan`).
    #[serde(rename = "driver", alias = "Driver", default)]
    pub driver: String,
    /// Owning engine identifier (`"podman"` or `"docker"`).
    #[serde(default)]
    pub engine: String,
}
