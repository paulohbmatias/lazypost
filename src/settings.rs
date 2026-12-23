use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

const DIR: &str = "lazypost";
const FILE: &str = "config.yaml";

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icons: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mouse: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complete: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workspaces: Vec<PathBuf>,
}

const MAX_RECENT: usize = 20;

impl Settings {
    pub fn load(path: Option<&PathBuf>) -> Settings {
        path.and_then(|path| fs::read_to_string(path).ok())
            .and_then(|text| serde_yaml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn remember_workspace(&mut self, root: &Path) {
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let root = clean(root);
        self.workspaces
            .retain(|known| known != &root && known.is_dir());
        self.workspaces.insert(0, root);
        self.workspaces.truncate(MAX_RECENT);
    }

    pub fn recent_workspaces(&self) -> impl Iterator<Item = &PathBuf> {
        self.workspaces.iter().filter(|path| path.is_dir())
    }

    pub fn save(&self, path: &PathBuf) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
        }
        fs::write(path, serde_yaml::to_string(self)?)
            .with_context(|| format!("writing {}", path.display()))
    }
}

fn clean(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(stripped) => PathBuf::from(stripped),
        None => path,
    }
}

pub fn default_path() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("LAZYPOST_CONFIG_DIR") {
        return Some(PathBuf::from(dir).join(FILE));
    }
    config_home().map(|home| home.join(DIR).join(FILE))
}

#[cfg(windows)]
fn config_home() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

#[cfg(not(windows))]
fn config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_yaml() {
        let path = std::env::temp_dir()
            .join(format!("lazypost-settings-{}", std::process::id()))
            .join(FILE);
        assert!(Settings::load(Some(&path)).theme.is_none());
        let mut settings = Settings {
            theme: Some("nord".into()),
            ..Settings::default()
        };
        let here = std::env::temp_dir();
        settings.remember_workspace(&here);
        settings.remember_workspace(&here);
        assert_eq!(settings.workspaces.len(), 1);
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(Some(&path)).theme.as_deref(), Some("nord"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
