use crate::tui::app::App;
use crate::tui::pane::{Focus, Motion};

impl App {
    pub fn move_cursor(&mut self, motion: Motion, count: usize) {
        if self.focus == Focus::Tree {
            self.move_tree(motion, count);
            return;
        }
        let len = self.content(self.focus).len();
        let wrap = self.wrap;
        let viewport = match self.focus {
            Focus::Response => &mut self.response.viewport,
            _ => &mut self.request.viewport,
        };
        viewport.apply(motion, count, len, wrap);
    }

    fn move_tree(&mut self, motion: Motion, count: usize) {
        let len = self.rows().len();
        let page = self.tree.page();
        let delta = count as isize;
        match motion {
            Motion::Down => self.tree.move_by(delta, len),
            Motion::Up => self.tree.move_by(-delta, len),
            Motion::HalfDown => self.tree.move_by((page / 2) as isize * delta, len),
            Motion::HalfUp => self.tree.move_by(-((page / 2) as isize) * delta, len),
            Motion::PageDown => self.tree.move_by(page as isize * delta, len),
            Motion::PageUp => self.tree.move_by(-(page as isize) * delta, len),
            Motion::Top => self.tree.move_to(0, len),
            Motion::Bottom => self.tree.move_to(len.saturating_sub(1), len),
            Motion::Left | Motion::Right | Motion::LineStart => {}
        }
        self.sync_selection();
    }

    pub fn cycle_focus(&mut self, step: isize) {
        let mut order = Vec::new();
        if self.show_explorer {
            order.push(Focus::Tree);
        }
        order.extend([Focus::Request, Focus::Response]);
        let index = order.iter().position(|f| *f == self.focus).unwrap_or(0) as isize;
        let next = order[(index + step).rem_euclid(order.len() as isize) as usize];
        self.set_focus(next);
    }

    pub fn focus_explorer(&mut self) {
        if self.show_explorer {
            self.set_focus(Focus::Tree);
        }
    }

    pub fn focus_detail(&mut self, focus: Focus) {
        self.set_focus(focus);
    }

    fn set_focus(&mut self, focus: Focus) {
        if focus != Focus::Tree {
            self.detail_focus = focus;
        }
        self.focus = focus;
    }

    pub fn activate(&mut self) {
        match self.cursor_row() {
            Some(row) if row.is_dir => self.tree.toggle(&row.path),
            Some(row) => self.run_path(row.path),
            None => {}
        }
    }

    pub fn expand(&mut self) {
        match self.cursor_row() {
            Some(row) if row.is_dir && !row.expanded => self.tree.set_collapsed(&row.path, false),
            Some(row) if row.is_dir => self.move_tree(Motion::Down, 1),
            Some(row) => {
                self.pin(&row.path);
                self.focus_detail(Focus::Request);
            }
            None => {}
        }
    }

    pub fn collapse(&mut self) {
        let Some(row) = self.cursor_row() else {
            return;
        };
        if row.is_dir && row.expanded {
            self.tree.set_collapsed(&row.path, true);
            return;
        }
        let rows = self.rows();
        if let Some(parent) = row.path.parent() {
            if let Some(index) = rows.iter().position(|r| r.path == parent) {
                self.tree.cursor = index;
            }
        }
    }

    pub fn fold(&mut self, collapse: Option<bool>) {
        let Some(row) = self.cursor_row() else {
            return;
        };
        let folder = if row.is_dir {
            row.path
        } else {
            match row.path.parent() {
                Some(parent) if parent != self.workspace.root => parent.to_path_buf(),
                _ => return,
            }
        };
        match collapse {
            Some(collapsed) => self.tree.set_collapsed(&folder, collapsed),
            None => self.tree.toggle(&folder),
        }
        if let Some(index) = self.rows().iter().position(|r| r.path == folder) {
            self.tree.cursor = index;
        }
    }

    pub fn fold_all(&mut self, collapse: bool) {
        if collapse {
            self.tree.collapse_all(&self.workspace.nodes);
        } else {
            self.tree.expand_all();
        }
        let len = self.rows().len();
        self.tree.move_to(self.tree.cursor, len);
    }

    pub fn cycle_tab(&mut self, step: isize) {
        match self.detail_focus {
            Focus::Response => self.response.cycle_tab(step),
            _ => self.request.cycle_tab(step),
        }
    }

    pub fn toggle_wrap(&mut self) {
        self.wrap = !self.wrap;
        self.notify(if self.wrap { "wrap on" } else { "wrap off" });
    }

    pub fn toggle_explorer(&mut self) {
        self.show_explorer = !self.show_explorer;
        if !self.show_explorer && self.focus == Focus::Tree {
            self.focus = self.detail_focus;
        }
    }
}
