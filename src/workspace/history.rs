use std::path::{Path, PathBuf};
use std::{fs, io};

use super::session::relative_key;
use super::state::{write_private, STATE_DIR};
use crate::http::SavedOutput;

const HISTORY_DIR: &str = "history";
const LIMIT: usize = 20;
const BODY_LIMIT: usize = 512 * 1024;

pub struct History;

impl History {
    pub fn load(root: &Path, request: &Path) -> Vec<SavedOutput> {
        file(root, request)
            .and_then(|file| fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn add(root: &Path, request: &Path, output: SavedOutput) -> io::Result<()> {
        let Some(file) = file(root, request) else {
            return Ok(());
        };
        let mut entries = History::load(root, request);
        entries.insert(0, output.shortened(BODY_LIMIT));
        entries.truncate(LIMIT);
        write_private(&file, &serde_json::to_string(&entries)?)
    }

    pub fn clear(root: &Path, request: &Path) -> io::Result<()> {
        match file(root, request).filter(|file| file.exists()) {
            Some(file) => fs::remove_file(file),
            None => Ok(()),
        }
    }
}

fn file(root: &Path, request: &Path) -> Option<PathBuf> {
    let name = relative_key(root, request)?.replace('/', "~");
    Some(
        root.join(STATE_DIR)
            .join(HISTORY_DIR)
            .join(format!("{name}.json")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_first_up_to_the_limit() {
        let root = std::env::temp_dir().join(format!("lazypost-history-{}", uuid::Uuid::new_v4()));
        let request = root.join("auth").join("login.yaml");
        for index in 0..LIMIT + 3 {
            let output = SavedOutput {
                logs: vec![index.to_string()],
                ..SavedOutput::default()
            };
            History::add(&root, &request, output).unwrap();
        }
        let entries = History::load(&root, &request);
        assert_eq!(entries.len(), LIMIT);
        assert_eq!(entries[0].logs, [(LIMIT + 2).to_string()]);
        assert!(History::load(&root, &root.join("other.yaml")).is_empty());
        History::clear(&root, &request).unwrap();
        assert!(History::load(&root, &request).is_empty());
        fs::remove_dir_all(root).unwrap();
    }
}
