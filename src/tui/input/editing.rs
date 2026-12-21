use ratatui::crossterm::event::KeyEvent;

use super::is_window_key;
use crate::tui::app::App;

impl App {
    pub(super) fn editor_key(&mut self, key: KeyEvent) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if editor.is_idle() && is_window_key(&key) {
            self.normal_key(&key);
            return;
        }
        let event = editor.handle(key, &mut self.clipboard);
        self.editor_event(event);
    }
}
