mod environment;
mod export;
mod fields;
mod import;
mod url;

use serde_json::Value;

pub use environment::{
    export as export_environment, export_globals, import as import_environment, import_globals,
};
pub use export::{Exporter, SCHEMA};

use crate::interop::ImportedTree;
use crate::workspace::Workspace;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Collection,
    Environment,
    Globals,
}

pub fn detect(json: &Value) -> Option<Kind> {
    if environment::is_globals(json) {
        return Some(Kind::Globals);
    }
    if json.get("info").is_some() || json.get("item").is_some() || json.get("requests").is_some() {
        return Some(Kind::Collection);
    }
    environment::is_environment(json).then_some(Kind::Environment)
}

pub fn import_collection(json: &Value) -> Result<(ImportedTree, Vec<String>), String> {
    let mut context = import::Context {
        warnings: Vec::new(),
    };
    let tree = import::collection(json, &mut context)?;
    Ok((tree, context.warnings))
}

pub fn export_collection(workspace: &Workspace) -> (Value, Vec<String>) {
    let mut exporter = Exporter::new(workspace);
    let collection = exporter.collection();
    (collection, exporter.warnings)
}

#[cfg(test)]
mod tests;
