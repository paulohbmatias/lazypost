use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use super::config::{FolderConfig, CONFIG_FILE, FOLDER_FILE, GLOBALS_FILE};
use super::env::{is_yaml, ENVS_DIR};
use super::request::{file_stem, RequestDef};
use super::yaml::parse_document;

const IGNORED_ROOT_DIRS: &[&str] = &[ENVS_DIR, "target", "node_modules"];

#[derive(Debug, Clone)]
pub struct Node {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone)]
pub struct LoadedRequest {
    pub source: String,
    pub def: Result<RequestDef, String>,
}

#[derive(Debug, Clone, Default)]
pub struct LoadedFolder {
    pub config: FolderConfig,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Scan {
    pub nodes: Vec<Node>,
    pub requests: BTreeMap<PathBuf, LoadedRequest>,
    pub folders: BTreeMap<PathBuf, LoadedFolder>,
    pub order: Vec<PathBuf>,
}

pub fn scan(root: &Path) -> Scan {
    let mut scan = Scan::default();
    scan.nodes = scan_dir(root, true, &mut scan);
    scan
}

fn scan_dir(dir: &Path, is_root: bool, scan: &mut Scan) -> Vec<Node> {
    let mut nodes = Vec::new();
    for (is_dir, name, path) in sorted_entries(dir) {
        if is_dir {
            if is_root && IGNORED_ROOT_DIRS.contains(&name.as_str()) {
                continue;
            }
            let folder = load_folder(&path);
            let children = scan_dir(&path, false, scan);
            if !children.is_empty() || folder.is_some() {
                let display = folder
                    .as_ref()
                    .and_then(|f| f.config.name.clone())
                    .unwrap_or(name);
                if let Some(folder) = folder {
                    scan.folders.insert(path.clone(), folder);
                }
                nodes.push(Node {
                    name: display,
                    path,
                    is_dir: true,
                    children,
                });
            }
        } else if is_yaml(&path) && !is_reserved(&name, is_root) {
            let request = load_request(&path);
            let name = match &request.def {
                Ok(def) => def.display_name(&path),
                Err(_) => file_stem(&path),
            };
            scan.order.push(path.clone());
            scan.requests.insert(path.clone(), request);
            nodes.push(Node {
                name,
                path,
                is_dir: false,
                children: Vec::new(),
            });
        }
    }
    nodes
}

fn is_reserved(name: &str, is_root: bool) -> bool {
    name.eq_ignore_ascii_case(FOLDER_FILE)
        || (is_root
            && (name.eq_ignore_ascii_case(CONFIG_FILE) || name.eq_ignore_ascii_case(GLOBALS_FILE)))
}

fn load_folder(dir: &Path) -> Option<LoadedFolder> {
    let text = fs::read_to_string(dir.join(FOLDER_FILE)).ok()?;
    Some(match parse_document::<FolderConfig>(&text) {
        Ok(config) => LoadedFolder {
            config,
            error: None,
        },
        Err(e) => LoadedFolder {
            config: FolderConfig::default(),
            error: Some(format!("{}: {e}", dir.join(FOLDER_FILE).display())),
        },
    })
}

fn load_request(path: &Path) -> LoadedRequest {
    match fs::read_to_string(path) {
        Ok(source) => LoadedRequest {
            def: RequestDef::parse(&source),
            source,
        },
        Err(e) => LoadedRequest {
            source: String::new(),
            def: Err(e.to_string()),
        },
    }
}

fn sorted_entries(dir: &Path) -> Vec<(bool, String, PathBuf)> {
    let mut entries: Vec<(bool, String, PathBuf)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let is_dir = entry.file_type().ok()?.is_dir();
            Some((is_dir, name, entry.path()))
        })
        .collect();
    entries.sort_by(|a, b| {
        sort_key(&a.1)
            .cmp(&sort_key(&b.1))
            .then_with(|| b.0.cmp(&a.0))
    });
    entries
}

fn sort_key(name: &str) -> (String, String) {
    let stem = name
        .rsplit_once('.')
        .filter(|(_, ext)| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml"))
        .map(|(stem, _)| stem)
        .unwrap_or(name);
    (stem.to_lowercase(), name.to_lowercase())
}

pub fn fingerprint(root: &Path) -> u64 {
    let mut hasher = DefaultHasher::new();
    hash_dir(root, &mut hasher);
    hasher.finish()
}

fn hash_dir(dir: &Path, hasher: &mut DefaultHasher) {
    for (is_dir, name, path) in sorted_entries(dir) {
        name.hash(hasher);
        if is_dir {
            hash_dir(&path, hasher);
        } else if is_yaml(&path) {
            if let Ok(meta) = fs::metadata(&path) {
                meta.len().hash(hasher);
                meta.modified().ok().hash(hasher);
            }
        }
    }
}
