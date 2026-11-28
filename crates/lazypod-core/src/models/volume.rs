use serde::{Deserialize, Serialize};

/// Storage volume descriptor returned by `podman` or `docker` volume listings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Volume {
    /// Volume name.
    #[serde(rename = "name", alias = "Name", default)]
    pub name: String,
    /// Backing storage driver (for example `local`).
    #[serde(rename = "driver", alias = "Driver", default)]
    pub driver: String,
    /// Host filesystem mountpoint path.
    #[serde(rename = "mountpoint", alias = "Mountpoint", default)]
    pub mountpoint: String,
    /// Owning engine identifier (`"podman"` or `"docker"`).
    #[serde(default)]
    pub engine: String,
}
