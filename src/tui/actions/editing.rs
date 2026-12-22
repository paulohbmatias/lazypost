use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::tui::app::App;
use crate::tui::editor::{Editor, EditorMode, Event, Host};
use crate::tui::mode::{Mode, Overlay};
use crate::tui::pane::{Focus, RequestTab};
use crate::tui::reader::ValueView;
use crate::workspace::FileKind;

const UNSAVED: &str = "unsaved changes: :w saves, :q! discards";

impl App {
    pub fn editor_has_focus(&self) -> bool {
        self.editor.is_some()
            && self.focus == Focus::Request
            && self.overlay.is_none()
            && self.keys.pending.is_none()
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.editor.as_ref().is_some_and(Editor::is_modified)
    }

    pub fn edit_inline_current(&mut self) {
        match self.current_request() {
            Some(path) => self.open_inline(path),
            None => self.notify("no request selected"),
        }
    }

    pub fn open_inline(&mut self, path: PathBuf) {
        if let Some(editor) = &self.editor {
            if editor.path() != path && editor.is_modified() {
                let relative = self.workspace.relative(editor.path());
                return self.fail(format!("{relative} has {UNSAVED}"));
            }
        }
        if self
            .editor
            .as_ref()
            .is_none_or(|editor| editor.path() != path)
        {
            let text = match fs::read_to_string(&path) {
                Ok(text) => text,
                Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
                Err(error) => {
                    return self.fail(format!("{}: {error}", self.workspace.relative(&path)))
                }
            };
            let kind = FileKind::of(&self.workspace.root, &path);
            if self.workspace.requests.contains_key(&path) {
                self.editor = None;
                self.select(&path);
                self.pin(&path);
            }
            self.editor = Some(Editor::new(
                &path,
                &text,
                Box::new(move |text| kind.validate(text)),
            ));
        }
        self.request.tab = RequestTab::Source;
        self.focus = Focus::Request;
        self.detail_focus = Focus::Request;
    }

    pub fn editor_paste(&mut self, text: &str) {
        if let Some(editor) = self.editor.as_mut() {
            editor.paste_text(text);
        }
    }

    pub fn editor_event(&mut self, event: Event) {
        match event {
            Event::None => {}
            Event::Save => {
                self.save_editor();
            }
            Event::SaveAndClose => {
                if self.save_editor() {
                    self.close_editor(true);
                }
            }
            Event::Close { force } => self.close_editor(force),
            Event::CommandLine => self.enter_line_mode(Mode::Command, ""),
            Event::CommandLineOnSelection => self.enter_line_mode(Mode::Command, "'<,'>"),
            Event::Search { forward } => {
                self.search.backup = self.search.query.clone();
                self.search.editor_forward = Some(forward);
                self.enter_line_mode(Mode::Search, "");
            }
            Event::Leader => self.keys.pending = Some(' '),
            Event::Message(text) => self.notify(text),
            Event::Hover(text) => self.open_value(text),
            Event::Variable(name) => self.open_variable(&name),
            Event::Unhandled(keys) => {
                for key in &keys {
                    self.normal_key(key);
                }
            }
        }
    }

    pub fn editor_search(&mut self, query: &str, forward: bool) {
        if !self.editor_has_focus() && self.reader_has_focus() {
            return self.reader_search(query, forward);
        }
        if let Some(editor) = self.editor.as_mut() {
            let event = editor.search(query, forward);
            self.editor_event(event);
        }
    }

    pub fn save_editor(&mut self) -> bool {
        let Some(editor) = self.editor.as_mut() else {
            self.notify("nothing to save, i edits the request");
            return false;
        };
        let path = editor.path().to_path_buf();
        let written = path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|_| fs::write(&path, editor.text()));
        let relative = self.workspace.relative(&path);
        if let Err(error) = written {
            self.fail(format!("could not write {relative}: {error}"));
            return false;
        }
        editor.mark_saved();
        let diagnostic = editor.diagnostic();
        let lines = editor.lines().len();
        let text = editor.text();
        if FileKind::of(&self.workspace.root, &path) == FileKind::Cookies {
            if let Err(error) = self.apply_edited_cookies(&text) {
                self.fail(format!("cookies not changed: {error}"));
                return false;
            }
        }
        self.reload(false);
        if self.workspace.requests.contains_key(&path) && self.selected.as_ref() != Some(&path) {
            self.select(&path);
        }
        match diagnostic {
            Ok(()) => self.notify(format!("\"{relative}\" {lines}L written")),
            Err(error) => self.fail(format!("\"{relative}\" written with errors: {error}")),
        }
        true
    }

    pub fn close_editor(&mut self, force: bool) {
        if !force && self.has_unsaved_changes() {
            return self.fail(UNSAVED);
        }
        self.editor = None;
    }

    pub fn discard_editor_changes(&mut self) {
        let Some(path) = self
            .editor
            .as_ref()
            .map(|editor| editor.path().to_path_buf())
        else {
            return;
        };
        self.editor = None;
        self.open_inline(path);
    }

    pub fn sync_editor_with_disk(&mut self) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        let Ok(text) = fs::read_to_string(editor.path()) else {
            return;
        };
        if !editor.reload(&text) {
            let relative = self.workspace.relative(editor.path());
            self.fail(format!(
                "{relative} changed on disk: :w overwrites it, :e! reloads it"
            ));
        }
    }

    pub fn release_editor_for(&mut self, selected: &Path) {
        let Some(editor) = &self.editor else {
            return;
        };
        if editor.path() == selected {
            return;
        }
        if editor.is_modified() {
            let relative = self.workspace.relative(editor.path());
            self.notify(format!("{relative} still open with unsaved changes"));
        } else {
            self.editor = None;
        }
    }

    pub fn save_before_run(&mut self) -> bool {
        !self.has_unsaved_changes() || self.save_editor()
    }

    pub fn substitute_command(&mut self, line: &str) -> bool {
        let focus = self.focus;
        let result = if self.reader_has_focus() {
            self.reader(focus).editor.substitute(line)
        } else {
            self.editor
                .as_mut()
                .filter(|_| focus == Focus::Request)
                .and_then(|editor| editor.substitute(line))
        };
        match result {
            Some(Ok(message)) => self.notify(message),
            Some(Err(error)) => self.fail(error),
            None => return false,
        }
        true
    }

    pub fn show_registers(&mut self) {
        let lines = self.clipboard.registers().describe();
        self.show_lines(lines, "Registers and macros", "no registers yet");
    }

    pub fn show_marks(&mut self) {
        let lines = match self.editor.as_ref() {
            Some(editor) if self.focus == Focus::Request => editor.describe_marks(),
            _ if self.reader_has_focus() => self.reader(self.focus).editor.describe_marks(),
            _ => Vec::new(),
        };
        self.show_lines(lines, "Marks", "no marks here");
    }

    fn show_lines(&mut self, lines: Vec<String>, title: &str, empty: &str) {
        if lines.is_empty() {
            return self.notify(empty);
        }
        let view = ValueView::new(title.to_string(), &lines.join("\n"));
        self.overlay = Some(Overlay::Value(Box::new(view)));
    }

    pub fn editor_command(&mut self, command: &str) -> bool {
        if self.editor.is_none() {
            return false;
        }
        match command {
            "w" | "write" => {
                self.save_editor();
            }
            "q" | "quit" | "close" => self.close_editor(false),
            "q!" | "quit!" => self.close_editor(true),
            "wq" | "x" | "xit" => {
                if self.save_editor() {
                    self.close_editor(true);
                }
            }
            "e!" | "edit!" => self.discard_editor_changes(),
            other => match other.parse::<usize>() {
                Ok(_) if !self.editor_has_focus() => return false,
                Ok(line) => {
                    if let Some(editor) = self.editor.as_mut() {
                        editor.goto_line(line);
                    }
                }
                Err(_) => return false,
            },
        }
        true
    }

    pub fn editor_mode(&self) -> Option<EditorMode> {
        if self.reader_has_focus() {
            return Some(self.reader(self.focus).editor.mode());
        }
        self.editor
            .as_ref()
            .filter(|_| self.focus == Focus::Request)
            .map(Editor::mode)
    }
}
