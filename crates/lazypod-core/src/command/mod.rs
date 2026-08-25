// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Headless core commands shared by every frontend.
//!
//! Each function takes a [`CommandCtx`] and performs exactly one engine
//! interaction, returning serializable data or errors. Frontends (the TUI
//! dispatcher, future IPC servers) adapt these into their own event types.

pub mod actions;
pub mod logs;
pub mod retry;
pub mod snapshot;

use std::sync::Arc;

use crate::engine::EngineClient;

pub use actions::{apply_action, image_history, inspect, search_images};
pub use logs::{container_logs, pod_logs};
pub use retry::{retry_with_backoff, retry_with_policy};
pub use snapshot::{snapshot, SnapshotData};

/// Shared context for headless core commands: the engine client plus the
/// list of engines to operate on.
pub struct CommandCtx {
    pub client: Arc<dyn EngineClient>,
    pub engines: Vec<String>,
}

impl CommandCtx {
    #[must_use]
    pub fn new(client: Arc<dyn EngineClient>, engines: Vec<String>) -> Self {
        Self { client, engines }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use anyhow::{anyhow, Result};
    use async_trait::async_trait;
    use chrono::Utc;

    use super::*;
    use crate::models::{Container, Image, Network, Pod, SearchResult, Volume};
    use crate::resource_action::{ResourceAction, ResourceKind, ResourceRef};

    /// Configurable fake engine: selected list queries fail to exercise
    /// partial-failure semantics; mutations are recorded for dispatch tests.
    /// Transient (`io::Error`) failures are injectable with a remaining-count
    /// so retry behavior is observable via call counters.
    #[derive(Default)]
    struct FakeEngine {
        fail_containers: bool,
        fail_volumes: bool,
        /// Remaining transient `io::Error` failures for `get_containers`.
        transient_container_failures: Mutex<u32>,
        /// Total `get_containers` invocations.
        container_calls: Mutex<u32>,
        /// When true, `action_container` fails transiently on every attempt
        /// (after recording the dispatch) to prove mutations never retry.
        fail_action_transiently: bool,
        actions: Mutex<Vec<(String, String, ResourceAction)>>,
        last_tail: Mutex<Option<usize>>,
    }

    impl FakeEngine {
        fn container_fixture() -> Vec<Container> {
            vec![Container {
                id: "c1".into(),
                image: "alpine".into(),
                command: None,
                created: None,
                state: Some(serde_json::Value::String("running".into())),
                status: None,
                names: None,
                name: Some("web".into()),
                ports: None,
                pod_id: None,
                engine: "fake".into(),
            }]
        }

        fn recorded(&self) -> Vec<(String, String, ResourceAction)> {
            self.actions.lock().expect("lock").clone()
        }
    }

    #[async_trait]
    impl EngineClient for FakeEngine {
        async fn get_containers(&self, _engines: &[String]) -> Result<Vec<Container>> {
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
                return Err(anyhow!("engine unreachable"));
            }
            Ok(Self::container_fixture())
        }
        async fn get_images(&self, _engines: &[String]) -> Result<Vec<Image>> {
            Ok(vec![])
        }
        async fn get_volumes(&self, _engines: &[String]) -> Result<Vec<Volume>> {
            if self.fail_volumes {
                return Err(anyhow!("volume daemon down"));
            }
            Ok(vec![])
        }
        async fn get_networks(&self, _engines: &[String]) -> Result<Vec<Network>> {
            Ok(vec![])
        }
        async fn get_pods(&self, _engines: &[String]) -> Result<Vec<Pod>> {
            Ok(vec![])
        }
        async fn get_container_logs(
            &self,
            _engine: &str,
            id: &str,
            tail: usize,
        ) -> Result<Vec<String>> {
            *self.last_tail.lock().expect("lock") = Some(tail);
            Ok(vec![format!("{id} log line")])
        }
        async fn get_pod_logs(
            &self,
            _engine: &str,
            _pod_id: &str,
            _tail: usize,
        ) -> Result<Vec<String>> {
            Ok(vec!["pod line".into()])
        }
        async fn action_container(
            &self,
            engine: &str,
            id: &str,
            action: ResourceAction,
        ) -> Result<()> {
            self.actions
                .lock()
                .expect("lock")
                .push((engine.to_string(), id.to_string(), action));
            if self.fail_action_transiently {
                return Err(anyhow::Error::new(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "engine hiccup during action",
                )));
            }
            Ok(())
        }
        async fn run_container(
            &self,
            _engine: &str,
            _image: &str,
            _name: &str,
            _ports: &str,
            _env: &str,
            _command: &str,
        ) -> Result<()> {
            Ok(())
        }
        async fn create_pod(
            &self,
            _engine: &str,
            _name: &str,
            _network: &str,
            _share: &str,
        ) -> Result<()> {
            Ok(())
        }
        async fn search_images(
            &self,
            _engines: &[String],
            term: &str,
        ) -> Result<Vec<SearchResult>> {
            Ok(vec![SearchResult {
                index: "1".into(),
                name: format!("{term}-image"),
                description: String::new(),
                stars: 1,
                official: "[OK]".into(),
            }])
        }
        async fn pull_image(&self, _engine: &str, _image: &str) -> Result<()> {
            Ok(())
        }
        async fn action_image(
            &self,
            _engine: &str,
            _id: &str,
            _action: ResourceAction,
        ) -> Result<()> {
            Ok(())
        }
        async fn action_volume(
            &self,
            _engine: &str,
            _id: &str,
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
        async fn action_pod(
            &self,
            _engine: &str,
            _id: &str,
            _action: ResourceAction,
        ) -> Result<()> {
            Ok(())
        }
        async fn get_container_inspect(&self, _engine: &str, id: &str) -> Result<String> {
            Ok(format!(r#"{{"Id":"{id}"}}"#))
        }
        async fn configure_registries(&self, _registries_csv: &str) -> Result<()> {
            Ok(())
        }
        async fn prune_images(&self, _engines: &[String], _all: bool) -> Result<String> {
            Ok("pruned".into())
        }
        async fn tag_image(&self, _engine: &str, _image_id: &str, _target_tag: &str) -> Result<()> {
            Ok(())
        }
        async fn get_image_history(&self, _engine: &str, image_id: &str) -> Result<Vec<String>> {
            Ok(vec![format!("layer of {image_id}")])
        }
    }

    fn ctx_with(engine: Arc<FakeEngine>) -> CommandCtx {
        CommandCtx::new(engine as Arc<dyn EngineClient>, vec!["fake".into()])
    }

    #[tokio::test]
    async fn test_snapshot_collects_all_categories() {
        let ctx = ctx_with(Arc::new(FakeEngine::default()));
        let (data, errors) = snapshot(&ctx).await.expect("snapshot");
        assert!(errors.is_empty());
        assert_eq!(data.running.len(), 1);
        assert!(data.stopped.is_empty());
        assert!(data.generated_at <= Utc::now());
    }

    #[tokio::test]
    async fn test_snapshot_reports_partial_failures() {
        let fake = Arc::new(FakeEngine {
            fail_containers: true,
            fail_volumes: true,
            ..FakeEngine::default()
        });
        let ctx = ctx_with(fake);
        let (data, errors) = snapshot(&ctx)
            .await
            .expect("snapshot must not fail outright");
        // Failed categories degrade to empty lists with descriptive errors.
        assert!(data.running.is_empty());
        assert!(data.volumes.is_empty());
        // Successful categories still populate.
        assert!(data.images.is_empty());
        assert_eq!(
            errors.len(),
            2,
            "expected one error each for containers and volumes: {errors:?}"
        );
        assert!(errors.iter().any(|e| e.contains("Containers:")));
        assert!(errors.iter().any(|e| e.contains("Volumes:")));
    }

    #[tokio::test]
    async fn test_snapshot_retries_transient_failures_then_succeeds() {
        let fake = Arc::new(FakeEngine {
            transient_container_failures: Mutex::new(2),
            ..FakeEngine::default()
        });
        let ctx = ctx_with(Arc::clone(&fake));
        let (data, errors) = snapshot(&ctx).await.expect("snapshot recovers");

        assert!(errors.is_empty(), "third attempt succeeds: {errors:?}");
        assert_eq!(data.running.len(), 1);
        // Two transient failures plus one success: exactly MAX_ATTEMPTS.
        assert_eq!(*fake.container_calls.lock().expect("lock"), 3);
        assert_eq!(
            *fake.transient_container_failures.lock().expect("lock"),
            0,
            "injected failures fully consumed"
        );
    }

    #[tokio::test]
    async fn test_snapshot_persistent_transient_failure_degrades_gracefully() {
        let fake = Arc::new(FakeEngine {
            transient_container_failures: Mutex::new(u32::MAX),
            ..FakeEngine::default()
        });
        let ctx = ctx_with(fake);
        let (data, errors) = snapshot(&ctx).await.expect("snapshot must not fail");

        assert!(data.running.is_empty());
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("Containers:"));
    }

    #[tokio::test]
    async fn test_apply_action_never_retries_transient_errors() {
        let fake = Arc::new(FakeEngine {
            fail_action_transiently: true,
            ..FakeEngine::default()
        });
        let ctx = ctx_with(Arc::clone(&fake));
        let reference = ResourceRef {
            kind: ResourceKind::Container,
            engine: "fake".into(),
            id: "c1".into(),
        };

        let result = apply_action(&ctx, &reference, ResourceAction::Stop).await;
        assert!(result.is_err(), "transient action failure surfaces");
        // Exactly one dispatch even though the error classifies transient:
        // mutations are single-shot by contract (never auto-retried).
        assert_eq!(fake.recorded().len(), 1);
        assert_eq!(
            fake.recorded(),
            vec![("fake".into(), "c1".into(), ResourceAction::Stop)]
        );
    }

    #[tokio::test]
    async fn test_apply_action_dispatches_by_kind() {
        let fake = Arc::new(FakeEngine::default());
        let ctx = ctx_with(Arc::clone(&fake));
        let reference = ResourceRef {
            kind: ResourceKind::Container,
            engine: "fake".into(),
            id: "c1".into(),
        };
        apply_action(&ctx, &reference, ResourceAction::Stop)
            .await
            .expect("apply");
        let recorded = fake.recorded();
        assert_eq!(
            recorded,
            vec![("fake".into(), "c1".into(), ResourceAction::Stop)]
        );
    }

    #[tokio::test]
    async fn test_container_logs_passes_tail() {
        let fake = Arc::new(FakeEngine::default());
        let ctx = ctx_with(Arc::clone(&fake));
        let reference = ResourceRef {
            kind: ResourceKind::Container,
            engine: "fake".into(),
            id: "c9".into(),
        };
        let logs = container_logs(&ctx, &reference, 42).await.expect("logs");
        assert_eq!(logs, vec!["c9 log line"]);
        assert_eq!(*fake.last_tail.lock().expect("lock"), Some(42));
    }

    #[tokio::test]
    async fn test_container_logs_rejects_wrong_kind() {
        let ctx = ctx_with(Arc::new(FakeEngine::default()));
        let reference = ResourceRef {
            kind: ResourceKind::Pod,
            engine: "fake".into(),
            id: "p1".into(),
        };
        let result = container_logs(&ctx, &reference, 50).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_inspect_and_history_and_search() {
        let ctx = ctx_with(Arc::new(FakeEngine::default()));

        let output = inspect(
            &ctx,
            &ResourceRef {
                kind: ResourceKind::Container,
                engine: "fake".into(),
                id: "c7".into(),
            },
        )
        .await
        .expect("inspect");
        assert!(output.contains(r#""Id":"c7""#));

        let history = image_history(
            &ctx,
            &ResourceRef {
                kind: ResourceKind::Image,
                engine: "fake".into(),
                id: "img3".into(),
            },
        )
        .await
        .expect("history");
        assert_eq!(history, vec!["layer of img3"]);

        let results = search_images(&ctx, "rust").await.expect("search");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "rust-image");
    }
}
