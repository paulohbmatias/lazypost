use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::LineEvent;
use crate::tui::app::App;
use crate::tui::mode::{Mode, Prompt};

impl App {
    pub(super) fn command_key(&mut self, key: &KeyEvent) {
        if self.assist_key(key) {
            return;
        }
        match self.line.handle(key) {
            LineEvent::Submit(text) => {
                self.mode = Mode::Normal;
                self.execute_command(&text);
            }
            LineEvent::Cancel => self.mode = Mode::Normal,
            LineEvent::Changed | LineEvent::Ignored => self.follow_typing(key),
        }
    }

    pub(super) fn search_key(&mut self, key: &KeyEvent) {
        match self.line.handle(key) {
            LineEvent::Submit(text) => {
                self.mode = Mode::Normal;
                self.search.query = text;
                if let Some(forward) = self.search.editor_forward.take() {
                    if !self.search.query.is_empty() {
                        let query = self.search.query.clone();
                        self.editor_search(&query, forward);
                    }
                } else if !self.search.query.is_empty() {
                    self.search_jump(true, 1, true);
                }
            }
            LineEvent::Cancel => {
                self.mode = Mode::Normal;
                self.search.editor_forward = None;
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
            _ if self.assist_key(key) => {}
            prompt => match self.line.handle(key) {
                LineEvent::Submit(text) => {
                    self.mode = Mode::Normal;
                    self.answer_prompt(prompt, &text);
                }
                LineEvent::Cancel => self.mode = Mode::Normal,
                LineEvent::Changed | LineEvent::Ignored => self.follow_typing(key),
            },
        }
    }

    fn answer_prompt(&mut self, prompt: Prompt, text: &str) {
        match prompt {
            Prompt::NewRequest => self.create_request(text),
            Prompt::NewFolder => self.create_folder(text),
            Prompt::Rename(path) => self.rename(&path, text),
            Prompt::Move(path) => self.move_file(&path, text),
            Prompt::SaveResponse => self.save_command(text),
            Prompt::Message(path) => self.answer_message(path, text),
            Prompt::ConfirmDelete(path) => self.delete_request(&path),
        }
    }
}
