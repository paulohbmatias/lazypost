use ratatui::crossterm::event::KeyEvent;

use super::is_window_key;
use crate::tui::app::App;
use crate::tui::editor::EditorMode;

impl App {
    pub(super) fn editor_key(&mut self, key: KeyEvent) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if editor.mode() == EditorMode::Insert && self.assist_key(&key) {
            return;
        }
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if editor.is_idle() && is_window_key(&key) {
            self.normal_key(&key);
            return;
        }
        let event = editor.handle(key, &mut self.clipboard);
        self.editor_event(event);
        self.follow_typing(&key);
    }
}
