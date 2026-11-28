use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::time::{Duration, UNIX_EPOCH};

/// Container image metadata returned by `podman images` or `docker images`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Image {
    /// Engine-assigned image digest or short ID.
    #[serde(rename = "id", alias = "Id", alias = "ID", default)]
    pub id: String,
    /// Parent image ID, if available.
    #[serde(rename = "parentId", alias = "ParentId", alias = "ParentID", default)]
    pub parent_id: Option<String>,
    /// Docker-style `Repository:Tag` list.
    #[serde(rename = "repoTags", alias = "RepoTags", default)]
    pub repo_tags: Option<serde_json::Value>,
    /// Repository name when reported separately from tag.
    #[serde(rename = "repository", alias = "Repository", default)]
    pub repository: Option<String>,
    /// Image tag when reported separately from repository.
    #[serde(rename = "tag", alias = "Tag", default)]
    pub tag: Option<String>,
    /// Podman-style `Names` array or string.
    #[serde(rename = "names", alias = "Names", default)]
    pub names: Option<serde_json::Value>,
    /// Image size in bytes or human-readable string.
    #[serde(rename = "size", alias = "Size", default)]
    pub size: Option<serde_json::Value>,
    /// Virtual image size reported by some Docker backends.
    #[serde(rename = "virtualSize", alias = "VirtualSize", default)]
    pub virtual_size: Option<serde_json::Value>,
    /// Image creation timestamp as epoch seconds or formatted string.
    #[serde(rename = "created", alias = "Created", default)]
    pub created: Option<serde_json::Value>,
    /// Explicit dangling flag from the engine, if present.
    #[serde(rename = "dangling", alias = "Dangling", default)]
    pub dangling: Option<bool>,
    /// Owning engine identifier (`"podman"` or `"docker"`).
    #[serde(default)]
    pub engine: String,
}

impl Image {
    /// Returns `true` if the image is untagged/dangling.
    #[must_use]
    pub fn is_dangling(&self) -> bool {
        if let Some(true) = self.dangling {
            return true;
        }
        let names = self.get_names();
        if names.is_empty() {
            return true;
        }
        names
            .iter()
            .all(|n| n == "<none>:<none>" || n == "<none>" || n.starts_with("<none>"))
    }
    /// Collects all repository:tag names associated with this image.
    #[must_use]
    pub fn get_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        if let Some(r) = &self.repository {
            if let Some(t) = &self.tag {
                names.push(format!("{r}:{t}"));
            } else {
                names.push(r.clone());
            }
        }
        if let Some(v) = &self.names {
            if let Some(arr) = v.as_array() {
                names.extend(arr.iter().filter_map(|x| x.as_str().map(String::from)));
            } else if let Some(s) = v.as_str() {
                names.push(s.to_string());
            }
        }
        if let Some(v) = &self.repo_tags {
            if let Some(arr) = v.as_array() {
                names.extend(arr.iter().filter_map(|x| x.as_str().map(String::from)));
            } else if let Some(s) = v.as_str() {
                names.push(s.to_string());
            }
        }
        names
    }

    /// Formats the image size into a human-readable unit string (for example `"142.50 MB"`).
    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn get_size_str(&self) -> String {
        let val = self.size.as_ref().or(self.virtual_size.as_ref());
        if let Some(v) = val {
            if let Some(s) = v.as_str() {
                if !s.is_empty() {
                    return s.to_string();
                }
            } else if let Some(n) = v.as_i64() {
                if n <= 0 {
                    return "0 B".to_string();
                }
                let units = ["B", "KB", "MB", "GB", "TB"];
                let mut size = n as f64;
                let mut unit_idx = 0;
                while size >= 1024.0 && unit_idx < units.len() - 1 {
                    size /= 1024.0;
                    unit_idx += 1;
                }
                return format!("{size:.2} {}", units[unit_idx]);
            }
        }
        "0 B".to_string()
    }

    /// Formats the image creation timestamp as `YYYY-MM-DD HH:MM:SS` or raw string.
    #[allow(clippy::cast_sign_loss)]
    #[must_use]
    pub fn get_created_str(&self) -> String {
        if let Some(v) = &self.created {
            if let Some(n) = v.as_i64() {
                // Unix timestamp: can be negative for pre-epoch dates (unlikely but defensive)
                if n >= 0 {
                    let d = UNIX_EPOCH + Duration::from_secs(n as u64);
                    let datetime: DateTime<Utc> = d.into();
                    return datetime.format("%Y-%m-%d %H:%M:%S").to_string();
                }
                // Negative timestamp: fall through to display raw value
                return format!("{n} (raw)");
            } else if let Some(s) = v.as_str() {
                return s.to_string();
            }
        }
        "Unknown".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(Some(serde_json::json!(500)), "500.00 B")]
    #[case(Some(serde_json::json!(1024)), "1.00 KB")]
    #[case(Some(serde_json::json!(1_048_576)), "1.00 MB")]
    #[case(Some(serde_json::json!(1_073_741_824)), "1.00 GB")]
    #[case(Some(serde_json::json!("77.8MB")), "77.8MB")]
    #[case(None, "0 B")]
    fn test_image_size_str(#[case] size: Option<serde_json::Value>, #[case] expected: &str) {
        let img = Image {
            id: "i1".into(),
            parent_id: None,
            repo_tags: None,
            repository: None,
            tag: None,
            names: None,
            size,
            virtual_size: None,
            created: None,
            dangling: None,
            engine: "docker".into(),
        };
        assert_eq!(img.get_size_str(), expected);
    }

    #[test]
    fn test_image_is_dangling() {
        let tagged_image = Image {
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
        assert!(!tagged_image.is_dangling());

        let dangling_none_names = Image {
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
        assert!(dangling_none_names.is_dangling());

        let empty_names_image = Image {
            id: "img3".into(),
            parent_id: None,
            repo_tags: None,
            repository: None,
            tag: None,
            names: None,
            size: None,
            virtual_size: None,
            created: None,
            dangling: None,
            engine: "docker".into(),
        };
        assert!(empty_names_image.is_dangling());

        let explicit_dangling = Image {
            id: "img4".into(),
            parent_id: None,
            repo_tags: None,
            repository: None,
            tag: None,
            names: Some(serde_json::json!(["some_name"])),
            size: None,
            virtual_size: None,
            created: None,
            dangling: Some(true),
            engine: "podman".into(),
        };
        assert!(explicit_dangling.is_dangling());
    }

    #[test]
    fn test_deserialize_real_image_json() {
        let json_str = r#"{
  "repository": "docker.io/library/academisource-ui",
  "tag": "latest",
  "Id": "13924a622062b704f1a5975c3bf1dac972bb9eefbb08c1ee6a85ffcb44a5a5f8",
  "ParentId": "c7bdf8a717c63f6649615ba2aa62891d44b7d1b0e9cc399e55fe7a5a86878b48",
  "RepoTags": [
    "docker.io/library/academisource-ui:latest"
  ],
  "RepoDigests": [
    "docker.io/library/academisource-ui@sha256:4c21acfc632119ed6e0eef12bcb45afaa9c0978fd3f2b18bd289cda69974aa5a"
  ],
  "Created": 1786971661,
  "Size": 221929507,
  "SharedSize": 0,
  "VirtualSize": 221929507,
  "Labels": {
    "com.docker.compose.image.builder": "classic",
    "io.buildah.version": "1.45.0",
    "maintainer": "NGINX Docker Maintainers <docker-maint@nginx.com>"
  },
  "Containers": 1,
  "Digest": "sha256:4c21acfc632119ed6e0eef12bcb45afaa9c0978fd3f2b18bd289cda69974aa5a",
  "History": [
    "docker.io/library/academisource-ui:latest"
  ],
  "Names": [
    "docker.io/library/academisource-ui:latest"
  ]
}"#;
        let res: Result<Image, _> = serde_json::from_str(json_str);
        println!("Deserialization result: {res:?}");
        assert!(res.is_ok());
        let img = res.unwrap();
        assert_eq!(
            img.id,
            "13924a622062b704f1a5975c3bf1dac972bb9eefbb08c1ee6a85ffcb44a5a5f8"
        );
    }
}
