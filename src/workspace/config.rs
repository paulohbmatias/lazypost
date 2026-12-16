use indexmap::IndexMap;
use serde::Deserialize;
use serde_yaml::Value;

use super::request::{Auth, Options, Scripts};

pub const CONFIG_FILE: &str = "lazypost.yaml";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceConfig {
    pub name: Option<String>,
    pub default_env: Option<String>,
    #[serde(default)]
    pub vars: IndexMap<String, Value>,
    #[serde(default)]
    pub headers: IndexMap<String, Value>,
    pub auth: Option<Auth>,
    #[serde(default)]
    pub scripts: Scripts,
    #[serde(default)]
    pub options: Options,
}
