use rhai::{Dynamic, EvalAltResult, Map};

use crate::vars::VarMap;

pub fn to_text(value: &Dynamic) -> String {
    if value.is_unit() {
        return String::new();
    }
    if value.is_string() {
        return value.clone().into_string().unwrap_or_default();
    }
    if value.is_map() || value.is_array() {
        return serde_json::to_string(value).unwrap_or_else(|_| value.to_string());
    }
    value.to_string()
}

pub fn var_map_to_map(map: &VarMap) -> Map {
    map.iter()
        .map(|(key, value)| (key.as_str().into(), Dynamic::from(value.clone())))
        .collect()
}

pub fn pairs_to_map(pairs: &[(String, String)], lowercase_keys: bool) -> Map {
    let mut map = Map::new();
    for (key, value) in pairs {
        let key = if lowercase_keys {
            key.to_ascii_lowercase()
        } else {
            key.clone()
        };
        let merged = match map.get(key.as_str()) {
            Some(existing) => format!("{}, {value}", to_text(existing)),
            None => value.clone(),
        };
        map.insert(key.into(), Dynamic::from(merged));
    }
    map
}

pub fn map_to_var_map(value: &Dynamic) -> Option<VarMap> {
    let map = value.clone().try_cast::<Map>()?;
    Some(
        map.iter()
            .map(|(key, value)| (key.to_string(), to_text(value)))
            .collect(),
    )
}

pub fn json_to_dynamic(value: &serde_json::Value) -> Dynamic {
    rhai::serde::to_dynamic(value).unwrap_or(Dynamic::UNIT)
}

pub fn parse_json(text: &str) -> Result<Dynamic, Box<EvalAltResult>> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}"))?;
    rhai::serde::to_dynamic(value)
}

pub fn error_message(error: &EvalAltResult) -> String {
    match error {
        EvalAltResult::ErrorRuntime(value, _) => to_text(value),
        EvalAltResult::ErrorInFunctionCall(_, _, inner, _) => error_message(inner),
        other => other.to_string(),
    }
}
