use serde_json::{json, Map, Value};

pub fn split_outside_vars(text: &str, separator: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut depth = 0usize;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '{' && chars.peek() == Some(&'{') {
            chars.next();
            depth += 1;
            if let Some(part) = parts.last_mut() {
                part.push_str("{{");
            }
        } else if ch == '}' && chars.peek() == Some(&'}') && depth > 0 {
            chars.next();
            depth -= 1;
            if let Some(part) = parts.last_mut() {
                part.push_str("}}");
            }
        } else if ch == separator && depth == 0 {
            parts.push(String::new());
        } else {
            if let Some(part) = parts.last_mut() {
                part.push(ch);
            }
        }
    }
    parts
}

fn find_outside_vars(text: &str, targets: &[char]) -> Option<usize> {
    let mut depth = 0usize;
    let bytes: Vec<(usize, char)> = text.char_indices().collect();
    let mut index = 0;
    while index < bytes.len() {
        let (offset, ch) = bytes[index];
        let next = bytes.get(index + 1).map(|(_, c)| *c);
        if ch == '{' && next == Some('{') {
            depth += 1;
            index += 2;
            continue;
        }
        if ch == '}' && next == Some('}') && depth > 0 {
            depth -= 1;
            index += 2;
            continue;
        }
        if depth == 0 && targets.contains(&ch) {
            return Some(offset);
        }
        index += 1;
    }
    None
}

pub struct RawParts {
    pub base: String,
    pub query: Option<String>,
    pub hash: Option<String>,
}

pub fn split_raw(raw: &str) -> RawParts {
    let (rest, hash) = match find_outside_vars(raw, &['#']) {
        Some(index) => (&raw[..index], Some(raw[index + 1..].to_string())),
        None => (raw, None),
    };
    let (base, query) = match find_outside_vars(rest, &['?']) {
        Some(index) => (
            rest[..index].to_string(),
            Some(rest[index + 1..].to_string()),
        ),
        None => (rest.to_string(), None),
    };
    RawParts { base, query, hash }
}

pub fn parse_query(query: &str) -> Vec<Value> {
    split_outside_vars(query, '&')
        .into_iter()
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) => json!({ "key": key, "value": value }),
            None => json!({ "key": pair, "value": null }),
        })
        .collect()
}

pub fn query_string(entries: &[Value]) -> String {
    entries
        .iter()
        .filter(|entry| {
            !entry
                .get("disabled")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        })
        .map(|entry| {
            let key = entry.get("key").and_then(Value::as_str).unwrap_or_default();
            match entry.get("value") {
                Some(Value::Null) | None => key.to_string(),
                Some(Value::String(value)) => format!("{key}={value}"),
                Some(other) => format!("{key}={other}"),
            }
        })
        .collect::<Vec<_>>()
        .join("&")
}

pub fn build(base: &str, query: &[Value], variables: &[Value]) -> Value {
    let parts = split_raw(base);
    let mut raw = parts.base.clone();
    let enabled = query_string(query);
    if !enabled.is_empty() {
        raw.push('?');
        raw.push_str(&enabled);
    }
    if let Some(hash) = &parts.hash {
        raw.push('#');
        raw.push_str(hash);
    }
    let mut object = Map::new();
    object.insert("raw".into(), Value::String(raw));
    let mut rest = parts.base.as_str();
    if let Some(index) = rest.find("://") {
        object.insert("protocol".into(), Value::String(rest[..index].to_string()));
        rest = &rest[index + 3..];
    }
    let (authority, path) = match find_outside_vars(rest, &['/']) {
        Some(index) => (&rest[..index], Some(&rest[index + 1..])),
        None => (rest, None),
    };
    let authority = authority
        .rsplit_once('@')
        .map(|(_, host)| host)
        .unwrap_or(authority);
    let (host, port) = match find_outside_vars(authority, &[':']) {
        Some(index) => (&authority[..index], Some(&authority[index + 1..])),
        None => (authority, None),
    };
    if !host.is_empty() {
        let segments: Vec<Value> = split_outside_vars(host, '.')
            .into_iter()
            .map(Value::String)
            .collect();
        object.insert("host".into(), Value::Array(segments));
    }
    if let Some(port) = port.filter(|p| !p.is_empty()) {
        object.insert("port".into(), Value::String(port.to_string()));
    }
    if let Some(path) = path {
        let segments: Vec<Value> = split_outside_vars(path, '/')
            .into_iter()
            .map(Value::String)
            .collect();
        object.insert("path".into(), Value::Array(segments));
    }
    if !query.is_empty() {
        object.insert("query".into(), Value::Array(query.to_vec()));
    }
    if let Some(hash) = parts.hash {
        object.insert("hash".into(), Value::String(hash));
    }
    if !variables.is_empty() {
        object.insert("variable".into(), Value::Array(variables.to_vec()));
    }
    Value::Object(object)
}

pub fn raw_from_object(object: &Map<String, Value>) -> String {
    if let Some(raw) = object.get("raw").and_then(Value::as_str) {
        return raw.to_string();
    }
    let join = |key: &str, separator: &str| -> Option<String> {
        match object.get(key)? {
            Value::Array(items) => Some(
                items
                    .iter()
                    .map(|v| {
                        v.as_str().map(str::to_string).unwrap_or_else(|| {
                            v.get("value")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string()
                        })
                    })
                    .collect::<Vec<_>>()
                    .join(separator),
            ),
            Value::String(text) => Some(text.clone()),
            _ => None,
        }
    };
    let mut raw = String::new();
    if let Some(protocol) = object.get("protocol").and_then(Value::as_str) {
        raw.push_str(protocol);
        raw.push_str("://");
    }
    raw.push_str(&join("host", ".").unwrap_or_default());
    if let Some(port) = object.get("port").and_then(Value::as_str) {
        raw.push(':');
        raw.push_str(port);
    }
    if let Some(path) = join("path", "/") {
        raw.push('/');
        raw.push_str(path.trim_start_matches('/'));
    }
    if let Some(Value::Array(query)) = object.get("query") {
        let text = query_string(query);
        if !text.is_empty() {
            raw.push('?');
            raw.push_str(&text);
        }
    }
    if let Some(hash) = object.get("hash").and_then(Value::as_str) {
        raw.push('#');
        raw.push_str(hash);
    }
    raw
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_postman_url_objects() {
        let query = vec![
            json!({ "key": "page", "value": "2" }),
            json!({ "key": "debug", "value": "1", "disabled": true }),
        ];
        let url = build(
            "{{base.url}}/users/:id#top",
            &query,
            &[json!({ "key": "id", "value": "7" })],
        );
        assert_eq!(url["raw"], "{{base.url}}/users/:id?page=2#top");
        assert_eq!(url["host"], json!(["{{base.url}}"]));
        assert_eq!(url["path"], json!(["users", ":id"]));
        assert_eq!(url["hash"], "top");
        let url = build("https://api.example.com:8443/v1/", &[], &[]);
        assert_eq!(url["protocol"], "https");
        assert_eq!(url["host"], json!(["api", "example", "com"]));
        assert_eq!(url["port"], "8443");
        assert_eq!(url["path"], json!(["v1", ""]));
    }

    #[test]
    fn rebuilds_raw_when_missing() {
        let object = json!({ "protocol": "https", "host": ["a", "test"], "path": ["x"], "query": [{ "key": "q", "value": "1" }] });
        assert_eq!(
            raw_from_object(object.as_object().unwrap()),
            "https://a.test/x?q=1"
        );
    }
}
