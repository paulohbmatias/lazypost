use serde::Deserialize;
use serde_json::{json, Value as Json};

use super::client;
use super::resolve::{Part, PartValue, ResolvedBody, ResolvedRequest};
use super::session::HttpSession;
use crate::script::SendFn;
use crate::workspace::Options;

#[derive(Debug, Deserialize)]
struct Payload {
    method: String,
    url: String,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
    form: Option<Vec<(String, String)>>,
}

impl Payload {
    fn into_request(self, options: Options) -> ResolvedRequest {
        let body = match (self.form, self.body) {
            (Some(fields), _) => ResolvedBody::Multipart(
                fields
                    .into_iter()
                    .map(|(name, value)| Part {
                        name,
                        value: PartValue::Text(value),
                        content_type: None,
                    })
                    .collect(),
            ),
            (None, Some(text)) => ResolvedBody::Bytes(text.into_bytes()),
            (None, None) => ResolvedBody::Empty,
        };
        ResolvedRequest {
            method: self.method,
            url: self.url,
            headers: self.headers,
            body,
            options,
            handshake: None,
            stream: Default::default(),
        }
    }
}

pub fn sender(session: HttpSession, options: Options) -> SendFn {
    Box::new(move |payload: &Json| {
        let request = match Payload::deserialize(payload) {
            Ok(payload) => payload.into_request(options.clone()),
            Err(error) => return json!({ "error": format!("invalid request: {error}") }),
        };
        match client::send(&request, &session) {
            Ok(response) => json!({ "response": response.to_script_value() }),
            Err(error) => json!({ "error": error }),
        }
    })
}
