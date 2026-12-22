use std::path::{Path, PathBuf};
use std::{fs, io};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::vars::VarMap;

pub const STATE_DIR: &str = ".lazypost";
const STATE_FILE: &str = "state.yaml";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub env: Option<String>,
    #[serde(default)]
    pub vars: VarMap,
}

impl State {
    pub fn load(root: &Path) -> State {
        fs::read_to_string(state_path(root))
            .ok()
            .and_then(|text| serde_yaml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        Ok(write_private(
            &state_path(root),
            &serde_yaml::to_string(self)?,
        )?)
    }

    pub fn apply(&mut self, changes: &[(String, Option<String>)]) -> bool {
        for (key, value) in changes {
            match value {
                Some(value) => {
                    self.vars.insert(key.clone(), value.clone());
                }
                None => {
                    self.vars.shift_remove(key);
                }
            }
        }
        !changes.is_empty()
    }
}

pub fn write_private(file: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
        let ignore = dir.join(".gitignore");
        if !ignore.exists() {
            fs::write(ignore, "*\n")?;
        }
    }
    fs::write(file, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(file, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

fn state_path(root: &Path) -> PathBuf {
    root.join(STATE_DIR).join(STATE_FILE)
}
