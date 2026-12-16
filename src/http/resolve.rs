use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use rhai::{Dynamic, Map};
use serde_json::Value as Json;
use url::Url;

use super::headers::{self, AUTHORIZATION, CONTENT_TYPE};
use super::template::{BodyTemplate, RequestTemplate};
use crate::script::pairs_to_map;
use crate::vars::Vars;
use crate::workspace::{ApiKeyLocation, Auth, Options};

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(String),
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResolvedBody {
    Empty,
    Bytes(Vec<u8>),
    File(PathBuf),
    Multipart(Vec<(String, Part)>),
}

#[derive(Debug, Clone)]
pub struct ResolvedRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: ResolvedBody,
    pub options: Options,
}

pub struct Resolver<'a> {
    vars: &'a Vars,
    base_dir: &'a Path,
    missing: Vec<String>,
}

impl<'a> Resolver<'a> {
    pub fn new(vars: &'a Vars, base_dir: &'a Path) -> Resolver<'a> {
        Resolver {
            vars,
            base_dir,
            missing: Vec::new(),
        }
    }

    pub fn missing(mut self) -> Vec<String> {
        self.missing.sort();
        self.missing.dedup();
        self.missing
    }

    pub fn resolve(&mut self, template: &RequestTemplate) -> Result<ResolvedRequest, String> {
        let method = self.text(&template.method).trim().to_uppercase();
        let mut url = self.url(&template.url)?;
        if !template.query.is_empty() {
            let pairs: Vec<(String, String)> = template
                .query
                .iter()
                .map(|(k, v)| (self.text(k), self.text(v)))
                .collect();
            url.query_pairs_mut().extend_pairs(pairs);
        }
        let mut headers: Vec<(String, String)> = template
            .headers
            .iter()
            .map(|(k, v)| (self.text(k), self.text(v)))
            .collect();
        if let Some(auth) = &template.auth {
            self.apply_auth(auth, &mut headers, &mut url);
        }
        if let Some(content_type) = template.body.default_content_type() {
            headers::ensure(&mut headers, CONTENT_TYPE, content_type);
        }
        let body = self.body(&template.body);
        Ok(ResolvedRequest {
            method,
            url: url.to_string(),
            headers,
            body,
            options: template.options.clone(),
        })
    }

    fn text(&mut self, text: &str) -> String {
        self.vars.interpolate(text, &mut self.missing)
    }

    fn url(&mut self, template: &str) -> Result<Url, String> {
        let text = self.text(template).trim().to_string();
        let text = if text.contains("://") {
            text
        } else {
            format!("http://{text}")
        };
        Url::parse(&text).map_err(|e| format!("invalid URL '{text}': {e}"))
    }

    fn apply_auth(&mut self, auth: &Auth, headers: &mut Vec<(String, String)>, url: &mut Url) {
        if headers::contains(headers, AUTHORIZATION) {
            return;
        }
        if let Some(token) = &auth.bearer {
            let token = self.text(token);
            headers.push((AUTHORIZATION.into(), format!("Bearer {token}")));
        } else if let Some(basic) = &auth.basic {
            let credentials = format!(
                "{}:{}",
                self.text(&basic.username),
                self.text(&basic.password)
            );
            headers.push((
                AUTHORIZATION.into(),
                format!("Basic {}", STANDARD.encode(credentials)),
            ));
        } else if let Some(key) = &auth.apikey {
            let (name, value) = (self.text(&key.name), self.text(&key.value));
            match key.location {
                ApiKeyLocation::Header => headers.push((name, value)),
                ApiKeyLocation::Query => {
                    url.query_pairs_mut().append_pair(&name, &value);
                }
            }
        }
    }

    fn body(&mut self, body: &BodyTemplate) -> ResolvedBody {
        match body {
            BodyTemplate::Empty => ResolvedBody::Empty,
            BodyTemplate::Json(value) => {
                let value = self.json(value);
                ResolvedBody::Bytes(serde_json::to_vec(&value).unwrap_or_default())
            }
            BodyTemplate::Raw(text) => ResolvedBody::Bytes(self.text(text).into_bytes()),
            BodyTemplate::Form(map) => {
                let pairs: Vec<(String, String)> = map
                    .iter()
                    .map(|(k, v)| (self.text(k), self.text(v)))
                    .collect();
                let encoded = url::form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(pairs)
                    .finish();
                ResolvedBody::Bytes(encoded.into_bytes())
            }
            BodyTemplate::Multipart(map) => ResolvedBody::Multipart(
                map.iter()
                    .map(|(k, v)| {
                        let value = self.text(v);
                        let part = match value.strip_prefix('@') {
                            Some(path) => Part::File(self.base_dir.join(path)),
                            None => Part::Text(value),
                        };
                        (self.text(k), part)
                    })
                    .collect(),
            ),
            BodyTemplate::File(path) => ResolvedBody::File(self.base_dir.join(self.text(path))),
        }
    }

    fn json(&mut self, value: &Json) -> Json {
        match value {
            Json::String(text) => Json::String(self.text(text)),
            Json::Array(items) => Json::Array(items.iter().map(|item| self.json(item)).collect()),
            Json::Object(map) => Json::Object(
                map.iter()
                    .map(|(k, v)| (self.text(k), self.json(v)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

impl ResolvedRequest {
    pub fn body_text(&self) -> String {
        match &self.body {
            ResolvedBody::Empty => String::new(),
            ResolvedBody::Bytes(bytes) => {
                let is_json =
                    headers::get(&self.headers, CONTENT_TYPE).is_some_and(|ct| ct.contains("json"));
                if is_json {
                    if let Ok(value) = serde_json::from_slice::<Json>(bytes) {
                        return serde_json::to_string_pretty(&value).unwrap_or_default();
                    }
                }
                String::from_utf8_lossy(bytes).into_owned()
            }
            ResolvedBody::File(path) => format!("<file {}>", path.display()),
            ResolvedBody::Multipart(parts) => parts
                .iter()
                .map(|(name, part)| match part {
                    Part::Text(value) => format!("{name}: {value}"),
                    Part::File(path) => format!("{name}: <file {}>", path.display()),
                })
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }

    pub fn to_script_value(&self) -> Dynamic {
        let mut map = Map::new();
        map.insert("method".into(), Dynamic::from(self.method.clone()));
        map.insert("url".into(), Dynamic::from(self.url.clone()));
        map.insert(
            "headers".into(),
            Dynamic::from(pairs_to_map(&self.headers, true)),
        );
        map.insert("body".into(), Dynamic::from(self.body_text()));
        Dynamic::from(map)
    }
}
