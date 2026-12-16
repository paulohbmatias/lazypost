use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::LineEvent;
use crate::tui::app::App;
use crate::tui::mode::{Mode, Prompt};

impl App {
    pub(super) fn command_key(&mut self, key: &KeyEvent) {
        match self.line.handle(key) {
            LineEvent::Submit(text) => {
                self.mode = Mode::Normal;
                self.execute_command(&text);
            }
            LineEvent::Cancel => self.mode = Mode::Normal,
            LineEvent::Changed | LineEvent::Ignored => {}
        }
    }

    pub(super) fn search_key(&mut self, key: &KeyEvent) {
        match self.line.handle(key) {
            LineEvent::Submit(text) => {
                self.mode = Mode::Normal;
                self.search.query = text;
                if !self.search.query.is_empty() {
                    self.search_jump(true, 1, true);
                }
            }
            LineEvent::Cancel => {
                self.mode = Mode::Normal;
                self.search.query = std::mem::take(&mut self.search.backup);
            }
            LineEvent::Changed => self.search.query = self.line.text().to_string(),
            LineEvent::Ignored => {}
        }
    }

    pub(super) fn prompt_key(&mut self, prompt: Prompt, key: &KeyEvent) {
        match prompt {
            Prompt::ConfirmDelete(path) => {
                self.mode = Mode::Normal;
                if matches!(key.code, KeyCode::Char('y') | KeyCode::Char('Y')) {
                    self.delete_request(&path);
                }
            }
            Prompt::NewRequest => match self.line.handle(key) {
                LineEvent::Submit(text) => {
                    self.mode = Mode::Normal;
                    self.create_request(&text);
                }
                LineEvent::Cancel => self.mode = Mode::Normal,
                LineEvent::Changed | LineEvent::Ignored => {}
            },
        }
    }
}
