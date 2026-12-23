mod editing;
pub mod keymap;
mod line;
mod modes;
mod mouse;
mod normal;
mod overlay;

use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

pub use line::{LineEvent, LineInput};
pub use mouse::{Click, Drag};

use super::app::App;
use super::mode::Mode;

const PASTE_BURST: usize = 3;
const FASTEST_TYPING: Duration = Duration::from_millis(25);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorShape {
    Default,
    Block,
    Bar,
}

pub fn is_window_key(key: &KeyEvent) -> bool {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    matches!(key.code, KeyCode::Tab | KeyCode::BackTab)
        || (ctrl && matches!(key.code, KeyCode::Char('h' | 'j' | 'k' | 'l' | 'o' | 'i')))
}

fn is_faster_than_typing(keys: usize, span: Duration) -> bool {
    keys >= PASTE_BURST && span < FASTEST_TYPING * keys as u32
}

fn burst_text(keys: &[KeyEvent]) -> Option<String> {
    keys.iter()
        .map(|key| {
            let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
            let alt = key.modifiers.contains(KeyModifiers::ALT);
            match key.code {
                KeyCode::Char(c) if ctrl == alt => Some(c),
                KeyCode::Enter => Some('\n'),
                KeyCode::Tab => Some('\t'),
                _ => None,
            }
        })
        .collect()
}

impl App {
    pub fn handle_keys(&mut self, keys: Vec<KeyEvent>, span: Duration) {
        let keys: Vec<KeyEvent> = keys
            .into_iter()
            .filter(|key| key.kind != KeyEventKind::Release)
            .collect();
        let inserting = self.mode == Mode::Normal
            && self.editor_has_focus()
            && self
                .editor
                .as_ref()
                .is_some_and(|e| e.mode() == crate::tui::editor::EditorMode::Insert);
        if inserting && is_faster_than_typing(keys.len(), span) {
            if let Some(text) = burst_text(&keys).filter(|text| text.contains('\n')) {
                return self.handle_paste(&text);
            }
        }
        for key in keys {
            self.handle_key(key);
        }
    }

    pub fn cursor_shape(&self) -> CursorShape {
        match self.editor_mode() {
            Some(crate::tui::editor::EditorMode::Insert) if self.mode == Mode::Normal => {
                CursorShape::Bar
            }
            Some(_) => CursorShape::Block,
            None => CursorShape::Default,
        }
    }

    pub fn handle_paste(&mut self, text: &str) {
        self.ensure_settled();
        self.assist.close();
        match self.mode {
            Mode::Command | Mode::Search | Mode::Prompt(_) => self.line.insert_str(text),
            Mode::Normal if self.editor_has_focus() => self.editor_paste(text),
            Mode::Normal if self.overlay.is_none() => self.import_text(text),
            Mode::Normal => {}
        }
        self.track_location();
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        if key.code == KeyCode::Char('i') && key.modifiers == KeyModifiers::CONTROL {
            self.jumps.saw_ctrl_i();
        }
        self.ensure_settled();
        self.dispatch_key(key);
        self.drop_stale_suggestions();
        self.track_location();
    }

    fn dispatch_key(&mut self, key: KeyEvent) {
        match self.mode.clone() {
            Mode::Command => self.command_key(&key),
            Mode::Search => self.search_key(&key),
            Mode::Prompt(prompt) => self.prompt_key(prompt, &key),
            Mode::Normal if self.overlay.is_some() => self.overlay_key(&key),
            Mode::Normal => {
                if self
                    .notice
                    .as_ref()
                    .is_some_and(|n| n.level == super::mode::NoticeLevel::Info)
                {
                    self.notice = None;
                }
                let interrupts = key.code == KeyCode::Char('c')
                    && key.modifiers == KeyModifiers::CONTROL
                    && !self.running.is_empty();
                if interrupts {
                    self.cancel_current();
                } else if self.editor_has_focus() {
                    self.editor_key(key);
                } else if self.reader_has_focus() {
                    self.reader_key(key);
                } else {
                    self.normal_key(&key);
                }
            }
        }
    }
}
