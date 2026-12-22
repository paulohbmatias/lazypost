use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageKind {
    Sent,
    Received,
    Note,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub kind: MessageKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    pub text: String,
    pub at_ms: u64,
}

impl Message {
    pub fn new(kind: MessageKind, text: impl Into<String>, at: Duration) -> Message {
        Message {
            kind,
            event: None,
            text: text.into(),
            at_ms: u64::try_from(at.as_millis()).unwrap_or(u64::MAX),
        }
    }

    pub fn lines(&self) -> Vec<String> {
        let arrow = match self.kind {
            MessageKind::Sent => "→",
            MessageKind::Received => "←",
            MessageKind::Note => "·",
        };
        let event = self
            .event
            .as_ref()
            .map(|event| format!("[{event}] "))
            .unwrap_or_default();
        let seconds = self.at_ms as f64 / 1000.0;
        let head = format!("{arrow} {seconds:>7.2}s  ");
        let indent = " ".repeat(head.chars().count());
        let mut lines = self.text.lines();
        let first = format!("{head}{event}{}", lines.next().unwrap_or_default());
        std::iter::once(first)
            .chain(lines.map(|line| format!("{indent}{line}")))
            .collect()
    }

    pub fn to_script_value(&self) -> Json {
        json!({
            "type": self.kind,
            "event": self.event,
            "data": self.text,
            "time": self.at_ms,
        })
    }
}
