use serde_json::{json, Map, Value};
use serde_yaml::Value as Yaml;

use crate::workspace::{
    ApiKeyAuth, ApiKeyLocation, Auth, AuthParams, BasicAuth, Entry, KeyValues, Scripts,
    PARAM_AUTH_TYPES,
};

pub fn to_yaml(value: &Value) -> Yaml {
    serde_yaml::to_value(value).unwrap_or(Yaml::Null)
}

pub fn to_json(value: &Yaml) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

pub fn text(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKind {
    Header,
    Query,
    Form,
    Multipart,
    Variable,
    PathVariable,
}

impl ListKind {
    fn default_type(self) -> Option<&'static str> {
        match self {
            ListKind::Header | ListKind::Form | ListKind::Multipart => Some("text"),
            ListKind::Variable => Some("string"),
            ListKind::Query | ListKind::PathVariable => None,
        }
    }
}

pub fn description_in(value: Option<&Value>, extras: &mut Map<String, Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Object(object) => {
            extras.insert("description".into(), Value::Object(object.clone()));
            object
                .get("content")
                .and_then(Value::as_str)
                .map(str::to_string)
        }
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

pub fn description_out(
    description: Option<&String>,
    extras: Option<&Map<String, Value>>,
) -> Option<Value> {
    let text = description?;
    if let Some(Value::Object(original)) = extras.and_then(|e| e.get("description")) {
        if original.get("content").and_then(Value::as_str) == Some(text.as_str()) {
            return Some(Value::Object(original.clone()));
        }
    }
    Some(Value::String(text.clone()))
}

pub fn entries_in(value: Option<&Value>, kind: ListKind) -> KeyValues {
    let items: Vec<Value> = match value {
        Some(Value::Array(items)) => items.clone(),
        Some(Value::String(text)) if kind == ListKind::Header => text
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(k, v)| json!({ "key": k.trim(), "value": v.trim() }))
            .collect(),
        Some(Value::Object(map)) => map
            .iter()
            .map(|(k, v)| json!({ "key": k, "value": v }))
            .collect(),
        _ => Vec::new(),
    };
    let entries: Vec<Entry> = items
        .iter()
        .filter_map(|item| entry_in(item, kind))
        .collect();
    let force_list = kind == ListKind::Multipart
        && entries
            .iter()
            .any(|e| e.is_file() || e.text().starts_with('@'));
    if force_list {
        KeyValues::List(entries)
    } else {
        KeyValues::from_entries(entries)
    }
}

fn entry_in(item: &Value, kind: ListKind) -> Option<Entry> {
    let object = item.as_object()?;
    let mut extra = object.clone();
    let key = text(extra.remove("key").as_ref());
    let mut entry = Entry::new(key, "");
    let item_type = extra
        .remove("type")
        .and_then(|v| v.as_str().map(str::to_string));
    let is_file = kind == ListKind::Multipart && item_type.as_deref() == Some("file");
    entry.value = if is_file {
        extra.remove("value");
        extra
            .remove("src")
            .map(|v| to_yaml(&v))
            .unwrap_or(Yaml::Null)
    } else {
        extra
            .remove("value")
            .map(|v| to_yaml(&v))
            .unwrap_or(Yaml::Null)
    };
    if kind == ListKind::Variable {
        if let Some(enabled) = extra.get("enabled").and_then(Value::as_bool) {
            extra.remove("enabled");
            entry.disabled = !enabled;
        }
    }
    entry.disabled |= extra
        .remove("disabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    entry.description = match extra.remove("description") {
        Some(Value::String(text)) => Some(text),
        Some(Value::Object(object)) => object
            .get("content")
            .and_then(Value::as_str)
            .map(str::to_string),
        _ => None,
    };
    entry.kind = item_type.filter(|t| Some(t.as_str()) != kind.default_type());
    entry.content_type = extra
        .remove("contentType")
        .and_then(|v| v.as_str().map(str::to_string));
    if !extra.is_empty() {
        entry.postman = Some(to_yaml(&Value::Object(extra)));
    }
    Some(entry)
}

pub fn entries_out(values: &KeyValues, kind: ListKind) -> Vec<Value> {
    values
        .entries()
        .iter()
        .map(|entry| entry_out(entry, kind, matches!(values, KeyValues::Map(_))))
        .collect()
}

fn entry_out(entry: &Entry, kind: ListKind, from_map: bool) -> Value {
    let mut object = Map::new();
    object.insert("key".into(), Value::String(entry.key.clone()));
    let mut file = entry.is_file();
    let mut value = to_json(&entry.value);
    if kind == ListKind::Multipart && from_map {
        if let Some(path) = entry.text().strip_prefix('@') {
            file = true;
            value = Value::String(path.to_string());
        }
    }
    let typed = kind == ListKind::Variable
        && matches!(entry.kind.as_deref(), Some("boolean" | "number" | "any"));
    if file {
        object.insert("type".into(), Value::String("file".into()));
        object.insert("src".into(), value);
    } else {
        let value = match value {
            Value::Null if kind == ListKind::Query => Value::Null,
            Value::Null => Value::String(String::new()),
            Value::String(text) => Value::String(text),
            other if typed => other,
            _ => Value::String(entry.text()),
        };
        object.insert("value".into(), value);
        let item_type = entry.kind.as_deref().or(kind.default_type());
        if let Some(item_type) = item_type {
            object.insert("type".into(), Value::String(item_type.into()));
        }
    }
    if let Some(content_type) = &entry.content_type {
        object.insert("contentType".into(), Value::String(content_type.clone()));
    }
    if let Some(description) = &entry.description {
        object.insert("description".into(), Value::String(description.clone()));
    }
    if entry.disabled {
        object.insert("disabled".into(), Value::Bool(true));
    }
    if let Some(Value::Object(extra)) = entry.postman.as_ref().map(to_json) {
        for (key, value) in extra {
            object.entry(key).or_insert(value);
        }
    }
    Value::Object(object)
}

fn auth_params_in(value: Option<&Value>) -> Map<String, Value> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| {
                Some((
                    item.get("key")?.as_str()?.to_string(),
                    item.get("value").cloned().unwrap_or(Value::Null),
                ))
            })
            .collect(),
        Some(Value::Object(object)) => object.clone(),
        _ => Map::new(),
    }
}

pub enum AuthIn {
    Inherit,
    Set(Box<Auth>),
}

pub fn auth_in(value: Option<&Value>, warnings: &mut Vec<String>) -> AuthIn {
    let Some(Value::Object(object)) = value else {
        return AuthIn::Inherit;
    };
    let kind = object
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("noauth");
    let params = auth_params_in(object.get(kind));
    let param = |key: &str| text(params.get(key));
    let mut auth = Auth::default();
    match kind {
        "inherit" => return AuthIn::Inherit,
        "noauth" => auth.none = true,
        "bearer" => auth.bearer = Some(param("token")),
        "basic" => {
            auth.basic = Some(BasicAuth {
                username: param("username"),
                password: param("password"),
            })
        }
        "apikey" => {
            auth.apikey = Some(ApiKeyAuth {
                name: param("key"),
                value: param("value"),
                location: if param("in") == "query" {
                    ApiKeyLocation::Query
                } else {
                    ApiKeyLocation::Header
                },
            })
        }
        kind if PARAM_AUTH_TYPES.contains(&kind) => {
            let map: AuthParams = params
                .iter()
                .map(|(k, v)| (k.clone(), to_yaml(v)))
                .collect();
            if let Some(slot) = auth.params_mut(kind) {
                *slot = Some(map);
            }
            if kind == "ntlm" {
                warnings.push("NTLM auth was imported but lazypost cannot send it yet".into());
            }
        }
        other => {
            warnings.push(format!(
                "auth type '{other}' is kept for export but not applied"
            ));
            auth.postman = Some(to_yaml(&Value::Object(object.clone())));
        }
    }
    AuthIn::Set(Box::new(auth))
}

fn param(key: &str, value: Value) -> Value {
    let kind = match &value {
        Value::Bool(_) => "boolean",
        Value::String(_) => "string",
        _ => "any",
    };
    json!({ "key": key, "value": value, "type": kind })
}

pub fn auth_out(auth: &Auth) -> Option<Value> {
    let kind = auth.kind()?;
    let params: Vec<Value> = match kind {
        "noauth" => return Some(json!({ "type": "noauth" })),
        "bearer" => vec![param(
            "token",
            Value::String(auth.bearer.clone().unwrap_or_default()),
        )],
        "basic" => {
            let basic = auth.basic.clone()?;
            vec![
                param("username", Value::String(basic.username)),
                param("password", Value::String(basic.password)),
            ]
        }
        "apikey" => {
            let key = auth.apikey.clone()?;
            let location = if key.location == ApiKeyLocation::Query {
                "query"
            } else {
                "header"
            };
            vec![
                param("key", Value::String(key.name)),
                param("value", Value::String(key.value)),
                param("in", Value::String(location.into())),
            ]
        }
        kind => auth
            .params(kind)?
            .iter()
            .map(|(k, v)| param(k, to_json(v)))
            .collect(),
    };
    Some(json!({ "type": kind, kind: params }))
}

pub fn auth_out_any(auth: &Auth) -> Option<Value> {
    auth_out(auth).or_else(|| auth.postman.as_ref().map(to_json))
}

pub fn scripts_in(value: Option<&Value>, extras: &mut Map<String, Value>) -> Scripts {
    let mut scripts = Scripts::default();
    let mut kept = Vec::new();
    for event in value.and_then(Value::as_array).into_iter().flatten() {
        let Some(object) = event.as_object() else {
            continue;
        };
        let listen = object
            .get("listen")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let script = object.get("script").and_then(Value::as_object);
        let code = match script.and_then(|s| s.get("exec")) {
            Some(Value::Array(lines)) => Some(
                lines
                    .iter()
                    .map(|l| l.as_str().unwrap_or_default())
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Some(Value::String(code)) => Some(code.clone()),
            _ => None,
        };
        let disabled = object
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let slot = match listen {
            "prerequest" => &mut scripts.pre,
            "test" => &mut scripts.post,
            _ => {
                kept.push(event.clone());
                continue;
            }
        };
        if disabled || slot.is_some() || code.is_none() {
            kept.push(event.clone());
            continue;
        }
        *slot = code;
        let mut meta = object.clone();
        if let Some(Value::Object(mut script)) = meta.remove("script") {
            script.remove("exec");
            if script.get("type").and_then(Value::as_str) == Some("text/javascript") {
                script.remove("type");
            }
            if !script.is_empty() {
                meta.insert("script".into(), Value::Object(script));
            }
        }
        if meta.len() > 1 {
            kept.push(Value::Object(meta));
        }
    }
    if !kept.is_empty() {
        extras.insert("event".into(), Value::Array(kept));
    }
    scripts
}

pub fn scripts_out(scripts: &Scripts, extras: Option<&Map<String, Value>>) -> Vec<Value> {
    let kept: Vec<Value> = extras
        .and_then(|e| e.get("event"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut events = Vec::new();
    let mut used = vec![false; kept.len()];
    for (listen, code) in [("prerequest", &scripts.pre), ("test", &scripts.post)] {
        let Some(code) = code else { continue };
        let meta_index = kept.iter().position(|event| {
            event.get("listen").and_then(Value::as_str) == Some(listen)
                && event.get("script").and_then(|s| s.get("exec")).is_none()
                && !event
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
        });
        let mut event = meta_index
            .and_then(|index| {
                used[index] = true;
                kept[index].as_object().cloned()
            })
            .unwrap_or_default();
        event.insert("listen".into(), Value::String(listen.into()));
        let mut script = event
            .get("script")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        script
            .entry("type")
            .or_insert(Value::String("text/javascript".into()));
        script.insert(
            "exec".into(),
            Value::Array(code.split('\n').map(|l| Value::String(l.into())).collect()),
        );
        event.insert("script".into(), Value::Object(script));
        events.push(Value::Object(event));
    }
    events.extend(
        kept.into_iter()
            .zip(used)
            .filter(|(_, used)| !used)
            .map(|(event, _)| event),
    );
    events
}
