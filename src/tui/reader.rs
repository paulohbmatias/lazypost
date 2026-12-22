use std::cell::RefMut;
use std::path::PathBuf;

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::app::App;
use super::content::Content;
use super::editor::{Editor, Event, Pos};
use super::input::is_window_key;
use super::mode::{Mode, Overlay};
use super::pane::{Focus, RequestTab, Tab};

const READ_ONLY: &str = "read-only here: i edits the request, y copies";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Signature {
    Slice(usize, usize),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    focus: Focus,
    tab: &'static str,
    path: Option<PathBuf>,
}

pub struct Reader {
    key: Key,
    signature: Signature,
    pub editor: Editor,
}

#[derive(Default)]
pub struct Readers {
    request: Option<Reader>,
    response: Option<Reader>,
}

impl Readers {
    fn slot(&mut self, focus: Focus) -> &mut Option<Reader> {
        match focus {
            Focus::Response => &mut self.response,
            _ => &mut self.request,
        }
    }

    pub fn editor_mut(&mut self, focus: Focus) -> Option<&mut Editor> {
        self.slot(focus).as_mut().map(|reader| &mut reader.editor)
    }

    pub fn take_jumped(&mut self) -> bool {
        [&mut self.request, &mut self.response]
            .into_iter()
            .flatten()
            .filter_map(|reader| reader.editor.take_jumped().then_some(()))
            .count()
            > 0
    }
}

pub struct ValueView {
    pub title: String,
    pub editor: Editor,
    pub variables_cursor: Option<usize>,
    pub is_diff: bool,
}

impl ValueView {
    pub fn new(title: String, text: &str) -> ValueView {
        let mut editor = Editor::reader(text);
        editor.set_wrap(true);
        ValueView {
            title,
            editor,
            variables_cursor: None,
            is_diff: false,
        }
    }

    pub fn diff(title: String, text: &str) -> ValueView {
        ValueView {
            is_diff: true,
            ..ValueView::new(title, text)
        }
    }

    fn parent(&self) -> Option<Overlay> {
        self.variables_cursor
            .map(|cursor| Overlay::Variables { cursor })
    }
}

impl std::fmt::Debug for ValueView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ValueView")
            .field("title", &self.title)
            .finish()
    }
}

fn signature(content: &Content) -> Signature {
    match content {
        Content::Json(lines) | Content::Plain(lines) | Content::Messages(lines) => {
            Signature::Slice(lines.as_ptr() as usize, lines.len())
        }
        Content::Styled(_) => Signature::Text(content.full_text()),
    }
}

impl App {
    fn reader_key_for(&self, focus: Focus) -> Key {
        let tab = match focus {
            Focus::Response => self.response.tab.title(),
            _ => self.request.tab.title(),
        };
        Key {
            focus,
            tab,
            path: self.selected.clone(),
        }
    }

    pub fn reader(&self, focus: Focus) -> RefMut<'_, Reader> {
        let content = self.content(focus);
        let is_live = self
            .selected
            .as_ref()
            .is_some_and(|path| self.is_live(path));
        let key = self.reader_key_for(focus);
        let signature = signature(&content);
        let mut readers = self.readers.borrow_mut();
        let slot = readers.slot(focus);
        let stale = slot
            .as_ref()
            .is_none_or(|reader| reader.key != key || reader.signature != signature);
        if stale {
            let mut editor = Editor::reader(&content.full_text());
            let previous = slot.as_ref().filter(|reader| reader.key == key);
            let follows = previous.map_or(is_live, |reader| reader.editor.is_on_last_line());
            if let Some(previous) = previous {
                editor.set_position(previous.editor.cursor());
            }
            if follows && matches!(content, Content::Messages(_)) {
                editor.go_to_last_line();
            }
            *slot = Some(Reader {
                key,
                signature,
                editor,
            });
        }
        let reader = slot.as_mut().expect("reader was just built");
        reader.editor.set_wrap(self.wrap);
        RefMut::map(readers, |readers| {
            readers.slot(focus).as_mut().expect("reader was just built")
        })
    }

    pub fn reader_has_focus(&self) -> bool {
        matches!(self.focus, Focus::Request | Focus::Response)
            && !(self.focus == Focus::Request && self.editor.is_some())
            && self.overlay.is_none()
            && self.keys.pending.is_none()
    }

    pub fn reader_cursor(&self, focus: Focus) -> Pos {
        self.reader(focus).editor.cursor()
    }

    pub(super) fn reader_key(&mut self, key: KeyEvent) {
        let focus = self.focus;
        let idle = self.reader(focus).editor.is_idle();
        if idle && is_window_key(&key) {
            self.normal_key(&key);
            return;
        }
        let copies = self.clipboard.copies();
        let event = {
            self.reader(focus);
            let mut readers = self.readers.borrow_mut();
            let reader = readers.slot(focus).as_mut().expect("reader exists");
            reader.editor.handle(key, &mut self.clipboard)
        };
        if self.clipboard.copies() != copies {
            self.notify(self.clipboard.describe_last());
        }
        self.reader_event(focus, event);
    }

    fn reader_event(&mut self, focus: Focus, event: Event) {
        match event {
            Event::None | Event::Save | Event::SaveAndClose | Event::Close { .. } => {}
            Event::Unhandled(keys) => self.replay(focus, &keys),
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
        }
    }

    fn replay(&mut self, focus: Focus, keys: &[KeyEvent]) {
        let cursor = self.reader_cursor(focus);
        let from_source = focus == Focus::Request && self.request.tab == RequestTab::Source;
        let had_editor = self.editor.is_some();
        let mut handled = false;
        for key in keys {
            handled |= self.normal_key(key);
        }
        if !handled {
            self.notify(READ_ONLY);
        }
        if from_source && !had_editor {
            if let Some(editor) = self.editor.as_mut() {
                editor.set_position(cursor);
            }
        }
    }

    pub fn reader_search(&mut self, query: &str, forward: bool) {
        let focus = self.focus;
        let event = self.reader(focus).editor.search(query, forward);
        self.reader_event(focus, event);
    }

    pub fn reader_goto_line(&mut self, line: usize) {
        let focus = self.focus;
        self.reader(focus).editor.goto_line(line);
    }

    pub fn open_value(&mut self, text: String) {
        let title = format!("Value · {} chars", text.chars().count());
        self.overlay = Some(Overlay::Value(Box::new(ValueView::new(title, &text))));
    }

    pub(super) fn value_key(
        &mut self,
        mut view: Box<ValueView>,
        key: &KeyEvent,
    ) -> Option<Overlay> {
        if matches!(key.code, KeyCode::Esc | KeyCode::Char('q')) && view.editor.is_idle() {
            return view.parent();
        }
        let copies = self.clipboard.copies();
        let event = view.editor.handle(*key, &mut self.clipboard);
        if self.clipboard.copies() != copies {
            self.notify(self.clipboard.describe_last());
        }
        match event {
            Event::Message(text) => self.notify(text),
            Event::Unhandled(keys)
                if keys
                    .iter()
                    .any(|key| matches!(key.code, KeyCode::Esc | KeyCode::Char('q'))) =>
            {
                return view.parent()
            }
            Event::Variable(name) => match self.variable_view(&name) {
                Ok(variable) => return Some(Overlay::Value(Box::new(variable))),
                Err(message) => self.fail(message),
            },
            _ => {}
        }
        Some(Overlay::Value(view))
    }
}
