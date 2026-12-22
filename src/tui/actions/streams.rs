use std::path::{Path, PathBuf};

use crate::http::{HttpResponse, RunOutput};
use crate::tui::app::App;
use crate::tui::mode::{Mode, Prompt};
use crate::tui::pane::ResponseTab;
use crate::workspace::Protocol;

const NOT_CONNECTED: &str = "no open stream: run a WebSocket or gRPC request first";

impl App {
    pub fn is_live(&self, path: &Path) -> bool {
        self.running
            .get(path)
            .is_some_and(|running| running.is_live())
    }

    pub(in crate::tui) fn show_live(&mut self, path: PathBuf, response: HttpResponse) {
        let Some(running) = self.running.get_mut(&path) else {
            return;
        };
        if running.mark_live() && self.selected.as_ref() == Some(&path) {
            self.response.viewport.reset();
            self.response.tab = ResponseTab::Body;
        }
        let output = RunOutput {
            response: Some(response),
            ..RunOutput::default()
        };
        self.results.insert(path, output);
    }

    pub fn prompt_message(&mut self, path: PathBuf) {
        let takes_messages = self
            .results
            .get(&path)
            .and_then(|output| output.response.as_ref())
            .is_some_and(|response| Protocol::of(&response.url) != Protocol::Http);
        if takes_messages {
            self.enter_line_mode(Mode::Prompt(Prompt::Message(path)), "");
        } else {
            self.notify("receiving, <C-c> stops it");
        }
    }

    pub(in crate::tui) fn answer_message(&mut self, path: PathBuf, text: &str) {
        self.send_to(&path, text);
        if self.is_live(&path) {
            self.prompt_message(path);
        }
    }

    pub fn send_message(&mut self, text: &str) {
        match self.current_request() {
            Some(path) if text.is_empty() && self.is_live(&path) => self.prompt_message(path),
            Some(path) => self.send_to(&path, text),
            None => self.notify(NOT_CONNECTED),
        }
    }

    fn send_to(&mut self, path: &Path, text: &str) {
        let vars = self.vars_for(Some(path));
        let mut missing = Vec::new();
        let text = vars.interpolate(text, &mut missing);
        match self.running.get(path).filter(|running| running.is_live()) {
            Some(running) if missing.is_empty() => running.send(text),
            Some(_) => self.fail(format!("missing vars: {}", missing.join(", "))),
            None => self.notify(NOT_CONNECTED),
        }
    }

    pub fn finish_sending(&mut self) {
        let running = self
            .current_request()
            .and_then(|path| self.running.get(&path))
            .filter(|running| running.is_live());
        match running {
            Some(running) => running.finish_sending(),
            None => self.notify(NOT_CONNECTED),
        }
    }
}
