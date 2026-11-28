// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::models::{Container, Image, Network, Pod, PodGroup, SearchResult, Volume};

/// Serializable, transport-agnostic event emitted by core operations.
///
/// Frontends (TUI, headless clients, IPC bridges) receive these events and
/// map them onto their own internal action types.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CoreEvent {
    /// Full inventory refresh across all active engines.
    Snapshot {
        /// Running containers included in this snapshot.
        running: Vec<Container>,
        /// Stopped or exited containers included in this snapshot.
        stopped: Vec<Container>,
        /// Locally cached container images.
        images: Vec<Image>,
        /// Locally defined volumes.
        volumes: Vec<Volume>,
        /// Locally defined container networks.
        networks: Vec<Network>,
        /// Discovered Podman pods.
        pods: Vec<Pod>,
        /// Pre-grouped pod + container view. Defaults to empty so older TUI
        /// builds that do not read this field continue to work without changes.
        #[serde(default)]
        pod_groups: Vec<PodGroup>,
        /// Containers that do not belong to any pod. Defaults to empty for the
        /// same forward-compatibility reason as `pod_groups`.
        #[serde(default)]
        ungrouped_containers: Vec<Container>,
        /// Instant at which the snapshot was generated.
        generated_at: DateTime<Utc>,
    },
    /// Bounded log snapshot for the selected container or pod.
    LogsRefreshed {
        /// Collected log lines ordered chronologically.
        logs: Vec<String>,
    },
    /// Registry search results for a query.
    SearchResults {
        /// Matching registry entries returned by the engine.
        results: Vec<SearchResult>,
    },
    /// Raw inspect output for the selected resource.
    InspectResult {
        /// Pretty-printed JSON inspect payload.
        output: String,
    },
    /// Layer history for the selected image.
    ImageHistoryRefreshed {
        /// Human-readable image layer history lines.
        history: Vec<String>,
    },
    /// Prune finished with a human-readable summary per engine.
    PruneComplete {
        /// Summary message returned by the prune operation.
        message: String,
    },
    /// An image pull finished.
    PullComplete,
    /// A mutation (action, create, tag, registry write) finished.
    ActionComplete,
    /// An operation failed; carries a user-presentable message.
    Error {
        /// User-presentable error description.
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_event_tagged_roundtrip() {
        let json = serde_json::to_string(&CoreEvent::Error {
            message: "boom".into(),
        })
        .expect("serialize");
        assert_eq!(json, r#"{"type":"error","message":"boom"}"#);
        let back: CoreEvent = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(
            back,
            CoreEvent::Error {
                message: "boom".into()
            }
        );
    }

    #[test]
    fn test_pull_complete_tag() {
        let json = serde_json::to_string(&CoreEvent::PullComplete).expect("serialize");
        assert_eq!(json, r#"{"type":"pull_complete"}"#);
        let back: CoreEvent = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, CoreEvent::PullComplete);
    }

    #[test]
    fn test_snapshot_roundtrip_preserves_generated_at() {
        let event = CoreEvent::Snapshot {
            running: vec![],
            stopped: vec![],
            images: vec![],
            volumes: vec![],
            networks: vec![],
            pods: vec![],
            pod_groups: vec![],
            ungrouped_containers: vec![],
            generated_at: Utc::now(),
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(json.contains(r#""type":"snapshot""#));
        let back: CoreEvent = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, event);
    }

    #[test]
    fn test_snapshot_new_fields_serialize_as_empty_arrays() {
        let event = CoreEvent::Snapshot {
            running: vec![],
            stopped: vec![],
            images: vec![],
            volumes: vec![],
            networks: vec![],
            pods: vec![],
            pod_groups: vec![],
            ungrouped_containers: vec![],
            generated_at: Utc::now(),
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(
            json.contains(r#""pod_groups":[]"#),
            "missing pod_groups in: {json}"
        );
        assert!(
            json.contains(r#""ungrouped_containers":[]"#),
            "missing ungrouped_containers in: {json}"
        );
    }

    #[test]
    fn test_snapshot_new_fields_default_when_absent() {
        // A JSON payload without pod_groups / ungrouped_containers (old format)
        // must deserialize successfully with both fields defaulting to empty vecs.
        let json = r#"{
            "type": "snapshot",
            "running": [],
            "stopped": [],
            "images": [],
            "volumes": [],
            "networks": [],
            "pods": [],
            "generated_at": "2026-01-01T00:00:00Z"
        }"#;
        let event: CoreEvent = serde_json::from_str(json).expect("deserialize");
        match event {
            CoreEvent::Snapshot {
                pod_groups,
                ungrouped_containers,
                ..
            } => {
                assert!(
                    pod_groups.is_empty(),
                    "pod_groups should default to empty vec"
                );
                assert!(
                    ungrouped_containers.is_empty(),
                    "ungrouped_containers should default to empty vec"
                );
            }
            other => panic!("expected Snapshot, got {other:?}"),
        }
    }
}
