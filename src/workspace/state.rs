use std::path::{Path, PathBuf};
use std::{fs, io};

use anyhow::Result;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::script::VarChange;
use crate::vars::{Scope, VarMap, VAULT_PREFIX};

pub const STATE_DIR: &str = ".lazypost";
const STATE_FILE: &str = "state.yaml";
const VAULT_FILE: &str = "vault.yaml";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub env: Option<String>,
    #[serde(default)]
    pub vars: VarMap,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub environments: IndexMap<String, VarMap>,
    #[serde(default, skip_serializing_if = "VarMap::is_empty")]
    pub collection: VarMap,
    #[serde(default, skip_serializing_if = "VarMap::is_empty")]
    pub globals: VarMap,
    #[serde(skip)]
    pub vault: VarMap,
}

impl State {
    pub fn load(root: &Path) -> State {
        let mut state: State = read(&state_file(root, STATE_FILE));
        state.vault = State::load_vault(root);
        state
    }

    pub fn load_vault(root: &Path) -> VarMap {
        read(&state_file(root, VAULT_FILE))
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        let vault = state_file(root, VAULT_FILE);
        if !self.vault.is_empty() || vault.exists() {
            write_private(&vault, &serde_yaml::to_string(&self.vault)?)?;
        }
        Ok(write_private(
            &state_file(root, STATE_FILE),
            &serde_yaml::to_string(self)?,
        )?)
    }

    pub fn stored(&self, scope: Scope, env: Option<&str>) -> VarMap {
        match scope {
            Scope::All => VarMap::new(),
            Scope::Runtime => self.vars.clone(),
            Scope::Collection => self.collection.clone(),
            Scope::Globals => self.globals.clone(),
            Scope::Environment => self
                .environments
                .get(env.unwrap_or_default())
                .cloned()
                .unwrap_or_default(),
            Scope::Vault => self
                .vault
                .iter()
                .map(|(name, value)| (format!("{VAULT_PREFIX}{name}"), value.clone()))
                .collect(),
        }
    }

    pub fn apply(&mut self, changes: &[VarChange], env: Option<&str>) -> bool {
        for change in changes {
            let Some((map, name)) = self.target(change.scope, env, &change.name) else {
                continue;
            };
            match &change.value {
                Some(value) => {
                    map.insert(name.to_string(), value.clone());
                }
                None => {
                    map.shift_remove(name);
                }
            }
        }
        !changes.is_empty()
    }

    pub fn remove(&mut self, scope: Scope, env: Option<&str>, name: &str) -> bool {
        self.target(scope, env, name)
            .is_some_and(|(map, name)| map.shift_remove(name).is_some())
    }

    pub fn clear_variables(&mut self) {
        self.vars.clear();
        self.environments.clear();
        self.collection.clear();
        self.globals.clear();
    }

    pub fn variable_count(&self, env: Option<&str>) -> usize {
        Scope::STORED
            .iter()
            .map(|scope| self.stored(*scope, env).len())
            .sum()
    }

    fn target<'n>(
        &mut self,
        scope: Scope,
        env: Option<&str>,
        name: &'n str,
    ) -> Option<(&mut VarMap, &'n str)> {
        Some(match scope {
            Scope::All => return None,
            Scope::Runtime => (&mut self.vars, name),
            Scope::Collection => (&mut self.collection, name),
            Scope::Globals => (&mut self.globals, name),
            Scope::Environment => (
                self.environments
                    .entry(env.unwrap_or_default().to_string())
                    .or_default(),
                name,
            ),
            Scope::Vault => (
                &mut self.vault,
                name.strip_prefix(VAULT_PREFIX).unwrap_or(name),
            ),
        })
    }
}

fn read<T: Default + serde::de::DeserializeOwned>(file: &Path) -> T {
    fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_yaml::from_str(&text).ok())
        .unwrap_or_default()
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

fn state_file(root: &Path, name: &str) -> PathBuf {
    root.join(STATE_DIR).join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(scope: Scope, name: &str, value: &str) -> VarChange {
        VarChange {
            scope,
            name: name.into(),
            value: Some(value.into()),
        }
    }

    #[test]
    fn keeps_scopes_apart_and_the_vault_in_its_own_file() {
        let root = std::env::temp_dir().join(format!("lazypost-state-{}", uuid::Uuid::new_v4()));
        let mut state = State::default();
        state.apply(
            &[
                change(Scope::Environment, "token", "dev"),
                change(Scope::Collection, "token", "shared"),
                change(Scope::Vault, "vault:key", "s3cret"),
            ],
            Some("dev"),
        );
        state.save(&root).unwrap();
        let text = fs::read_to_string(state_file(&root, STATE_FILE)).unwrap();
        assert!(!text.contains("s3cret"));
        let loaded = State::load(&root);
        assert_eq!(
            loaded.stored(Scope::Environment, Some("dev"))["token"],
            "dev"
        );
        assert!(loaded.stored(Scope::Environment, Some("prod")).is_empty());
        assert_eq!(loaded.collection["token"], "shared");
        assert_eq!(loaded.stored(Scope::Vault, None)["vault:key"], "s3cret");
        fs::remove_dir_all(root).unwrap();
    }
}
