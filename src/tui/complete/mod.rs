mod command;
mod document;
mod fuzzy;
mod headers;
mod learned;
mod paths;
mod popup;
mod schema;
mod script;
#[cfg(test)]
mod tests;
mod variables;
mod yaml;

use std::path::Path;
use std::rc::Rc;

pub use command::{suggest as suggest_command, suggest_file, suggest_folder, CommandScene};
pub use document::suggest as suggest_document;
pub use learned::Learned;
pub use popup::Popup;
pub use variables::suggest_text as suggest_variables;

use crate::http::HttpResponse;
use crate::vars::Vars;
use crate::workspace::{FileKind, Workspace};

pub const CARET: char = '\u{1}';

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Field,
    Value,
    Learned,
    Variable,
    Dynamic,
    Header,
    Url,
    File,
    Folder,
    Method,
    Property,
    Local,
    Snippet,
    Command,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Field => "field",
            Kind::Value => "value",
            Kind::Learned => "used before",
            Kind::Variable => "variable",
            Kind::Dynamic => "generated",
            Kind::Header => "header",
            Kind::Url => "address",
            Kind::File => "file",
            Kind::Folder => "folder",
            Kind::Method => "function",
            Kind::Property => "property",
            Kind::Local => "local",
            Kind::Snippet => "snippet",
            Kind::Command => "command",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Suggestion {
    pub kind: Kind,
    pub label: String,
    pub insert: String,
    pub detail: String,
    pub doc: String,
    pub back: usize,
}

impl Suggestion {
    pub fn new(kind: Kind, label: impl Into<String>) -> Suggestion {
        let label = label.into();
        Suggestion {
            kind,
            insert: label.clone(),
            label,
            detail: String::new(),
            doc: String::new(),
            back: 0,
        }
    }

    pub fn insert(mut self, text: impl Into<String>) -> Suggestion {
        self.insert = text.into();
        self
    }

    pub fn detail(mut self, text: impl Into<String>) -> Suggestion {
        self.detail = text.into();
        self
    }

    pub fn doc(mut self, text: impl Into<String>) -> Suggestion {
        self.doc = text.into();
        self
    }

    pub fn back(mut self, columns: usize) -> Suggestion {
        self.back = columns;
        self
    }
}

#[derive(Debug, Default)]
pub struct Found {
    pub start: usize,
    pub end: usize,
    pub query: String,
    pub items: Vec<Suggestion>,
    pub passive: bool,
}

pub struct Scene<'a> {
    pub workspace: &'a Workspace,
    pub path: &'a Path,
    pub kind: FileKind,
    pub vars: Vars,
    pub learned: Rc<Learned>,
    pub response: Option<&'a HttpResponse>,
}

pub fn shorten(text: &str, limit: usize) -> String {
    let line = text.lines().next().unwrap_or_default();
    let more = text.lines().nth(1).is_some();
    if line.chars().count() <= limit && !more {
        return line.to_string();
    }
    let kept: String = line.chars().take(limit.saturating_sub(1)).collect();
    format!("{kept}…")
}
