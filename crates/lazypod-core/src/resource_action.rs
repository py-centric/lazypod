// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Deserialize, Serialize};

/// Typed lifecycle action that can be applied to a container engine resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceAction {
    /// Start a stopped container or pod.
    Start,
    /// Gracefully stop a running container or pod.
    Stop,
    /// Restart a container or pod.
    Restart,
    /// Forcibly kill a running container or pod (`SIGKILL`).
    Kill,
    /// Permanently remove a resource.
    Remove,
}

impl ResourceAction {
    /// CLI subcommand verb understood by both docker and podman.
    #[must_use]
    pub fn cli_verb(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
            Self::Kill => "kill",
            Self::Remove => "rm",
        }
    }

    /// True when the action destroys or forcibly terminates the target and
    /// therefore requires user confirmation before execution.
    #[must_use]
    pub fn destructive(self) -> bool {
        matches!(self, Self::Remove | Self::Kill)
    }
}

/// The kind of engine resource an action targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    /// Container instance.
    Container,
    /// Container image.
    Image,
    /// Named storage volume.
    Volume,
    /// Container network.
    Network,
    /// Podman pod.
    Pod,
}

impl ResourceKind {
    /// Human-readable lowercase name used in error messages and logs.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Container => "container",
            Self::Image => "image",
            Self::Volume => "volume",
            Self::Network => "network",
            Self::Pod => "pod",
        }
    }
}

/// Fully qualified reference to a resource living on a specific engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceRef {
    /// Kind of resource targeted.
    pub kind: ResourceKind,
    /// Owning engine identifier (`"podman"` or `"docker"`).
    pub engine: String,
    /// Engine-local identifier or name of the resource.
    pub id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_verbs() {
        assert_eq!(ResourceAction::Start.cli_verb(), "start");
        assert_eq!(ResourceAction::Stop.cli_verb(), "stop");
        assert_eq!(ResourceAction::Restart.cli_verb(), "restart");
        assert_eq!(ResourceAction::Kill.cli_verb(), "kill");
        assert_eq!(ResourceAction::Remove.cli_verb(), "rm");
    }

    #[test]
    fn test_destructive_classification() {
        assert!(!ResourceAction::Start.destructive());
        assert!(!ResourceAction::Stop.destructive());
        assert!(!ResourceAction::Restart.destructive());
        assert!(ResourceAction::Kill.destructive());
        assert!(ResourceAction::Remove.destructive());
    }

    #[test]
    fn test_serde_snake_case_roundtrip() {
        let serialized = serde_json::to_string(&ResourceAction::Remove).expect("serialize action");
        assert_eq!(serialized, r#""remove""#);
        let deserialized: ResourceAction =
            serde_json::from_str(&serialized).expect("deserialize action");
        assert_eq!(deserialized, ResourceAction::Remove);
    }

    #[test]
    fn test_resource_ref_serialization() {
        let reference = ResourceRef {
            kind: ResourceKind::Container,
            engine: "podman".into(),
            id: "abc123".into(),
        };
        let json = serde_json::to_string(&reference).expect("serialize ref");
        assert!(json.contains(r#""kind":"container""#));
        let back: ResourceRef = serde_json::from_str(&json).expect("deserialize ref");
        assert_eq!(back, reference);
    }

    #[test]
    fn test_resource_kind_names() {
        assert_eq!(ResourceKind::Container.as_str(), "container");
        assert_eq!(ResourceKind::Image.as_str(), "image");
        assert_eq!(ResourceKind::Volume.as_str(), "volume");
        assert_eq!(ResourceKind::Network.as_str(), "network");
        assert_eq!(ResourceKind::Pod.as_str(), "pod");
    }
}
