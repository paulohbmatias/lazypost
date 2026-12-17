mod actions;
mod app;
mod clipboard;
mod content;
mod editor;
mod external;
mod highlight;
mod input;
mod mode;
mod pane;
mod picker;
mod render;
mod runner;
mod terminal;
#[cfg(test)]
mod tests;
mod theme;
mod tree;
mod worker;

use std::path::PathBuf;

use anyhow::Result;

pub fn run(root: PathBuf) -> Result<()> {
    let mut app = app::App::new(&root);
    terminal::run(&mut app)
}
