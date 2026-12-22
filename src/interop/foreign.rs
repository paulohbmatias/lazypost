use serde_json::Value;

use super::{insomnia, openapi, ImportedTree};
use crate::workspace::Entry;

#[derive(Debug, Default)]
pub struct Foreign {
    pub tree: ImportedTree,
    pub environments: Vec<(String, Vec<(Entry, bool)>)>,
    pub warnings: Vec<String>,
}

impl Foreign {
    pub fn warn(&mut self, warning: impl Into<String>) {
        let warning = warning.into();
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }
}

pub fn read(document: &Value) -> Option<Result<Foreign, String>> {
    if openapi::matches(document) {
        return Some(openapi::import(document));
    }
    if insomnia::matches(document) {
        return Some(insomnia::import(document));
    }
    None
}
