use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::workspace::Node;

#[derive(Debug, Clone)]
pub struct Row {
    pub depth: usize,
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub expanded: bool,
}

#[derive(Debug, Default)]
pub struct TreeState {
    pub cursor: usize,
    pub offset: Cell<usize>,
    pub height: Cell<u16>,
    collapsed: HashSet<PathBuf>,
    scrolled_with: Option<usize>,
}

impl TreeState {
    pub fn rows(&self, nodes: &[Node]) -> Vec<Row> {
        let mut rows = Vec::new();
        self.collect(nodes, 0, &mut rows);
        rows
    }

    fn collect(&self, nodes: &[Node], depth: usize, rows: &mut Vec<Row>) {
        for node in nodes {
            let expanded = node.is_dir && !self.collapsed.contains(&node.path);
            rows.push(Row {
                depth,
                path: node.path.clone(),
                name: node.name.clone(),
                is_dir: node.is_dir,
                expanded,
            });
            if expanded {
                self.collect(&node.children, depth + 1, rows);
            }
        }
    }

    pub fn move_by(&mut self, delta: isize, len: usize) {
        let last = len.saturating_sub(1) as isize;
        self.cursor = (self.cursor as isize + delta).clamp(0, last.max(0)) as usize;
    }

    pub fn move_to(&mut self, index: usize, len: usize) {
        self.cursor = index.min(len.saturating_sub(1));
    }

    pub fn scroll_by(&mut self, delta: isize, len: usize) {
        let last = len.saturating_sub(self.page()) as isize;
        let offset = (self.offset.get() as isize + delta).clamp(0, last);
        self.offset.set(offset as usize);
        self.scrolled_with = Some(self.cursor);
    }

    pub fn visible_cursor(&self) -> Option<usize> {
        let top = self.offset.get();
        let hidden = self.scrolled_with == Some(self.cursor)
            && !(top..top + self.page()).contains(&self.cursor);
        (!hidden).then_some(self.cursor)
    }

    pub fn page(&self) -> usize {
        usize::from(self.height.get()).max(1)
    }

    pub fn is_collapsed(&self, path: &Path) -> bool {
        self.collapsed.contains(path)
    }

    pub fn set_collapsed(&mut self, path: &Path, collapsed: bool) {
        if collapsed {
            self.collapsed.insert(path.to_path_buf());
        } else {
            self.collapsed.remove(path);
        }
    }

    pub fn toggle(&mut self, path: &Path) {
        let collapsed = !self.is_collapsed(path);
        self.set_collapsed(path, collapsed);
    }

    pub fn collapse_all(&mut self, nodes: &[Node]) {
        for node in nodes.iter().filter(|n| n.is_dir) {
            self.collapsed.insert(node.path.clone());
            self.collapse_all(&node.children);
        }
    }

    pub fn collapsed(&self) -> impl Iterator<Item = &PathBuf> {
        self.collapsed.iter()
    }

    pub fn expand_all(&mut self) {
        self.collapsed.clear();
    }

    pub fn reveal(&mut self, path: &Path) {
        for ancestor in path.ancestors().skip(1) {
            self.collapsed.remove(ancestor);
        }
    }
}
