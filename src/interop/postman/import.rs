use serde_json::{Map, Value};
use serde_yaml::Value as Yaml;

use super::fields::{
    auth_in, description_in, entries_in, scripts_in, text, to_yaml, AuthIn, ListKind,
};
use super::url::{parse_query, raw_from_object, split_raw};
use crate::interop::{ImportedItem, ImportedTree};
use crate::workspace::{Auth, Body, FolderConfig, GraphQl, KeyValues, RequestDef, WorkspaceConfig};

pub struct Context {
    pub warnings: Vec<String>,
}

fn extras_value(extras: Map<String, Value>) -> Option<Yaml> {
    (!extras.is_empty()).then(|| to_yaml(&Value::Object(extras)))
}

fn auth(value: Option<&Value>, context: &mut Context) -> Option<Auth> {
    match auth_in(value, &mut context.warnings) {
        AuthIn::Inherit => None,
        AuthIn::Set(auth) => Some(*auth),
    }
}

pub fn collection(json: &Value, context: &mut Context) -> Result<ImportedTree, String> {
    let object = json
        .as_object()
        .ok_or("the collection is not a JSON object")?;
    if object.contains_key("requests") && !object.contains_key("item") {
        return Err("Postman v1 collections are not supported: open it in Postman and export it as Collection v2.1".into());
    }
    let mut extras = object.clone();
    let mut info = match extras.remove("info") {
        Some(Value::Object(info)) => info,
        _ => Map::new(),
    };
    let name = info.remove("name").map(|n| text(Some(&n)));
    let mut description_extras = Map::new();
    let description = description_in(info.remove("description").as_ref(), &mut description_extras);
    extras.extend(description_extras);
    if !info.is_empty() {
        extras.insert("info".into(), Value::Object(info));
    }
    let items = items(extras.remove("item").as_ref(), context);
    let auth = auth(extras.remove("auth").as_ref(), context);
    let scripts = scripts_in(extras.remove("event").as_ref(), &mut extras);
    let vars = entries_in(extras.remove("variable").as_ref(), ListKind::Variable);
    let config = WorkspaceConfig {
        name,
        description,
        vars,
        auth,
        scripts,
        postman: extras_value(extras),
        ..WorkspaceConfig::default()
    };
    Ok(ImportedTree { config, items })
}

fn items(value: Option<&Value>, context: &mut Context) -> Vec<ImportedItem> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_object())
        .map(|item| {
            if item.contains_key("item") || !item.contains_key("request") {
                folder(item, context)
            } else {
                ImportedItem::Request(Box::new(request(item, context)))
            }
        })
        .collect()
}

fn folder(object: &Map<String, Value>, context: &mut Context) -> ImportedItem {
    let mut extras = object.clone();
    let name = extras.remove("name").map(|n| text(Some(&n)));
    let description = description_in(extras.remove("description").as_ref(), &mut extras);
    let items = items(extras.remove("item").as_ref(), context);
    let auth = auth(extras.remove("auth").as_ref(), context);
    let scripts = scripts_in(extras.remove("event").as_ref(), &mut extras);
    let vars = entries_in(extras.remove("variable").as_ref(), ListKind::Variable);
    ImportedItem::Folder {
        config: Box::new(FolderConfig {
            name,
            description,
            vars,
            auth,
            scripts,
            postman: extras_value(extras),
        }),
        items,
    }
}

fn request(object: &Map<String, Value>, context: &mut Context) -> RequestDef {
    let mut extras = object.clone();
    let name = extras
        .remove("name")
        .map(|n| text(Some(&n)))
        .unwrap_or_else(|| "request".into());
    let mut description = description_in(extras.remove("description").as_ref(), &mut extras);
    if description.is_some() {
        extras.insert("descriptionOnItem".into(), Value::Bool(true));
    }
    let scripts = scripts_in(extras.remove("event").as_ref(), &mut extras);
    let vars = entries_in(extras.remove("variable").as_ref(), ListKind::Variable);
    if matches!(extras.get("response"), Some(Value::Array(list)) if list.is_empty()) {
        extras.remove("response");
    }
    let mut def = RequestDef::new(&name, "GET", "");
    def.scripts = scripts;
    def.vars = vars;

    let mut request = match extras.remove("request") {
        Some(Value::String(url)) => {
            let mut map = Map::new();
            map.insert("url".into(), Value::String(url));
            map
        }
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    };
    def.method = request
        .remove("method")
        .and_then(|m| m.as_str().map(str::to_uppercase))
        .unwrap_or_else(|| "GET".into());
    url_in(request.remove("url").as_ref(), &mut def);
    def.headers = entries_in(request.remove("header").as_ref(), ListKind::Header);
    def.body = request.remove("body").and_then(|body| body_in(&body));
    def.auth = auth(request.remove("auth").as_ref(), context);
    if let Some(request_description) = request.remove("description") {
        let mut scratch = Map::new();
        let text = description_in(Some(&request_description), &mut scratch);
        if description.is_none() {
            description = text;
            extras.extend(scratch);
        } else {
            request.insert("description".into(), request_description);
        }
    }
    def.description = description;
    if !request.is_empty() {
        extras.insert("request".into(), Value::Object(request));
    }
    if let Some(Value::Object(mut behavior)) = extras.remove("protocolProfileBehavior") {
        if let Some(follow) = behavior.remove("followRedirects").and_then(|v| v.as_bool()) {
            def.options.follow_redirects = Some(follow);
        }
        if let Some(strict) = behavior.remove("strictSSL").and_then(|v| v.as_bool()) {
            def.options.insecure = Some(!strict);
        }
        if !behavior.is_empty() {
            extras.insert("protocolProfileBehavior".into(), Value::Object(behavior));
        }
    }
    def.postman = extras_value(extras);
    def
}

fn url_in(value: Option<&Value>, def: &mut RequestDef) {
    let (raw, query, variables) = match value {
        Some(Value::String(raw)) => (raw.clone(), None, None),
        Some(Value::Object(object)) => (
            raw_from_object(object),
            object.get("query").cloned(),
            object.get("variable").cloned(),
        ),
        _ => (String::new(), None, None),
    };
    let parts = split_raw(&raw);
    let query = query.unwrap_or_else(|| {
        Value::Array(parts.query.as_deref().map(parse_query).unwrap_or_default())
    });
    def.url = match parts.hash {
        Some(hash) => format!("{}#{hash}", parts.base),
        None => parts.base,
    };
    def.query = entries_in(Some(&query), ListKind::Query);
    def.path_vars = entries_in(variables.as_ref(), ListKind::PathVariable);
}

fn body_in(value: &Value) -> Option<Body> {
    let mut object = value.as_object()?.clone();
    if object.is_empty() {
        return None;
    }
    let mode = object
        .remove("mode")
        .and_then(|m| m.as_str().map(str::to_string));
    let mut body = Body {
        disabled: object
            .remove("disabled")
            .and_then(|d| d.as_bool())
            .unwrap_or(false),
        ..Body::default()
    };
    match mode.as_deref() {
        Some("raw") => {
            body.raw = Some(text(object.remove("raw").as_ref()));
            if let Some(Value::Object(mut options)) = object.remove("options") {
                if let Some(Value::Object(mut raw)) = options.remove("raw") {
                    body.language = raw
                        .remove("language")
                        .and_then(|l| l.as_str().map(str::to_string));
                    if !raw.is_empty() {
                        options.insert("raw".into(), Value::Object(raw));
                    }
                }
                if !options.is_empty() {
                    object.insert("options".into(), Value::Object(options));
                }
            }
        }
        Some("urlencoded") => {
            body.form = Some(entries_in(
                object.remove("urlencoded").as_ref(),
                ListKind::Form,
            ))
        }
        Some("formdata") => {
            body.multipart = Some(entries_in(
                object.remove("formdata").as_ref(),
                ListKind::Multipart,
            ))
        }
        Some("file") => {
            let file = object.remove("file");
            body.file = Some(text(file.as_ref().and_then(|f| f.get("src"))));
            if let Some(Value::Object(mut file)) = file {
                file.remove("src");
                if !file.is_empty() {
                    object.insert("file".into(), Value::Object(file));
                }
            }
        }
        Some("graphql") => {
            let graphql = object.remove("graphql").unwrap_or(Value::Null);
            let variables = match graphql.get("variables") {
                None | Some(Value::Null) => None,
                Some(Value::String(text)) => Some(Yaml::String(text.clone())),
                Some(other) => Some(Yaml::String(
                    serde_json::to_string_pretty(other).unwrap_or_default(),
                )),
            };
            body.graphql = Some(GraphQl {
                query: text(graphql.get("query")),
                variables,
                operation_name: None,
            });
        }
        Some(other) => {
            object.insert("mode".into(), Value::String(other.into()));
        }
        None => {}
    }
    if !object.is_empty() {
        body.postman = Some(to_yaml(&Value::Object(object)));
    }
    let _ = KeyValues::default();
    Some(body)
}
