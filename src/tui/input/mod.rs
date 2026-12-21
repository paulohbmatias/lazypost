mod editing;
pub mod keymap;
mod line;
mod modes;
mod normal;
mod overlay;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

pub use line::{LineEvent, LineInput};

use super::app::App;
use super::mode::Mode;

const PASTE_BURST: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorShape {
    Default,
    Block,
    Bar,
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
    pub fn handle_keys(&mut self, keys: Vec<KeyEvent>) {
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
        if inserting && keys.len() >= PASTE_BURST {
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
        match self.mode {
            Mode::Command | Mode::Search | Mode::Prompt(_) => self.line.insert_str(text),
            Mode::Normal if self.editor_has_focus() => self.editor_paste(text),
            Mode::Normal if self.overlay.is_none() => self.import_text(text),
            Mode::Normal => {}
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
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
                if self.editor_has_focus() {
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
