use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Volume {
    #[serde(rename = "name", alias = "Name", default)]
    pub name: String,
    #[serde(rename = "driver", alias = "Driver", default)]
    pub driver: String,
    #[serde(rename = "mountpoint", alias = "Mountpoint", default)]
    pub mountpoint: String,
    #[serde(default)]
    pub engine: String,
}
