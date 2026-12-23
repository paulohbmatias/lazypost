mod editing;
pub mod keymap;
mod line;
mod modes;
mod mouse;
mod normal;
mod overlay;
mod paste;

use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

pub use line::{LineEvent, LineInput};
pub use mouse::{Click, Drag};
pub use paste::Flood;

use super::app::App;
use super::mode::{Mode, Prompt};

const SHORTEST_IMPORT: usize = 8;
const ALT_GR: KeyModifiers = KeyModifiers::CONTROL.union(KeyModifiers::ALT);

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

fn without_alt_gr(mut key: KeyEvent) -> KeyEvent {
    let is_symbol = matches!(key.code, KeyCode::Char(c) if !c.is_ascii_alphanumeric());
    if is_symbol && key.modifiers.contains(ALT_GR) {
        key.modifiers.remove(ALT_GR);
    }
    key
}

impl App {
    pub fn handle_keys(&mut self, keys: Vec<KeyEvent>, span: Duration) {
        let keys: Vec<KeyEvent> = keys
            .into_iter()
            .filter(|key| key.kind != KeyEventKind::Release)
            .map(without_alt_gr)
            .collect();
        let flood = Flood::of(&keys);
        let pasted = paste::text_of(&keys)
            .filter(|text| flood.could_be_a_paste() && self.takes_as_paste(text))
            .filter(|text| flood.is_faster_than_typing(span) || self.clipboard.holds(text));
        if let Some(text) = pasted {
            return self.handle_paste(&text);
        }
        for key in keys {
            self.handle_key(key);
        }
    }

    fn takes_as_paste(&self, text: &str) -> bool {
        let is_writing = match &self.mode {
            Mode::Command | Mode::Search => true,
            Mode::Prompt(prompt) => !matches!(prompt, Prompt::ConfirmDelete(_)),
            Mode::Normal => self.is_inserting(),
        };
        if is_writing {
            text.contains('\n')
        } else {
            self.overlay.is_none() && text.chars().count() >= SHORTEST_IMPORT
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
