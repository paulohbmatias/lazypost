use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ratatui::text::Line;

use super::clipboard::Clipboard;
use super::editor::Editor;
use super::hits::Hits;
use super::input::{Click, Drag, LineInput};
use super::jumplist::JumpList;
use super::mode::{KeyState, Mode, Notice, NoticeLevel, Overlay, SearchState};
use super::pane::{Focus, Pane, RequestTab, ResponseTab};
use super::render::layout::Sizes;
use super::runner::Runner;
use super::tree::{Row, TreeState};
use super::worker::Worker;
use crate::http::{Cancel, Job, RunOutput};
use crate::vars::{VarMap, Vars};
use crate::workspace::{fingerprint, SavedResponses, State, Workspace};

const SCAN_INTERVAL: Duration = Duration::from_millis(1000);
const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub struct PreviewCache {
    pub path: PathBuf,
    pub generation: u64,
    pub lines: Vec<Line<'static>>,
}

pub struct App {
    pub workspace: Workspace,
    pub state: State,
    pub focus: Focus,
    pub detail_focus: Focus,
    pub show_explorer: bool,
    pub mode: Mode,
    pub overlay: Option<Overlay>,
    pub line: LineInput,
    pub tree: TreeState,
    pub selected: Option<PathBuf>,
    pub request: Pane<RequestTab>,
    pub response: Pane<ResponseTab>,
    pub wrap: bool,
    pub results: HashMap<PathBuf, RunOutput>,
    pub running: HashMap<PathBuf, Cancel>,
    pub runner: Option<Runner>,
    pub keys: KeyState,
    pub search: SearchState,
    pub notice: Option<Notice>,
    pub generation: u64,
    pub preview: RefCell<Option<PreviewCache>>,
    pub ticks: usize,
    pub pending_edit: Option<PathBuf>,
    pub editor: Option<Editor>,
    pub readers: RefCell<crate::tui::reader::Readers>,
    pub should_quit: bool,
    pub(super) worker: Worker,
    pub(super) clipboard: Clipboard,
    fingerprint: u64,
    last_scan: Instant,
    pub settings_path: Option<PathBuf>,
    pub theme_before_preview: Option<&'static str>,
    pub tabs: Vec<PathBuf>,
    pub saved: SavedResponses,
    pub session_written: Option<String>,
    pub jumps: JumpList,
    pub hits: Hits,
    pub sizes: Sizes,
    pub mouse: bool,
    pub(super) dragging: Option<Drag>,
    pub(super) last_click: Option<Click>,
}

impl App {
    pub fn new(root: &Path) -> App {
        let workspace = Workspace::load(root);
        let mut state = State::load(&workspace.root);
        state.env = workspace.initial_env(&state);
        let mut app = App {
            fingerprint: fingerprint(&workspace.root),
            worker: Worker::new(&workspace.root),
            workspace,
            state,
            focus: Focus::Tree,
            detail_focus: Focus::Request,
            show_explorer: true,
            mode: Mode::Normal,
            overlay: None,
            line: LineInput::default(),
            tree: TreeState::default(),
            selected: None,
            request: Pane::new(RequestTab::Overview),
            response: Pane::new(ResponseTab::Body),
            wrap: false,
            results: HashMap::new(),
            running: HashMap::new(),
            runner: None,
            keys: KeyState::default(),
            search: SearchState::default(),
            notice: None,
            generation: 0,
            preview: RefCell::new(None),
            ticks: 0,
            pending_edit: None,
            editor: None,
            readers: RefCell::default(),
            should_quit: false,
            clipboard: Clipboard::default(),
            last_scan: Instant::now(),
            settings_path: crate::settings::default_path(),
            theme_before_preview: None,
            tabs: Vec::new(),
            saved: SavedResponses::default(),
            session_written: None,
            jumps: JumpList::default(),
            hits: Hits::default(),
            sizes: Sizes::default(),
            mouse: true,
            dragging: None,
            last_click: None,
        };
        if let Some(first) = app.rows().iter().position(|row| !row.is_dir) {
            app.tree.cursor = first;
        }
        app.restore_session();
        app.sync_selection();
        app.report_workspace_errors();
        app
    }

    pub fn rows(&self) -> Vec<Row> {
        self.tree.rows(&self.workspace.nodes)
    }

    pub fn cursor_row(&self) -> Option<Row> {
        self.rows().into_iter().nth(self.tree.cursor)
    }

    pub fn current_request(&self) -> Option<PathBuf> {
        if self.focus == Focus::Tree {
            if let Some(row) = self.cursor_row().filter(|row| !row.is_dir) {
                return Some(row.path);
            }
        }
        self.selected.clone()
    }

    pub fn sync_selection(&mut self) {
        let Some(row) = self.cursor_row() else {
            return;
        };
        if !row.is_dir && self.selected.as_ref() != Some(&row.path) {
            self.release_editor_for(&row.path);
            self.selected = Some(row.path);
            self.request.viewport.reset();
            self.response.viewport.reset();
        }
    }

    pub fn select(&mut self, path: &Path) {
        self.tree.reveal(path);
        if let Some(index) = self.rows().iter().position(|row| row.path == path) {
            self.tree.cursor = index;
        }
        self.sync_selection();
    }

    pub fn env_name(&self) -> Option<&str> {
        self.state.env.as_deref()
    }

    pub fn base_layers(&self) -> Vec<(String, VarMap)> {
        self.workspace.base_layers(self.env_name())
    }

    pub fn job(&self, path: &Path) -> Job {
        Job::new(&self.workspace, path, self.env_name())
    }

    pub fn vars_for(&self, path: Option<&Path>) -> Vars {
        match path {
            Some(path) => self.job(path).vars(&self.state.vars),
            None => {
                let mut layers = self.base_layers();
                layers.push((
                    crate::vars::RUNTIME_LAYER.to_string(),
                    self.state.vars.clone(),
                ));
                Vars::new(layers)
            }
        }
    }

    pub fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice::new(text.into(), NoticeLevel::Info));
    }

    pub fn fail(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice::new(text.into(), NoticeLevel::Error));
    }

    pub fn spinner(&self) -> &'static str {
        SPINNER[self.ticks % SPINNER.len()]
    }

    pub fn save_state(&mut self) {
        if let Err(error) = self.state.save(&self.workspace.root) {
            self.fail(format!("could not save state: {error}"));
        }
        self.invalidate();
    }

    pub fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        if self.notice.as_ref().is_some_and(Notice::is_expired) {
            self.notice = None;
        }
        if self.last_scan.elapsed() >= SCAN_INTERVAL {
            self.last_scan = Instant::now();
            self.save_session();
            if fingerprint(&self.workspace.root) != self.fingerprint {
                self.reload(false);
            }
        }
    }

    pub fn reload(&mut self, manual: bool) {
        let cursor_path = self.cursor_row().map(|row| row.path);
        self.workspace = Workspace::load(&self.workspace.root);
        self.fingerprint = fingerprint(&self.workspace.root);
        if self
            .env_name()
            .is_some_and(|name| self.workspace.environment(name).is_none())
        {
            self.state.env = None;
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|p| !self.workspace.requests.contains_key(p))
        {
            self.selected = None;
        }
        let requests = &self.workspace.requests;
        self.tabs.retain(|path| requests.contains_key(path));
        let rows = self.rows();
        match cursor_path.and_then(|path| rows.iter().position(|row| row.path == path)) {
            Some(index) => self.tree.cursor = index,
            None => self.tree.move_to(self.tree.cursor, rows.len()),
        }
        self.sync_selection();
        self.sync_editor_with_disk();
        self.invalidate();
        if !self.report_workspace_errors() && manual {
            self.notify(format!("reloaded {} requests", self.workspace.order.len()));
        }
    }

    fn report_workspace_errors(&mut self) -> bool {
        let error = self.workspace.config_error.clone().or_else(|| {
            self.workspace
                .environments
                .iter()
                .find_map(|env| env.error.clone())
        });
        match error {
            Some(error) => {
                self.fail(error);
                true
            }
            None => false,
        }
    }
}
