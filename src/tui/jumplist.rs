use std::path::PathBuf;

use super::app::App;
use super::editor::{Editor, Place};
use super::pane::{Focus, RequestTab, ResponseTab};

const CAPACITY: usize = 100;
const UNSAVED: &str = "unsaved changes: :w saves, :q! discards";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Location {
    selected: Option<PathBuf>,
    editing: Option<PathBuf>,
    focus: Focus,
    request_tab: RequestTab,
    response_tab: ResponseTab,
    place: Place,
}

impl Location {
    fn same_buffer(&self, other: &Location) -> bool {
        let same_section = match (self.focus, other.focus) {
            (Focus::Request, Focus::Request) => self.request_tab == other.request_tab,
            (Focus::Response, Focus::Response) => self.response_tab == other.response_tab,
            _ => true,
        };
        self.selected == other.selected && self.editing == other.editing && same_section
    }

    fn same_line(&self, other: &Location) -> bool {
        self.same_buffer(other)
            && self.focus == other.focus
            && self.place.cursor.row == other.place.cursor.row
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Travel {
    Older,
    Newer,
}

#[derive(Debug, Default)]
pub struct JumpList {
    older: Vec<Location>,
    newer: Vec<Location>,
    settled: Option<Location>,
    chosen_in_explorer: bool,
    ctrl_i_is_distinct: bool,
}

impl JumpList {
    fn push(&mut self, location: Location) {
        self.newer.clear();
        self.older.retain(|entry| !entry.same_line(&location));
        self.older.push(location);
        if self.older.len() > CAPACITY {
            self.older.remove(0);
        }
    }

    pub fn settle_in_explorer(&mut self) {
        self.chosen_in_explorer = true;
    }

    pub fn saw_ctrl_i(&mut self) {
        self.ctrl_i_is_distinct = true;
    }

    pub fn tab_goes_forward(&self) -> bool {
        !self.ctrl_i_is_distinct && !self.newer.is_empty()
    }
}

impl App {
    fn location(&self) -> Location {
        let place = match (self.focus, &self.editor) {
            (Focus::Tree, _) => Place::default(),
            (Focus::Request, Some(editor)) => editor.place(),
            (focus, _) => self.reader(focus).editor.place(),
        };
        Location {
            selected: self.selected.clone(),
            editing: self
                .editor
                .as_ref()
                .map(|editor| editor.path().to_path_buf()),
            focus: self.focus,
            request_tab: self.request.tab,
            response_tab: self.response.tab,
            place,
        }
    }

    pub(super) fn ensure_settled(&mut self) {
        if self.jumps.settled.is_none() {
            self.jumps.settled = Some(self.location());
        }
    }

    pub(super) fn track_location(&mut self) {
        let in_editor = self.editor.as_mut().is_some_and(Editor::take_jumped);
        let in_reader = self.readers.borrow_mut().take_jumped();
        let chosen = std::mem::take(&mut self.jumps.chosen_in_explorer);
        if self.focus == Focus::Tree && !chosen {
            return;
        }
        let now = self.location();
        let last = self.jumps.settled.replace(now.clone());
        let Some(last) = last else {
            return;
        };
        let moved = (in_editor || in_reader) && last.place.cursor != now.place.cursor;
        if moved || !last.same_buffer(&now) {
            self.jumps.push(last);
        }
    }

    fn is_reachable(&self, location: &Location) -> bool {
        location
            .selected
            .as_ref()
            .is_none_or(|path| self.workspace.requests.contains_key(path))
            && location.editing.as_ref().is_none_or(|path| path.is_file())
    }

    fn would_lose_changes(&self, target: &Location) -> bool {
        let Some(editor) = self.editor.as_ref().filter(|editor| editor.is_modified()) else {
            return false;
        };
        let keeps_editor = target.editing.as_deref() == Some(editor.path());
        let beside_editor = target.focus == Focus::Response && target.selected == self.selected;
        !keeps_editor && !beside_editor
    }

    pub fn travel(&mut self, direction: Travel, count: usize) {
        let mut older = self.jumps.older.clone();
        let mut newer = self.jumps.newer.clone();
        let (from, to) = match direction {
            Travel::Older => (&mut older, &mut newer),
            Travel::Newer => (&mut newer, &mut older),
        };
        let start = self.location();
        let mut here = start.clone();
        let mut remaining = count.max(1);
        while remaining > 0 {
            let Some(next) = from.pop() else {
                break;
            };
            if !self.is_reachable(&next) || next.same_line(&here) {
                continue;
            }
            to.push(std::mem::replace(&mut here, next));
            remaining -= 1;
        }
        if here == start {
            return self.notify(match direction {
                Travel::Older => "no older position",
                Travel::Newer => "no newer position",
            });
        }
        if self.would_lose_changes(&here) {
            return self.fail(UNSAVED);
        }
        self.jumps.older = older;
        self.jumps.newer = newer;
        self.go_to(&here);
        self.jumps.settled = Some(self.location());
    }

    fn go_to(&mut self, target: &Location) {
        if let Some(path) = target
            .selected
            .as_ref()
            .filter(|path| self.selected.as_ref() != Some(path))
        {
            self.select(path);
        }
        match &target.editing {
            Some(path) => self.open_inline(path.clone()),
            None if !self.has_unsaved_changes() => self.editor = None,
            None => {}
        }
        self.request.tab = target.request_tab;
        self.response.tab = target.response_tab;
        match target.focus {
            Focus::Tree => return self.focus_explorer(),
            focus => self.focus_detail(focus),
        }
        match self.editor.as_mut() {
            Some(editor) if target.focus == Focus::Request => editor.go_to_place(target.place),
            _ => self.reader(target.focus).editor.go_to_place(target.place),
        }
    }
}
