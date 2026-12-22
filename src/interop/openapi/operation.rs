use serde_json::Value;

use super::sample::given;
use super::{list, object, security, text, Spec, BASE_URL};
use crate::workspace::{Body, Entry, KeyValues, RequestDef};

const DEDICATED_HEADERS: [&str; 3] = ["accept", "content-type", "authorization"];

pub fn request<'a>(
    spec: &Spec<'a>,
    method: &str,
    path: &str,
    item: &'a Value,
    definition: &'a Value,
) -> RequestDef {
    let method = method.to_uppercase();
    let name = text(definition, "summary")
        .or_else(|| text(definition, "operationId"))
        .unwrap_or_else(|| format!("{method} {path}"));
    let mut request = RequestDef::new(&name, &method, "");
    request.description = text(definition, "description");
    let parameters = parameters(spec, item, definition);
    let (url, embedded) = url(path);
    request.url = url;
    let mut path_vars = Vec::new();
    let mut vars = Vec::new();
    let mut query = Vec::new();
    let mut headers = Vec::new();
    let mut form = Vec::new();
    for parameter in &parameters {
        let Some(entry) = entry(spec, parameter) else {
            continue;
        };
        match text(parameter, "in").as_deref() {
            Some("path") if embedded.contains(&entry.key) => vars.push(entry),
            Some("path") => path_vars.push(entry),
            Some("query") => query.push(entry),
            Some("header") if DEDICATED_HEADERS.contains(&entry.key.to_lowercase().as_str()) => {}
            Some("header") => headers.push(entry),
            Some("cookie") => headers.push(Entry {
                value: format!("{}={}", entry.key, entry.text()).into(),
                key: "Cookie".into(),
                ..entry
            }),
            Some("formData") => form.push(Entry {
                kind: (text(parameter, "type").as_deref() == Some("file")).then(|| "file".into()),
                ..entry
            }),
            _ => {}
        }
    }
    request.path_vars = KeyValues::from_entries(path_vars);
    request.vars = KeyValues::from_entries(vars);
    request.query = KeyValues::from_entries(query);
    request.headers = KeyValues::from_entries(headers);
    request.body = if spec.is_swagger() {
        swagger_body(spec, definition, &parameters, form)
    } else {
        body(spec, definition)
    };
    request.auth = definition
        .get("security")
        .filter(|own| Some(*own) != spec.root.get("security"))
        .and_then(|own| security::of(spec, Some(own)));
    request
}

fn parameters<'a>(spec: &Spec<'a>, item: &'a Value, definition: &'a Value) -> Vec<&'a Value> {
    let identity = |value: &Value| (text(value, "name"), text(value, "in"));
    let mut parameters: Vec<&Value> = Vec::new();
    for parameter in list(item, "parameters").chain(list(definition, "parameters")) {
        let parameter = spec.follow(parameter);
        match parameters
            .iter_mut()
            .find(|known| identity(known) == identity(parameter))
        {
            Some(known) => *known = parameter,
            None => parameters.push(parameter),
        }
    }
    parameters
}

fn url(path: &str) -> (String, Vec<String>) {
    let mut embedded = Vec::new();
    let segments: Vec<String> = path
        .split('/')
        .map(|segment| {
            let whole = segment
                .strip_prefix('{')
                .and_then(|rest| rest.strip_suffix('}'))
                .filter(|name| !name.contains(['{', '}']));
            if let Some(name) = whole {
                return format!(":{name}");
            }
            let mut text = String::new();
            let mut rest = segment;
            while let Some((before, after)) = rest.split_once('{') {
                let Some((name, tail)) = after.split_once('}') else {
                    break;
                };
                text.push_str(&format!("{before}{{{{{name}}}}}"));
                embedded.push(name.to_string());
                rest = tail;
            }
            text + rest
        })
        .collect();
    (
        format!("{{{{{BASE_URL}}}}}{}", segments.join("/")),
        embedded,
    )
}

fn entry<'a>(spec: &Spec<'a>, parameter: &'a Value) -> Option<Entry> {
    let name = text(parameter, "name")?;
    let schema = parameter.get("schema").unwrap_or(parameter);
    let value = given(parameter)
        .or_else(|| {
            object(parameter.get("examples"))
                .next()
                .and_then(|(_, example)| spec.follow(example).get("value").cloned())
        })
        .unwrap_or_else(|| spec.sample(schema));
    let required = parameter.get("required") == Some(&Value::Bool(true));
    Some(Entry {
        disabled: !required,
        description: text(parameter, "description"),
        ..Entry::new(name, flat(&value))
    })
}

fn flat(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(flat).collect::<Vec<_>>().join(","),
        other => other.to_string(),
    }
}

fn is_json(media: &str) -> bool {
    let media = media.split(';').next().unwrap_or("").trim();
    media.ends_with("/json") || media.ends_with("+json")
}

fn body<'a>(spec: &Spec<'a>, definition: &'a Value) -> Option<Body> {
    let content = spec
        .follow(definition.get("requestBody")?)
        .get("content")?
        .as_object()?;
    let (media, details) = content
        .iter()
        .find(|(media, _)| is_json(media))
        .or_else(|| content.iter().next())?;
    let schema = details.get("schema").unwrap_or(&Value::Null);
    let value = details
        .get("example")
        .cloned()
        .or_else(|| {
            object(details.get("examples"))
                .next()
                .and_then(|(_, example)| spec.follow(example).get("value").cloned())
        })
        .unwrap_or_else(|| spec.sample(schema));
    Some(with_media(spec, media, schema, value))
}

fn with_media<'a>(spec: &Spec<'a>, media: &str, schema: &'a Value, value: Value) -> Body {
    if is_json(media) {
        return Body {
            json: serde_yaml::to_value(&value).ok(),
            content_type: (media != "application/json").then(|| media.to_string()),
            ..Body::default()
        };
    }
    let fields = || -> KeyValues {
        let properties = spec.follow(schema).get("properties");
        KeyValues::from_entries(
            object(Some(&value))
                .map(|(name, value)| {
                    let is_file = properties
                        .and_then(|properties| properties.get(name))
                        .is_some_and(|property| is_binary(spec.follow(property)));
                    Entry {
                        kind: is_file.then(|| "file".to_string()),
                        ..Entry::new(
                            name,
                            if is_file {
                                "file.bin".to_string()
                            } else {
                                flat(value)
                            },
                        )
                    }
                })
                .collect(),
        )
    };
    match media {
        "application/x-www-form-urlencoded" => Body {
            form: Some(fields()),
            ..Body::default()
        },
        "multipart/form-data" => Body {
            multipart: Some(fields()),
            ..Body::default()
        },
        _ if is_binary(spec.follow(schema)) => Body {
            file: Some("file.bin".into()),
            content_type: Some(media.to_string()),
            ..Body::default()
        },
        _ => Body {
            raw: Some(flat(&value)),
            content_type: Some(media.to_string()),
            ..Body::default()
        },
    }
}

fn is_binary(schema: &Value) -> bool {
    matches!(text(schema, "format").as_deref(), Some("binary" | "byte"))
        || schema.get("contentMediaType").is_some()
}

fn swagger_body<'a>(
    spec: &Spec<'a>,
    definition: &'a Value,
    parameters: &[&'a Value],
    form: Vec<Entry>,
) -> Option<Body> {
    let consumes = list(definition, "consumes")
        .chain(list(spec.root, "consumes"))
        .find_map(Value::as_str);
    if !form.is_empty() {
        let multipart = consumes == Some("multipart/form-data") || form.iter().any(Entry::is_file);
        let fields = Some(KeyValues::from_entries(form));
        return Some(if multipart {
            Body {
                multipart: fields,
                ..Body::default()
            }
        } else {
            Body {
                form: fields,
                ..Body::default()
            }
        });
    }
    let parameter = parameters
        .iter()
        .find(|parameter| text(parameter, "in").as_deref() == Some("body"))?;
    let schema = parameter.get("schema")?;
    let media = consumes.unwrap_or("application/json");
    Some(with_media(spec, media, schema, spec.sample(schema)))
}
