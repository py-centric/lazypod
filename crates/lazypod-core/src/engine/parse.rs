/// Parses Podman JSON arrays or Docker newline-delimited JSON streams into typed `Vec<T>`.
#[must_use]
pub fn parse_json_output<T: serde::de::DeserializeOwned>(stdout: &[u8]) -> Vec<T> {
    if stdout.is_empty() {
        return vec![];
    }

    // Try parsing as a top-level JSON array first (Podman format: `[ {...}, {...} ]`)
    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(stdout) {
        if let Some(arr) = val.as_array() {
            return arr
                .iter()
                .filter_map(|v| serde_json::from_value(v.clone()).ok())
                .collect();
        }
    }

    // Next try stream / newline-delimited JSON (Docker format: `{"ID":"1"}\n{"ID":"2"}\n`)
    let stream_items: Vec<T> = serde_json::Deserializer::from_slice(stdout)
        .into_iter::<T>()
        .filter_map(Result::ok)
        .collect();
    if !stream_items.is_empty() {
        return stream_items;
    }

    // Fallback: line-by-line parsing
    let text = String::from_utf8_lossy(stdout);
    let mut results = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if !line.is_empty() {
            if let Ok(item) = serde_json::from_str::<T>(line) {
                results.push(item);
            }
        }
    }

    results
}
