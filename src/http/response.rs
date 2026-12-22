use std::time::Duration;

use serde_json::{json, Value as Json};

use super::headers::{self, CONTENT_TYPE};
use super::stream::{Head, Message, MessageKind};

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
    pub messages: Vec<Message>,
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
            messages: Vec::new(),
        }
    }

    pub fn from_head(head: Head, body: Vec<u8>, elapsed: Duration) -> HttpResponse {
        HttpResponse::new(
            head.status,
            head.reason,
            head.url,
            head.headers,
            body,
            elapsed,
        )
    }

    pub fn streamed(
        head: Head,
        messages: Vec<Message>,
        body: Vec<u8>,
        elapsed: Duration,
    ) -> HttpResponse {
        let body = if body.is_empty() {
            let received: Vec<&str> = messages
                .iter()
                .filter(|message| message.kind == MessageKind::Received)
                .map(|message| message.text.as_str())
                .collect();
            received.join("\n").into_bytes()
        } else {
            body
        };
        HttpResponse {
            status: head.status,
            reason: head.reason,
            url: head.url,
            headers: head.headers,
            text: String::from_utf8_lossy(&body).into_owned(),
            body,
            json: None,
            lines: messages.iter().flat_map(Message::lines).collect(),
            elapsed,
            messages,
        }
    }

    pub fn is_stream(&self) -> bool {
        !self.messages.is_empty()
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

    pub fn to_script_value(&self) -> Json {
        json!({
            "status": self.status,
            "reason": self.reason,
            "url": self.url,
            "header_list": self.headers,
            "body": self.text,
            "time": self.elapsed_ms() as u64,
            "size": self.body.len(),
            "messages": self.messages.iter().map(Message::to_script_value).collect::<Vec<_>>(),
        })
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
