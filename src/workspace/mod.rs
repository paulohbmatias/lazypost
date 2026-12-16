mod config;
mod env;
mod request;
mod scaffold;
mod state;
mod tree;
mod yaml;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub use config::{WorkspaceConfig, CONFIG_FILE};
pub use env::{Environment, ENVS_DIR};
pub use request::{file_stem, ApiKeyLocation, Auth, Body, Options, RequestDef};
pub use scaffold::{request_template, scaffold};
pub use state::State;
pub use tree::{fingerprint, LoadedRequest, Node};
pub use yaml::to_var_map;

pub struct Workspace {
    pub root: PathBuf,
    pub config: WorkspaceConfig,
    pub config_error: Option<String>,
    pub nodes: Vec<Node>,
    pub requests: BTreeMap<PathBuf, LoadedRequest>,
    pub order: Vec<PathBuf>,
    pub environments: Vec<Environment>,
}

impl Workspace {
    pub fn load(root: &Path) -> Workspace {
        let root = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
        let (config, config_error) = load_config(&root);
        let scan = tree::scan(&root);
        Workspace {
            environments: env::load_environments(&root.join(ENVS_DIR)),
            root,
            config,
            config_error,
            nodes: scan.nodes,
            requests: scan.requests,
            order: scan.order,
        }
    }

    pub fn find_root(start: &Path) -> PathBuf {
        start
            .ancestors()
            .find(|dir| dir.join(CONFIG_FILE).is_file())
            .unwrap_or(start)
            .to_path_buf()
    }

    pub fn name(&self) -> String {
        self.config.name.clone().unwrap_or_else(|| {
            self.root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "workspace".to_string())
        })
    }

    pub fn environment(&self, name: &str) -> Option<&Environment> {
        self.environments.iter().find(|env| env.name == name)
    }

    pub fn request(&self, path: &Path) -> Option<&RequestDef> {
        self.requests.get(path).and_then(|r| r.def.as_ref().ok())
    }

    pub fn request_name(&self, path: &Path) -> String {
        self.request(path)
            .map(|def| def.display_name(path))
            .unwrap_or_else(|| request::file_stem(path))
    }

    pub fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }

    pub fn requests_under(&self, dir: &Path) -> Vec<PathBuf> {
        self.order
            .iter()
            .filter(|p| p.starts_with(dir))
            .cloned()
            .collect()
    }

    pub fn initial_env(&self, state: &State) -> Option<String> {
        state
            .env
            .clone()
            .or_else(|| self.config.default_env.clone())
            .filter(|name| self.environment(name).is_some())
    }
}

fn load_config(root: &Path) -> (WorkspaceConfig, Option<String>) {
    match fs::read_to_string(root.join(CONFIG_FILE)) {
        Ok(text) => match yaml::parse_document::<WorkspaceConfig>(&text) {
            Ok(config) => (config, None),
            Err(e) => (
                WorkspaceConfig::default(),
                Some(format!("{CONFIG_FILE}: {e}")),
            ),
        },
        Err(_) => (WorkspaceConfig::default(), None),
    }
}
