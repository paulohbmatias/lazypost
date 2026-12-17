use serde_json::{json, Value};

use super::fields::to_yaml;
use crate::workspace::{scalar_to_string, Entry, Environment, KeyValues};

pub struct ImportedEnvironment {
    pub name: String,
    pub entries: Vec<(Entry, bool)>,
}

pub fn import(json: &Value) -> Result<ImportedEnvironment, String> {
    let name = json
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("imported")
        .to_string();
    let values = json
        .get("values")
        .and_then(Value::as_array)
        .ok_or("the environment has no values")?;
    let entries = values
        .iter()
        .filter_map(|item| {
            let key = item.get("key")?.as_str()?.to_string();
            let mut entry = Entry::new(key, "");
            entry.value = match item.get("value") {
                Some(Value::String(text)) => serde_yaml::Value::String(text.clone()),
                Some(Value::Null) | None => serde_yaml::Value::String(String::new()),
                Some(other) => to_yaml(other),
            };
            entry.disabled = item.get("enabled").and_then(Value::as_bool) == Some(false);
            let secret = item.get("type").and_then(Value::as_str) == Some("secret");
            Some((entry, secret))
        })
        .collect();
    Ok(ImportedEnvironment { name, entries })
}

pub fn import_globals(json: &Value) -> Result<KeyValues, String> {
    let environment = import(json)?;
    Ok(KeyValues::from_entries(
        environment
            .entries
            .into_iter()
            .map(|(entry, _)| entry)
            .collect(),
    ))
}

fn value(entry: &Entry, secret: bool) -> Value {
    json!({
        "key": entry.key,
        "value": scalar_to_string(&entry.value),
        "type": if secret { "secret" } else { "default" },
        "enabled": !entry.disabled,
    })
}

fn document(name: &str, values: Vec<Value>, scope: &str) -> Value {
    json!({
        "id": uuid::Uuid::new_v4().to_string(),
        "name": name,
        "values": values,
        "_postman_variable_scope": scope,
        "_postman_exported_at": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        "_postman_exported_using": concat!("lazypost/", env!("CARGO_PKG_VERSION")),
    })
}

pub fn export(environment: &Environment) -> Value {
    let values = environment
        .entries
        .iter()
        .map(|entry| value(entry, environment.secret.contains(&entry.key)))
        .collect();
    document(&environment.name, values, "environment")
}

pub fn export_globals(globals: &KeyValues) -> Value {
    document(
        "Globals",
        globals.entries().iter().map(|e| value(e, false)).collect(),
        "globals",
    )
}

pub fn is_environment(json: &Value) -> bool {
    json.get("_postman_variable_scope").and_then(Value::as_str) == Some("environment")
        || (json.get("values").is_some()
            && json.get("info").is_none()
            && json.get("_postman_variable_scope").is_none())
}

pub fn is_globals(json: &Value) -> bool {
    json.get("_postman_variable_scope").and_then(Value::as_str) == Some("globals")
}
