use std::fs;
use std::path::{Path, PathBuf};

use crate::tui::app::App;
use crate::tui::mode::{Mode, Prompt};
use crate::tui::pane::Focus;
use crate::workspace::{file_stem, set_document_name, FOLDER_FILE};

const UNSAVED: &str = "save or discard the editor changes first (:w or :q!)";

impl App {
    fn file_target(&self) -> Option<PathBuf> {
        match self.focus {
            Focus::Tree => self.cursor_row().map(|row| row.path),
            _ => self.selected.clone(),
        }
    }

    pub fn cursor_folder_prefix(&self) -> String {
        let folder = match self.cursor_row() {
            Some(row) if row.is_dir => Some(row.path),
            Some(row) => row.path.parent().map(Path::to_path_buf),
            None => None,
        };
        folder
            .map(|folder| self.workspace.relative(&folder))
            .filter(|relative| !relative.is_empty())
            .map(|relative| format!("{relative}/"))
            .unwrap_or_default()
    }

    pub fn rename_command(&mut self, name: &str) {
        if let Some(path) = self.file_target() {
            self.rename(&path, name);
        }
    }

    pub fn move_command(&mut self, destination: &str) {
        if let Some(path) = self.file_target() {
            self.move_file(&path, destination);
        }
    }

    fn display_name(&self, path: &Path) -> String {
        if self.workspace.requests.contains_key(path) {
            self.workspace.request_name(path)
        } else {
            self.workspace.folder_name(path)
        }
    }

    pub fn prompt_rename(&mut self) {
        if let Some(path) = self.file_target() {
            let name = self.display_name(&path);
            self.enter_line_mode(Mode::Prompt(Prompt::Rename(path)), &name);
        }
    }

    pub fn prompt_move(&mut self) {
        if let Some(path) = self.file_target() {
            let relative = self.workspace.relative(&path);
            self.enter_line_mode(Mode::Prompt(Prompt::Move(path)), &relative);
        }
    }

    pub fn prompt_new_folder(&mut self) {
        let prefix = self.cursor_folder_prefix();
        self.enter_line_mode(Mode::Prompt(Prompt::NewFolder), &prefix);
    }

    pub fn rename(&mut self, path: &Path, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return self.fail("the name cannot be empty");
        }
        if self.has_unsaved_changes() {
            return self.fail(UNSAVED);
        }
        let file = if path.is_dir() {
            path.join(FOLDER_FILE)
        } else {
            path.to_path_buf()
        };
        let text = fs::read_to_string(&file).unwrap_or_default();
        let renamed = set_document_name(&text, name)
            .and_then(|text| fs::write(&file, text).map_err(|error| error.to_string()));
        match renamed {
            Ok(()) => {
                self.reload(false);
                self.notify(format!("renamed to {name}"));
            }
            Err(error) => self.fail(format!("could not rename: {error}")),
        }
    }

    pub fn duplicate_request(&mut self) {
        let Some(path) = self.file_target() else {
            return;
        };
        if path.is_dir() {
            return self.notify("only requests can be duplicated");
        }
        if self.has_unsaved_changes() {
            return self.fail(UNSAVED);
        }
        let copy = free_name(&path);
        let name = format!("{} copy", self.workspace.request_name(&path));
        let created = fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|text| set_document_name(&text, &name))
            .and_then(|text| fs::write(&copy, text).map_err(|error| error.to_string()));
        match created {
            Ok(()) => {
                self.reload(false);
                self.select(&copy);
                self.pin(&copy);
                self.notify(format!("created {}", self.workspace.relative(&copy)));
            }
            Err(error) => self.fail(format!("could not duplicate: {error}")),
        }
    }

    pub fn move_file(&mut self, from: &Path, destination: &str) {
        let destination = destination.trim().replace('\\', "/");
        let destination = destination.trim_matches('/');
        let is_dir = from.is_dir();
        if destination.is_empty() || destination.split('/').any(|part| part == "..") {
            return self.fail("type a path inside the workspace, like users/create");
        }
        if self.has_unsaved_changes() {
            return self.fail(UNSAVED);
        }
        if !self.running.is_empty() || self.runner.as_ref().is_some_and(|r| r.is_running()) {
            return self.fail("wait for the running requests to finish");
        }
        let mut to = self.workspace.root.join(destination);
        if !is_dir {
            if to.is_dir() {
                to = to.join(from.file_name().unwrap_or_default());
            } else if !matches!(
                to.extension().and_then(|extension| extension.to_str()),
                Some("yaml" | "yml")
            ) {
                to = PathBuf::from(format!("{}.yaml", to.display()));
            }
        }
        if to == from {
            return;
        }
        let relative = self.workspace.relative(&to);
        if to.exists() {
            return self.fail(format!("{relative} already exists"));
        }
        if to.starts_with(from) {
            return self.fail("a folder cannot be moved into itself");
        }
        let moved = to
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::rename(from, &to));
        if let Err(error) = moved {
            return self.fail(format!("could not move: {error}"));
        }
        self.follow_move(from, &to);
        self.notify(format!("moved to {relative}"));
    }

    fn follow_move(&mut self, from: &Path, to: &Path) {
        let relocate = |path: &Path| match path.strip_prefix(from) {
            Ok(rest) if rest.as_os_str().is_empty() => to.to_path_buf(),
            Ok(rest) => to.join(rest),
            Err(_) => path.to_path_buf(),
        };
        self.editor = None;
        self.tabs = self.tabs.iter().map(|path| relocate(path)).collect();
        self.selected = self.selected.as_deref().map(relocate);
        self.results = std::mem::take(&mut self.results)
            .into_iter()
            .map(|(path, output)| (relocate(&path), output))
            .collect();
        self.reload(false);
        self.remember_results();
        self.select(to);
    }

    pub fn create_folder(&mut self, relative: &str) {
        let relative = relative.trim().replace('\\', "/");
        let relative = relative.trim_matches('/');
        if relative.is_empty() || relative.split('/').any(|part| part == "..") {
            return self.fail("type a folder name, like users");
        }
        let folder = self.workspace.root.join(relative);
        if folder.exists() {
            return self.fail(format!("{relative} already exists"));
        }
        let name = relative.rsplit('/').next().unwrap_or(relative);
        let created = fs::create_dir_all(&folder)
            .map_err(|error| error.to_string())
            .and_then(|()| set_document_name("", name))
            .and_then(|text| {
                fs::write(folder.join(FOLDER_FILE), text).map_err(|error| error.to_string())
            });
        match created {
            Ok(()) => {
                self.reload(false);
                self.select(&folder);
                self.notify(format!("created {relative}/, a adds a request to it"));
            }
            Err(error) => self.fail(format!("could not create {relative}: {error}")),
        }
    }
}

fn free_name(path: &Path) -> PathBuf {
    let stem = file_stem(path);
    let dir = path.parent().unwrap_or(Path::new("."));
    (1..)
        .map(|number| match number {
            1 => dir.join(format!("{stem}-copy.yaml")),
            _ => dir.join(format!("{stem}-copy-{number}.yaml")),
        })
        .find(|candidate| !candidate.exists())
        .expect("there is always a free name")
}
