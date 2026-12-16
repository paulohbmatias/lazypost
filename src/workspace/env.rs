use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde_yaml::Value;

use super::yaml::{parse_document, to_var_map};
use crate::vars::VarMap;

pub const ENVS_DIR: &str = "envs";
const LOCAL_SUFFIX: &str = ".local";

#[derive(Debug, Clone)]
pub struct Environment {
    pub name: String,
    pub vars: VarMap,
    pub files: Vec<PathBuf>,
    pub error: Option<String>,
}

impl Environment {
    fn new(name: &str) -> Environment {
        Environment {
            name: name.to_string(),
            vars: VarMap::new(),
            files: Vec::new(),
            error: None,
        }
    }

    fn merge_file(&mut self, path: &Path) {
        self.files.push(path.to_path_buf());
        let parsed = fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| parse_document::<IndexMap<String, Value>>(&text));
        match parsed {
            Ok(map) => self.vars.extend(to_var_map(&map)),
            Err(e) => self.error = Some(format!("{}: {e}", path.display())),
        }
    }
}

pub fn load_environments(dir: &Path) -> Vec<Environment> {
    let mut files: Vec<(String, bool, PathBuf)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_yaml(path))
        .map(|path| {
            let stem = super::request::file_stem(&path);
            match stem.strip_suffix(LOCAL_SUFFIX) {
                Some(base) => (base.to_string(), true, path),
                None => (stem, false, path),
            }
        })
        .collect();
    files.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));

    let mut environments: BTreeMap<String, Environment> = BTreeMap::new();
    for (name, _, path) in files {
        environments
            .entry(name.clone())
            .or_insert_with(|| Environment::new(&name))
            .merge_file(&path);
    }
    environments.into_values().collect()
}

pub fn is_yaml(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("yaml") || e.eq_ignore_ascii_case("yml"))
}
