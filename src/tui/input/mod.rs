mod batch;
mod editing;
mod held;
pub mod keymap;
mod line;
mod modes;
mod mouse;
mod normal;
mod overlay;
mod paste;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub use batch::{Batch, EventSource, TerminalEvents};
pub use line::{LineEvent, LineInput};
pub use mouse::{Click, Drag};

use super::app::App;
use super::mode::Mode;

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

impl App {
    pub fn cursor_shape(&self) -> CursorShape {
        match self.editor_mode() {
            Some(crate::tui::editor::EditorMode::Insert) if self.mode == Mode::Normal => {
                CursorShape::Bar
            }
            Some(_) => CursorShape::Block,
            None => CursorShape::Default,
        }
    }

    pub fn help_key(&self) -> &'static str {
        if self.editor_has_focus() || self.reader_has_focus() {
            "space ?"
        } else {
            "?"
        }
    }

    fn handle_key(&mut self, key: KeyEvent) {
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
