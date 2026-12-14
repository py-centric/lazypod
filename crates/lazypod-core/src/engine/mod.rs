//! Engine abstraction facade: trait, local subprocess implementation,
//! JSON output parsing, and timeout budgets.

pub mod budget;
/// Async [`EngineClient`] trait defining container engine operations.
pub mod client;
pub mod container_stats;
/// Bounded read-only engine daemon health probes.
pub mod health;
pub mod host_stats;
pub(crate) mod list;
/// Subprocess-backed [`EngineClient`] implementation for local `podman` and `docker`.
pub mod local;
pub(crate) mod local_images;
/// Resilient JSON array / NDJSON stream parser for engine CLI stdout.
pub mod parse;

#[allow(unused_imports)]
pub use budget::{
    ACTION, INSPECT, LIST, LIST_IMAGES, LOGS_SNAPSHOT, PRUNE, PULL, REGISTRIES_WRITE,
    RUN_OR_CREATE, SEARCH, TAG_HISTORY,
};
pub use client::EngineClient;
pub use local::LocalEngines;
pub use parse::parse_json_output;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Container, Image, Network};

    #[test]
    fn test_parse_containers() {
        let raw_json = r#"[
            {
                "Id": "123",
                "Image": "alpine",
                "Command": ["sh"],
                "Created": 123456789,
                "State": "running",
                "Status": "Up 2 hours",
                "Names": ["my_container"]
            }
        ]"#;
        let containers: Vec<Container> = parse_json_output(raw_json.as_bytes());
        assert_eq!(containers.len(), 1);
        assert_eq!(containers[0].id, "123");
        assert!(containers[0].is_running());
        assert_eq!(containers[0].get_names(), vec!["my_container"]);
        assert_eq!(containers[0].get_command(), "sh");
    }

    #[test]
    fn test_container_get_names_edge_cases() {
        let mut c = Container {
            id: "1".into(),
            image: "test".into(),
            command: None,
            created: None,
            state: None,
            status: None,
            names: Some(serde_json::Value::Array(vec!["names_entry".into()])),
            name: Some("name_entry".into()),
            ports: None,
            pod_id: None,
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: "test".into(),
        };
        assert_eq!(c.get_names(), vec!["name_entry"]);

        c.name = None;
        assert_eq!(c.get_names(), vec!["names_entry"]);

        c.names = Some(serde_json::Value::String("string_name".into()));
        assert_eq!(c.get_names(), vec!["string_name"]);

        c.names = None;
        assert!(c.get_names().is_empty());
    }

    #[test]
    fn test_container_get_command_variants() {
        let mut c = Container {
            id: "1".into(),
            image: "test".into(),
            command: Some(serde_json::Value::Array(vec!["ls".into(), "-l".into()])),
            created: None,
            state: None,
            status: None,
            names: None,
            name: None,
            ports: None,
            pod_id: None,
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: "test".into(),
        };
        assert_eq!(c.get_command(), "ls -l");

        c.command = Some(serde_json::Value::String("ps aux".into()));
        assert_eq!(c.get_command(), "ps aux");

        c.command = None;
        assert_eq!(c.get_command(), "");
    }

    #[test]
    fn test_container_status_fallback() {
        let c = Container {
            id: "1".into(),
            image: "test".into(),
            command: None,
            created: None,
            state: None,
            status: None,
            names: None,
            name: None,
            ports: None,
            pod_id: None,
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: "test".into(),
        };
        assert_eq!(c.get_status_str(), "");
        assert_eq!(c.get_state_str(), "unknown");
    }

    #[test]
    fn test_container_is_running_variants() {
        let mut c = Container {
            id: "1".into(),
            image: "test".into(),
            command: None,
            created: None,
            state: Some(serde_json::Value::String("Running".into())),
            status: None,
            names: None,
            name: None,
            ports: None,
            pod_id: None,
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: "test".into(),
        };
        assert!(c.is_running());

        c.state = Some(serde_json::Value::String("Up".into()));
        assert!(c.is_running());

        c.state = Some(serde_json::Value::String("Exited".into()));
        c.status = Some(serde_json::Value::String("Up 5 seconds".into()));
        assert!(c.is_running());

        c.status = Some(serde_json::Value::String("Exited (0)".into()));
        assert!(!c.is_running());
    }

    #[allow(clippy::too_many_lines)]
    #[test]
    fn test_container_get_ports() {
        use crate::models::PortMapping;

        // Test array format (Docker-style)
        let c = Container {
            id: "1".into(),
            image: "test".into(),
            command: None,
            created: None,
            state: None,
            status: None,
            names: None,
            name: None,
            ports: Some(serde_json::json!([
                { "IP": "0.0.0.0", "PrivatePort": 80, "PublicPort": 8080, "Type": "tcp" }
            ])),
            pod_id: None,
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: "test".into(),
        };
        let ports = c.get_ports();
        assert_eq!(ports.len(), 1);
        assert_eq!(
            ports[0],
            PortMapping {
                host_ip: "0.0.0.0".into(),
                host_port: 8080,
                container_port: 80,
                protocol: "tcp".into(),
            }
        );

        // Test string format (Podman-style)
        let c2 = Container {
            id: "2".into(),
            image: "test".into(),
            command: None,
            created: None,
            state: None,
            status: None,
            names: None,
            name: None,
            ports: Some(serde_json::Value::String("0.0.0.0:8080->80/tcp".into())),
            pod_id: None,
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: "test".into(),
        };
        let ports2 = c2.get_ports();
        assert_eq!(ports2.len(), 1);
        assert_eq!(
            ports2[0],
            PortMapping {
                host_ip: "0.0.0.0".into(),
                host_port: 8080,
                container_port: 80,
                protocol: "tcp".into(),
            }
        );

        // Test multiple ports with IPv6
        let c3 = Container {
            id: "3".into(),
            image: "test".into(),
            command: None,
            created: None,
            state: None,
            status: None,
            names: None,
            name: None,
            ports: Some(serde_json::Value::String(
                "0.0.0.0:8080->80/tcp, :::9090->9090/tcp".into(),
            )),
            pod_id: None,
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: "test".into(),
        };
        let ports3 = c3.get_ports();
        assert_eq!(ports3.len(), 2);
        assert_eq!(ports3[1].host_port, 9090);
        assert_eq!(ports3[1].container_port, 9090);

        // Test exposed-only port (no host binding)
        let c4 = Container {
            id: "4".into(),
            image: "test".into(),
            command: None,
            created: None,
            state: None,
            status: None,
            names: None,
            name: None,
            ports: Some(serde_json::Value::String("80/tcp".into())),
            pod_id: None,
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: "test".into(),
        };
        let ports4 = c4.get_ports();
        assert_eq!(ports4.len(), 1);
        assert_eq!(ports4[0].host_port, 0);
        assert_eq!(ports4[0].container_port, 80);

        // Test no ports
        let c5 = Container {
            id: "5".into(),
            image: "test".into(),
            command: None,
            created: None,
            state: None,
            status: None,
            names: None,
            name: None,
            ports: None,
            pod_id: None,
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: "test".into(),
        };
        assert!(c5.get_ports().is_empty());

        // Test get_port_strings convenience
        let strings = c.get_port_strings();
        assert_eq!(strings, vec!["0.0.0.0:8080->80/tcp"]);
    }

    #[test]
    fn test_image_get_names_full() {
        let img = Image {
            id: "img1".into(),
            parent_id: None,
            repo_tags: Some(serde_json::Value::Array(vec!["tag1".into(), "tag2".into()])),
            repository: None,
            tag: None,
            names: Some(serde_json::Value::String("name1".into())),
            size: Some(serde_json::json!(100)),
            virtual_size: None,
            created: Some(serde_json::Value::Number(1_678_901_234.into())),
            dangling: None,
            engine: "test".into(),
        };
        let names = img.get_names();
        assert!(names.contains(&"name1".to_string()));
        assert!(names.contains(&"tag1".to_string()));
        assert!(names.contains(&"tag2".to_string()));
    }

    #[test]
    fn test_parse_json_output_robustness() {
        let empty: Vec<Network> = parse_json_output(b"");
        assert!(empty.is_empty());

        let invalid: Vec<Network> = parse_json_output(b"not json");
        assert!(invalid.is_empty());

        let partial = b"[{\"name\": \"ok\"}, \"bad\"]";
        let nets: Vec<Network> = parse_json_output(partial);
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].name, "ok");

        // Docker stream format (newline-delimited JSON objects)
        let stream = b"{\"name\": \"net1\", \"id\": \"1\"}\n{\"name\": \"net2\", \"id\": \"2\"}\n";
        let stream_nets: Vec<Network> = parse_json_output(stream);
        assert_eq!(stream_nets.len(), 2);
        assert_eq!(stream_nets[0].name, "net1");
        assert_eq!(stream_nets[1].name, "net2");

        // Docker images with string sizes in stream format
        let img_stream =
            b"{\"id\": \"i1\", \"Size\": \"50MB\"}\n{\"id\": \"i2\", \"Size\": \"1.2GB\"}\n";
        let images: Vec<Image> = parse_json_output(img_stream);
        assert_eq!(images.len(), 2);
        assert_eq!(images[0].get_size_str(), "50MB");
        assert_eq!(images[1].get_size_str(), "1.2GB");

        // NDJSON with preamble banner (e.g. docker emulation msg)
        let img_ndjson_with_banner = b"Emulate Docker CLI using podman.\n{\"repository\":\"alpine\",\"tag\":\"latest\",\"Id\":\"sha256:123\",\"Size\":5000000}\n{\"repository\":\"<none>\",\"tag\":\"<none>\",\"Id\":\"sha256:456\",\"Size\":2000000}\n";
        let parsed_ndjson: Vec<Image> = parse_json_output(img_ndjson_with_banner);
        assert_eq!(parsed_ndjson.len(), 2);
        assert_eq!(parsed_ndjson[0].repository.as_deref(), Some("alpine"));
        assert!(parsed_ndjson[1].is_dangling());
    }
}
