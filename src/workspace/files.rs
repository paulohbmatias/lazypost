use std::path::{Component, Path};

use super::config::{FolderConfig, WorkspaceConfig, CONFIG_FILE, FOLDER_FILE, GLOBALS_FILE};
use super::env::{is_yaml, ENVS_DIR};
use super::fields::KeyValues;
use super::request::RequestDef;
use super::state::STATE_DIR;
use super::yaml::parse_document;
use crate::http::validate_cookies;

pub const COOKIES_FILE: &str = "cookies.yaml";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Config,
    Globals,
    Folder,
    Environment,
    Request,
    Cookies,
    Other,
}

impl FileKind {
    pub fn of(root: &Path, path: &Path) -> FileKind {
        if !is_yaml(path) {
            return FileKind::Other;
        }
        let Ok(relative) = path.strip_prefix(root) else {
            return FileKind::Other;
        };
        let parts: Vec<String> = relative
            .components()
            .filter_map(|component| match component {
                Component::Normal(part) => Some(part.to_string_lossy().to_lowercase()),
                _ => None,
            })
            .collect();
        let name = parts.last().map(String::as_str).unwrap_or_default();
        match parts.as_slice() {
            [single] if single == CONFIG_FILE => FileKind::Config,
            [single] if single == GLOBALS_FILE => FileKind::Globals,
            [first, ..] if first == ENVS_DIR && parts.len() == 2 => FileKind::Environment,
            [dir, file] if dir == STATE_DIR && file == COOKIES_FILE => FileKind::Cookies,
            _ if name == FOLDER_FILE => FileKind::Folder,
            _ if parts.iter().any(|part| part.starts_with('.')) => FileKind::Other,
            _ => FileKind::Request,
        }
    }

    pub fn validate(self, text: &str) -> Result<(), String> {
        match self {
            FileKind::Config => parse_document::<WorkspaceConfig>(text).map(drop),
            FileKind::Globals | FileKind::Environment => {
                parse_document::<KeyValues>(text).map(drop)
            }
            FileKind::Folder => parse_document::<FolderConfig>(text).map(drop),
            FileKind::Request => RequestDef::parse(text).map(drop),
            FileKind::Cookies => validate_cookies(text),
            FileKind::Other => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_workspace_files() {
        let root = Path::new("/ws");
        assert_eq!(
            FileKind::of(root, &root.join("lazypost.yaml")),
            FileKind::Config
        );
        assert_eq!(
            FileKind::of(root, &root.join("globals.yaml")),
            FileKind::Globals
        );
        assert_eq!(
            FileKind::of(root, &root.join("envs/dev.yaml")),
            FileKind::Environment
        );
        assert_eq!(
            FileKind::of(root, &root.join("auth/folder.yaml")),
            FileKind::Folder
        );
        assert_eq!(
            FileKind::of(root, &root.join("auth/login.yaml")),
            FileKind::Request
        );
        assert_eq!(
            FileKind::of(root, &root.join(".lazypost/state.yaml")),
            FileKind::Other
        );
        assert_eq!(FileKind::of(root, &root.join("notes.md")), FileKind::Other);
    }

    #[test]
    fn validates_by_kind() {
        assert!(FileKind::Request
            .validate("url: https://x\nmethod: GET\n")
            .is_ok());
        assert!(FileKind::Request
            .validate("url: https://x\nheader: {}\n")
            .is_err());
        assert!(FileKind::Environment.validate("token: abc\n").is_ok());
        assert!(FileKind::Config.validate("name: [\n").is_err());
    }
}
