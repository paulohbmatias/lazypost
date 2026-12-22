use std::path::PathBuf;

use crate::tui::app::App;
use crate::workspace::{write_private, COOKIES_FILE, STATE_DIR};

impl App {
    fn cookies_path(&self) -> PathBuf {
        self.workspace.root.join(STATE_DIR).join(COOKIES_FILE)
    }

    pub fn edit_cookies(&mut self) {
        self.save_cookies();
        self.open_inline(self.cookies_path());
        if self.worker.session().cookies.len() == 0 {
            self.notify("no cookies yet: write a host with a list of name=value; Path=/");
        }
    }

    pub fn save_cookies(&mut self) {
        let path = self.cookies_path();
        let text = self.worker.session().cookies.to_yaml();
        let written = std::fs::read_to_string(&path).unwrap_or_default();
        if written == text {
            return;
        }
        if let Err(error) = write_private(&path, &text) {
            self.fail(format!("could not save the cookies: {error}"));
        }
    }

    pub fn apply_edited_cookies(&mut self, text: &str) -> Result<(), String> {
        self.worker.session().cookies.load_yaml(text)
    }
}
