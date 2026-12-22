use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::Serialize;

use super::slug::{slugify, Numbering};
use crate::workspace::{
    Entry, FolderConfig, KeyValues, RequestDef, WorkspaceConfig, CONFIG_FILE, ENVS_DIR,
    FOLDER_FILE, LOCAL_SUFFIX,
};

const GITIGNORE: &str = ".lazypost/\nenvs/*.local.yaml\n";

#[derive(Debug, Clone, PartialEq)]
pub enum ImportedItem {
    Folder {
        config: Box<FolderConfig>,
        items: Vec<ImportedItem>,
    },
    Request(Box<RequestDef>),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportedTree {
    pub config: WorkspaceConfig,
    pub items: Vec<ImportedItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteMode {
    Workspace,
    Folder,
}

pub fn to_yaml<T: Serialize>(value: &T) -> Result<String> {
    Ok(serde_yaml::to_string(value)?)
}

pub fn write_tree(dir: &Path, tree: &ImportedTree, mode: WriteMode) -> Result<PathBuf> {
    match mode {
        WriteMode::Workspace => {
            if dir.join(CONFIG_FILE).exists() {
                bail!("{} already has a {CONFIG_FILE}", dir.display());
            }
            fs::create_dir_all(dir)?;
            fs::write(dir.join(CONFIG_FILE), to_yaml(&tree.config)?)?;
            if !dir.join(".gitignore").exists() {
                fs::write(dir.join(".gitignore"), GITIGNORE)?;
            }
            write_items(dir, &tree.items)?;
            Ok(dir.to_path_buf())
        }
        WriteMode::Folder => {
            let name = tree
                .config
                .name
                .clone()
                .unwrap_or_else(|| "imported".into());
            let target = free_path(dir, &slugify(&name), "");
            let folder = FolderConfig {
                name: Some(name),
                description: tree.config.description.clone(),
                vars: tree.config.vars.clone(),
                auth: tree.config.auth.clone(),
                scripts: tree.config.scripts.clone(),
                postman: tree.config.postman.clone(),
            };
            fs::create_dir_all(&target)?;
            fs::write(target.join(FOLDER_FILE), to_yaml(&folder)?)?;
            write_items(&target, &tree.items)?;
            Ok(target)
        }
    }
}

fn write_items(dir: &Path, items: &[ImportedItem]) -> Result<()> {
    let mut numbering = Numbering::new(items.len());
    for (index, item) in items.iter().enumerate() {
        match item {
            ImportedItem::Folder { config, items } => {
                let name = config.name.as_deref().unwrap_or("folder");
                let path = dir.join(numbering.name(index, name));
                fs::create_dir_all(&path)?;
                fs::write(path.join(FOLDER_FILE), to_yaml(config)?)?;
                write_items(&path, items)?;
            }
            ImportedItem::Request(request) => {
                let name = request.name.as_deref().unwrap_or("request");
                let path = dir.join(format!("{}.yaml", numbering.name(index, name)));
                fs::write(&path, to_yaml(request.as_ref())?)
                    .with_context(|| path.display().to_string())?;
            }
        }
    }
    Ok(())
}

fn free_path(dir: &Path, stem: &str, extension: &str) -> PathBuf {
    let mut candidate = dir.join(format!("{stem}{extension}"));
    let mut suffix = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{stem}-{suffix}{extension}"));
        suffix += 1;
    }
    candidate
}

pub fn write_request(dir: &Path, request: &RequestDef) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let name = request.name.as_deref().unwrap_or("request");
    let path = free_path(dir, &slugify(name), ".yaml");
    fs::write(&path, to_yaml(request)?)?;
    Ok(path)
}

pub fn file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| {
            if matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || ch.is_control()
            {
                '-'
            } else {
                ch
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        slugify(name)
    } else {
        cleaned
    }
}

pub fn free_environment(root: &Path, name: &str) -> String {
    let path = free_path(&root.join(ENVS_DIR), &file_name(name), ".yaml");
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn write_environment(
    root: &Path,
    name: &str,
    entries: &[(Entry, bool)],
) -> Result<Vec<PathBuf>> {
    let dir = root.join(ENVS_DIR);
    fs::create_dir_all(&dir)?;
    let stem = file_name(name);
    let public: Vec<Entry> = entries
        .iter()
        .map(|(entry, secret)| {
            let mut entry = entry.clone();
            if *secret {
                entry.value = serde_yaml::Value::String(String::new());
            }
            entry
        })
        .collect();
    let secret: Vec<Entry> = entries
        .iter()
        .filter(|(_, secret)| *secret)
        .map(|(e, _)| e.clone())
        .collect();
    let mut written = Vec::new();
    let path = dir.join(format!("{stem}.yaml"));
    fs::write(&path, to_yaml(&KeyValues::from_entries(public))?)?;
    written.push(path);
    if !secret.is_empty() {
        let path = dir.join(format!("{stem}{LOCAL_SUFFIX}.yaml"));
        fs::write(&path, to_yaml(&KeyValues::from_entries(secret))?)?;
        written.push(path);
    }
    Ok(written)
}
