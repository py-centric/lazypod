use super::*;

#[test]
fn test_inspect_info_from_json() {
    let raw = serde_json::json!({
        "Id": "abc123def456",
        "Name": "/my_service",
        "Created": "2026-01-01T00:00:00Z",
        "Config": {
            "Image": "nginx:alpine",
            "Env": ["PORT=80", "MODE=prod"],
            "Cmd": ["nginx", "-g", "daemon off;"]
        },
        "State": {
            "Status": "running",
            "Running": true,
            "Pid": 1234
        },
        "NetworkSettings": {
            "IPAddress": "172.17.0.2",
            "Gateway": "172.17.0.1",
            "Ports": {
                "80/tcp": [{
                    "HostIp": "0.0.0.0",
                    "HostPort": "8080"
                }]
            }
        }
    });

    let info = InspectInfo::from_inspect_json(&raw, "docker");
    assert_eq!(info.id, "abc123def456");
    assert_eq!(info.name, "my_service");
    assert_eq!(info.image, "nginx:alpine");
    assert_eq!(info.state, "running");
    assert_eq!(info.ip_address, "172.17.0.2");
    assert_eq!(info.ports.len(), 1);
    assert_eq!(info.ports[0].host_port, 8080);
    assert_eq!(info.ports[0].container_port, 80);

    let rendered = info.format_display();
    assert!(rendered.contains("my_service"));
    assert!(rendered.contains("abc123def456"));
    assert!(rendered.contains("0.0.0.0:8080->80/tcp"));
}
