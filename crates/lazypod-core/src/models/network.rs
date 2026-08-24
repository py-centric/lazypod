use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Network {
    #[serde(rename = "name", alias = "Name", default)]
    pub name: String,
    #[serde(rename = "id", alias = "Id", alias = "ID", default)]
    pub id: String,
    #[serde(rename = "driver", alias = "Driver", default)]
    pub driver: String,
    #[serde(default)]
    pub engine: String,
}
