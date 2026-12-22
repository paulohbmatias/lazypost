use std::time::Duration;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use super::pipeline::RunOutput;
use super::response::HttpResponse;
use super::stream::{Head, Message};
use super::visual::Visual;
use crate::script::TestResult;

const MAX_BODY: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<SavedResponse>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<SavedTest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub logs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual: Option<SavedVisual>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedVisual {
    pub html: String,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedResponse {
    pub status: u16,
    pub reason: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
    pub elapsed_ms: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedTest {
    pub name: String,
    pub passed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl SavedOutput {
    pub fn capture(output: &RunOutput) -> SavedOutput {
        SavedOutput {
            response: output.response.as_ref().map(|response| {
                let body = shortened(&response.text, MAX_BODY);
                SavedResponse {
                    status: response.status,
                    reason: response.reason.clone(),
                    url: response.url.clone(),
                    headers: response.headers.clone(),
                    body: body.to_string(),
                    truncated: body.len() < response.text.len(),
                    elapsed_ms: u64::try_from(response.elapsed.as_millis()).unwrap_or(u64::MAX),
                    messages: response.messages.clone(),
                }
            }),
            tests: output
                .tests
                .iter()
                .map(|test| SavedTest {
                    name: test.name.clone(),
                    passed: test.passed,
                    message: test.message.clone(),
                })
                .collect(),
            logs: output.logs.clone(),
            error: output.error.clone(),
            finished_at: output.finished_at.map(|at| at.to_rfc3339()),
            visual: output.visual.as_ref().map(|visual| SavedVisual {
                html: visual.html.clone(),
                data: visual.data.clone(),
            }),
        }
    }

    pub fn shortened(mut self, limit: usize) -> SavedOutput {
        if let Some(response) = self.response.as_mut() {
            if response.body.len() > limit {
                response.body = shortened(&response.body, limit).to_string();
                response.truncated = true;
            }
        }
        self
    }

    pub fn restore(self) -> RunOutput {
        RunOutput {
            response: self.response.map(|saved| {
                let head = Head {
                    status: saved.status,
                    reason: saved.reason,
                    url: saved.url,
                    headers: saved.headers,
                };
                let body = saved.body.into_bytes();
                let elapsed = Duration::from_millis(saved.elapsed_ms);
                if saved.messages.is_empty() {
                    HttpResponse::from_head(head, body, elapsed)
                } else {
                    HttpResponse::streamed(head, saved.messages, body, elapsed)
                }
            }),
            tests: self
                .tests
                .into_iter()
                .map(|test| TestResult {
                    name: test.name,
                    passed: test.passed,
                    message: test.message,
                })
                .collect(),
            logs: self.logs,
            error: self.error,
            finished_at: self
                .finished_at
                .and_then(|at| DateTime::parse_from_rfc3339(&at).ok())
                .map(|at| at.with_timezone(&Local)),
            visual: self
                .visual
                .map(|visual| Visual::new(visual.html, visual.data)),
            ..RunOutput::default()
        }
    }
}

fn shortened(text: &str, limit: usize) -> &str {
    let mut end = text.len().min(limit);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_what_it_captured() {
        let output = RunOutput {
            response: Some(HttpResponse::new(
                201,
                "Created".into(),
                "http://x/users".into(),
                vec![("content-type".into(), "application/json".into())],
                br#"{"id":1}"#.to_vec(),
                Duration::from_millis(42),
            )),
            tests: vec![TestResult {
                name: "created".into(),
                passed: true,
                message: None,
            }],
            logs: vec!["done".into()],
            finished_at: Some(Local::now()),
            ..RunOutput::default()
        };
        let saved = SavedOutput::capture(&output);
        let json = serde_json::to_string(&saved).unwrap();
        let restored = serde_json::from_str::<SavedOutput>(&json)
            .unwrap()
            .restore();
        let response = restored.response.unwrap();
        assert_eq!(response.status, 201);
        assert_eq!(response.elapsed_ms(), 42);
        assert!(response.is_json());
        assert_eq!(restored.tests, output.tests);
        assert_eq!(restored.logs, vec!["done".to_string()]);
        assert_eq!(
            restored.finished_at.map(|at| at.timestamp()),
            output.finished_at.map(|at| at.timestamp())
        );
    }
}
