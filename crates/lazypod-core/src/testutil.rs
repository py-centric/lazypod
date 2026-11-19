// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Shared test utilities for Lazypod consumers.
//!
//! Gated behind the `test-util` feature so production builds never link
//! test scaffolding.

use anyhow::Result;
use async_trait::async_trait;

use crate::engine::EngineClient;
use crate::models::{Container, Image, Network, Pod, SearchResult, Volume};

/// Deterministic in-memory [`EngineClient`] returning one fixture per
/// resource type. Suitable for unit and integration tests.
pub struct MockEngine;

#[async_trait]
impl EngineClient for MockEngine {
    async fn get_containers(&self, engines: &[String]) -> Result<Vec<Container>> {
        Ok(vec![Container {
            id: "1".into(),
            image: "img".into(),
            command: None,
            created: None,
            state: Some(serde_json::Value::String("running".into())),
            status: Some(serde_json::Value::String("Up".into())),
            names: Some(serde_json::Value::Array(vec!["test".into()])),
            name: None,
            ports: None,
            pod_id: None,
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: engines.first().cloned().unwrap_or_else(|| "mock".into()),
        }])
    }
    async fn get_images(&self, _engines: &[String]) -> Result<Vec<Image>> {
        Ok(vec![Image {
            id: "img1".into(),
            parent_id: None,
            repo_tags: Some(serde_json::Value::Array(vec!["alpine:latest".into()])),
            repository: None,
            tag: None,
            names: None,
            size: Some(serde_json::json!(5000)),
            virtual_size: None,
            created: Some(serde_json::Value::Number(1_678_901_234.into())),
            dangling: None,
            engine: "mock".into(),
        }])
    }
    async fn get_volumes(&self, _engines: &[String]) -> Result<Vec<Volume>> {
        Ok(vec![Volume {
            name: "vol1".into(),
            driver: "local".into(),
            mountpoint: "/v".into(),
            engine: "mock".into(),
        }])
    }
    async fn get_networks(&self, _engines: &[String]) -> Result<Vec<Network>> {
        Ok(vec![Network {
            name: "net1".into(),
            id: "n1".into(),
            driver: "bridge".into(),
            engine: "mock".into(),
        }])
    }
    async fn get_pods(&self, _engines: &[String]) -> Result<Vec<Pod>> {
        Ok(vec![])
    }
    async fn get_container_logs(
        &self,
        _engine: &str,
        _id: &str,
        _tail: usize,
    ) -> Result<Vec<String>> {
        Ok(vec!["mock logs".into()])
    }
    async fn get_pod_logs(
        &self,
        _engine: &str,
        _pod_id: &str,
        _tail: usize,
    ) -> Result<Vec<String>> {
        Ok(vec!["mock pod logs".into()])
    }
    async fn action_container(
        &self,
        _engine: &str,
        _id: &str,
        _action: crate::resource_action::ResourceAction,
    ) -> Result<()> {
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
    async fn search_images(&self, _engines: &[String], _term: &str) -> Result<Vec<SearchResult>> {
        Ok(vec![SearchResult {
            index: "1".into(),
            name: "search_res".into(),
            description: "desc".into(),
            stars: 10,
            official: "OK".into(),
        }])
    }
    async fn pull_image(&self, _engine: &str, _image: &str) -> Result<()> {
        Ok(())
    }
    async fn action_image(
        &self,
        _engine: &str,
        _id: &str,
        _action: crate::resource_action::ResourceAction,
    ) -> Result<()> {
        Ok(())
    }
    async fn action_volume(
        &self,
        _engine: &str,
        _name: &str,
        _action: crate::resource_action::ResourceAction,
    ) -> Result<()> {
        Ok(())
    }
    async fn action_network(
        &self,
        _engine: &str,
        _id: &str,
        _action: crate::resource_action::ResourceAction,
    ) -> Result<()> {
        Ok(())
    }
    async fn action_pod(
        &self,
        _engine: &str,
        _id: &str,
        _action: crate::resource_action::ResourceAction,
    ) -> Result<()> {
        Ok(())
    }
    async fn get_container_inspect(&self, _engine: &str, _id: &str) -> Result<String> {
        Ok("{}".into())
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
