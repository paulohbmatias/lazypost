use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Position;

use crate::settings::Settings;
use crate::tui::app::App;
use crate::tui::complete::{
    self, suggest_command, suggest_document, suggest_file, suggest_folder, suggest_variables,
    CommandScene, Found, Learned, Popup, Scene,
};
use crate::tui::editor::EditorMode;
use crate::tui::hits::Target;
use crate::tui::mode::{Mode, Prompt};
use crate::vars::{Scope, VAULT_PREFIX};
use crate::workspace::FileKind;

const SAME_AS_CTRL_SPACE: [char; 3] = [' ', '@', '2'];

pub struct Assist {
    popup: Option<Popup>,
    anchor: Cell<Option<Position>>,
    seen: Cell<bool>,
    learned: Option<(u64, Rc<Learned>)>,
    pub automatic: bool,
}

impl Default for Assist {
    fn default() -> Assist {
        Assist {
            popup: None,
            anchor: Cell::new(None),
            seen: Cell::new(false),
            learned: None,
            automatic: true,
        }
    }
}

impl Assist {
    pub fn popup(&self) -> Option<&Popup> {
        self.popup.as_ref()
    }

    pub fn close(&mut self) {
        self.show(None);
    }

    fn show(&mut self, popup: Option<Popup>) {
        if popup.is_none() {
            self.seen.set(false);
        }
        self.popup = popup;
    }

    fn take(&mut self) -> Option<Popup> {
        self.seen.set(false);
        self.popup.take()
    }

    pub fn mark_seen(&self) {
        self.seen.set(true);
    }

    fn accepts_enter(&self) -> bool {
        self.popup
            .as_ref()
            .is_some_and(|popup| popup.is_moved() || (popup.accepts_enter() && self.seen.get()))
    }

    pub fn move_by(&mut self, delta: isize) {
        if let Some(popup) = self.popup.as_mut() {
            popup.move_by(delta);
        }
    }

    pub fn anchor(&self, position: Option<Position>) {
        self.anchor.set(position);
    }

    pub fn position(&self) -> Option<Position> {
        self.anchor.get()
    }
}

fn is_ctrl(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && !key.modifiers.contains(KeyModifiers::ALT)
}

fn asks_for_suggestions(key: &KeyEvent) -> bool {
    match key.code {
        KeyCode::Null => true,
        KeyCode::Char(c) => is_ctrl(key) && SAME_AS_CTRL_SPACE.contains(&c),
        _ => false,
    }
}

fn continues(inserted: &str) -> bool {
    !inserted.contains(complete::CARET)
        && (inserted.contains('\n') || inserted.ends_with(['/', '.']))
}

impl App {
    fn in_line(&self) -> bool {
        matches!(self.mode, Mode::Command | Mode::Prompt(_))
    }

    pub fn is_inserting(&self) -> bool {
        self.mode == Mode::Normal
            && self.overlay.is_none()
            && self.editor_has_focus()
            && self
                .editor
                .as_ref()
                .is_some_and(|editor| editor.mode() == EditorMode::Insert)
    }

    pub fn assist_key(&mut self, key: &KeyEvent) -> bool {
        if asks_for_suggestions(key) {
            self.refresh_suggestions(true);
            return true;
        }
        let in_line = self.in_line();
        let ctrl = is_ctrl(key);
        let accepts_enter = self.assist.accepts_enter();
        let Some(popup) = self.assist.popup.as_mut() else {
            let opens = match key.code {
                KeyCode::Tab => in_line,
                KeyCode::Char('n' | 'p') => ctrl,
                _ => false,
            };
            if opens {
                self.refresh_suggestions(true);
            }
            return opens;
        };
        match key.code {
            KeyCode::Down => popup.move_by(1),
            KeyCode::Up | KeyCode::BackTab => popup.move_by(-1),
            KeyCode::Char('n') if ctrl => popup.move_by(1),
            KeyCode::Char('p') if ctrl => popup.move_by(-1),
            KeyCode::Char('e') if ctrl => self.assist.close(),
            KeyCode::Tab => self.accept_suggestion(),
            KeyCode::Char('y') if ctrl => self.accept_suggestion(),
            KeyCode::Enter if accepts_enter => {
                self.accept_suggestion();
                return !in_line;
            }
            _ => return false,
        }
        true
    }

    pub fn follow_typing(&mut self, key: &KeyEvent) {
        let types = matches!(key.code, KeyCode::Char(_)) && !is_ctrl(key);
        let erases = key.code == KeyCode::Backspace && self.assist.popup.is_some();
        if self.assist.automatic && (types || erases) {
            self.refresh_suggestions(false);
        } else {
            self.assist.close();
        }
    }

    pub fn drop_stale_suggestions(&mut self) {
        if !self.in_line() && !self.is_inserting() {
            self.assist.close();
        }
    }

    pub fn press_suggestion(&mut self, at: Position) -> bool {
        let Some(popup) = self.assist.popup.as_mut() else {
            return false;
        };
        match self.hits.at(at) {
            Some((_, Target::Suggestion(row))) => {
                popup.move_to(row);
                self.accept_suggestion();
                true
            }
            _ => {
                self.assist.close();
                false
            }
        }
    }

    fn accept_suggestion(&mut self) {
        let Some(popup) = self.assist.take() else {
            return;
        };
        let choice = popup.choice();
        let text = &choice.item.insert;
        if self.in_line() {
            self.line.replace(choice.start, choice.end, text);
        } else if let Some(editor) = self.editor.as_mut() {
            editor.complete(
                choice.start,
                choice.end,
                text,
                complete::CARET,
                &mut self.clipboard,
            );
        }
        if self.assist.automatic || continues(text) {
            let is_done = self.in_line() && !continues(text);
            if !is_done {
                self.refresh_suggestions(continues(text));
            }
        }
    }

    fn refresh_suggestions(&mut self, manual: bool) {
        let found = if self.in_line() {
            self.line_suggestions(manual)
        } else if self.is_inserting() {
            self.editor_suggestions(manual)
        } else {
            None
        };
        let keeps_typed = manual || self.in_line();
        self.assist
            .show(found.and_then(|found| Popup::new(found, keeps_typed)));
    }

    fn learned(&mut self) -> Rc<Learned> {
        let previous = match &self.assist.learned {
            Some((generation, learned)) if *generation == self.generation => {
                return Rc::clone(learned)
            }
            Some((_, learned)) => Rc::clone(learned),
            None => Rc::default(),
        };
        let learned = Rc::new(previous.updated(&self.workspace));
        self.assist.learned = Some((self.generation, Rc::clone(&learned)));
        learned
    }

    fn editor_suggestions(&mut self, manual: bool) -> Option<Found> {
        let learned = self.learned();
        let editor = self.editor.as_ref()?;
        let path = editor.path();
        let request = if self.workspace.requests.contains_key(path) {
            Some(path)
        } else {
            self.selected.as_deref()
        };
        let scene = Scene {
            workspace: &self.workspace,
            path,
            kind: FileKind::of(&self.workspace.root, path),
            vars: self.vars_for(request),
            learned,
            response: request
                .and_then(|path| self.results.get(path))
                .and_then(|result| result.response.as_ref()),
        };
        suggest_document(&scene, editor.lines(), editor.cursor(), manual)
    }

    fn line_suggestions(&self, manual: bool) -> Option<Found> {
        let before = self.line.before_cursor();
        if before.trim().is_empty() && !manual {
            return None;
        }
        match &self.mode {
            Mode::Command => suggest_command(&self.command_scene(), before),
            Mode::Prompt(Prompt::NewRequest | Prompt::NewFolder | Prompt::Move(_)) => {
                suggest_folder(&self.workspace, before)
            }
            Mode::Prompt(Prompt::SaveResponse) => suggest_file(&PathBuf::new(), before),
            Mode::Prompt(Prompt::Message(path)) => {
                let vars = self.vars_for(Some(path));
                suggest_variables(&vars, before, self.line.after_cursor())
            }
            _ => None,
        }
    }

    fn command_scene(&self) -> CommandScene<'_> {
        let vars = self.vars_for(self.current_request().as_deref());
        let names = |vars: Vec<crate::vars::ResolvedVar>| -> Vec<String> {
            vars.into_iter().map(|var| var.name).collect()
        };
        let mut stored: Vec<String> = Scope::STORED
            .into_iter()
            .flat_map(|scope| vars.stored_names(scope))
            .collect();
        stored.sort();
        stored.dedup();
        CommandScene {
            workspace: &self.workspace,
            stored,
            variables: names(vars.entries())
                .into_iter()
                .filter(|name| !name.starts_with(VAULT_PREFIX))
                .collect(),
            vault: self.state.vault.keys().cloned().collect(),
            recent: Settings::load(self.settings_path.as_ref())
                .recent_workspaces()
                .cloned()
                .collect(),
        }
    }
}
