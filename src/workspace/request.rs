use std::path::Path;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use super::fields::KeyValues;
use super::protocol::Protocol;
use serde_yaml::Value;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scripts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post: Option<String>,
}

impl Scripts {
    pub fn is_empty(&self) -> bool {
        self.pre.is_none() && self.post.is_none()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_redirects: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insecure: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ca: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certificate: Option<ClientCertificate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_messages: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientCertificate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cert: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pfx: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passphrase: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosts: Vec<String>,
}

fn anchor(path: &Option<String>, dir: &Path) -> Option<String> {
    path.as_ref().map(|path| {
        if path.trim_start().starts_with("{{") {
            return path.clone();
        }
        dir.join(path).to_string_lossy().into_owned()
    })
}

impl Options {
    pub fn overridden_by(&self, other: &Options) -> Options {
        Options {
            timeout: other.timeout.or(self.timeout),
            follow_redirects: other.follow_redirects.or(self.follow_redirects),
            insecure: other.insecure.or(self.insecure),
            ca: other.ca.clone().or_else(|| self.ca.clone()),
            certificate: other
                .certificate
                .clone()
                .or_else(|| self.certificate.clone()),
            proxy: other.proxy.clone().or_else(|| self.proxy.clone()),
            max_messages: other.max_messages.or(self.max_messages),
        }
    }

    pub fn anchored(&self, dir: &Path) -> Options {
        Options {
            ca: anchor(&self.ca, dir),
            certificate: self
                .certificate
                .as_ref()
                .map(|certificate| ClientCertificate {
                    cert: anchor(&certificate.cert, dir),
                    key: anchor(&certificate.key, dir),
                    pfx: anchor(&certificate.pfx, dir),
                    ..certificate.clone()
                }),
            ..self.clone()
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Options::default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BasicAuth {
    pub username: String,
    #[serde(default)]
    pub password: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApiKeyLocation {
    #[default]
    Header,
    Query,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiKeyAuth {
    pub name: String,
    pub value: String,
    #[serde(default, rename = "in", skip_serializing_if = "is_header")]
    pub location: ApiKeyLocation,
}

fn is_header(location: &ApiKeyLocation) -> bool {
    *location == ApiKeyLocation::Header
}

pub type AuthParams = IndexMap<String, Value>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Auth {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bearer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basic: Option<BasicAuth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apikey: Option<ApiKeyAuth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oauth2: Option<AuthParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<AuthParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awsv4: Option<AuthParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jwt: Option<AuthParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oauth1: Option<AuthParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hawk: Option<AuthParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edgegrid: Option<AuthParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ntlm: Option<AuthParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asap: Option<AuthParams>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub none: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postman: Option<Value>,
}

pub const PARAM_AUTH_TYPES: &[&str] = &[
    "oauth2", "digest", "awsv4", "jwt", "oauth1", "hawk", "edgegrid", "ntlm", "asap",
];

impl Auth {
    pub fn params(&self, kind: &str) -> Option<&AuthParams> {
        match kind {
            "oauth2" => self.oauth2.as_ref(),
            "digest" => self.digest.as_ref(),
            "awsv4" => self.awsv4.as_ref(),
            "jwt" => self.jwt.as_ref(),
            "oauth1" => self.oauth1.as_ref(),
            "hawk" => self.hawk.as_ref(),
            "edgegrid" => self.edgegrid.as_ref(),
            "ntlm" => self.ntlm.as_ref(),
            "asap" => self.asap.as_ref(),
            _ => None,
        }
    }

    pub fn params_mut(&mut self, kind: &str) -> Option<&mut Option<AuthParams>> {
        Some(match kind {
            "oauth2" => &mut self.oauth2,
            "digest" => &mut self.digest,
            "awsv4" => &mut self.awsv4,
            "jwt" => &mut self.jwt,
            "oauth1" => &mut self.oauth1,
            "hawk" => &mut self.hawk,
            "edgegrid" => &mut self.edgegrid,
            "ntlm" => &mut self.ntlm,
            "asap" => &mut self.asap,
            _ => return None,
        })
    }

    pub fn kind(&self) -> Option<&'static str> {
        if self.none {
            return Some("noauth");
        }
        if self.bearer.is_some() {
            return Some("bearer");
        }
        if self.basic.is_some() {
            return Some("basic");
        }
        if self.apikey.is_some() {
            return Some("apikey");
        }
        PARAM_AUTH_TYPES
            .iter()
            .copied()
            .find(|kind| self.params(kind).is_some())
    }

    pub fn count(&self) -> usize {
        usize::from(self.bearer.is_some())
            + usize::from(self.basic.is_some())
            + usize::from(self.apikey.is_some())
            + PARAM_AUTH_TYPES
                .iter()
                .filter(|kind| self.params(kind).is_some())
                .count()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphQl {
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variables: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation_name: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub json: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<KeyValues>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multipart: Option<KeyValues>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphql: Option<GraphQl>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postman: Option<Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrpcSource {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub protos: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub import_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestDef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default = "default_method")]
    pub method: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "KeyValues::is_empty")]
    pub vars: KeyValues,
    #[serde(default, skip_serializing_if = "KeyValues::is_empty")]
    pub path_vars: KeyValues,
    #[serde(default, skip_serializing_if = "KeyValues::is_empty")]
    pub query: KeyValues,
    #[serde(default, skip_serializing_if = "KeyValues::is_empty")]
    pub headers: KeyValues,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<Auth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grpc: Option<GrpcSource>,
    #[serde(default, skip_serializing_if = "Scripts::is_empty")]
    pub scripts: Scripts,
    #[serde(default, skip_serializing_if = "Options::is_empty")]
    pub options: Options,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postman: Option<Value>,
}

fn default_method() -> String {
    "GET".to_string()
}

impl RequestDef {
    pub fn parse(text: &str) -> Result<RequestDef, String> {
        let def: RequestDef = serde_yaml::from_str(text).map_err(|e| e.to_string())?;
        if def.auth.as_ref().is_some_and(|auth| auth.count() > 1) {
            return Err("auth: use only one auth type".into());
        }
        Ok(def)
    }

    pub fn new(name: &str, method: &str, url: &str) -> RequestDef {
        RequestDef {
            name: Some(name.to_string()),
            method: method.to_string(),
            url: url.to_string(),
            description: None,
            vars: KeyValues::default(),
            path_vars: KeyValues::default(),
            query: KeyValues::default(),
            headers: KeyValues::default(),
            auth: None,
            body: None,
            messages: Vec::new(),
            grpc: None,
            scripts: Scripts::default(),
            options: Options::default(),
            postman: None,
        }
    }

    pub fn verb(&self) -> String {
        Protocol::verb(&self.url, &self.method)
    }

    pub fn display_name(&self, path: &Path) -> String {
        self.name.clone().unwrap_or_else(|| file_stem(path))
    }
}

pub fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}
