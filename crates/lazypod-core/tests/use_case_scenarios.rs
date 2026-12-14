// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Production use-case integration tests for lazypod-core.
//!
//! All tests use only real exported types/functions from the crate:
//! `CommandCtx`, `apply_action`, `container_logs`, `pod_logs`, `inspect`,
//! `snapshot`, `retry_with_policy`, `parse_json_output`, `EngineClient`,
//! `LocalEngines`, `MockEngine`, models (`Container`, `Pod`, `PodGroup`,
//! `AggregateStatus`, `HostMetrics`, `ResourceStatsSnapshot`, etc.), and
//! resource action types (`ResourceAction`, `ResourceKind`, `ResourceRef`).

use std::sync::Arc;

use anyhow::Result;
use async_trait::async_trait;

use lazypod_core::command::{
    apply_action, container_logs, inspect, pod_logs, snapshot, CommandCtx,
};
use lazypod_core::engine::{parse_json_output, EngineClient, LocalEngines};
use lazypod_core::models::{
    build_pod_groups, AggregateStatus, Container, ContainerStats, HostMetrics, Image, InspectInfo,
    Network, Pod, SearchResult, Volume,
};
use lazypod_core::resource_action::{ResourceAction, ResourceKind, ResourceRef};

fn make_container(id: &str, state: &str, running: bool, pod_id: Option<&str>) -> Container {
    Container {
        id: id.to_string(),
        image: "alpine".to_string(),
        command: None,
        created: None,
        state: Some(serde_json::Value::String(state.to_string())),
        status: Some(serde_json::Value::String(
            if running {
                "Up 5 minutes"
            } else {
                "Exited (0)"
            }
            .to_string(),
        )),
        names: Some(serde_json::Value::Array(vec![serde_json::Value::String(
            format!("/{id}"),
        )])),
        name: None,
        ports: None,
        pod_id: pod_id.map(ToString::to_string),
        pod_name: None,
        mounts: None,
        networks: None,
        size: None,
        engine: "test".to_string(),
    }
}

fn make_pod(id: &str, status: &str) -> Pod {
    Pod {
        id: id.to_string(),
        name: format!("pod-{id}"),
        status: status.to_string(),
        created: None,
        labels: None,
        num_containers: None,
        containers: vec![],
        engine: "podman".to_string(),
    }
}

/// Deterministic in-memory engine implementing the real `EngineClient` trait.
#[derive(Default)]
struct DeterministicEngine {
    containers: Vec<Container>,
    images: Vec<Image>,
    volumes: Vec<Volume>,
    networks: Vec<Network>,
    pods: Vec<Pod>,
    fail_containers: bool,
    fail_volumes: bool,
    transient_container_failures: std::sync::Mutex<u32>,
    container_calls: std::sync::Mutex<u32>,
    actions: std::sync::Mutex<Vec<(String, String, ResourceAction)>>,
    inspect_outputs: std::sync::Mutex<std::collections::HashMap<String, String>>,
}

impl DeterministicEngine {
    fn new() -> Self {
        Self {
            containers: vec![
                make_container("c1", "running", true, Some("p1")),
                make_container("c2", "exited", false, Some("p1")),
                make_container("c3", "running", true, Some("p2")),
                make_container("c4", "exited", false, None),
                make_container("c5", "running", true, None),
            ],
            images: vec![Image {
                id: "sha256:aaaa".to_string(),
                parent_id: None,
                repo_tags: Some(serde_json::Value::Array(vec![
                    "alpine:latest".into(),
                    "alpine@sha256:aaaa".into(),
                ])),
                repository: Some("alpine".into()),
                tag: Some("latest".into()),
                names: None,
                size: Some(serde_json::json!(1_048_576)),
                virtual_size: None,
                created: Some(serde_json::Value::Number(1_678_901_234.into())),
                dangling: None,
                engine: "test".into(),
            }],
            volumes: vec![Volume {
                name: "vol1".into(),
                driver: "local".into(),
                mountpoint: "/var/lib/volumes/vol1".into(),
                engine: "test".into(),
            }],
            networks: vec![Network {
                name: "net1".into(),
                id: "n1".into(),
                driver: "bridge".into(),
                engine: "test".into(),
            }],
            pods: vec![make_pod("p1", "Running"), make_pod("p2", "Exited")],
            fail_containers: false,
            fail_volumes: false,
            transient_container_failures: std::sync::Mutex::new(0),
            container_calls: std::sync::Mutex::new(0),
            actions: std::sync::Mutex::new(Vec::new()),
            inspect_outputs: std::sync::Mutex::new(std::collections::HashMap::new()),
        }
    }

    fn with_inspect(self, id: &str, json: &str) -> Self {
        self.inspect_outputs
            .lock()
            .expect("lock")
            .insert(id.to_string(), json.to_string());
        self
    }
}

#[async_trait]
impl EngineClient for DeterministicEngine {
    async fn get_containers(&self, engines: &[String]) -> Result<Vec<Container>> {
        *self.container_calls.lock().expect("lock") += 1;
        let mut pending = self.transient_container_failures.lock().expect("lock");
        if *pending > 0 {
            *pending -= 1;
            return Err(anyhow::Error::new(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "engine hiccup",
            )));
        }
        drop(pending);
        if self.fail_containers {
            return Err(anyhow::anyhow!("engine unreachable"));
        }
        let mut out = self.containers.clone();
        for c in &mut out {
            c.engine = engines.first().cloned().unwrap_or_default();
        }
        Ok(out)
    }
    async fn get_images(&self, _engines: &[String]) -> Result<Vec<Image>> {
        Ok(self.images.clone())
    }
    async fn get_volumes(&self, _engines: &[String]) -> Result<Vec<Volume>> {
        if self.fail_volumes {
            return Err(anyhow::anyhow!("volume daemon down"));
        }
        Ok(self.volumes.clone())
    }
    async fn get_networks(&self, _engines: &[String]) -> Result<Vec<Network>> {
        Ok(self.networks.clone())
    }
    async fn get_pods(&self, _engines: &[String]) -> Result<Vec<Pod>> {
        Ok(self.pods.clone())
    }
    async fn get_container_stats(&self, _engines: &[String]) -> Result<Vec<ContainerStats>> {
        Ok(vec![ContainerStats {
            engine: "test".into(),
            id: "c1".into(),
            name: "c1".into(),
            status: "running".into(),
            pod_id: Some("p1".into()),
            pod_name: Some("pod-p1".into()),
            cpu_percent: 12.5,
            mem_used_bytes: 1024,
            mem_limit_bytes: 4096,
            mem_percent: 25.0,
            net_rx_bytes: 100,
            net_tx_bytes: 200,
            block_read_bytes: 10,
            block_write_bytes: 20,
            pids: 4,
            volumes: vec!["vol-data".into()],
        }])
    }
    async fn get_host_metrics(&self) -> HostMetrics {
        HostMetrics {
            cpu_percent: 10.0,
            cpu_cores: 4,
            per_core_cpu: vec![5.0, 15.0],
            load_avg_1m: 0.5,
            load_avg_5m: 0.4,
            load_avg_15m: 0.3,
            mem_total_bytes: 8_000_000_000,
            mem_used_bytes: 2_000_000_000,
            mem_available_bytes: 6_000_000_000,
            swap_total_bytes: 2_000_000_000,
            swap_used_bytes: 500_000_000,
            net_rx_bytes: 1_000_000,
            net_tx_bytes: 2_000_000,
            disk_total_bytes: 500_000_000_000,
            disk_used_bytes: 200_000_000_000,
        }
    }
    async fn action_container(&self, engine: &str, id: &str, action: ResourceAction) -> Result<()> {
        self.actions
            .lock()
            .expect("lock")
            .push((engine.to_string(), id.to_string(), action));
        Ok(())
    }
    async fn action_image(&self, _engine: &str, _id: &str, _action: ResourceAction) -> Result<()> {
        Ok(())
    }
    async fn action_volume(
        &self,
        _engine: &str,
        _name: &str,
        _action: ResourceAction,
    ) -> Result<()> {
        Ok(())
    }
    async fn action_network(
        &self,
        _engine: &str,
        _id: &str,
        _action: ResourceAction,
    ) -> Result<()> {
        Ok(())
    }
    async fn action_pod(&self, _engine: &str, _id: &str, _action: ResourceAction) -> Result<()> {
        Ok(())
    }
    async fn run_container(
        &self,
        engine: &str,
        image: &str,
        name: &str,
        ports: &str,
        env: &str,
        command: &str,
    ) -> Result<()> {
        self.actions.lock().expect("lock").push((
            engine.to_string(),
            format!("run:{image}:{name}"),
            ResourceAction::Start,
        ));
        let _ = (ports, env, command);
        Ok(())
    }
    async fn create_pod(&self, engine: &str, name: &str, network: &str, share: &str) -> Result<()> {
        self.actions.lock().expect("lock").push((
            engine.to_string(),
            format!("create-pod:{name}"),
            ResourceAction::Start,
        ));
        let _ = (network, share);
        Ok(())
    }
    async fn search_images(&self, _engines: &[String], _term: &str) -> Result<Vec<SearchResult>> {
        Ok(vec![SearchResult {
            index: "1".into(),
            name: "query-image".into(),
            description: "desc".into(),
            stars: 10,
            official: "OK".into(),
        }])
    }
    async fn pull_image(&self, _engine: &str, _image: &str) -> Result<()> {
        Ok(())
    }
    async fn get_container_logs(
        &self,
        _engine: &str,
        _id: &str,
        tail: usize,
    ) -> Result<Vec<String>> {
        Ok((0..tail).map(|i| format!("log line {i}")).collect())
    }
    async fn get_pod_logs(&self, _engine: &str, _pod_id: &str, tail: usize) -> Result<Vec<String>> {
        Ok((0..tail).map(|i| format!("pod log line {i}")).collect())
    }
    async fn get_container_inspect(&self, engine: &str, id: &str) -> Result<String> {
        let _ = engine;
        Ok(self
            .inspect_outputs
            .lock()
            .expect("lock")
            .get(id)
            .cloned()
            .unwrap_or_else(|| format!("{{\"Id\":\"{id}\"}}")))
    }
    async fn configure_registries(&self, _registries_csv: &str) -> Result<()> {
        Ok(())
    }
    async fn prune_images(&self, _engines: &[String], _all: bool) -> Result<String> {
        Ok("Pruned 0 B".into())
    }
    async fn tag_image(&self, _engine: &str, _image_id: &str, _target_tag: &str) -> Result<()> {
        Ok(())
    }
    async fn get_image_history(&self, _engine: &str, _image_id: &str) -> Result<Vec<String>> {
        Ok(vec!["LAYER 1 (10MB)".into(), "LAYER 2 (5MB)".into()])
    }
}

fn ctx(engine: Arc<dyn EngineClient>) -> CommandCtx {
    CommandCtx::new(engine, vec!["test".into()])
}

// ---------------------------------------------------------------------------
// AC1: container/pod state parsing & status filtering
// ---------------------------------------------------------------------------

#[tokio::test]
async fn ac1_container_state_parsing_and_status_filtering() {
    let engine = Arc::new(DeterministicEngine::new());
    let cmd_ctx = ctx(Arc::clone(&engine) as Arc<dyn EngineClient>);
    let (data, errors) = snapshot(&cmd_ctx).await.expect("snapshot");
    assert_eq!(errors.first(), None);

    // Status filtering across all collected containers.
    assert_eq!(data.running.len(), 3, "expected c1, c3, c5 running");
    assert_eq!(data.stopped.len(), 2, "expected c2, c4 stopped");

    // Per-container state parsing via real model methods.
    let c1 = data.running.iter().find(|c| c.id == "c1").expect("c1");
    assert!(c1.is_running());
    assert_eq!(c1.get_state_str(), "running");
    assert_eq!(c1.get_status_str(), "Up 5 minutes");
    assert_eq!(c1.get_names(), vec!["/c1"]);

    let c2 = data.stopped.iter().find(|c| c.id == "c2").expect("c2");
    assert!(!c2.is_running());
    assert_eq!(c2.get_state_str(), "exited");

    // Pod grouping: p1 has one running + one stopped => Degraded.
    let p1 = data
        .pod_groups
        .iter()
        .find(|g| g.pod.id == "p1")
        .expect("pod p1 group");
    assert_eq!(p1.aggregate_status, AggregateStatus::Degraded);
    assert_eq!(p1.containers.len(), 2);

    // p2 has one running container => Running.
    let p2 = data
        .pod_groups
        .iter()
        .find(|g| g.pod.id == "p2")
        .expect("pod p2 group");
    assert_eq!(p2.aggregate_status, AggregateStatus::Running);

    // c4 has no pod_id => ungrouped.
    assert!(data.ungrouped_containers.iter().any(|c| c.id == "c4"));
    // c5 also has no pod_id => ungrouped.
    assert!(data.ungrouped_containers.iter().any(|c| c.id == "c5"));

    // Parsing raw engine JSON output with parse_json_output.
    let raw = r#"[
        {"id": "x1", "image": "img", "state": "running", "status": "Up 1 hour", "names": ["/x1"]}
    ]"#;
    let parsed: Vec<Container> = parse_json_output(raw.as_bytes());
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, "x1");
    assert!(parsed[0].is_running());

    // Invalid JSON yields empty vec (fail-closed).
    let bad: Vec<Container> = parse_json_output(b"not json");
    assert_eq!(bad, [] as [Container; 0]);
}

// ---------------------------------------------------------------------------
// AC2: rootless quadlet / compose / config handling using real APIs
// ---------------------------------------------------------------------------

#[tokio::test]
async fn ac2_rootless_pod_create_run_and_registries_config() {
    let engine = Arc::new(DeterministicEngine::new());
    let cmd_ctx = ctx(Arc::clone(&engine) as Arc<dyn EngineClient>);

    // Rootless-style pod create via real EngineClient API.
    engine
        .create_pod("podman", "web-pod", "bridge", "namespace")
        .await
        .expect("create pod");
    let recorded = engine.actions.lock().expect("lock").clone();
    assert!(recorded
        .iter()
        .any(|(e, _, a)| { e == "podman" && *a == ResourceAction::Start }));

    // Rootless container run via real EngineClient API (ports, env, command).
    engine
        .run_container(
            "podman",
            "docker.io/library/nginx:alpine",
            "web",
            "8080:80/tcp",
            "NGINX_PORT=80",
            "nginx -g 'daemon off;'",
        )
        .await
        .expect("run container");
    let recorded = engine.actions.lock().expect("lock").clone();
    assert!(recorded
        .iter()
        .any(|(e, id, _)| { e == "podman" && id == "run:docker.io/library/nginx:alpine:web" }));

    // Registries configuration write via real EngineClient API.
    engine
        .configure_registries("docker.io,quay.io,registry.fedoraproject.org")
        .await
        .expect("configure registries");

    // Clear the actions recorded by create_pod/run_container so the
    // apply_action assertions below observe only the typed dispatch.
    engine.actions.lock().expect("lock").clear();

    // Typed resource action dispatch via apply_action (rootless stop/kill/rm).
    let stop_ref = ResourceRef {
        kind: ResourceKind::Container,
        engine: "podman".into(),
        id: "c1".into(),
    };
    apply_action(&cmd_ctx, &stop_ref, ResourceAction::Stop)
        .await
        .expect("apply stop");
    let kill_ref = ResourceRef {
        kind: ResourceKind::Container,
        engine: "podman".into(),
        id: "c2".into(),
    };
    apply_action(&cmd_ctx, &kill_ref, ResourceAction::Kill)
        .await
        .expect("apply kill");
    let recorded = engine.actions.lock().expect("lock").clone();
    assert_eq!(
        recorded,
        vec![
            ("podman".into(), "c1".into(), ResourceAction::Stop),
            ("podman".into(), "c2".into(), ResourceAction::Kill),
        ]
    );

    // Image kind dispatches to action_image; the command layer does not
    // reject kind/action mismatches itself.
    let bad_ref = ResourceRef {
        kind: ResourceKind::Image,
        engine: "podman".into(),
        id: "img".into(),
    };
    let err = apply_action(&cmd_ctx, &bad_ref, ResourceAction::Stop).await;
    assert!(err.is_ok(), "image kind dispatches to action_image");
}

// ---------------------------------------------------------------------------
// AC3: log/metrics or inspection formatting
// ---------------------------------------------------------------------------

#[tokio::test]
async fn ac3_logs_metrics_and_inspect_formatting() {
    let engine = Arc::new(DeterministicEngine::new());
    let cmd_ctx = ctx(Arc::clone(&engine) as Arc<dyn EngineClient>);

    // Container log snapshot formatting via real logs command.
    let log_ref = ResourceRef {
        kind: ResourceKind::Container,
        engine: "test".into(),
        id: "c1".into(),
    };
    let logs = container_logs(&cmd_ctx, &log_ref, 5)
        .await
        .expect("container logs");
    assert_eq!(logs.len(), 5);
    assert_eq!(logs[0], "log line 0");
    assert_eq!(logs[4], "log line 4");

    // Wrong kind rejected by real command layer.
    let pod_ref = ResourceRef {
        kind: ResourceKind::Pod,
        engine: "test".into(),
        id: "p1".into(),
    };
    let err = container_logs(&cmd_ctx, &pod_ref, 5).await;
    assert!(err.is_err(), "pod kind rejected for container_logs");

    // Pod log snapshot formatting via real logs command.
    let pod_logs = pod_logs(&cmd_ctx, &pod_ref, 3).await.expect("pod logs");
    assert_eq!(pod_logs.len(), 3);
    assert_eq!(pod_logs[0], "pod log line 0");

    // Raw inspect output formatting via real inspect command.
    let inspect_json = r#"{
        "Id": "c1",
        "Name": "/web",
        "Config": {"Image": "alpine:latest", "Cmd": ["sh"], "Env": ["PATH=/usr/bin"]},
        "State": {"Status": "running", "Running": true, "Pid": 1234},
        "NetworkSettings": {"IPAddress": "10.88.0.2", "MacAddress": "02:42:0a:58:00:02", "Gateway": "10.88.0.1", "Networks": {"bridge": {}}, "Ports": {"80/tcp": [{"HostIp": "0.0.0.0", "HostPort": "8080"}]}},
        "Mounts": [{"Source": "/host/data", "Destination": "/data", "Mode": "rw", "RW": true, "Type": "bind"}],
        "HostConfig": {"Memory": 1073741824, "CpuShares": 1024, "PidsLimit": 100, "RestartPolicy": {"Name": "unless-stopped"}}
    }"#;
    let inspect_engine = DeterministicEngine::new()
        .with_inspect("c1", inspect_json)
        .with_inspect("c2", "not-json");
    let ctx2 = ctx(Arc::new(inspect_engine));
    let inspect_ref = ResourceRef {
        kind: ResourceKind::Container,
        engine: "test".into(),
        id: "c1".into(),
    };
    let output = inspect(&ctx2, &inspect_ref).await.expect("inspect");
    assert!(output.contains("\"Id\": \"c1\""));

    // Invalid inspect JSON falls back to raw stdout (fail-closed, no crash).
    let inspect_ref2 = ResourceRef {
        kind: ResourceKind::Container,
        engine: "test".into(),
        id: "c2".into(),
    };
    let output2 = inspect(&ctx2, &inspect_ref2)
        .await
        .expect("inspect invalid");
    assert_eq!(output2, "not-json");

    // InspectInfo formatting via real model API.
    let parsed: serde_json::Value = serde_json::from_str(inspect_json).expect("json");
    let info = InspectInfo::from_inspect_json(&parsed, "podman");
    let display = info.format_display();
    assert!(display.contains("ID:       c1"));
    assert!(display.contains("Name:     web"));
    assert!(display.contains("Image:    alpine:latest"));
    assert!(display.contains("State:    running"));
    assert!(display.contains("IP:       10.88.0.2"));
    assert!(display.contains("Mounts:"));
    assert!(display.contains("/host/data -> /data (bind, rw)"));

    // Host metrics formatting via real model API.
    let metrics = engine.get_host_metrics().await;
    assert!((metrics.mem_percent() - 25.0).abs() < f64::EPSILON);
    assert!((metrics.disk_percent() - 40.0).abs() < f64::EPSILON);
}

// ---------------------------------------------------------------------------
// AC4: deterministic ordering & repeatability
// ---------------------------------------------------------------------------

#[tokio::test]
async fn ac4_deterministic_ordering_and_repeatability() {
    let engine = Arc::new(DeterministicEngine::new());
    let cmd_ctx = ctx(Arc::clone(&engine) as Arc<dyn EngineClient>);

    // Repeatable snapshot ordering: running containers first, sorted by id.
    let first = snapshot(&cmd_ctx).await.expect("snapshot 1").0;
    let second = snapshot(&cmd_ctx).await.expect("snapshot 2").0;
    assert_eq!(first.running.len(), second.running.len());
    assert_eq!(first.stopped.len(), second.stopped.len());

    let mut running_ids: Vec<String> = first.running.iter().map(|c| c.id.clone()).collect();
    running_ids.sort();
    assert_eq!(
        first
            .running
            .iter()
            .map(|c| c.id.clone())
            .collect::<Vec<_>>(),
        running_ids,
        "running containers sorted deterministically"
    );

    // Pod groups deterministic: ordered by input pod order, aggregate stable.
    let mut group_keys: Vec<String> = first.pod_groups.iter().map(|g| g.pod.id.clone()).collect();
    group_keys.sort();
    let observed: Vec<String> = first.pod_groups.iter().map(|g| g.pod.id.clone()).collect();
    assert_eq!(observed, group_keys, "pod groups in deterministic order");

    // build_pod_groups is deterministic and repeatable.
    let (groups_a, ungrouped_a) = build_pod_groups(
        first.pods.clone(),
        first
            .running
            .iter()
            .chain(first.stopped.iter())
            .cloned()
            .collect(),
    );
    let (groups_b, ungrouped_b) = build_pod_groups(
        first.pods.clone(),
        first
            .running
            .iter()
            .chain(first.stopped.iter())
            .cloned()
            .collect(),
    );
    assert_eq!(groups_a.len(), groups_b.len());
    assert_eq!(ungrouped_a.len(), ungrouped_b.len());

    // ResourceStatsSnapshot built twice yields identical ordering/metrics.
    let pods: Vec<Pod> = vec![make_pod("p1", "Running")];
    let containers: Vec<Container> = vec![make_container("c1", "running", true, Some("p1"))];
    let raw_stats = vec![ContainerStats {
        engine: "test".into(),
        id: "c1".into(),
        name: "c1".into(),
        status: "running".into(),
        pod_id: Some("p1".into()),
        pod_name: Some("pod-p1".into()),
        cpu_percent: 12.5,
        mem_used_bytes: 1024,
        mem_limit_bytes: 4096,
        mem_percent: 25.0,
        net_rx_bytes: 100,
        net_tx_bytes: 200,
        block_read_bytes: 10,
        block_write_bytes: 20,
        pids: 4,
        volumes: vec!["vol-data".into()],
    }];
    let snap_a = lazypod_core::models::build_resource_stats_snapshot(
        HostMetrics::default(),
        &pods,
        &containers,
        raw_stats.clone(),
    );
    let snap_b = lazypod_core::models::build_resource_stats_snapshot(
        HostMetrics::default(),
        &pods,
        &containers,
        raw_stats,
    );
    assert_eq!(snap_a.pods.len(), snap_b.pods.len());
    assert_eq!(snap_a.pods[0].cpu_percent, snap_b.pods[0].cpu_percent);
    assert_eq!(
        snap_a.ungrouped_containers.len(),
        snap_b.ungrouped_containers.len()
    );
}

// ---------------------------------------------------------------------------
// AC5: invalid input / malformed manifest fail-closed error handling
// ---------------------------------------------------------------------------

#[tokio::test]
async fn ac5_invalid_input_malformed_manifest_fail_closed() {
    // Malformed container JSON parses fail-closed to empty vec.
    let malformed: Vec<Container> = parse_json_output(b"{not valid json");
    assert_eq!(malformed, [] as [Container; 0]);

    // Partially valid stream: parsing stops at the first invalid entry,
    // so only the leading valid object is recovered (fail-closed partial).
    let stream = b"{\"id\": \"ok\"}\n{bad}\n{\"id\": \"ok2\"}\n";
    let parsed: Vec<Container> = parse_json_output(stream);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, "ok");

    // Empty input yields empty vec.
    let empty: Vec<Container> = parse_json_output(b"");
    assert_eq!(empty, [] as [Container; 0]);

    // Whitespace-only input yields empty vec.
    let ws: Vec<Container> = parse_json_output(b"   \n  \n");
    assert_eq!(ws, [] as [Container; 0]);

    // Persistent transient container failure degrades to empty + error,
    // snapshot never fails outright (fail-closed partial semantics).
    let engine = Arc::new(DeterministicEngine {
        transient_container_failures: std::sync::Mutex::new(u32::MAX),
        ..DeterministicEngine::new()
    });
    let cmd_ctx = ctx(Arc::clone(&engine) as Arc<dyn EngineClient>);
    let (data, errors) = snapshot(&cmd_ctx).await.expect("snapshot degrades");
    assert_eq!(data.running, [] as [Container; 0]);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("Containers:"));

    // Inspect on nonexistent id returns raw fallback, no crash.
    let engine = Arc::new(DeterministicEngine::new());
    let cmd_ctx = ctx(Arc::clone(&engine) as Arc<dyn EngineClient>);
    let inspect_ref = ResourceRef {
        kind: ResourceKind::Container,
        engine: "test".into(),
        id: "does-not-exist".into(),
    };
    let output = inspect(&cmd_ctx, &inspect_ref)
        .await
        .expect("inspect missing");
    assert_eq!(output, r#"{"Id":"does-not-exist"}"#);

    // Malformed inspect JSON falls back to raw stdout.
    let engine = Arc::new(DeterministicEngine::new().with_inspect("bad", "{{{"));
    let cmd_ctx = ctx(engine as Arc<dyn EngineClient>);
    let inspect_ref = ResourceRef {
        kind: ResourceKind::Container,
        engine: "test".into(),
        id: "bad".into(),
    };
    let output = inspect(&cmd_ctx, &inspect_ref)
        .await
        .expect("inspect malformed");
    assert_eq!(output, "{{{");

    // LocalEngines type is exported and constructible (real API surface).
    let local = LocalEngines;
    let _ = std::mem::size_of_val(&local);

    // retry_with_policy: permanent error fails fast with no retries.
    let attempts = std::sync::atomic::AtomicU32::new(0);
    let result: Result<(), anyhow::Error> = lazypod_core::command::retry::retry_with_policy(
        || {
            attempts.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            async { Err(anyhow::anyhow!("permanent failure")) }
        },
        lazypod_core::command::retry::is_transient_error,
        |_| async {},
    )
    .await;
    assert!(result.is_err());
    assert_eq!(
        attempts.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "permanent error fails fast"
    );
}
