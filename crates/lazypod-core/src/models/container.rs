use serde::{Deserialize, Serialize};

// ═══════════════════════════════════════════════════════════════════════════════
// PORT MAPPING: unified struct for Docker (JSON array) and Podman (string) ports
// ═══════════════════════════════════════════════════════════════════════════════

/// A single port mapping from host → container.
/// Both Docker and Podman expose the same four-tuple: `host_ip`, `host_port`, `container_port`, protocol.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PortMapping {
    /// Bound host IP address (for example `"0.0.0.0"`).
    pub host_ip: String,
    /// Published host port (`0` when exposed-only).
    pub host_port: u16,
    /// Target port inside the container.
    pub container_port: u16,
    /// Transport protocol (`"tcp"` or `"udp"`).
    pub protocol: String, // "tcp" or "udp"
}

impl PortMapping {
    /// Format as "0.0.0.0:8080->80/tcp" (matching `docker ps` display format)
    #[must_use]
    pub fn display(&self) -> String {
        let proto = if self.protocol.starts_with('/') {
            self.protocol.clone()
        } else {
            format!("/{}", self.protocol)
        };
        if self.host_port > 0 {
            format!(
                "{}:{}->{}{}",
                self.host_ip, self.host_port, self.container_port, proto
            )
        } else {
            format!("{}{}", self.container_port, proto)
        }
    }
}

/// Parse Docker-style ports: `[{"PrivatePort":80,"PublicPort":8080,"Type":"tcp","IP":"0.0.0.0"}]`
#[allow(clippy::cast_possible_truncation)]
fn parse_docker_ports(value: &serde_json::Value) -> Vec<PortMapping> {
    let mut ports = Vec::new();
    if let Some(arr) = value.as_array() {
        for entry in arr {
            let container_port = match entry.get("PrivatePort").and_then(serde_json::Value::as_u64)
            {
                Some(p) => p as u16,
                None => continue,
            };
            let host_port = entry
                .get("PublicPort")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0) as u16;
            let protocol = entry
                .get("Type")
                .and_then(|t| t.as_str())
                .unwrap_or("tcp")
                .to_string();
            let host_ip = entry
                .get("IP")
                .and_then(|i| i.as_str())
                .unwrap_or("0.0.0.0")
                .to_string();
            ports.push(PortMapping {
                host_ip,
                host_port,
                container_port,
                protocol,
            });
        }
    }
    ports
}

/// Parse Podman-style ports string: "0.0.0.0:8080->80/tcp, `:::9090->9090/tcp`"
fn parse_podman_ports(s: &str) -> Vec<PortMapping> {
    let mut ports = Vec::new();
    for part in s.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        // Format: "[host_ip:]host_port->container_port/protocol" or "container_port/protocol"
        if let Some(arrow_pos) = part.find("->") {
            let left = &part[..arrow_pos];
            let right = &part[arrow_pos + 2..];

            let (protocol, port_str) = if let Some(slash_pos) = right.find('/') {
                (right[slash_pos + 1..].to_string(), &right[..slash_pos])
            } else {
                ("tcp".to_string(), right)
            };

            let container_port: u16 = port_str.parse().unwrap_or(0);

            // left can be "0.0.0.0:8080" or ":::8080" or just "8080"
            let (host_ip, host_port) = if let Some(colon_pos) = left.rfind(':') {
                let ip = &left[..colon_pos];
                let h_port: u16 = left[colon_pos + 1..].parse().unwrap_or(0);
                let ip = if ip.is_empty() || ip == "::" {
                    "0.0.0.0".to_string()
                } else {
                    ip.to_string()
                };
                (ip, h_port)
            } else {
                ("0.0.0.0".to_string(), left.parse().unwrap_or(0))
            };

            ports.push(PortMapping {
                host_ip,
                host_port,
                container_port,
                protocol,
            });
        } else {
            // No arrow: exposed-only port like "80/tcp"
            let (protocol, port_str) = if let Some(slash_pos) = part.find('/') {
                (part[slash_pos + 1..].to_string(), &part[..slash_pos])
            } else {
                ("tcp".to_string(), part)
            };
            let container_port: u16 = port_str.parse().unwrap_or(0);
            ports.push(PortMapping {
                host_ip: String::new(),
                host_port: 0,
                container_port,
                protocol,
            });
        }
    }
    ports
}

/// Container metadata normalized across `podman ps` and `docker ps` JSON schemas.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Container {
    /// Engine-assigned container ID.
    #[serde(rename = "id", alias = "Id", alias = "ID", default)]
    pub id: String,
    /// Image reference used to start the container.
    #[serde(rename = "image", alias = "Image", default)]
    pub image: String,
    /// Entrypoint command array or string.
    #[serde(rename = "command", alias = "Command", default)]
    pub command: Option<serde_json::Value>,
    /// Creation timestamp as epoch seconds or formatted string.
    #[serde(rename = "created", alias = "Created", default)]
    pub created: Option<serde_json::Value>,
    /// Lifecycle state string (for example `"running"` or `"exited"`).
    #[serde(rename = "state", alias = "State", default)]
    pub state: Option<serde_json::Value>,
    /// Human-readable status summary (for example `"Up 2 hours"`).
    #[serde(rename = "status", alias = "Status", default)]
    pub status: Option<serde_json::Value>,
    /// Container name list or string (`Names`).
    #[serde(rename = "names", alias = "Names", default)]
    pub names: Option<serde_json::Value>,
    /// Single container name (`Name`), when reported separately.
    #[serde(rename = "name", alias = "Name", default)]
    pub name: Option<String>,
    /// Raw port mappings payload (Docker array or Podman string).
    #[serde(rename = "ports", alias = "Ports", default)]
    pub ports: Option<serde_json::Value>,
    /// Podman adds this field when containers are queried with `podman ps --pod`.
    /// Docker containers never have a `pod_id`.
    #[serde(
        rename = "podid",
        alias = "PodID",
        alias = "PodId",
        alias = "pod_id",
        alias = "Pod",
        default
    )]
    pub pod_id: Option<String>,
    /// Human-readable owning pod name (Podman).
    #[serde(rename = "podname", alias = "PodName", default)]
    pub pod_name: Option<String>,
    /// Raw mount list or comma-separated mount string.
    #[serde(rename = "mounts", alias = "Mounts", default)]
    pub mounts: Option<serde_json::Value>,
    /// Raw attached network list or comma-separated string.
    #[serde(rename = "networks", alias = "Networks", default)]
    pub networks: Option<serde_json::Value>,
    /// Container writable layer / virtual size payload.
    #[serde(rename = "size", alias = "Size", default)]
    pub size: Option<serde_json::Value>,
    /// Owning engine identifier (`"podman"` or `"docker"`).
    #[serde(default)]
    pub engine: String,
}

impl Container {
    /// Returns all known names for this container.
    #[must_use]
    pub fn get_names(&self) -> Vec<String> {
        if let Some(n) = &self.name {
            if !n.is_empty() {
                return vec![n.clone()];
            }
        }
        if let Some(v) = &self.names {
            if let Some(arr) = v.as_array() {
                return arr
                    .iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect();
            } else if let Some(s) = v.as_str() {
                return vec![s.to_string()];
            }
        }
        vec![]
    }

    /// Formats the container command as a single space-delimited string.
    #[must_use]
    pub fn get_command(&self) -> String {
        if let Some(v) = &self.command {
            if let Some(arr) = v.as_array() {
                return arr
                    .iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect::<Vec<_>>()
                    .join(" ");
            } else if let Some(s) = v.as_str() {
                return s.to_string();
            }
        }
        String::new()
    }

    /// Returns the lifecycle state string, defaulting to `"unknown"`.
    #[must_use]
    pub fn get_state_str(&self) -> String {
        if let Some(s) = &self.state {
            if let Some(st) = s.as_str() {
                return st.to_string();
            }
        }
        "unknown".into()
    }

    /// Returns the human-readable status string, or empty if absent.
    #[must_use]
    pub fn get_status_str(&self) -> String {
        if let Some(s) = &self.status {
            if let Some(st) = s.as_str() {
                return st.to_string();
            }
        }
        String::new()
    }

    /// Parse ports into structured `PortMapping` values.
    /// Handles both Docker (JSON array) and Podman (comma-separated string) formats.
    #[must_use]
    pub fn get_ports(&self) -> Vec<PortMapping> {
        if let Some(v) = &self.ports {
            if v.is_array() {
                return parse_docker_ports(v);
            } else if let Some(s) = v.as_str() {
                return parse_podman_ports(s);
            }
        }
        Vec::new()
    }

    /// Convenience: format ports as display strings for UI.
    #[must_use]
    pub fn get_port_strings(&self) -> Vec<String> {
        self.get_ports().iter().map(PortMapping::display).collect()
    }

    /// Extract mounted volume names or host paths from `Mounts`.
    #[must_use]
    pub fn get_mounts(&self) -> Vec<String> {
        parse_string_or_csv(self.mounts.as_ref())
    }

    /// Extract attached network names from `Networks`.
    #[must_use]
    pub fn get_networks(&self) -> Vec<String> {
        parse_string_or_csv(self.networks.as_ref())
    }

    /// Returns `true` when the container state or status indicates it is running.
    #[must_use]
    pub fn is_running(&self) -> bool {
        let state = self.get_state_str().to_lowercase();
        let status = self.get_status_str().to_lowercase();

        if state == "running" || state == "up" || status.starts_with("up") {
            return true;
        }
        if state == "exited" || state == "stopped" || state == "created" || state == "paused" {
            return false;
        }
        false
    }
}

fn parse_string_or_csv(val: Option<&serde_json::Value>) -> Vec<String> {
    let Some(v) = val else {
        return Vec::new();
    };
    if let Some(arr) = v.as_array() {
        return arr
            .iter()
            .filter_map(|item| {
                item.as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
            .collect();
    }
    if let Some(s) = v.as_str() {
        return s
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect();
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[test]
    fn test_engine_attribution_roundtrip() {
        // Payloads from docker/podman carry no engine key: field defaults to empty.
        let parsed: Container =
            serde_json::from_str(r#"{"id": "c1", "image": "alpine"}"#).expect("deserialize");
        assert_eq!(parsed.engine, "");

        // The (empty) attribution is still serialized rather than skipped.
        let json = serde_json::to_string(&parsed).expect("serialize");
        assert!(json.contains("\"engine\":\"\""));

        // Attribution set by the client must survive serialization.
        let mut attributed = parsed;
        attributed.engine = "podman".into();
        let json = serde_json::to_string(&attributed).expect("serialize attributed");
        assert!(json.contains(r#""engine":"podman""#));
        let back: Container = serde_json::from_str(&json).expect("deserialize attributed");
        assert_eq!(back.engine, "podman");
    }

    #[rstest]
    #[case("0.0.0.0:8080->80/tcp", "0.0.0.0", 8080, 80, "tcp")]
    #[case("127.0.0.1:3000->3000/udp", "127.0.0.1", 3000, 3000, "udp")]
    #[case(":::9090->9090/tcp", "0.0.0.0", 9090, 9090, "tcp")]
    #[case("80/tcp", "", 0, 80, "tcp")]
    fn test_parse_port_string(
        #[case] input: &str,
        #[case] expected_ip: &str,
        #[case] expected_host_port: u16,
        #[case] expected_container_port: u16,
        #[case] expected_protocol: &str,
    ) {
        let ports = parse_podman_ports(input);
        assert_eq!(ports.len(), 1);
        let p = &ports[0];
        assert_eq!(p.host_ip, expected_ip);
        assert_eq!(p.host_port, expected_host_port);
        assert_eq!(p.container_port, expected_container_port);
        assert_eq!(p.protocol, expected_protocol);
    }
}
