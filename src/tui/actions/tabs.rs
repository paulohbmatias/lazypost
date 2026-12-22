use std::path::{Path, PathBuf};

use crate::tui::app::App;
use crate::tui::pane::Focus;

pub struct OpenTab {
    pub path: PathBuf,
    pub pinned: bool,
}

impl App {
    pub fn open_tabs(&self) -> Vec<OpenTab> {
        let mut tabs: Vec<OpenTab> = self
            .tabs
            .iter()
            .map(|path| OpenTab {
                path: path.clone(),
                pinned: true,
            })
            .collect();
        if let Some(selected) = self.selected.as_ref().filter(|p| !self.tabs.contains(p)) {
            tabs.push(OpenTab {
                path: selected.clone(),
                pinned: false,
            });
        }
        tabs
    }

    pub fn open_file(&mut self, file: &Path) -> bool {
        let wanted = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
        let found = self
            .workspace
            .order
            .iter()
            .find(|path| path.canonicalize().is_ok_and(|path| path == wanted))
            .cloned();
        let Some(path) = found else {
            return false;
        };
        self.focus = Focus::Tree;
        self.select(&path);
        self.pin(&path);
        self.focus = self.detail_focus;
        true
    }

    pub fn pin(&mut self, path: &Path) {
        if !self.tabs.iter().any(|tab| tab == path) {
            self.tabs.push(path.to_path_buf());
        }
    }

    pub fn cycle_open_tab(&mut self, step: isize) {
        let tabs = self.open_tabs();
        if tabs.len() < 2 {
            return;
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|selected| tabs.iter().position(|tab| &tab.path == selected))
            .unwrap_or(0) as isize;
        let next = (current + step).rem_euclid(tabs.len() as isize) as usize;
        let path = tabs[next].path.clone();
        self.jumps.settle_in_explorer();
        self.select(&path);
    }

    pub fn close_tab(&mut self) {
        let Some(selected) = self.selected.clone() else {
            return;
        };
        if self
            .editor
            .as_ref()
            .is_some_and(|e| e.path() == selected && e.is_modified())
        {
            return self.fail("save or discard the changes before closing the tab (:w or :q!)");
        }
        let Some(index) = self.tabs.iter().position(|tab| *tab == selected) else {
            return;
        };
        self.jumps.settle_in_explorer();
        self.tabs.remove(index);
        if let Some(path) = self
            .tabs
            .get(index.min(self.tabs.len().saturating_sub(1)))
            .cloned()
        {
            self.select(&path);
        }
    }

    pub fn close_tab_at(&mut self, path: &Path) {
        if self.selected.as_deref() != Some(path) {
            return self.tabs.retain(|tab| tab != path);
        }
        if self.tabs.iter().any(|tab| tab == path) {
            return self.close_tab();
        }
        if let Some(last) = self.tabs.last().cloned() {
            self.jumps.settle_in_explorer();
            self.select(&last);
        }
    }

    pub fn close_other_tabs(&mut self) {
        let keep = self.selected.clone();
        self.tabs.retain(|tab| Some(tab) == keep.as_ref());
        self.notify("closed the other tabs");
    }

    pub fn toggle_pin(&mut self) {
        let Some(selected) = self.selected.clone() else {
            return;
        };
        if self.tabs.contains(&selected) {
            self.tabs.retain(|tab| *tab != selected);
        } else {
            self.tabs.push(selected);
        }
    }
}
