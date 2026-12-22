mod request;
mod template;
#[cfg(test)]
mod tests;

use serde_json::{Map, Value};

use super::foreign::Foreign;
use super::{ImportedItem, ImportedTree};
use crate::workspace::{Entry, FolderConfig, KeyValues, WorkspaceConfig};

const V5_PREFIXES: [&str; 2] = ["collection.insomnia", "environment.insomnia"];

pub fn matches(document: &Value) -> bool {
    let is_v4 = document.get("_type").and_then(Value::as_str) == Some("export")
        && document.get("resources").is_some();
    let is_v5 = document
        .get("type")
        .and_then(Value::as_str)
        .is_some_and(|kind| V5_PREFIXES.iter().any(|prefix| kind.starts_with(prefix)));
    is_v4 || is_v5
}

struct Environment {
    name: String,
    data: Value,
}

struct Base {
    data: Value,
    children: Vec<Environment>,
}

pub fn import(document: &Value) -> Result<Foreign, String> {
    if document.get("resources").is_some() {
        v4(document)
    } else {
        Ok(v5(document))
    }
}

fn string(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .map(str::to_string)
}

fn children<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn v5(document: &Value) -> Foreign {
    let mut foreign = Foreign::default();
    let base = document
        .get("environments")
        .or_else(|| document.get("environment"))
        .map(|environment| Base {
            data: environment.get("data").cloned().unwrap_or_default(),
            children: children(environment, "subEnvironments")
                .map(|child| Environment {
                    name: string(child, "name").unwrap_or_else(|| "environment".into()),
                    data: child.get("data").cloned().unwrap_or_default(),
                })
                .collect(),
        });
    let items = v5_items(&mut foreign, document, "collection");
    foreign.tree = ImportedTree {
        config: WorkspaceConfig {
            name: string(document, "name"),
            description: document
                .get("meta")
                .and_then(|meta| string(meta, "description")),
            ..WorkspaceConfig::default()
        },
        items,
    };
    add_environments(&mut foreign, base);
    foreign
}

fn v5_items(foreign: &mut Foreign, parent: &Value, key: &str) -> Vec<ImportedItem> {
    let mut nodes: Vec<&Value> = children(parent, key).collect();
    nodes.sort_by(|a, b| {
        order(a.pointer("/meta/sortKey")).total_cmp(&order(b.pointer("/meta/sortKey")))
    });
    nodes
        .into_iter()
        .filter_map(|node| {
            if node.get("children").is_some() {
                let items = v5_items(foreign, node, "children");
                return Some(folder(foreign, node, items));
            }
            item(foreign, node)
        })
        .collect()
}

fn v4(document: &Value) -> Result<Foreign, String> {
    let resources: Vec<&Value> = children(document, "resources").collect();
    let of_kind = |kind: &'static str| {
        resources
            .iter()
            .copied()
            .filter(move |resource| string(resource, "_type").as_deref() == Some(kind))
    };
    let workspaces: Vec<&Value> = of_kind("workspace").collect();
    let mut foreign = Foreign::default();
    let mut trees: Vec<(&Value, Vec<ImportedItem>)> = workspaces
        .iter()
        .map(|workspace| {
            let id = string(workspace, "_id").unwrap_or_default();
            (*workspace, v4_items(&mut foreign, &resources, &id))
        })
        .collect();
    let environment = |workspace: &Value| {
        let id = string(workspace, "_id");
        of_kind("environment")
            .find(|environment| string(environment, "parentId") == id)
            .map(|base| Base {
                data: base.get("data").cloned().unwrap_or_default(),
                children: of_kind("environment")
                    .filter(|child| string(child, "parentId") == string(base, "_id"))
                    .map(|child| Environment {
                        name: string(child, "name").unwrap_or_else(|| "environment".into()),
                        data: child.get("data").cloned().unwrap_or_default(),
                    })
                    .collect(),
            })
    };
    trees.retain(|(workspace, items)| {
        !items.is_empty() || environment(workspace).is_some() || workspaces.len() == 1
    });
    if trees.is_empty() {
        return Err("the Insomnia export has no workspace".into());
    }
    let bases: Vec<Option<Base>> = trees
        .iter()
        .map(|(workspace, _)| environment(workspace))
        .collect();
    let config = |workspace: &Value| WorkspaceConfig {
        name: string(workspace, "name"),
        description: string(workspace, "description"),
        ..WorkspaceConfig::default()
    };
    if trees.len() == 1 {
        let (workspace, items) = trees.remove(0);
        foreign.tree = ImportedTree {
            config: config(workspace),
            items,
        };
    } else {
        foreign.tree = ImportedTree {
            config: WorkspaceConfig {
                name: Some("Insomnia".into()),
                ..WorkspaceConfig::default()
            },
            items: trees
                .into_iter()
                .map(|(workspace, items)| folder(&mut Foreign::default(), workspace, items))
                .collect(),
        };
    }
    for base in bases {
        add_environments(&mut foreign, base);
    }
    Ok(foreign)
}

fn v4_items(foreign: &mut Foreign, resources: &[&Value], parent: &str) -> Vec<ImportedItem> {
    let mut nodes: Vec<&Value> = resources
        .iter()
        .copied()
        .filter(|node| string(node, "parentId").as_deref() == Some(parent))
        .collect();
    nodes.sort_by(|a, b| order(a.get("metaSortKey")).total_cmp(&order(b.get("metaSortKey"))));
    nodes
        .into_iter()
        .filter_map(|node| match string(node, "_type").as_deref() {
            Some("request_group") => {
                let id = string(node, "_id").unwrap_or_default();
                let items = v4_items(foreign, resources, &id);
                Some(folder(foreign, node, items))
            }
            Some("request" | "grpc_request" | "websocket_request" | "socketio_request") => {
                item(foreign, node)
            }
            _ => None,
        })
        .collect()
}

fn order(key: Option<&Value>) -> f64 {
    key.and_then(Value::as_f64).unwrap_or(f64::MAX)
}

fn item(foreign: &mut Foreign, node: &Value) -> Option<ImportedItem> {
    let name = string(node, "name").unwrap_or_else(|| "request".into());
    if node.get("method").is_none() || node.get("protoFileId").is_some() {
        foreign.warn(format!("{name}: only HTTP requests are imported"));
        return None;
    }
    let request = request::convert(foreign, &name, node);
    Some(ImportedItem::Request(Box::new(request)))
}

fn folder(foreign: &mut Foreign, node: &Value, items: Vec<ImportedItem>) -> ImportedItem {
    let environment = node.get("environment").cloned().unwrap_or_default();
    let vars = variables(foreign, &environment);
    ImportedItem::Folder {
        config: Box::new(FolderConfig {
            name: string(node, "name"),
            description: string(node, "description"),
            vars: KeyValues::from_entries(vars),
            auth: request::auth(foreign, node.get("authentication")),
            scripts: request::scripts(node),
            postman: None,
        }),
        items,
    }
}

fn add_environments(foreign: &mut Foreign, base: Option<Base>) {
    let Some(base) = base else {
        return;
    };
    let mut shared = foreign.tree.config.vars.entries();
    let own = variables(foreign, &base.data);
    shared.retain(|entry| own.iter().all(|new| new.key != entry.key));
    shared.extend(own);
    foreign.tree.config.vars = KeyValues::from_entries(shared);
    for child in base.children {
        let entries = variables(foreign, &child.data);
        foreign.environments.push((
            child.name,
            entries.into_iter().map(|entry| (entry, false)).collect(),
        ));
    }
}

fn variables(foreign: &mut Foreign, data: &Value) -> Vec<Entry> {
    let mut entries = Vec::new();
    if let Some(data) = data.as_object() {
        flatten(foreign, "", data, &mut entries);
    }
    entries
}

fn flatten(foreign: &mut Foreign, prefix: &str, data: &Map<String, Value>, out: &mut Vec<Entry>) {
    for (name, value) in data {
        let name = format!("{prefix}{name}");
        match value {
            Value::Object(nested) if !nested.is_empty() => {
                flatten(foreign, &format!("{name}."), nested, out)
            }
            Value::String(text) => out.push(Entry::new(name, template::convert(foreign, text))),
            Value::Null => out.push(Entry::new(name, "")),
            other => out.push(Entry::new(name, other.to_string())),
        }
    }
}
