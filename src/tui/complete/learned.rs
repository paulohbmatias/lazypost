use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde_yaml::Value;

use super::yaml::ITEM;
use crate::workspace::Workspace;

const LONGEST_VALUE: usize = 200;

struct Source {
    path: PathBuf,
    name: String,
    document: Value,
}

#[derive(Default)]
pub struct Learned {
    sources: Vec<Source>,
}

pub struct LearnedKey {
    pub from: String,
    pub is_container: bool,
}

fn visit<'a>(value: &'a Value, path: &[&str], found: &mut dyn FnMut(&'a Value)) {
    match (path, value) {
        ([], value) => found(value),
        ([ITEM, rest @ ..], Value::Sequence(items)) => {
            for item in items {
                visit(item, rest, found);
            }
        }
        ([key, rest @ ..], Value::Mapping(map)) => {
            if let Some(child) = map.get(*key) {
                visit(child, rest, found);
            }
        }
        _ => {}
    }
}

fn scalar(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    let fits = !text.trim().is_empty() && !text.contains('\n') && text.len() <= LONGEST_VALUE;
    fits.then_some(text)
}

impl Learned {
    pub fn from(workspace: &Workspace) -> Learned {
        let sources = workspace
            .requests
            .iter()
            .filter_map(|(path, loaded)| {
                Some(Source {
                    path: path.clone(),
                    name: workspace.request_name(path),
                    document: serde_yaml::from_str(&loaded.source).ok()?,
                })
            })
            .collect();
        Learned { sources }
    }

    fn others<'a>(&'a self, skip: &'a Path) -> impl Iterator<Item = &'a Source> {
        self.sources
            .iter()
            .filter(move |source| source.path != skip)
    }

    pub fn keys(&self, path: &[&str], skip: &Path) -> IndexMap<String, LearnedKey> {
        let mut keys = IndexMap::new();
        for source in self.others(skip) {
            visit(&source.document, path, &mut |value| {
                for (key, value) in value.as_mapping().into_iter().flatten() {
                    if let Some(key) = key.as_str() {
                        keys.entry(key.to_string()).or_insert_with(|| LearnedKey {
                            from: source.name.clone(),
                            is_container: value.is_mapping() || value.is_sequence(),
                        });
                    }
                }
            });
        }
        keys
    }

    pub fn values(&self, path: &[&str], skip: &Path) -> IndexMap<String, String> {
        let mut values = IndexMap::new();
        for source in self.others(skip) {
            visit(&source.document, path, &mut |value| {
                if let Some(text) = scalar(value) {
                    values.entry(text).or_insert_with(|| source.name.clone());
                }
            });
        }
        values
    }
}
