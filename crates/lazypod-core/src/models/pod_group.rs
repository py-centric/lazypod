use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::{Container, Pod};

// ═══════════════════════════════════════════════════════════════════════════════
// AGGREGATE STATUS
// ═══════════════════════════════════════════════════════════════════════════════

/// Aggregate lifecycle status derived from the running state of member containers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AggregateStatus {
    /// All member containers are running.
    Running,
    /// At least one but not all member containers are running.
    Degraded,
    /// At least one member container exists and none are running.
    Stopped,
    /// The pod has no member containers.
    Empty,
}

// ═══════════════════════════════════════════════════════════════════════════════
// POD GROUP
// ═══════════════════════════════════════════════════════════════════════════════

/// A pod record together with its fully resolved member containers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PodGroup {
    /// The pod metadata record.
    pub pod: Pod,
    /// Fully resolved member containers (all fields populated by the engine).
    pub containers: Vec<Container>,
    /// Computed aggregate status from member container states.
    pub aggregate_status: AggregateStatus,
}

impl PodGroup {
    /// Compute the aggregate status from a slice of containers.
    ///
    /// - `Empty`   - containers list is empty
    /// - `Running` - every container satisfies `is_running()`
    /// - `Degraded`- at least one but not all containers are running
    /// - `Stopped` - no container is running and the list is non-empty
    #[must_use]
    pub fn compute_aggregate_status(containers: &[Container]) -> AggregateStatus {
        if containers.is_empty() {
            return AggregateStatus::Empty;
        }
        let running_count = containers.iter().filter(|c| c.is_running()).count();
        match running_count {
            0 => AggregateStatus::Stopped,
            n if n == containers.len() => AggregateStatus::Running,
            _ => AggregateStatus::Degraded,
        }
    }
}

// ===============================================================================
// GROUPING FUNCTION
// ===============================================================================

/// Join pods and containers into `PodGroup`s plus a list of ungrouped containers.
///
/// A container is a member of a `PodGroup` when its `pod_id` matches the pod's
/// `id`. Containers whose `pod_id` references no known pod, or have no `pod_id`,
/// land in the returned `ungrouped_containers` vector.
///
/// The algorithm is O(n + m): one `HashMap` pass over pods, one classification
/// pass over containers.
#[must_use]
pub fn build_pod_groups(
    pods: Vec<Pod>,
    containers: Vec<Container>,
) -> (Vec<PodGroup>, Vec<Container>) {
    // Build an index: pod_id → position in the output vec.
    let mut pod_index: HashMap<String, usize> = HashMap::with_capacity(pods.len());
    let mut groups: Vec<(Pod, Vec<Container>)> = pods
        .into_iter()
        .enumerate()
        .map(|(i, pod)| {
            pod_index.insert(pod.id.clone(), i);
            (pod, Vec::new())
        })
        .collect();

    let mut ungrouped: Vec<Container> = Vec::new();

    for container in containers {
        match container
            .pod_id
            .as_deref()
            .filter(|id| !id.is_empty())
            .and_then(|id| pod_index.get(id))
        {
            Some(&idx) => groups[idx].1.push(container),
            None => ungrouped.push(container),
        }
    }

    let pod_groups = groups
        .into_iter()
        .map(|(pod, containers)| {
            let aggregate_status = PodGroup::compute_aggregate_status(&containers);
            PodGroup {
                pod,
                containers,
                aggregate_status,
            }
        })
        .collect();

    (pod_groups, ungrouped)
}

// ═══════════════════════════════════════════════════════════════════════════════
// TESTS
// ═══════════════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // ── helpers ──────────────────────────────────────────────────────────────

    fn make_pod(id: &str) -> Pod {
        Pod {
            id: id.to_string(),
            name: format!("pod-{id}"),
            status: "Running".to_string(),
            created: None,
            labels: None,
            num_containers: None,
            containers: vec![],
            engine: "podman".to_string(),
        }
    }

    fn make_container(id: &str, pod_id: Option<&str>, running: bool) -> Container {
        Container {
            id: id.to_string(),
            image: "alpine".to_string(),
            command: None,
            created: None,
            state: Some(json!(if running { "running" } else { "exited" })),
            status: None,
            names: Some(json!(vec![format!("/{id}")])),
            name: None,
            ports: None,
            pod_id: pod_id.map(String::from),
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: "podman".to_string(),
        }
    }

    // ── build_pod_groups ─────────────────────────────────────────────────────

    #[test]
    fn empty_inputs_return_empty_outputs() {
        let (groups, ungrouped) = build_pod_groups(vec![], vec![]);
        assert!(groups.is_empty());
        assert!(ungrouped.is_empty());
    }

    #[test]
    fn containers_with_matching_pod_id_join_group() {
        let pod = make_pod("p1");
        let c1 = make_container("c1", Some("p1"), true);
        let c2 = make_container("c2", Some("p1"), false);

        let (groups, ungrouped) = build_pod_groups(vec![pod], vec![c1.clone(), c2.clone()]);

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].containers.len(), 2);
        assert!(ungrouped.is_empty());

        let ids: Vec<_> = groups[0].containers.iter().map(|c| c.id.as_str()).collect();
        assert!(ids.contains(&"c1"));
        assert!(ids.contains(&"c2"));
    }

    #[test]
    fn container_without_pod_id_is_ungrouped() {
        let pod = make_pod("p1");
        let standalone = make_container("c-standalone", None, true);

        let (groups, ungrouped) = build_pod_groups(vec![pod], vec![standalone.clone()]);

        assert_eq!(groups.len(), 1);
        assert!(groups[0].containers.is_empty());
        assert_eq!(ungrouped.len(), 1);
        assert_eq!(ungrouped[0].id, "c-standalone");
    }

    #[test]
    fn container_with_orphaned_pod_id_is_ungrouped() {
        let pod = make_pod("p1");
        let orphan = make_container("c-orphan", Some("p-nonexistent"), false);

        let (groups, ungrouped) = build_pod_groups(vec![pod], vec![orphan.clone()]);

        assert_eq!(groups.len(), 1);
        assert!(groups[0].containers.is_empty());
        assert_eq!(ungrouped.len(), 1);
        assert_eq!(ungrouped[0].id, "c-orphan");
    }

    #[test]
    fn multiple_pods_each_get_their_own_containers() {
        let p1 = make_pod("p1");
        let p2 = make_pod("p2");
        let c1 = make_container("c1", Some("p1"), true);
        let c2 = make_container("c2", Some("p2"), false);
        let c3 = make_container("c3", None, true);

        let (groups, ungrouped) = build_pod_groups(vec![p1, p2], vec![c1, c2, c3]);

        assert_eq!(groups.len(), 2);
        let group_p1 = groups.iter().find(|g| g.pod.id == "p1").unwrap();
        let group_p2 = groups.iter().find(|g| g.pod.id == "p2").unwrap();

        assert_eq!(group_p1.containers.len(), 1);
        assert_eq!(group_p1.containers[0].id, "c1");

        assert_eq!(group_p2.containers.len(), 1);
        assert_eq!(group_p2.containers[0].id, "c2");

        assert_eq!(ungrouped.len(), 1);
        assert_eq!(ungrouped[0].id, "c3");
    }

    #[test]
    fn no_container_appears_more_than_once() {
        let p1 = make_pod("p1");
        let p2 = make_pod("p2");
        let c1 = make_container("c1", Some("p1"), true);
        let c2 = make_container("c2", Some("p2"), false);
        let c3 = make_container("c3", None, false);

        let (groups, ungrouped) = build_pod_groups(vec![p1, p2], vec![c1, c2, c3]);

        let mut all_ids: Vec<String> = groups
            .iter()
            .flat_map(|g| g.containers.iter().map(|c| c.id.clone()))
            .chain(ungrouped.iter().map(|c| c.id.clone()))
            .collect();
        all_ids.sort();
        let len_before = all_ids.len();
        all_ids.dedup();
        assert_eq!(all_ids.len(), len_before, "duplicate container ids found");
    }

    // ── compute_aggregate_status ─────────────────────────────────────────────

    #[test]
    fn aggregate_empty_when_no_containers() {
        assert_eq!(
            PodGroup::compute_aggregate_status(&[]),
            AggregateStatus::Empty
        );
    }

    #[test]
    fn aggregate_running_when_all_running() {
        let containers = vec![
            make_container("c1", None, true),
            make_container("c2", None, true),
        ];
        assert_eq!(
            PodGroup::compute_aggregate_status(&containers),
            AggregateStatus::Running
        );
    }

    #[test]
    fn aggregate_stopped_when_none_running() {
        let containers = vec![
            make_container("c1", None, false),
            make_container("c2", None, false),
        ];
        assert_eq!(
            PodGroup::compute_aggregate_status(&containers),
            AggregateStatus::Stopped
        );
    }

    #[test]
    fn aggregate_degraded_when_some_running() {
        let containers = vec![
            make_container("c1", None, true),
            make_container("c2", None, false),
        ];
        assert_eq!(
            PodGroup::compute_aggregate_status(&containers),
            AggregateStatus::Degraded
        );
    }

    #[test]
    fn aggregate_running_single_running_container() {
        let containers = vec![make_container("c1", None, true)];
        assert_eq!(
            PodGroup::compute_aggregate_status(&containers),
            AggregateStatus::Running
        );
    }

    #[test]
    fn aggregate_stopped_single_stopped_container() {
        let containers = vec![make_container("c1", None, false)];
        assert_eq!(
            PodGroup::compute_aggregate_status(&containers),
            AggregateStatus::Stopped
        );
    }

    // ── serde ────────────────────────────────────────────────────────────────

    #[test]
    fn aggregate_status_serializes_to_snake_case() {
        assert_eq!(
            serde_json::to_string(&AggregateStatus::Running).unwrap(),
            "\"running\""
        );
        assert_eq!(
            serde_json::to_string(&AggregateStatus::Degraded).unwrap(),
            "\"degraded\""
        );
        assert_eq!(
            serde_json::to_string(&AggregateStatus::Stopped).unwrap(),
            "\"stopped\""
        );
        assert_eq!(
            serde_json::to_string(&AggregateStatus::Empty).unwrap(),
            "\"empty\""
        );
    }

    #[test]
    fn pod_group_round_trip() {
        let pod = make_pod("p1");
        let containers = vec![
            make_container("c1", Some("p1"), true),
            make_container("c2", Some("p1"), false),
        ];
        let group = PodGroup {
            aggregate_status: PodGroup::compute_aggregate_status(&containers),
            pod,
            containers,
        };

        let json = serde_json::to_string(&group).expect("serialize");
        let back: PodGroup = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(group, back);
    }

    #[test]
    fn pod_group_json_contains_snake_case_aggregate_status() {
        let pod = make_pod("p1");
        let group = PodGroup {
            aggregate_status: AggregateStatus::Degraded,
            pod,
            containers: vec![],
        };
        let json = serde_json::to_string(&group).unwrap();
        assert!(
            json.contains("\"aggregate_status\":\"degraded\""),
            "unexpected json: {json}"
        );
    }
}
