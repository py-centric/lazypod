use serde::{Deserialize, Serialize};

use super::container::PortMapping;

// ═══════════════════════════════════════════════════════════════════════════════
// INSPECT OUTPUT: simplified extraction from the large `docker/podman inspect` JSON blob
// ═══════════════════════════════════════════════════════════════════════════════

/// Simplified view of `docker inspect` / `podman inspect` output.
/// Extracts the most useful fields for display in the TUI details popup.
#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InspectInfo {
    /// Full container or resource identifier.
    pub id: String,
    /// Human-readable container name without leading `/`.
    pub name: String,
    /// Image reference used to create the container.
    pub image: String,
    /// Lifecycle state string (for example `"running"`).
    pub state: String,
    /// Human-readable status summary including running flag and PID.
    pub status: String,
    /// Creation timestamp string from inspect JSON.
    pub created: String,
    /// Owning engine identifier (`"podman"` or `"docker"`).
    pub engine: String,
    /// Target OS/architecture platform string.
    pub platform: String,
    /// Configured container restart policy name.
    pub restart_policy: String,

    // Config
    /// Environment variables configured on the container (`KEY=VAL`).
    pub env: Vec<String>,
    /// Container command vector (`Config.Cmd`).
    pub cmd: Vec<String>,
    /// Container entrypoint vector (`Config.Entrypoint`).
    pub entrypoint: Vec<String>,
    /// Configured working directory inside the container.
    pub working_dir: String,
    /// User or UID:GID configured for container processes.
    pub user: String,

    // Network
    /// Published and exposed port mappings.
    pub ports: Vec<PortMapping>,
    /// Attached network names.
    pub networks: Vec<String>,
    /// Primary IPv4 address assigned to the container.
    pub ip_address: String,
    /// Primary MAC address assigned to the container.
    pub mac_address: String,
    /// Default gateway IP address.
    pub gateway: String,

    // Mounts
    /// Bind, volume, and tmpfs mounts attached to the container.
    pub mounts: Vec<InspectMount>,

    // Resources
    /// Configured memory cgroup limit in bytes, if any.
    pub memory_limit: Option<u64>,
    /// Configured CPU shares weight, if any.
    pub cpu_shares: Option<u64>,
    /// Configured PID count limit, if any.
    pub pids_limit: Option<i64>,
}

/// A single mount/volume from inspect output.
#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InspectMount {
    /// Host path or volume name.
    pub source: String,
    /// Mount destination path inside the container.
    pub destination: String,
    /// Mount mode flags (for example `"rw"` or `"ro"`).
    pub mode: String,
    /// Whether the mount is writable.
    pub rw: bool,
    /// Mount kind (`"bind"`, `"volume"`, or `"tmpfs"`).
    pub mount_type: String, // "bind", "volume", "tmpfs"
}

#[allow(dead_code)]
impl InspectInfo {
    /// Parse the raw inspect JSON (Docker or Podman format) into a simplified `InspectInfo`.
    #[allow(clippy::too_many_lines)]
    #[must_use]
    pub fn from_inspect_json(raw: &serde_json::Value, engine: &str) -> Self {
        let mut info = InspectInfo {
            engine: engine.to_string(),
            ..Default::default()
        };

        // Top-level fields
        info.id = raw
            .get("Id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        info.name = raw
            .get("Name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        // Docker nests name with leading "/"
        if info.name.starts_with('/') {
            info.name = info.name[1..].to_string();
        }

        info.created = raw
            .get("Created")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        // Image: Docker: Config.Image, Podman: Image or Config.Image
        info.image = raw
            .get("Config")
            .and_then(|c| c.get("Image"))
            .and_then(|v| v.as_str())
            .or_else(|| raw.get("Image").and_then(|v| v.as_str()))
            .unwrap_or("")
            .to_string();

        // State
        if let Some(state) = raw.get("State") {
            info.state = state
                .get("Status")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            info.status = format!(
                "{} (running: {}, pid: {})",
                info.state,
                state
                    .get("Running")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false),
                state
                    .get("Pid")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(0),
            );
        }

        // Config section
        if let Some(config) = raw.get("Config") {
            info.env = config
                .get("Env")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();

            info.cmd = config
                .get("Cmd")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();

            info.entrypoint = config
                .get("Entrypoint")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();

            info.working_dir = config
                .get("WorkingDir")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            info.user = config
                .get("User")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
        }

        // Network settings
        if let Some(net) = raw.get("NetworkSettings") {
            info.ip_address = net
                .get("IPAddress")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            info.mac_address = net
                .get("MacAddress")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            info.gateway = net
                .get("Gateway")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            // Networks
            if let Some(nets) = net.get("Networks").and_then(|v| v.as_object()) {
                info.networks = nets.keys().cloned().collect();
            }

            // Ports: Docker format (object with nested arrays)
            if let Some(ports_obj) = net.get("Ports").and_then(|v| v.as_object()) {
                for (container_port_proto, bindings) in ports_obj {
                    let parts: Vec<&str> = container_port_proto.splitn(2, '/').collect();
                    let container_port: u16 =
                        parts.first().and_then(|p| p.parse().ok()).unwrap_or(0);
                    let protocol = parts.get(1).unwrap_or(&"tcp").to_string();

                    if let Some(arr) = bindings.as_array() {
                        for binding in arr {
                            let host_ip = binding
                                .get("HostIp")
                                .and_then(|v| v.as_str())
                                .unwrap_or("0.0.0.0")
                                .to_string();
                            let host_port = binding
                                .get("HostPort")
                                .and_then(|v| v.as_str().and_then(|s| s.parse().ok()))
                                .unwrap_or(0);
                            info.ports.push(PortMapping {
                                host_ip,
                                host_port,
                                container_port,
                                protocol: protocol.clone(),
                            });
                        }
                    } else if bindings.is_null() {
                        // Exposed-only port (no host binding)
                        info.ports.push(PortMapping {
                            host_ip: String::new(),
                            host_port: 0,
                            container_port,
                            protocol,
                        });
                    }
                }
            }
        }

        // Mounts
        if let Some(mounts) = raw.get("Mounts").and_then(|v| v.as_array()) {
            info.mounts = mounts
                .iter()
                .map(|m| InspectMount {
                    source: m
                        .get("Source")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    destination: m
                        .get("Destination")
                        .or_else(|| m.get("Dest"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    mode: m
                        .get("Mode")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    rw: m
                        .get("RW")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(true),
                    mount_type: m
                        .get("Type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                })
                .collect();
        }

        // HostConfig resources
        if let Some(hc) = raw.get("HostConfig") {
            info.memory_limit = hc.get("Memory").and_then(serde_json::Value::as_u64);
            info.cpu_shares = hc.get("CpuShares").and_then(serde_json::Value::as_u64);
            info.pids_limit = hc.get("PidsLimit").and_then(serde_json::Value::as_i64);
            info.restart_policy = hc
                .get("RestartPolicy")
                .and_then(|rp| rp.get("Name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
        }

        info
    }

    /// Format as a human-readable string for the TUI inspect popup.
    #[must_use]
    pub fn format_display(&self) -> String {
        let mut lines = Vec::new();

        lines.push(format!(
            "ID:       {}",
            &self.id[..std::cmp::min(12, self.id.len())]
        ));
        lines.push(format!("Name:     {}", self.name));
        lines.push(format!("Image:    {}", self.image));
        lines.push(format!("State:    {}", self.state));
        lines.push(format!("Created:  {}", self.created));
        lines.push(format!("Engine:   {}", self.engine));

        if !self.cmd.is_empty() {
            lines.push(format!("Command:  {}", self.cmd.join(" ")));
        }
        if !self.entrypoint.is_empty() {
            lines.push(format!("Entrypt:  {}", self.entrypoint.join(" ")));
        }
        if !self.working_dir.is_empty() {
            lines.push(format!("WorkDir:  {}", self.working_dir));
        }
        if !self.user.is_empty() {
            lines.push(format!("User:     {}", self.user));
        }
        if !self.restart_policy.is_empty() {
            lines.push(format!("Restart:  {}", self.restart_policy));
        }

        // Ports
        if !self.ports.is_empty() {
            lines.push(String::new());
            lines.push("Ports:".to_string());
            for p in &self.ports {
                lines.push(format!("  {}", p.display()));
            }
        }

        // Networks
        if !self.networks.is_empty() {
            lines.push(String::new());
            lines.push("Networks:".to_string());
            for n in &self.networks {
                lines.push(format!("  {n}"));
            }
        }
        if !self.ip_address.is_empty() {
            lines.push(format!("IP:       {}", self.ip_address));
        }

        // Mounts
        if !self.mounts.is_empty() {
            lines.push(String::new());
            lines.push("Mounts:".to_string());
            for m in &self.mounts {
                lines.push(format!(
                    "  {} -> {} ({}, {})",
                    m.source,
                    m.destination,
                    m.mount_type,
                    if m.mount_type == "bind" || m.rw {
                        "rw"
                    } else {
                        "ro"
                    }
                ));
            }
        }

        // Environment (first 10)
        if !self.env.is_empty() {
            lines.push(String::new());
            lines.push(format!("Env ({} vars):", self.env.len()));
            for e in self.env.iter().take(10) {
                lines.push(format!("  {e}"));
            }
            if self.env.len() > 10 {
                lines.push(format!("  ... and {} more", self.env.len() - 10));
            }
        }

        lines.join("\n")
    }
}

#[cfg(test)]
#[cfg(test)]
#[path = "inspect_tests.rs"]
mod tests;
