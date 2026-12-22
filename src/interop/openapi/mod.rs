mod operation;
mod sample;
mod security;
#[cfg(test)]
mod tests;

use std::cell::RefCell;

use serde_json::{Map, Value};

use super::foreign::Foreign;
use super::{ImportedItem, ImportedTree};
use crate::workspace::{Entry, FolderConfig, KeyValues, WorkspaceConfig};

const METHODS: [&str; 8] = [
    "get", "post", "put", "patch", "delete", "head", "options", "trace",
];
const BASE_URL: &str = "base_url";
const MAX_REFERENCES: usize = 16;

pub fn matches(document: &Value) -> bool {
    document.get("openapi").is_some() || document.get("swagger").is_some()
}

struct Spec<'a> {
    root: &'a Value,
    warnings: RefCell<Vec<String>>,
}

impl<'a> Spec<'a> {
    fn is_swagger(&self) -> bool {
        self.root.get("swagger").is_some()
    }

    fn follow(&self, value: &'a Value) -> &'a Value {
        let mut current = value;
        for _ in 0..MAX_REFERENCES {
            let Some(reference) = current.get("$ref").and_then(Value::as_str) else {
                return current;
            };
            let target = reference
                .strip_prefix('#')
                .and_then(|pointer| self.root.pointer(&decode(pointer)));
            match target {
                Some(target) => current = target,
                None => {
                    self.warn(format!("reference not resolved: {reference}"));
                    return &Value::Null;
                }
            }
        }
        &Value::Null
    }

    fn warn(&self, warning: String) {
        self.warnings.borrow_mut().push(warning);
    }
}

fn decode(pointer: &str) -> String {
    percent_decode(pointer).unwrap_or_else(|| pointer.to_string())
}

fn percent_decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let digits = [rest.next()?, rest.next()?];
            let digits = std::str::from_utf8(&digits).ok()?;
            bytes.push(u8::from_str_radix(digits, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

fn text(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn list<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

pub fn import(document: &Value) -> Result<Foreign, String> {
    let spec = Spec {
        root: document,
        warnings: RefCell::default(),
    };
    let paths = document
        .get("paths")
        .and_then(Value::as_object)
        .ok_or("the OpenAPI document has no paths")?;
    let info = document.get("info").unwrap_or(&Value::Null);
    let servers = servers(&spec);
    let auth = security::of(&spec, document.get("security"));
    let mut vars = vec![Entry::new(
        BASE_URL,
        servers
            .first()
            .map_or("http://localhost", |(_, url)| url.as_str()),
    )];
    vars.extend(security::variables(&spec));
    let items = grouped(&spec, paths);
    let mut foreign = Foreign {
        tree: ImportedTree {
            config: WorkspaceConfig {
                name: text(info, "title"),
                description: text(info, "description"),
                vars: KeyValues::from_entries(vars),
                auth,
                ..WorkspaceConfig::default()
            },
            items,
        },
        ..Foreign::default()
    };
    if servers.len() > 1 {
        foreign.environments = servers
            .into_iter()
            .map(|(name, url)| (name, vec![(Entry::new(BASE_URL, url), false)]))
            .collect();
    }
    for warning in spec.warnings.into_inner() {
        foreign.warn(warning);
    }
    Ok(foreign)
}

fn servers(spec: &Spec) -> Vec<(String, String)> {
    if spec.is_swagger() {
        let host = text(spec.root, "host").unwrap_or_else(|| "localhost".into());
        let base = text(spec.root, "basePath").unwrap_or_default();
        let mut schemes: Vec<String> = list(spec.root, "schemes")
            .filter_map(|scheme| scheme.as_str().map(str::to_string))
            .collect();
        schemes.sort_by_key(|scheme| scheme != "https");
        let scheme = schemes.first().map_or("https", String::as_str);
        let url = format!("{scheme}://{host}{}", base.trim_end_matches('/'));
        return vec![(host, url)];
    }
    list(spec.root, "servers")
        .filter_map(|server| {
            let mut url = text(server, "url")?;
            for (name, variable) in object(server.get("variables")) {
                let default = text(variable, "default").unwrap_or_default();
                url = url.replace(&format!("{{{name}}}"), &default);
            }
            if !url.contains("://") {
                spec.warn(format!("the server '{url}' has no host: check base_url"));
                url = format!("http://localhost/{}", url.trim_start_matches('/'));
            }
            let url = url.trim_end_matches('/').to_string();
            let name = text(server, "description")
                .unwrap_or_else(|| url.split("://").nth(1).unwrap_or(&url).replace('/', "-"));
            Some((name, url))
        })
        .collect()
}

fn object(value: Option<&Value>) -> impl Iterator<Item = (&String, &Value)> {
    value.and_then(Value::as_object).into_iter().flatten()
}

fn grouped<'a>(spec: &Spec<'a>, paths: &'a Map<String, Value>) -> Vec<ImportedItem> {
    let mut folders: Vec<(String, Option<String>, Vec<ImportedItem>)> = list(spec.root, "tags")
        .filter_map(|tag| Some((text(tag, "name")?, text(tag, "description"), Vec::new())))
        .collect();
    let mut loose = Vec::new();
    for (path, item) in paths {
        let item = spec.follow(item);
        for method in METHODS {
            let Some(definition) = item.get(method) else {
                continue;
            };
            let request = operation::request(spec, method, path, item, definition);
            let request = ImportedItem::Request(Box::new(request));
            let Some(tag) = list(definition, "tags").find_map(Value::as_str) else {
                loose.push(request);
                continue;
            };
            match folders.iter_mut().find(|(name, ..)| name == tag) {
                Some((.., items)) => items.push(request),
                None => folders.push((tag.to_string(), None, vec![request])),
            }
        }
    }
    folders
        .into_iter()
        .filter(|(.., items)| !items.is_empty())
        .map(|(name, description, items)| ImportedItem::Folder {
            config: Box::new(FolderConfig {
                name: Some(name),
                description,
                ..FolderConfig::default()
            }),
            items,
        })
        .chain(loose)
        .collect()
}
