use std::path::Path;

use serde_json::{json, Map, Value};

use super::fields::{auth_out_any, description_out, entries_out, scripts_out, to_json, ListKind};
use super::url::{build, parse_query, split_raw};
use crate::workspace::{Body, Entry, KeyValues, Node, Options, Protocol, RequestDef, Workspace};

pub const SCHEMA: &str = "https://schema.getpostman.com/json/collection/v2.1.0/collection.json";

pub struct Exporter<'a> {
    workspace: &'a Workspace,
    pub warnings: Vec<String>,
}

fn extras(value: Option<&serde_yaml::Value>) -> Map<String, Value> {
    match value.map(to_json) {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn merge_rest(target: &mut Map<String, Value>, mut rest: Map<String, Value>, skip: &[&str]) {
    for key in skip {
        rest.remove(*key);
    }
    for (key, value) in rest {
        target.entry(key).or_insert(value);
    }
}

fn behavior(options: &Options, extras: &Map<String, Value>) -> Option<Value> {
    let mut behavior = match extras.get("protocolProfileBehavior") {
        Some(Value::Object(map)) => map.clone(),
        _ => Map::new(),
    };
    if let Some(follow) = options.follow_redirects {
        behavior.insert("followRedirects".into(), Value::Bool(follow));
    }
    if let Some(insecure) = options.insecure {
        behavior.insert("strictSSL".into(), Value::Bool(!insecure));
    }
    (!behavior.is_empty()).then_some(Value::Object(behavior))
}

impl<'a> Exporter<'a> {
    pub fn new(workspace: &'a Workspace) -> Exporter<'a> {
        Exporter {
            workspace,
            warnings: Vec::new(),
        }
    }

    pub fn collection(&mut self) -> Value {
        let config = &self.workspace.config;
        let extras = extras(config.postman.as_ref());
        let mut info = Map::new();
        let saved_info = extras
            .get("info")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        info.insert(
            "_postman_id".into(),
            saved_info
                .get("_postman_id")
                .cloned()
                .unwrap_or_else(|| Value::String(uuid::Uuid::new_v4().to_string())),
        );
        info.insert("name".into(), Value::String(self.workspace.name()));
        if let Some(description) = description_out(config.description.as_ref(), Some(&extras)) {
            info.insert("description".into(), description);
        }
        info.insert("schema".into(), Value::String(SCHEMA.into()));
        merge_rest(&mut info, saved_info, &["schema"]);

        let mut collection = Map::new();
        collection.insert("info".into(), Value::Object(info));
        let nodes = self.workspace.nodes.clone();
        collection.insert("item".into(), Value::Array(self.items(&nodes)));
        if let Some(auth) = config.auth.as_ref().and_then(auth_out_any) {
            collection.insert("auth".into(), auth);
        }
        let events = scripts_out(&config.scripts, Some(&extras));
        if !events.is_empty() {
            collection.insert("event".into(), Value::Array(events));
        }
        if !config.vars.is_empty() {
            collection.insert(
                "variable".into(),
                Value::Array(entries_out(&config.vars, ListKind::Variable)),
            );
        }
        if let Some(behavior) = behavior(
            &Options {
                timeout: None,
                ..config.options.clone()
            },
            &extras,
        ) {
            collection.insert("protocolProfileBehavior".into(), behavior);
        }
        if config.options.timeout.is_some() {
            self.warnings
                .push("options.timeout has no Postman equivalent and was not exported".into());
        }
        merge_rest(&mut collection, extras, &["info", "event", "description"]);
        Value::Object(collection)
    }

    fn items(&mut self, nodes: &[Node]) -> Vec<Value> {
        nodes
            .iter()
            .filter_map(|node| {
                if node.is_dir {
                    Some(self.folder(node))
                } else {
                    self.request_item(&node.path)
                }
            })
            .collect()
    }

    fn folder(&mut self, node: &Node) -> Value {
        let folder = self
            .workspace
            .folders
            .get(&node.path)
            .map(|f| f.config.clone())
            .unwrap_or_default();
        let extras = extras(folder.postman.as_ref());
        let mut item = Map::new();
        if let Some(id) = extras.get("id") {
            item.insert("id".into(), id.clone());
        }
        item.insert(
            "name".into(),
            Value::String(self.workspace.folder_name(&node.path)),
        );
        if let Some(description) = description_out(folder.description.as_ref(), Some(&extras)) {
            item.insert("description".into(), description);
        }
        item.insert("item".into(), Value::Array(self.items(&node.children)));
        if let Some(auth) = folder.auth.as_ref().and_then(auth_out_any) {
            item.insert("auth".into(), auth);
        }
        let events = scripts_out(&folder.scripts, Some(&extras));
        if !events.is_empty() {
            item.insert("event".into(), Value::Array(events));
        }
        if !folder.vars.is_empty() {
            item.insert(
                "variable".into(),
                Value::Array(entries_out(&folder.vars, ListKind::Variable)),
            );
        }
        merge_rest(&mut item, extras, &["event", "description"]);
        Value::Object(item)
    }

    fn request_item(&mut self, path: &Path) -> Option<Value> {
        let loaded = self.workspace.requests.get(path)?;
        let def = match &loaded.def {
            Ok(def) => def.clone(),
            Err(error) => {
                self.warnings.push(format!(
                    "skipped {}: {error}",
                    self.workspace.relative(path)
                ));
                return None;
            }
        };
        if def.options.timeout.is_some() {
            self.warnings.push(format!(
                "{}: options.timeout was not exported",
                self.workspace.relative(path)
            ));
        }
        if Protocol::of(&def.url) != Protocol::Http {
            self.warnings.push(format!(
                "{}: Postman collections have no WebSocket or gRPC requests, only the URL and headers were exported",
                self.workspace.relative(path)
            ));
        }
        let name = def.display_name(path);
        Some(self.request(&def, &name))
    }

    pub fn request(&mut self, def: &RequestDef, name: &str) -> Value {
        let extras = extras(def.postman.as_ref());
        let mut item = Map::new();
        if let Some(id) = extras.get("id") {
            item.insert("id".into(), id.clone());
        }
        item.insert("name".into(), Value::String(name.to_string()));
        let events = scripts_out(&def.scripts, Some(&extras));
        if !events.is_empty() {
            item.insert("event".into(), Value::Array(events));
        }
        if let Some(behavior) = behavior(&def.options, &extras) {
            item.insert("protocolProfileBehavior".into(), behavior);
        }
        if !def.vars.is_empty() {
            item.insert(
                "variable".into(),
                Value::Array(entries_out(&def.vars, ListKind::Variable)),
            );
        }

        let mut request = Map::new();
        if let Some(auth) = def.auth.as_ref().and_then(auth_out_any) {
            request.insert("auth".into(), auth);
        }
        request.insert("method".into(), Value::String(def.method.to_uppercase()));
        request.insert("header".into(), Value::Array(self.headers(def)));
        if let Some(body) = def.body.as_ref().and_then(body_out) {
            request.insert("body".into(), body);
        }
        let parts = split_raw(&def.url);
        let mut query = parts.query.as_deref().map(parse_query).unwrap_or_default();
        query.extend(entries_out(&def.query, ListKind::Query));
        let base = match parts.hash {
            Some(hash) => format!("{}#{hash}", parts.base),
            None => parts.base,
        };
        request.insert(
            "url".into(),
            build(
                &base,
                &query,
                &entries_out(&def.path_vars, ListKind::PathVariable),
            ),
        );
        if let Some(description) = description_out(def.description.as_ref(), Some(&extras)) {
            if extras.get("descriptionOnItem") == Some(&Value::Bool(true)) {
                item.insert("description".into(), description);
            } else {
                request.insert("description".into(), description);
            }
        }
        if let Some(Value::Object(saved)) = extras.get("request") {
            merge_rest(&mut request, saved.clone(), &[]);
        }
        item.insert("request".into(), Value::Object(request));
        item.insert(
            "response".into(),
            extras.get("response").cloned().unwrap_or(json!([])),
        );
        merge_rest(
            &mut item,
            extras,
            &[
                "event",
                "description",
                "request",
                "protocolProfileBehavior",
                "descriptionOnItem",
            ],
        );
        Value::Object(item)
    }

    fn headers(&self, def: &RequestDef) -> Vec<Value> {
        let own = def.headers.entries();
        let mut entries: Vec<Entry> = self
            .workspace
            .config
            .headers
            .enabled()
            .into_iter()
            .filter(|shared| !own.iter().any(|e| e.key.eq_ignore_ascii_case(&shared.key)))
            .collect();
        entries.extend(own);
        if let Some(content_type) = def.body.as_ref().and_then(|b| b.content_type.clone()) {
            entries.retain(|e| !e.key.eq_ignore_ascii_case("Content-Type"));
            entries.push(Entry::new("Content-Type", content_type));
        }
        let force_list = matches!(def.headers, KeyValues::List(_));
        let values = if force_list {
            KeyValues::List(entries)
        } else {
            KeyValues::from_entries(entries)
        };
        entries_out(&values, ListKind::Header)
    }
}

fn body_out(body: &Body) -> Option<Value> {
    let mut object = Map::new();
    let saved = extras(body.postman.as_ref());
    if let Some(value) = &body.json {
        object.insert("mode".into(), json!("raw"));
        object.insert(
            "raw".into(),
            Value::String(serde_json::to_string_pretty(&to_json(value)).unwrap_or_default()),
        );
        object.insert("options".into(), json!({ "raw": { "language": "json" } }));
    } else if let Some(raw) = &body.raw {
        object.insert("mode".into(), json!("raw"));
        object.insert("raw".into(), Value::String(raw.clone()));
        let mut options = saved
            .get("options")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(language) = &body.language {
            let mut raw_options = options
                .get("raw")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            raw_options.insert("language".into(), Value::String(language.clone()));
            options.insert("raw".into(), Value::Object(raw_options));
        }
        if !options.is_empty() {
            object.insert("options".into(), Value::Object(options));
        }
    } else if let Some(form) = &body.form {
        object.insert("mode".into(), json!("urlencoded"));
        object.insert(
            "urlencoded".into(),
            Value::Array(entries_out(form, ListKind::Form)),
        );
    } else if let Some(parts) = &body.multipart {
        object.insert("mode".into(), json!("formdata"));
        object.insert(
            "formdata".into(),
            Value::Array(entries_out(parts, ListKind::Multipart)),
        );
    } else if let Some(file) = &body.file {
        object.insert("mode".into(), json!("file"));
        let mut file_object = saved
            .get("file")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        file_object.insert("src".into(), Value::String(file.clone()));
        object.insert("file".into(), Value::Object(file_object));
    } else if let Some(graphql) = &body.graphql {
        object.insert("mode".into(), json!("graphql"));
        let mut value = Map::new();
        value.insert("query".into(), Value::String(graphql.query.clone()));
        let variables = match &graphql.variables {
            Some(serde_yaml::Value::String(text)) => Some(text.clone()),
            Some(other) => serde_json::to_string_pretty(&to_json(other)).ok(),
            None => None,
        };
        if let Some(variables) = variables {
            value.insert("variables".into(), Value::String(variables));
        }
        object.insert("graphql".into(), Value::Object(value));
    }
    if body.disabled {
        object.insert("disabled".into(), Value::Bool(true));
    }
    merge_rest(&mut object, saved, &["options", "file"]);
    (!object.is_empty()).then_some(Value::Object(object))
}
