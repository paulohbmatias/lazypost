mod actions;
mod app;
mod browser;
mod clipboard;
mod complete;
mod content;
mod editor;
mod external;
mod highlight;
mod hits;
mod icons;
mod input;
mod jumplist;
mod menu;
mod mode;
mod overview;
mod pane;
mod picker;
mod reader;
mod render;
mod runner;
mod running;
#[cfg(test)]
mod snapshot;
mod terminal;
#[cfg(test)]
mod tests;
mod theme;
mod tree;
mod worker;

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::settings::{self, Settings};
use crate::workspace::{Workspace, CONFIG_FILE};

fn start_root(dir: Option<PathBuf>, open: Option<&Path>) -> PathBuf {
    if let Some(dir) = dir {
        return dir;
    }
    if let Some(found) = open
        .and_then(Path::parent)
        .map(Workspace::find_root)
        .filter(|root| root.join(CONFIG_FILE).is_file())
    {
        return found;
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let found = Workspace::find_root(&cwd);
    if found.join(CONFIG_FILE).is_file() {
        return found;
    }
    Settings::load(settings::default_path().as_ref())
        .recent_workspaces()
        .next()
        .cloned()
        .unwrap_or(found)
}

pub fn run(dir: Option<PathBuf>, open: Option<PathBuf>) -> Result<()> {
    let root = start_root(dir, open.as_deref());
    let mut app = app::App::new(&root);
    app.apply_saved_theme();
    app.apply_saved_interface();
    app.remember_workspace();
    if let Some(file) = &open {
        app.open_file(file);
    }
    terminal::run(&mut app)
}
