use serde::{Deserialize, Serialize};

/// Container image search result returned by registry search commands.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SearchResult {
    /// Registry index or host serving the image.
    #[serde(alias = "Index", default)]
    pub index: String,
    /// Repository or image name.
    #[serde(alias = "Name", default)]
    pub name: String,
    /// Short repository description from the registry.
    #[serde(alias = "Description", default)]
    pub description: String,
    /// Community star count reported by the registry.
    #[serde(alias = "Stars", default)]
    pub stars: u32,
    /// Indicator whether the image is an official registry build.
    #[serde(alias = "Official", default)]
    pub official: String,
}
