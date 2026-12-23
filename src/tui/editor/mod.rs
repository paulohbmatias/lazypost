mod buffer;
mod command;
mod complete;
mod fold;
mod history;
mod hover;
mod insert;
mod jump;
mod macros;
mod marks;
mod motion;
mod normal;
mod object;
mod pointer;
mod register;
mod substitute;
#[cfg(test)]
mod tests;
mod view;
mod visual;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent};

pub use buffer::Pos;
pub use jump::Jump;
pub use register::{Host, Registers};
pub use view::{column_of, Layout, View};

use buffer::Buffer;
use command::ctrl;
use fold::Folds;
use history::{History, Snapshot};
use macros::Recording;
use marks::{Marks, PREVIOUS, SELECTION_END, SELECTION_START};
use motion::{Context, FindSpec};
use register::{Register, Step};

pub type Validator = Box<dyn Fn(&str) -> Result<(), String>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    Normal,
    Insert,
    Visual { line: bool },
}

impl EditorMode {
    pub fn label(self) -> &'static str {
        match self {
            EditorMode::Normal => "NORMAL",
            EditorMode::Insert => "INSERT",
            EditorMode::Visual { line: false } => "VISUAL",
            EditorMode::Visual { line: true } => "V-LINE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    None,
    Save,
    SaveAndClose,
    Close { force: bool },
    CommandLine,
    CommandLineOnSelection,
    Search { forward: bool },
    Leader,
    Message(String),
    Hover(String),
    Variable(String),
    Unhandled(Vec<KeyEvent>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub start: Pos,
    pub end: Pos,
    pub linewise: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Place {
    pub cursor: Pos,
    pub top: usize,
}

const FLASH_DURATION: Duration = Duration::from_millis(400);

pub struct Editor {
    path: PathBuf,
    buffer: Buffer,
    cursor: Pos,
    want_col: usize,
    mode: EditorMode,
    anchor: Pos,
    pending: Vec<KeyEvent>,
    register: Register,
    chosen_register: Option<char>,
    marks: Marks,
    macro_recording: Option<Recording>,
    playing: usize,
    failed: bool,
    notice: Option<String>,
    history: History,
    last_find: Option<FindSpec>,
    last_search: Option<(String, bool)>,
    saved_text: String,
    change_start: Option<Snapshot>,
    recording: Vec<KeyEvent>,
    last_change: Vec<KeyEvent>,
    replaying: bool,
    history_handled: bool,
    dot_eligible: bool,
    auto_indent_row: Option<usize>,
    view: View,
    folds: Folds,
    wrap: bool,
    read_only: bool,
    flash: Option<(Selection, Instant)>,
    jump: Option<Jump>,
    jumped: bool,
    validator: Validator,
    diagnostic: RefCell<Option<(String, Result<(), String>)>>,
}

impl Editor {
    pub fn new(path: &Path, text: &str, validator: Validator) -> Editor {
        let buffer = Buffer::from_text(text);
        Editor {
            path: path.to_path_buf(),
            saved_text: buffer.text(),
            buffer,
            cursor: Pos::default(),
            want_col: 0,
            mode: EditorMode::Normal,
            anchor: Pos::default(),
            pending: Vec::new(),
            register: Register::default(),
            chosen_register: None,
            marks: Marks::default(),
            macro_recording: None,
            playing: 0,
            failed: false,
            notice: None,
            history: History::default(),
            last_find: None,
            last_search: None,
            change_start: None,
            recording: Vec::new(),
            last_change: Vec::new(),
            replaying: false,
            history_handled: false,
            dot_eligible: false,
            auto_indent_row: None,
            view: View::default(),
            folds: Folds::default(),
            wrap: false,
            read_only: false,
            flash: None,
            jump: None,
            jumped: false,
            validator,
            diagnostic: RefCell::new(None),
        }
        .with_folds()
    }

    pub fn reader(text: &str) -> Editor {
        let mut editor = Editor::new(Path::new(""), text, Box::new(|_| Ok(())));
        editor.read_only = true;
        editor
    }

    fn with_folds(mut self) -> Editor {
        self.folds.refresh(&self.buffer);
        self
    }

    pub fn set_wrap(&mut self, wrap: bool) {
        self.wrap = wrap;
    }

    pub fn wraps(&self) -> bool {
        self.wrap
    }

    pub fn layout(&self) -> Layout<'_> {
        Layout {
            buffer: &self.buffer,
            folds: &self.folds,
            wrap: self.wrap.then(|| self.view.width().max(1)),
        }
    }

    pub fn set_position(&mut self, pos: Pos) {
        self.set_cursor(pos);
        self.normalize_cursor();
        self.view.scroll_into_view(&self.layout(), self.cursor);
    }

    pub fn is_on_last_line(&self) -> bool {
        self.cursor.row + 1 >= self.buffer.len()
    }

    pub fn go_to_last_line(&mut self) {
        let row = self.buffer.len().saturating_sub(1);
        self.set_position(Pos { row, col: 0 });
    }

    pub fn place(&self) -> Place {
        Place {
            cursor: self.cursor,
            top: self.view.top(),
        }
    }

    pub fn go_to_place(&mut self, place: Place) {
        self.set_cursor(place.cursor);
        self.folds.open_containing(self.cursor.row);
        self.view.set_top(place.top, &self.buffer);
        self.keep_cursor_visible();
    }

    pub fn take_jumped(&mut self) -> bool {
        std::mem::take(&mut self.jumped)
    }

    fn normalize_cursor(&mut self) {
        if self.folds.has_closed() {
            let row = self.folds.visible_row(self.cursor.row);
            if row != self.cursor.row {
                self.cursor = self.buffer.clamp(Pos::new(row, self.cursor.col), false);
            }
        }
    }

    fn keep_cursor_visible(&self) {
        self.view.scroll_into_view(&self.layout(), self.cursor);
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn lines(&self) -> &[String] {
        self.buffer.lines()
    }

    pub fn text(&self) -> String {
        self.buffer.text()
    }

    pub fn cursor(&self) -> Pos {
        self.cursor
    }

    pub fn mode(&self) -> EditorMode {
        self.mode
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn fit(&self, height: usize, width: usize) {
        self.view.resize(height, width);
        self.keep_cursor_visible();
    }

    pub fn is_idle(&self) -> bool {
        self.mode == EditorMode::Normal && self.pending.is_empty() && self.jump.is_none()
    }

    pub fn pending_keys(&self) -> String {
        if let Some(jump) = &self.jump {
            return format!("s{}", jump.query());
        }
        self.pending
            .iter()
            .filter_map(|key| match key.code {
                KeyCode::Char(' ') => Some('␣'),
                KeyCode::Char(c) => Some(c),
                _ => None,
            })
            .collect()
    }

    pub fn is_modified(&self) -> bool {
        self.buffer.text() != self.saved_text
    }

    pub fn mark_saved(&mut self) {
        self.saved_text = self.buffer.text();
    }

    pub fn reload(&mut self, text: &str) -> bool {
        if Buffer::from_text(text).text() == self.saved_text {
            return true;
        }
        if self.is_modified() {
            return false;
        }
        self.buffer.set_text(text);
        self.saved_text = self.buffer.text();
        self.cursor = self.buffer.clamp(self.cursor, false);
        self.folds.refresh(&self.buffer);
        self.normalize_cursor();
        true
    }

    pub fn diagnostic(&self) -> Result<(), String> {
        let text = self.buffer.text();
        let mut cache = self.diagnostic.borrow_mut();
        match cache.as_ref() {
            Some((cached, result)) if *cached == text => result.clone(),
            _ => {
                let result = (self.validator)(&text);
                *cache = Some((text, result.clone()));
                result
            }
        }
    }

    pub fn selection(&self) -> Option<Selection> {
        let EditorMode::Visual { line } = self.mode else {
            return None;
        };
        let (start, end) = if self.anchor <= self.cursor {
            (self.anchor, self.cursor)
        } else {
            (self.cursor, self.anchor)
        };
        Some(Selection {
            start,
            end,
            linewise: line,
        })
    }

    pub fn yanked(&self) -> Option<Selection> {
        self.flash
            .filter(|(_, since)| since.elapsed() < FLASH_DURATION)
            .map(|(selection, _)| selection)
    }

    pub fn flash_all(&mut self) {
        self.flash_yank(Selection {
            start: Pos::default(),
            end: Pos::new(self.buffer.last_row(), 0),
            linewise: true,
        });
    }

    fn flash_yank(&mut self, selection: Selection) {
        self.flash = Some((selection, Instant::now()));
    }

    pub fn search_query(&self) -> Option<&str> {
        self.last_search.as_ref().map(|(query, _)| query.as_str())
    }

    pub fn search(&mut self, query: &str, forward: bool) -> Event {
        self.last_search = Some((query.to_string(), forward));
        self.record(Step::Search {
            query: query.to_string(),
            forward,
        });
        match motion::search(&self.buffer, self.cursor, query, forward) {
            Some(pos) => {
                self.jumped = true;
                self.marks.set(PREVIOUS, self.cursor);
                self.set_cursor(pos);
                self.folds.open_containing(self.cursor.row);
                self.keep_cursor_visible();
                Event::None
            }
            None => {
                self.failed = true;
                Event::Message(format!("pattern not found: {query}"))
            }
        }
    }

    pub fn goto_line(&mut self, line: usize) {
        self.jumped = true;
        self.marks.set(PREVIOUS, self.cursor);
        let row = line.saturating_sub(1).min(self.buffer.last_row());
        self.set_cursor(Pos::new(row, self.buffer.first_non_blank(row)));
        self.folds.open_containing(self.cursor.row);
        self.keep_cursor_visible();
    }

    pub fn paste_text(&mut self, text: &str) {
        if self.read_only {
            return;
        }
        self.jump = None;
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let starting = self.is_idle();
        if starting {
            self.change_start = Some(self.snapshot());
            self.dot_eligible = false;
        }
        let at = if self.mode == EditorMode::Insert {
            self.cursor
        } else {
            self.buffer.clamp(self.cursor, true)
        };
        self.cursor = self.buffer.insert(at, &text);
        if self.mode != EditorMode::Insert {
            self.cursor = self.buffer.clamp(
                Pos::new(self.cursor.row, self.cursor.col.saturating_sub(1)),
                false,
            );
        }
        self.want_col = self.cursor.col;
        if starting {
            self.finish_change();
        }
        self.folds.refresh(&self.buffer);
        self.keep_cursor_visible();
    }

    pub fn handle(&mut self, key: KeyEvent, host: &mut dyn Host) -> Event {
        self.flash = None;
        if ctrl(&key) && key.code == KeyCode::Char('s') {
            self.jump = None;
        }
        if self.read_only && ctrl(&key) && key.code == KeyCode::Char('s') {
            return Event::Unhandled(vec![key]);
        }
        if ctrl(&key) && key.code == KeyCode::Char('s') {
            self.pending.clear();
            match self.mode {
                EditorMode::Insert => self.leave_insert(),
                EditorMode::Visual { .. } => self.mode = EditorMode::Normal,
                EditorMode::Normal => {}
            }
            self.finish_change();
            return Event::Save;
        }
        if self.is_idle() {
            self.change_start = Some(self.snapshot());
            self.recording.clear();
            self.dot_eligible = true;
            self.history_handled = false;
        }
        self.recording.push(key);
        self.record(Step::Key(key));
        let from = self.cursor;
        let had_jumped = std::mem::take(&mut self.jumped);
        if let Some(selection) = self.selection() {
            self.marks.set(SELECTION_START, selection.start);
            self.marks.set(SELECTION_END, selection.end);
        }
        let event = match self.mode {
            _ if self.jump.is_some() => self.jump_key(key, host),
            EditorMode::Normal => self.normal_key(key, host),
            EditorMode::Insert => self.insert_key(key),
            EditorMode::Visual { line } => {
                self.dot_eligible = false;
                self.visual_key(key, line, host)
            }
        };
        if self.is_idle() {
            self.finish_change();
        }
        if !self.read_only {
            self.folds.refresh(&self.buffer);
        }
        if self.jumped {
            self.marks.set(PREVIOUS, from);
        }
        self.jumped |= had_jumped;
        self.normalize_cursor();
        self.keep_cursor_visible();
        match (event, self.notice.take()) {
            (Event::None, Some(notice)) => Event::Message(notice),
            (event, _) => event,
        }
    }

    pub fn describe_marks(&self) -> Vec<String> {
        self.marks
            .iter()
            .map(|(name, pos)| {
                format!(
                    "{name}  {}:{}  {}",
                    pos.row + 1,
                    pos.col + 1,
                    self.buffer.line(pos.row).trim()
                )
            })
            .collect()
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            buffer: self.buffer.clone(),
            cursor: self.cursor,
        }
    }

    fn restore(&mut self, snapshot: Snapshot) {
        self.buffer = snapshot.buffer;
        self.set_cursor(snapshot.cursor);
    }

    fn finish_change(&mut self) {
        let Some(start) = self.change_start.take() else {
            return;
        };
        self.marks.follow(start.buffer.lines(), self.buffer.lines());
        if std::mem::take(&mut self.history_handled) {
            return;
        }
        if start.buffer != self.buffer {
            self.history.record(start);
            if self.dot_eligible && !self.replaying {
                self.last_change = std::mem::take(&mut self.recording);
            }
        }
    }

    fn set_cursor(&mut self, pos: Pos) {
        self.cursor = self.buffer.clamp(pos, self.mode == EditorMode::Insert);
        self.want_col = self.cursor.col;
    }

    fn context(&self, count: usize, explicit_count: bool) -> Context<'_> {
        Context {
            buffer: &self.buffer,
            cursor: self.cursor,
            want_col: self.want_col,
            count: count.max(1),
            explicit_count,
            last_find: self.last_find,
            search: self
                .last_search
                .as_ref()
                .map(|(query, forward)| (query.as_str(), *forward)),
            view_top: self.view.top(),
            view_height: self.view.height(),
            folds: &self.folds,
            wrap: self.wrap.then(|| self.view.width().max(1)),
            marks: &self.marks,
        }
    }
}
