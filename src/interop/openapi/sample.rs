use serde_json::{json, Map, Value};

use super::{list, Spec};

const MAX_DEPTH: usize = 8;

impl<'a> Spec<'a> {
    pub fn sample(&self, schema: &'a Value) -> Value {
        self.sample_at(schema, &mut Vec::new())
    }

    fn sample_at(&self, schema: &'a Value, open: &mut Vec<*const Value>) -> Value {
        let schema = self.follow(schema);
        let identity: *const Value = schema;
        if open.len() >= MAX_DEPTH || open.contains(&identity) {
            return Value::Null;
        }
        if let Some(value) = given(schema) {
            return value;
        }
        open.push(identity);
        let value = self.build(schema, open);
        open.pop();
        value
    }

    fn build(&self, schema: &'a Value, open: &mut Vec<*const Value>) -> Value {
        if schema.get("allOf").is_some() {
            let mut merged = Map::new();
            for part in list(schema, "allOf") {
                if let Value::Object(fields) = self.sample_at(part, open) {
                    merged.extend(fields);
                }
            }
            merged.extend(self.properties(schema, open));
            return Value::Object(merged);
        }
        let choice = list(schema, "oneOf")
            .chain(list(schema, "anyOf"))
            .find(|option| option.get("type").and_then(Value::as_str) != Some("null"));
        if let Some(choice) = choice {
            return self.sample_at(choice, open);
        }
        match kind(schema) {
            "object" => Value::Object(self.properties(schema, open)),
            "array" => match schema.get("items") {
                Some(items) => match self.sample_at(items, open) {
                    Value::Null => json!([]),
                    item => json!([item]),
                },
                None => json!([]),
            },
            "integer" | "number" => schema.get("minimum").cloned().unwrap_or(json!(0)),
            "boolean" => json!(true),
            "null" => Value::Null,
            _ => json!(string(schema)),
        }
    }

    fn properties(&self, schema: &'a Value, open: &mut Vec<*const Value>) -> Map<String, Value> {
        super::object(schema.get("properties"))
            .filter(|(_, property)| {
                self.follow(property).get("readOnly") != Some(&Value::Bool(true))
            })
            .map(|(name, property)| (name.clone(), self.sample_at(property, open)))
            .collect()
    }
}

pub fn given(schema: &Value) -> Option<Value> {
    ["example", "default", "const"]
        .iter()
        .find_map(|key| schema.get(*key))
        .or_else(|| list(schema, "examples").next())
        .or_else(|| list(schema, "enum").next())
        .cloned()
}

fn kind(schema: &Value) -> &str {
    let declared = match schema.get("type") {
        Some(Value::String(kind)) => Some(kind.as_str()),
        Some(Value::Array(kinds)) => kinds
            .iter()
            .filter_map(Value::as_str)
            .find(|kind| *kind != "null"),
        _ => None,
    };
    declared.unwrap_or(if schema.get("properties").is_some() {
        "object"
    } else if schema.get("items").is_some() {
        "array"
    } else {
        "string"
    })
}

fn string(schema: &Value) -> &'static str {
    match schema.get("format").and_then(Value::as_str) {
        Some("date-time") => "2026-01-01T00:00:00Z",
        Some("date") => "2026-01-01",
        Some("time") => "12:00:00Z",
        Some("uuid") => "00000000-0000-4000-8000-000000000000",
        Some("email") => "user@example.com",
        Some("uri" | "url") => "https://example.com",
        Some("hostname") => "example.com",
        Some("ipv4") => "192.0.2.1",
        Some("ipv6") => "2001:db8::1",
        _ => "string",
    }
}
