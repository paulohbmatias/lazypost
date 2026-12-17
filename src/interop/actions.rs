use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Result};
use serde_json::Value;

use super::curl;
use super::postman::{self, Kind};
use super::writer::{file_name, to_yaml, write_environment, write_request, write_tree, WriteMode};
use crate::workspace::{Entry, Environment, KeyValues, Workspace, CONFIG_FILE, GLOBALS_FILE};

#[derive(Debug, Default)]
pub struct Report {
    pub summary: String,
    pub created: Vec<PathBuf>,
    pub warnings: Vec<String>,
}

pub fn import_text(text: &str, root: &Path, target: &Path) -> Result<Report> {
    if curl::looks_like_curl(text) {
        return import_curl(text, target);
    }
    let json: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| anyhow!("not a curl command nor JSON: {e}"))?;
    match postman::detect(&json) {
        Some(Kind::Collection) => import_collection(&json, root, target),
        Some(Kind::Environment) => {
            let environment = postman::import_environment(&json).map_err(|e| anyhow!(e))?;
            let created = write_environment(root, &environment.name, &environment.entries)?;
            Ok(Report {
                summary: format!(
                    "environment '{}' with {} variables",
                    file_name(&environment.name),
                    environment.entries.len()
                ),
                created,
                warnings: Vec::new(),
            })
        }
        Some(Kind::Globals) => {
            let imported = postman::import_globals(&json).map_err(|e| anyhow!(e))?;
            let path = root.join(GLOBALS_FILE);
            let mut entries: Vec<Entry> = fs::read_to_string(&path)
                .ok()
                .and_then(|text| serde_yaml::from_str::<KeyValues>(&text).ok())
                .map(|values| values.entries())
                .unwrap_or_default();
            let count = imported.entries().len();
            for entry in imported.entries() {
                match entries.iter_mut().find(|e| e.key == entry.key) {
                    Some(existing) => *existing = entry,
                    None => entries.push(entry),
                }
            }
            fs::write(&path, to_yaml(&KeyValues::from_entries(entries))?)?;
            Ok(Report {
                summary: format!("{count} global variables"),
                created: vec![path],
                warnings: Vec::new(),
            })
        }
        None => {
            bail!("unrecognised JSON: expected a Postman collection, environment or globals export")
        }
    }
}

pub fn import_file(path: &Path, root: &Path, target: &Path) -> Result<Report> {
    let text = fs::read_to_string(path).map_err(|e| anyhow!("{}: {e}", path.display()))?;
    import_text(&text, root, target)
}

fn import_curl(text: &str, target: &Path) -> Result<Report> {
    let imports = curl::parse(text).map_err(|e| anyhow!(e))?;
    let mut report = Report::default();
    for import in &imports {
        report.created.push(write_request(target, &import.request)?);
        report.warnings.extend(import.warnings.iter().cloned());
    }
    report.summary = match imports.as_slice() {
        [one] => format!(
            "request '{}'",
            one.request.name.as_deref().unwrap_or_default()
        ),
        many => format!("{} requests", many.len()),
    };
    Ok(report)
}

fn import_collection(json: &Value, root: &Path, target: &Path) -> Result<Report> {
    let (tree, warnings) = postman::import_collection(json).map_err(|e| anyhow!(e))?;
    let mode = if root.join(CONFIG_FILE).exists() {
        WriteMode::Folder
    } else {
        WriteMode::Workspace
    };
    let destination = if mode == WriteMode::Workspace {
        root
    } else {
        target
    };
    let path = write_tree(destination, &tree, mode)?;
    let count = count_requests(&tree.items);
    let where_ = if mode == WriteMode::Workspace {
        "as the workspace"
    } else {
        "as a folder"
    };
    Ok(Report {
        summary: format!(
            "collection '{}' with {count} requests {where_}",
            tree.config.name.as_deref().unwrap_or("")
        ),
        created: vec![path],
        warnings,
    })
}

fn count_requests(items: &[super::ImportedItem]) -> usize {
    items
        .iter()
        .map(|item| match item {
            super::ImportedItem::Folder { items, .. } => count_requests(items),
            super::ImportedItem::Request(_) => 1,
        })
        .sum()
}

pub struct ExportOptions<'a> {
    pub output: PathBuf,
    pub environments: Vec<&'a Environment>,
    pub globals: bool,
}

pub fn default_collection_path(workspace: &Workspace) -> PathBuf {
    workspace.root.join(format!(
        "{}.postman_collection.json",
        file_name(&workspace.name())
    ))
}

pub fn export_postman(workspace: &Workspace, options: &ExportOptions) -> Result<Report> {
    let (collection, mut warnings) = postman::export_collection(workspace);
    let mut created = Vec::new();
    write_json(&options.output, &collection)?;
    created.push(options.output.clone());
    let dir = options
        .output
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    for environment in &options.environments {
        if environment.error.is_some() {
            warnings.push(format!(
                "environment '{}' has errors and was skipped",
                environment.name
            ));
            continue;
        }
        let path = dir.join(format!(
            "{}.postman_environment.json",
            file_name(&environment.name)
        ));
        write_json(&path, &postman::export_environment(environment))?;
        created.push(path);
    }
    if options.globals && !workspace.globals.is_empty() {
        let path = dir.join("globals.postman_globals.json");
        write_json(&path, &postman::export_globals(&workspace.globals))?;
        created.push(path);
    }
    let requests = workspace.order.len();
    Ok(Report {
        summary: format!(
            "{requests} requests and {} environments",
            options.environments.len()
        ),
        created,
        warnings,
    })
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    fs::write(path, text)?;
    Ok(())
}
