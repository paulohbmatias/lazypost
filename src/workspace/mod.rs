mod config;
mod env;
mod fields;
mod files;
mod history;
mod naming;
mod protocol;
mod request;
mod scaffold;
mod session;
mod state;
mod tree;
mod yaml;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::vars::{VarMap, COLLECTION_LAYER, GLOBALS_LAYER};

pub use config::{FolderConfig, WorkspaceConfig, CONFIG_FILE, FOLDER_FILE, GLOBALS_FILE};
pub use env::{Environment, ENVS_DIR, LOCAL_SUFFIX};
pub use fields::{Entry, KeyValues};
pub use files::{FileKind, COOKIES_FILE};
pub use history::History;
pub use naming::set_document_name;
pub use protocol::Protocol;
pub use request::{
    file_stem, ApiKeyAuth, ApiKeyLocation, Auth, AuthParams, BasicAuth, Body, ClientCertificate,
    GraphQl, GrpcSource, Options, RequestDef, Scripts, PARAM_AUTH_TYPES,
};
pub use scaffold::{request_template, scaffold};
pub use session::{
    load_responses, relative_key, resolve_key, save_responses, SavedResponses, Session,
};
pub use state::{write_private, State, STATE_DIR};
pub use tree::{fingerprint, LoadedFolder, LoadedRequest, Node};
pub use yaml::{scalar_to_string, to_var_map};

pub struct Workspace {
    pub root: PathBuf,
    pub config: WorkspaceConfig,
    pub config_error: Option<String>,
    pub globals: KeyValues,
    pub nodes: Vec<Node>,
    pub requests: BTreeMap<PathBuf, LoadedRequest>,
    pub folders: BTreeMap<PathBuf, LoadedFolder>,
    pub order: Vec<PathBuf>,
    pub environments: Vec<Environment>,
}

impl Workspace {
    pub fn load(root: &Path) -> Workspace {
        let root = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
        let (config, mut config_error) = load_config(&root);
        let globals = match fs::read_to_string(root.join(GLOBALS_FILE)) {
            Ok(text) => yaml::parse_document::<KeyValues>(&text).unwrap_or_else(|e| {
                config_error.get_or_insert(format!("{GLOBALS_FILE}: {e}"));
                KeyValues::default()
            }),
            Err(_) => KeyValues::default(),
        };
        let scan = tree::scan(&root);
        Workspace {
            config_error: config_error
                .or_else(|| scan.folders.values().find_map(|f| f.error.clone())),
            environments: env::load_environments(&root.join(ENVS_DIR)),
            root,
            config,
            globals,
            nodes: scan.nodes,
            requests: scan.requests,
            folders: scan.folders,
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

    pub fn folder_chain(&self, path: &Path) -> Vec<&FolderConfig> {
        let mut chain: Vec<&FolderConfig> = path
            .ancestors()
            .skip(1)
            .take_while(|dir| dir.starts_with(&self.root) && *dir != self.root)
            .filter_map(|dir| self.folders.get(dir).map(|f| &f.config))
            .collect();
        chain.reverse();
        chain
    }

    pub fn folder_name(&self, dir: &Path) -> String {
        self.folders
            .get(dir)
            .and_then(|f| f.config.name.clone())
            .unwrap_or_else(|| {
                dir.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
    }

    pub fn base_layers(&self, env: Option<&str>) -> Vec<(String, VarMap)> {
        let env_vars = env
            .and_then(|name| self.environment(name))
            .map(|e| e.vars.clone())
            .unwrap_or_default();
        vec![
            (GLOBALS_LAYER.to_string(), to_var_map(&self.globals)),
            (COLLECTION_LAYER.to_string(), to_var_map(&self.config.vars)),
            (format!("env:{}", env.unwrap_or("none")), env_vars),
        ]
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
