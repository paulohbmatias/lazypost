use std::time::Duration;

use rhai::{Dynamic, Map};
use serde_json::Value as Json;

use super::headers::{self, CONTENT_TYPE};
use crate::script::{json_to_dynamic, pairs_to_map};

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub reason: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub text: String,
    pub json: Option<Json>,
    pub lines: Vec<String>,
    pub elapsed: Duration,
}

impl HttpResponse {
    pub fn new(
        status: u16,
        reason: String,
        url: String,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
        elapsed: Duration,
    ) -> HttpResponse {
        let text = String::from_utf8_lossy(&body).into_owned();
        let json = if body.is_empty() {
            None
        } else {
            serde_json::from_slice::<Json>(&body).ok()
        };
        let lines = render_lines(&body, &text, json.as_ref());
        HttpResponse {
            status,
            reason,
            url,
            headers,
            body,
            text,
            json,
            lines,
            elapsed,
        }
    }

    pub fn is_json(&self) -> bool {
        self.json.is_some()
    }

    pub fn content_type(&self) -> Option<&str> {
        headers::get(&self.headers, CONTENT_TYPE)
    }

    pub fn elapsed_ms(&self) -> u128 {
        self.elapsed.as_millis()
    }

    pub fn to_script_value(&self) -> Dynamic {
        let mut map = Map::new();
        map.insert("status".into(), Dynamic::from(i64::from(self.status)));
        map.insert("reason".into(), Dynamic::from(self.reason.clone()));
        map.insert("url".into(), Dynamic::from(self.url.clone()));
        map.insert(
            "headers".into(),
            Dynamic::from(pairs_to_map(&self.headers, true)),
        );
        map.insert("body".into(), Dynamic::from(self.text.clone()));
        let json = self
            .json
            .as_ref()
            .map(json_to_dynamic)
            .unwrap_or(Dynamic::UNIT);
        map.insert("json".into(), json);
        map.insert("time".into(), Dynamic::from(self.elapsed_ms() as i64));
        map.insert("size".into(), Dynamic::from(self.body.len() as i64));
        Dynamic::from(map)
    }
}

fn render_lines(body: &[u8], text: &str, json: Option<&Json>) -> Vec<String> {
    if let Some(value) = json {
        let pretty = serde_json::to_string_pretty(value).unwrap_or_default();
        return pretty.lines().map(str::to_string).collect();
    }
    if body.contains(&0) {
        return vec![format!("<binary body, {} bytes>", body.len())];
    }
    text.lines().map(str::to_string).collect()
}

pub fn format_size(bytes: usize) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}
