use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde_json::{json, Value as Json};
use url::Url;

use super::headers::{self, AUTHORIZATION, CONTENT_TYPE};
use super::oauth2;
use super::stream::StreamInput;
use super::template::{pairs_to_json, BodyTemplate, RequestTemplate};
use crate::auth;
use crate::vars::{VarMap, Vars};
use crate::workspace::{
    scalar_to_string, ApiKeyLocation, Auth, AuthParams, ClientCertificate, Options, Protocol,
    PARAM_AUTH_TYPES,
};

#[derive(Debug, Clone, PartialEq)]
pub enum PartValue {
    Text(String),
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub name: String,
    pub value: PartValue,
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResolvedBody {
    Empty,
    Bytes(Vec<u8>),
    File(PathBuf),
    Multipart(Vec<Part>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Handshake {
    Digest(auth::Params),
    Ntlm(auth::Params),
    OAuth2(auth::Params),
}

impl Handshake {
    pub fn params(&self) -> &auth::Params {
        match self {
            Handshake::Digest(params) | Handshake::Ntlm(params) | Handshake::OAuth2(params) => {
                params
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: ResolvedBody,
    pub options: Options,
    pub handshake: Option<Handshake>,
    pub stream: StreamInput,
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
        let mut url = self.url(&template.url, &template.path_vars)?;
        if !template.query.is_empty() {
            let pairs: Vec<(String, String)> = template
                .query
                .iter()
                .map(|(k, v)| (self.text(k), self.text(v)))
                .collect();
            append_query(&mut url, &pairs);
        }
        let mut headers: Vec<(String, String)> = template
            .headers
            .iter()
            .map(|(k, v)| (self.text(k), self.text(v)))
            .collect();
        if let Some(content_type) = template.body.default_content_type() {
            headers::ensure(&mut headers, CONTENT_TYPE, content_type);
        }
        let body = self.body(&template.body);
        let mut handshake = None;
        if let Some(auth) = &template.auth {
            handshake = self.apply_auth(auth, &method, &mut headers, &mut url, &body)?;
        }
        Ok(ResolvedRequest {
            method,
            url: url.to_string(),
            headers,
            body,
            options: self.options(&template.options),
            handshake,
            stream: self.stream(template),
        })
    }

    fn stream(&mut self, template: &RequestTemplate) -> StreamInput {
        let messages = template
            .messages
            .iter()
            .map(|message| match self.body(message) {
                ResolvedBody::Bytes(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                _ => String::new(),
            })
            .collect();
        let mut paths = |texts: &[String]| {
            texts
                .iter()
                .map(|text| self.base_dir.join(self.text(text)))
                .collect()
        };
        StreamInput {
            messages,
            protos: paths(&template.grpc.protos),
            import_paths: paths(&template.grpc.import_paths),
        }
    }

    fn text(&mut self, text: &str) -> String {
        self.vars.interpolate(text, &mut self.missing)
    }

    fn url(&mut self, template: &str, path_vars: &VarMap) -> Result<Url, String> {
        let with_path = substitute_path_vars(template, path_vars);
        let text = self.text(&with_path).trim().to_string();
        let text = if text.contains("://") {
            text
        } else {
            format!("http://{text}")
        };
        Url::parse(&text).map_err(|e| format!("invalid URL '{text}': {e}"))
    }

    fn params(&mut self, params: &AuthParams) -> auth::Params {
        params
            .iter()
            .map(|(key, value)| (key.clone(), self.text(&scalar_to_string(value))))
            .collect()
    }

    fn apply_auth(
        &mut self,
        auth: &Auth,
        method: &str,
        headers: &mut Vec<(String, String)>,
        url: &mut Url,
        body: &ResolvedBody,
    ) -> Result<Option<Handshake>, String> {
        if let Some(token) = &auth.bearer {
            let token = self.text(token);
            headers::ensure(headers, AUTHORIZATION, &format!("Bearer {token}"));
        } else if let Some(basic) = &auth.basic {
            let credentials = format!(
                "{}:{}",
                self.text(&basic.username),
                self.text(&basic.password)
            );
            let value = format!("Basic {}", STANDARD.encode(credentials));
            headers::ensure(headers, AUTHORIZATION, &value);
        } else if let Some(key) = &auth.apikey {
            let (name, value) = (self.text(&key.name), self.text(&key.value));
            match key.location {
                ApiKeyLocation::Header => headers::ensure(headers, &name, &value),
                ApiKeyLocation::Query => append_query(url, &[(name, value)]),
            }
        } else if let Some(kind) = auth.kind().filter(|kind| PARAM_AUTH_TYPES.contains(kind)) {
            let params = auth
                .params(kind)
                .map(|p| self.params(p))
                .unwrap_or_default();
            if kind == "digest" && !params.contains_key("nonce") {
                return Ok(Some(Handshake::Digest(params)));
            }
            if kind == "oauth2" && oauth2::is_requested(&params) {
                return Ok(Some(Handshake::OAuth2(params)));
            }
            if kind == "ntlm" {
                return Ok(Some(Handshake::Ntlm(params)));
            }
            let bytes = match body {
                ResolvedBody::Bytes(bytes) => Some(bytes.as_slice()),
                ResolvedBody::Empty => Some(&[][..]),
                _ => None,
            };
            let mut request = auth::Signable {
                method,
                url,
                headers,
                body: bytes,
            };
            auth::sign(kind, &params, &mut request)?;
        }
        Ok(None)
    }

    fn options(&mut self, options: &Options) -> Options {
        let mut optional = |text: &Option<String>| text.as_ref().map(|text| self.text(text));
        let ca = optional(&options.ca);
        let proxy = optional(&options.proxy);
        let certificate = options
            .certificate
            .as_ref()
            .map(|certificate| ClientCertificate {
                cert: optional(&certificate.cert),
                key: optional(&certificate.key),
                pfx: optional(&certificate.pfx),
                passphrase: optional(&certificate.passphrase),
                hosts: certificate.hosts.clone(),
            });
        Options {
            ca,
            proxy,
            certificate,
            ..options.clone()
        }
    }

    fn body(&mut self, body: &BodyTemplate) -> ResolvedBody {
        match body {
            BodyTemplate::Empty => ResolvedBody::Empty,
            BodyTemplate::Json(value) => {
                let value = self.json(value);
                ResolvedBody::Bytes(serde_json::to_vec(&value).unwrap_or_default())
            }
            BodyTemplate::Raw { text, .. } => ResolvedBody::Bytes(self.text(text).into_bytes()),
            BodyTemplate::Form(pairs) => {
                let pairs: Vec<(String, String)> = pairs
                    .iter()
                    .map(|(k, v)| (self.text(k), self.text(v)))
                    .collect();
                let encoded = url::form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(pairs)
                    .finish();
                ResolvedBody::Bytes(encoded.into_bytes())
            }
            BodyTemplate::Multipart(parts) => ResolvedBody::Multipart(
                parts
                    .iter()
                    .map(|part| {
                        let value = self.text(&part.value);
                        Part {
                            name: self.text(&part.name),
                            value: if part.file {
                                PartValue::File(self.base_dir.join(value))
                            } else {
                                PartValue::Text(value)
                            },
                            content_type: part.content_type.as_ref().map(|ct| self.text(ct)),
                        }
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
    pub fn protocol(&self) -> Protocol {
        Protocol::of(&self.url)
    }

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
                .map(|part| match &part.value {
                    PartValue::Text(value) => format!("{}: {value}", part.name),
                    PartValue::File(path) => format!("{}: <file {}>", part.name, path.display()),
                })
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }

    pub fn to_script_value(&self, name: &str) -> Json {
        json!({
            "name": name,
            "method": self.method,
            "url": self.url,
            "query": [],
            "headers": pairs_to_json(&self.headers),
            "body": self.body_text(),
        })
    }
}

pub fn encode_query_part(text: &str, extra: &[char]) -> String {
    let mut encoded = String::with_capacity(text.len());
    for ch in text.chars() {
        let reserved = matches!(ch, ' ' | '"' | '#' | '\'' | '<' | '>') || extra.contains(&ch);
        if ch.is_ascii_control() || !ch.is_ascii() || reserved {
            let mut buffer = [0u8; 4];
            for byte in ch.encode_utf8(&mut buffer).bytes() {
                encoded.push_str(&format!("%{byte:02X}"));
            }
        } else {
            encoded.push(ch);
        }
    }
    encoded
}

pub fn encode_query(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(key, value)| {
            format!(
                "{}={}",
                encode_query_part(key, &['&', '=']),
                encode_query_part(value, &['&'])
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn append_query(url: &mut Url, pairs: &[(String, String)]) {
    let encoded = encode_query(pairs);
    let query = match url.query() {
        Some(existing) if !existing.is_empty() => format!("{existing}&{encoded}"),
        _ => encoded,
    };
    url.set_query(Some(&query));
}

pub fn substitute_path_vars(url: &str, vars: &VarMap) -> String {
    if vars.is_empty() {
        return url.to_string();
    }
    let (base, rest) = match url.find(['?', '#']) {
        Some(index) => url.split_at(index),
        None => (url, ""),
    };
    let segments: Vec<String> = base
        .split('/')
        .map(|segment| {
            segment
                .strip_prefix(':')
                .and_then(|name| vars.get(name))
                .cloned()
                .unwrap_or_else(|| segment.to_string())
        })
        .collect();
    format!("{}{rest}", segments.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_variables_replace_whole_segments() {
        let vars: VarMap = [("id".to_string(), "42".to_string())].into_iter().collect();
        assert_eq!(
            substitute_path_vars("{{base}}/users/:id/posts?x=:id", &vars),
            "{{base}}/users/42/posts?x=:id"
        );
        assert_eq!(
            substitute_path_vars("http://h:8080/:idx", &vars),
            "http://h:8080/:idx"
        );
    }

    #[test]
    fn query_keeps_duplicates_and_spaces() {
        let mut url = Url::parse("https://a.test/x?keep=1").unwrap();
        append_query(
            &mut url,
            &[
                ("id".into(), "1".into()),
                ("id".into(), "a b&c".into()),
                ("pct".into(), "%2F+=".into()),
            ],
        );
        assert_eq!(
            url.as_str(),
            "https://a.test/x?keep=1&id=1&id=a%20b%26c&pct=%2F+="
        );
    }
}
