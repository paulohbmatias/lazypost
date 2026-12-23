use std::sync::LazyLock;

use serde_json::Value;

use super::yaml::ITEM;
use crate::workspace::FileKind;

const SHARED: &str = "request.schema.json";

static REQUEST: LazyLock<Value> =
    LazyLock::new(|| read(include_str!("../../../schema/request.schema.json")));
static FOLDER: LazyLock<Value> =
    LazyLock::new(|| read(include_str!("../../../schema/folder.schema.json")));
static WORKSPACE: LazyLock<Value> =
    LazyLock::new(|| read(include_str!("../../../schema/workspace.schema.json")));

fn read(text: &str) -> Value {
    serde_json::from_str(text).expect("bundled schemas are valid JSON")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Scalar,
    Container,
    Text,
}

#[derive(Debug, Clone)]
pub struct Node {
    schema: &'static Value,
    description: String,
}

impl Node {
    fn root(kind: FileKind) -> Option<Node> {
        let schema = match kind {
            FileKind::Request => &REQUEST,
            FileKind::Folder => &FOLDER,
            FileKind::Config => &WORKSPACE,
            _ => return None,
        };
        Some(Node::at(schema))
    }

    fn at(schema: &'static Value) -> Node {
        let mut description = String::new();
        let mut schema = schema;
        loop {
            if description.is_empty() {
                description = text(schema, "description").to_string();
            }
            match schema["$ref"].as_str().and_then(follow) {
                Some(target) => schema = target,
                None => break,
            }
        }
        Node {
            schema,
            description,
        }
    }

    fn alternatives(self) -> Vec<Node> {
        match self.schema["oneOf"].as_array() {
            Some(options) => options.iter().map(Node::at).collect(),
            None => vec![self],
        }
    }

    fn child(&self, key: &str) -> Option<Node> {
        if key == ITEM {
            return self.schema.get("items").map(Node::at);
        }
        self.schema["properties"]
            .get(key)
            .or_else(|| {
                self.schema
                    .get("additionalProperties")
                    .filter(|extra| extra.is_object())
            })
            .map(Node::at)
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn fields(&self) -> impl Iterator<Item = (&'static str, Node)> {
        self.schema["properties"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, schema)| (name.as_str(), Node::at(schema)))
    }

    pub fn default(&self) -> Option<String> {
        self.schema.get("default").map(plain)
    }

    pub fn is_boolean(&self) -> bool {
        self.schema["type"] == "boolean"
    }

    pub fn is_closed(&self) -> bool {
        self.is_boolean() || self.schema.get("enum").is_some()
    }

    pub fn values(&self) -> Vec<String> {
        if self.is_boolean() {
            return vec!["true".into(), "false".into()];
        }
        ["enum", "examples"]
            .into_iter()
            .filter_map(|key| self.schema[key].as_array())
            .flatten()
            .map(plain)
            .collect()
    }

    pub fn shape(&self) -> Shape {
        let kind = &self.schema["type"];
        if kind == "object" || kind == "array" || self.schema.get("oneOf").is_some() {
            Shape::Container
        } else {
            Shape::Scalar
        }
    }

    pub fn type_name(&self) -> &str {
        if self.schema.get("oneOf").is_some() {
            return "map";
        }
        match self.schema["type"].as_str() {
            Some("object") => "map",
            Some("array") => "list",
            Some("string") => "text",
            Some(name) => name,
            None => "any",
        }
    }
}

fn text(schema: &'static Value, key: &str) -> &'static str {
    schema[key].as_str().unwrap_or_default()
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn follow(reference: &str) -> Option<&'static Value> {
    let pointer = reference.strip_prefix(SHARED).unwrap_or(reference);
    REQUEST.pointer(pointer.strip_prefix('#')?)
}

pub fn nodes(kind: FileKind, path: &[&str]) -> Vec<Node> {
    let mut nodes: Vec<Node> = Node::root(kind).into_iter().collect();
    for key in path {
        nodes = nodes
            .into_iter()
            .flat_map(Node::alternatives)
            .filter_map(|node| node.child(key))
            .collect();
    }
    nodes.into_iter().flat_map(Node::alternatives).collect()
}

pub fn shape_of(path: &[&str], name: &str, node: &Node) -> Shape {
    match (path, name) {
        (["scripts"], _) | (["body"], "raw") | (["body", "graphql"], "query") => Shape::Text,
        (["body"], "json")
        | (["body", "graphql"], "variables")
        | (["auth", "jwt"], "payload" | "header")
        | (["auth", "asap"], "claims") => Shape::Container,
        _ => node.shape(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(kind: FileKind, path: &[&str]) -> Vec<&'static str> {
        nodes(kind, path)
            .iter()
            .flat_map(|node| node.fields().map(|(name, _)| name).collect::<Vec<_>>())
            .collect()
    }

    #[test]
    fn walks_references_lists_and_alternatives() {
        assert!(names(FileKind::Request, &[]).contains(&"method"));
        assert!(names(FileKind::Folder, &["auth"]).contains(&"oauth2"));
        assert!(names(FileKind::Config, &["options"]).contains(&"timeout"));
        assert!(names(FileKind::Request, &["headers", ITEM]).contains(&"disabled"));
        assert!(names(FileKind::Request, &["options", "certificate"]).contains(&"pfx"));
        assert!(names(FileKind::Environment, &[]).is_empty());
    }

    #[test]
    fn offers_the_values_of_a_field() {
        let values = |path: &[&str]| nodes(FileKind::Request, path)[0].values();
        assert!(values(&["method"]).contains(&"PATCH".to_string()));
        assert_eq!(values(&["options", "insecure"]), ["true", "false"]);
        assert!(values(&["auth", "oauth2", "grant_type"]).contains(&"client_credentials".into()));
    }

    #[test]
    fn every_field_is_described() {
        fn check(trail: String, node: &Node, depth: usize) {
            for (name, child) in node.fields() {
                let trail = format!("{trail}.{name}");
                assert!(
                    !child.description().is_empty(),
                    "{trail} has no description"
                );
                if depth < 5 {
                    check(trail, &child, depth + 1);
                }
            }
        }
        for kind in [FileKind::Request, FileKind::Folder, FileKind::Config] {
            check(String::new(), &Node::root(kind).unwrap(), 0);
        }
    }
}
