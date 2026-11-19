//! Tests for [`crate::app::App`] state transitions and navigation.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use lazypod_core::event::CoreEvent;
use lazypod_core::testutil::MockEngine;

use super::*;

#[test]
fn test_app_initialization() {
    let app = App::new();
    assert_eq!(app.active_tab, Tab::Running);
    assert!(!app.should_quit);
    assert_eq!(app.engine_view, EngineView::Both);
    assert!(!app.filter_dangling_images);
    assert!(app.tag_image_form.is_none());
    assert!(app.image_history.is_empty());
}

#[test]
fn test_dangling_filter_and_tagging() {
    let mut app = App::new();
    let tagged = Image {
        id: "img1".into(),
        parent_id: None,
        repo_tags: Some(serde_json::json!(["alpine:latest"])),
        repository: Some("alpine".into()),
        tag: Some("latest".into()),
        names: None,
        size: None,
        virtual_size: None,
        created: None,
        dangling: None,
        engine: "podman".into(),
    };
    let dangling = Image {
        id: "img2".into(),
        parent_id: None,
        repo_tags: None,
        repository: None,
        tag: None,
        names: Some(serde_json::json!(["<none>:<none>"])),
        size: None,
        virtual_size: None,
        created: None,
        dangling: None,
        engine: "podman".into(),
    };

    app.images = vec![tagged, dangling];
    assert_eq!(app.get_filtered_images().len(), 2);
    assert_eq!(app.get_list_len_for_tab(&Tab::Images), 2);

    app.filter_dangling_images = true;
    assert_eq!(app.get_filtered_images().len(), 1);
    assert_eq!(app.get_list_len_for_tab(&Tab::Images), 1);
    assert_eq!(app.get_filtered_images()[0].id, "img2");

    app.active_tab = Tab::Images;
    app.selected_index = 0;
    assert_eq!(
        app.get_selected_resource(),
        Some((Tab::Images, "podman".into(), "img2".into()))
    );
}

#[tokio::test]
async fn test_app_update_navigation() {
    let mut app = App::with_client(Box::new(MockEngine));

    app.update(Action::Core(CoreEvent::Snapshot {
        running: vec![],
        stopped: vec![],
        images: vec![],
        volumes: vec![],
        networks: vec![],
        pods: vec![],
        pod_groups: vec![],
        ungrouped_containers: vec![],
        generated_at: chrono::Utc::now(),
    }));

    assert_eq!(app.selected_index, 0);
    assert_eq!(app.active_tab, Tab::Running);

    app.update(Action::Key(KeyEvent::new(
        KeyCode::Tab,
        KeyModifiers::empty(),
    )));
    assert_eq!(app.active_tab, Tab::Stopped);
    app.update(Action::Key(KeyEvent::new(
        KeyCode::Tab,
        KeyModifiers::empty(),
    )));
    assert_eq!(app.active_tab, Tab::Images);
    app.update(Action::Key(KeyEvent::new(
        KeyCode::Tab,
        KeyModifiers::empty(),
    )));
    assert_eq!(app.active_tab, Tab::Volumes);
    app.update(Action::Key(KeyEvent::new(
        KeyCode::Tab,
        KeyModifiers::empty(),
    )));
    assert_eq!(app.active_tab, Tab::Networks);
    app.update(Action::Key(KeyEvent::new(
        KeyCode::Tab,
        KeyModifiers::empty(),
    )));
    assert_eq!(app.active_tab, Tab::Pods);
    app.update(Action::Key(KeyEvent::new(
        KeyCode::Tab,
        KeyModifiers::empty(),
    )));
    assert!(app.logs_focused);

    app.update(Action::Key(KeyEvent::new(
        KeyCode::Char('h'),
        KeyModifiers::empty(),
    )));
    assert!(!app.logs_focused);

    assert_eq!(app.engine_view, EngineView::Both);
    app.update(Action::Key(KeyEvent::new(
        KeyCode::Char('E'),
        KeyModifiers::empty(),
    )));
    assert_eq!(app.engine_view, EngineView::Docker);
}

#[test]
fn test_app_get_active_engines() {
    let mut app = App::new();
    app.available_engines = vec!["docker".to_string(), "podman".to_string()];
    app.engine_view = EngineView::Both;
    assert_eq!(app.get_active_engines().len(), 2);

    app.engine_view = EngineView::Docker;
    assert_eq!(app.get_active_engines(), vec!["docker".to_string()]);

    app.engine_view = EngineView::Podman;
    assert_eq!(app.get_active_engines(), vec!["podman".to_string()]);
}

#[test]
fn test_error_handling() {
    let mut app = App::with_client(Box::new(MockEngine));
    app.update(Action::Core(CoreEvent::Error {
        message: "Test error".to_string(),
    }));
    assert_eq!(app.status_message, Some("Test error".to_string()));
}

#[test]
fn test_inspect_popup() {
    let mut app = App::with_client(Box::new(MockEngine));
    app.update(Action::Core(CoreEvent::InspectResult {
        output: "test output".to_string(),
    }));
    assert_eq!(app.inspect_popup, Some("test output".to_string()));
}

#[test]
fn test_dashboard_toggle_and_stats_update() {
    let mut app = App::with_client(Box::new(MockEngine));
    assert!(!app.show_dashboard);

    app.update(Action::Key(KeyEvent::new(
        KeyCode::Char('b'),
        KeyModifiers::empty(),
    )));
    assert!(app.show_dashboard);

    let mut snap = lazypod_core::models::ResourceStatsSnapshot::default();
    snap.host.cpu_percent = 42.6;
    app.update(Action::StatsUpdated(snap));
    assert_eq!(app.host_cpu_history, vec![43]);

    app.update(Action::Key(KeyEvent::new(
        KeyCode::Esc,
        KeyModifiers::empty(),
    )));
    assert!(!app.show_dashboard);
}

#[test]
fn test_dashboard_sort_toggle() {
    let mut app = App::with_client(Box::new(MockEngine));
    assert_eq!(app.dashboard_sort, DashboardSort::Cpu);
    assert!(app.dashboard_sort_desc);

    // Clicking active column reverses direction
    app.set_or_toggle_dashboard_sort(DashboardSort::Cpu);
    assert_eq!(app.dashboard_sort, DashboardSort::Cpu);
    assert!(!app.dashboard_sort_desc);

    // Clicking a numeric column defaults to descending
    app.set_or_toggle_dashboard_sort(DashboardSort::Memory);
    assert_eq!(app.dashboard_sort, DashboardSort::Memory);
    assert!(app.dashboard_sort_desc);

    // Clicking a text column defaults to ascending
    app.set_or_toggle_dashboard_sort(DashboardSort::Name);
    assert_eq!(app.dashboard_sort, DashboardSort::Name);
    assert!(!app.dashboard_sort_desc);
}

#[test]
fn test_fuzzy_match_and_orphan_usage() {
    use crate::app::state::fuzzy_match;

    assert!(fuzzy_match("", "anything"));
    assert!(fuzzy_match("pydb", "pycentric-dev-db-1"));
    assert!(fuzzy_match("PYWB", "pycentric-dev-web-1"));
    assert!(!fuzzy_match("xyz", "pycentric-dev-web-1"));

    let mut app = App::with_client(Box::new(MockEngine));
    let c: lazypod_core::Container = serde_json::from_str(
        r#"{"id":"c1","name":"api","image":"alpine","Mounts":["vol-used"],"Networks":["net-used"],"PodName":"web-pod"}"#,
    )
    .expect("deserialize container");
    app.running.push(c);

    let vol_used = lazypod_core::Volume {
        name: "vol-used".into(),
        driver: "local".into(),
        mountpoint: String::new(),
        engine: "podman".into(),
    };
    let vol_orphan = lazypod_core::Volume {
        name: "vol-orphan".into(),
        driver: "local".into(),
        mountpoint: String::new(),
        engine: "podman".into(),
    };
    assert_eq!(
        app.volume_users("vol-used"),
        vec!["Pod: web-pod / Container: api"]
    );
    assert!(!app.is_volume_orphaned(&vol_used));
    assert!(app.is_volume_orphaned(&vol_orphan));

    let net_used = lazypod_core::Network {
        id: "n1".into(),
        name: "net-used".into(),
        driver: "bridge".into(),
        engine: "podman".into(),
    };
    let net_orphan = lazypod_core::Network {
        id: "n2".into(),
        name: "net-orphan".into(),
        driver: "bridge".into(),
        engine: "podman".into(),
    };
    assert_eq!(
        app.network_users("net-used"),
        vec!["Pod: web-pod / Container: api"]
    );
    assert!(!app.is_network_orphaned(&net_used));
    assert!(app.is_network_orphaned(&net_orphan));
}
