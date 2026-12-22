use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use indexmap::IndexMap;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::state::STATE_DIR;
use crate::http::SavedOutput;

const SESSION_FILE: &str = "session.yaml";
const RESPONSES_FILE: &str = "responses.json";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collapsed: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_tab: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_tab: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hide_explorer: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wrap: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explorer_width: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<u16>,
}

pub type SavedResponses = IndexMap<String, SavedOutput>;

impl Session {
    pub fn load(root: &Path) -> Session {
        read(&root.join(STATE_DIR).join(SESSION_FILE), |text| {
            serde_yaml::from_str(text).ok()
        })
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        write(root, SESSION_FILE, &serde_yaml::to_string(self)?)
    }
}

pub fn load_responses(root: &Path) -> SavedResponses {
    read(&root.join(STATE_DIR).join(RESPONSES_FILE), json)
}

pub fn save_responses(root: &Path, responses: &SavedResponses) -> Result<()> {
    write(root, RESPONSES_FILE, &serde_json::to_string(responses)?)
}

pub fn relative_key(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    Some(
        relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
    )
}

pub fn resolve_key(root: &Path, key: &str) -> PathBuf {
    key.split('/')
        .fold(root.to_path_buf(), |path, part| path.join(part))
}

fn json<T: DeserializeOwned>(text: &str) -> Option<T> {
    serde_json::from_str(text).ok()
}

fn read<T: Default>(path: &Path, parse: impl Fn(&str) -> Option<T>) -> T {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| parse(&text))
        .unwrap_or_default()
}

fn write(root: &Path, file: &str, text: &str) -> Result<()> {
    let dir = root.join(STATE_DIR);
    fs::create_dir_all(&dir)?;
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        fs::write(ignore, "*\n")?;
    }
    fs::write(dir.join(file), text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_portable_and_round_trip() {
        let root = std::env::temp_dir().join(format!("lazypost-session-{}", std::process::id()));
        let path = root.join("auth").join("login.yaml");
        let key = relative_key(&root, &path).unwrap();
        assert_eq!(key, "auth/login.yaml");
        assert_eq!(resolve_key(&root, &key), path);
        let session = Session {
            tabs: vec![key.clone()],
            active: Some(key),
            wrap: true,
            ..Session::default()
        };
        session.save(&root).unwrap();
        assert_eq!(Session::load(&root), session);
        assert!(load_responses(&root).is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
