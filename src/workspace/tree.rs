use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use super::config::CONFIG_FILE;
use super::env::{is_yaml, ENVS_DIR};
use super::request::{file_stem, RequestDef};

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

#[derive(Default)]
pub struct Scan {
    pub nodes: Vec<Node>,
    pub requests: BTreeMap<PathBuf, LoadedRequest>,
    pub order: Vec<PathBuf>,
}

pub fn scan(root: &Path) -> Scan {
    let mut scan = Scan::default();
    scan.nodes = scan_dir(root, true, &mut scan.requests, &mut scan.order);
    scan
}

fn scan_dir(
    dir: &Path,
    is_root: bool,
    requests: &mut BTreeMap<PathBuf, LoadedRequest>,
    order: &mut Vec<PathBuf>,
) -> Vec<Node> {
    let mut nodes = Vec::new();
    for (is_dir, name, path) in sorted_entries(dir) {
        if is_dir {
            if is_root && IGNORED_ROOT_DIRS.contains(&name.as_str()) {
                continue;
            }
            let children = scan_dir(&path, false, requests, order);
            if !children.is_empty() {
                nodes.push(Node {
                    name,
                    path,
                    is_dir: true,
                    children,
                });
            }
        } else if is_yaml(&path) && !(is_root && name.eq_ignore_ascii_case(CONFIG_FILE)) {
            let request = load_request(&path);
            let name = match &request.def {
                Ok(def) => def.display_name(&path),
                Err(_) => file_stem(&path),
            };
            order.push(path.clone());
            requests.insert(path.clone(), request);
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
        b.0.cmp(&a.0)
            .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
    });
    entries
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
