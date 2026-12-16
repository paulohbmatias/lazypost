use std::path::Path;

use indexmap::IndexMap;
use serde::Deserialize;
use serde_yaml::Value;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scripts {
    pub pre: Option<String>,
    pub post: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub timeout: Option<f64>,
    pub follow_redirects: Option<bool>,
    pub insecure: Option<bool>,
}

impl Options {
    pub fn overridden_by(&self, other: &Options) -> Options {
        Options {
            timeout: other.timeout.or(self.timeout),
            follow_redirects: other.follow_redirects.or(self.follow_redirects),
            insecure: other.insecure.or(self.insecure),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BasicAuth {
    pub username: String,
    #[serde(default)]
    pub password: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApiKeyLocation {
    #[default]
    Header,
    Query,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiKeyAuth {
    pub name: String,
    pub value: String,
    #[serde(default, rename = "in")]
    pub location: ApiKeyLocation,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Auth {
    pub bearer: Option<String>,
    pub basic: Option<BasicAuth>,
    pub apikey: Option<ApiKeyAuth>,
    #[serde(default)]
    pub none: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphQl {
    pub query: String,
    pub variables: Option<Value>,
    pub operation_name: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub json: Option<Value>,
    pub raw: Option<String>,
    pub form: Option<IndexMap<String, Value>>,
    pub multipart: Option<IndexMap<String, Value>>,
    pub file: Option<String>,
    pub graphql: Option<GraphQl>,
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestDef {
    pub name: Option<String>,
    #[serde(default = "default_method")]
    pub method: String,
    pub url: String,
    pub description: Option<String>,
    #[serde(default)]
    pub vars: IndexMap<String, Value>,
    #[serde(default)]
    pub query: IndexMap<String, Value>,
    #[serde(default)]
    pub headers: IndexMap<String, Value>,
    pub auth: Option<Auth>,
    pub body: Option<Body>,
    #[serde(default)]
    pub scripts: Scripts,
    #[serde(default)]
    pub options: Options,
}

fn default_method() -> String {
    "GET".to_string()
}

impl RequestDef {
    pub fn parse(text: &str) -> Result<RequestDef, String> {
        serde_yaml::from_str(text).map_err(|e| e.to_string())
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
