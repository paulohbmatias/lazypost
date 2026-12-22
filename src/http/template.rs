use serde_json::{json, Value as Json};

use super::headers::{self, CONTENT_TYPE};
use crate::vars::VarMap;
use crate::workspace::{
    scalar_to_string, to_var_map, Auth, Body, Entry, FolderConfig, GrpcSource, KeyValues, Options,
    RequestDef, WorkspaceConfig,
};

pub const JSON_CONTENT_TYPE: &str = "application/json";
pub const FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded";
pub const TEXT_CONTENT_TYPE: &str = "text/plain";

pub type Pairs = Vec<(String, String)>;

#[derive(Debug, Clone, PartialEq)]
pub struct PartTemplate {
    pub name: String,
    pub value: String,
    pub file: bool,
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BodyTemplate {
    Empty,
    Json(Json),
    Raw {
        text: String,
        content_type: Option<&'static str>,
    },
    Form(Pairs),
    Multipart(Vec<PartTemplate>),
    File(String),
}

pub fn language_content_type(language: Option<&str>) -> Option<&'static str> {
    Some(match language? {
        "json" => JSON_CONTENT_TYPE,
        "javascript" => "application/javascript",
        "html" => "text/html",
        "xml" => "application/xml",
        "text" => TEXT_CONTENT_TYPE,
        _ => return None,
    })
}

fn parts(values: &KeyValues) -> Vec<PartTemplate> {
    values
        .enabled()
        .into_iter()
        .flat_map(|entry: Entry| {
            let content_type = entry.content_type.clone();
            let file = entry.is_file();
            let values: Vec<String> = match (&entry.value, file) {
                (serde_yaml::Value::Sequence(items), true) => {
                    items.iter().map(scalar_to_string).collect()
                }
                _ => vec![entry.text()],
            };
            values
                .into_iter()
                .map(move |value| match value.strip_prefix('@') {
                    Some(path) if !file => PartTemplate {
                        name: entry.key.clone(),
                        value: path.to_string(),
                        file: true,
                        content_type: content_type.clone(),
                    },
                    _ => PartTemplate {
                        name: entry.key.clone(),
                        value,
                        file,
                        content_type: content_type.clone(),
                    },
                })
        })
        .collect()
}

fn message_template(value: &serde_yaml::Value) -> Result<BodyTemplate, String> {
    match value {
        serde_yaml::Value::Mapping(_) | serde_yaml::Value::Sequence(_) => {
            serde_json::to_value(value)
                .map(BodyTemplate::Json)
                .map_err(|e| format!("messages: {e}"))
        }
        text => Ok(BodyTemplate::Raw {
            text: scalar_to_string(text),
            content_type: None,
        }),
    }
}

fn graphql_variables(variables: Option<&serde_yaml::Value>) -> Result<Json, String> {
    match variables {
        None => Ok(Json::Null),
        Some(serde_yaml::Value::String(text)) if text.trim().is_empty() => Ok(Json::Null),
        Some(serde_yaml::Value::String(text)) => {
            serde_json::from_str(text).map_err(|e| format!("body.graphql.variables: {e}"))
        }
        Some(value) => {
            serde_json::to_value(value).map_err(|e| format!("body.graphql.variables: {e}"))
        }
    }
}

impl BodyTemplate {
    fn from_body(body: &Body) -> Result<BodyTemplate, String> {
        let kinds = [
            body.json.is_some(),
            body.raw.is_some(),
            body.form.is_some(),
            body.multipart.is_some(),
            body.file.is_some(),
            body.graphql.is_some(),
        ];
        if kinds.iter().filter(|present| **present).count() > 1 {
            return Err("body: use only one of json, raw, form, multipart, file or graphql".into());
        }
        if body.disabled {
            return Ok(BodyTemplate::Empty);
        }
        if let Some(value) = &body.json {
            return serde_json::to_value(value)
                .map(BodyTemplate::Json)
                .map_err(|e| format!("body.json: {e}"));
        }
        if let Some(graphql) = &body.graphql {
            let mut payload = json!({
                "query": graphql.query,
                "variables": graphql_variables(graphql.variables.as_ref())?,
            });
            if let Some(operation) = &graphql.operation_name {
                payload["operationName"] = Json::String(operation.clone());
            }
            return Ok(BodyTemplate::Json(payload));
        }
        Ok(if let Some(text) = &body.raw {
            BodyTemplate::Raw {
                text: text.clone(),
                content_type: language_content_type(body.language.as_deref())
                    .or(Some(TEXT_CONTENT_TYPE)),
            }
        } else if let Some(values) = &body.form {
            BodyTemplate::Form(values.pairs())
        } else if let Some(values) = &body.multipart {
            BodyTemplate::Multipart(parts(values))
        } else if let Some(path) = &body.file {
            BodyTemplate::File(path.clone())
        } else {
            BodyTemplate::Empty
        })
    }

    pub fn default_content_type(&self) -> Option<&'static str> {
        match self {
            BodyTemplate::Json(_) => Some(JSON_CONTENT_TYPE),
            BodyTemplate::Raw { content_type, .. } => *content_type,
            BodyTemplate::Form(_) => Some(FORM_CONTENT_TYPE),
            BodyTemplate::File(_) => Some("application/octet-stream"),
            BodyTemplate::Empty | BodyTemplate::Multipart(_) => None,
        }
    }

    pub fn editable_text(&self) -> Option<String> {
        match self {
            BodyTemplate::Json(value) => serde_json::to_string_pretty(value).ok(),
            BodyTemplate::Raw { text, .. } => Some(text.clone()),
            BodyTemplate::Form(pairs) => Some(
                pairs
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect::<Vec<_>>()
                    .join("&"),
            ),
            BodyTemplate::Empty | BodyTemplate::Multipart(_) | BodyTemplate::File(_) => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RequestTemplate {
    pub method: String,
    pub url: String,
    pub path_vars: VarMap,
    pub query: Pairs,
    pub headers: Pairs,
    pub body: BodyTemplate,
    pub auth: Option<Auth>,
    pub options: Options,
    pub messages: Vec<BodyTemplate>,
    pub grpc: GrpcSource,
}

pub fn effective_auth(
    def: &RequestDef,
    folders: &[FolderConfig],
    config: &WorkspaceConfig,
) -> Option<Auth> {
    def.auth
        .iter()
        .chain(
            folders
                .iter()
                .rev()
                .filter_map(|folder| folder.auth.as_ref()),
        )
        .chain(config.auth.iter())
        .next()
        .filter(|auth| !auth.none)
        .cloned()
}

pub fn set_header(headers: &mut Pairs, name: &str, value: String) {
    headers.retain(|(key, _)| !key.eq_ignore_ascii_case(name));
    headers.push((name.to_string(), value));
}

impl RequestTemplate {
    pub fn new(
        def: &RequestDef,
        folders: &[FolderConfig],
        config: &WorkspaceConfig,
    ) -> Result<RequestTemplate, String> {
        let body = match &def.body {
            Some(body) => BodyTemplate::from_body(body)?,
            None => BodyTemplate::Empty,
        };
        let own = def.headers.pairs();
        let mut headers: Pairs = config
            .headers
            .pairs()
            .into_iter()
            .filter(|(name, _)| !own.iter().any(|(key, _)| key.eq_ignore_ascii_case(name)))
            .collect();
        headers.extend(own);
        if let Some(content_type) = def.body.as_ref().and_then(|b| b.content_type.clone()) {
            set_header(&mut headers, CONTENT_TYPE, content_type);
        }
        Ok(RequestTemplate {
            method: def.method.clone(),
            url: def.url.clone(),
            path_vars: to_var_map(&def.path_vars),
            query: def.query.pairs(),
            headers,
            body,
            auth: effective_auth(def, folders, config),
            options: config.options.overridden_by(&def.options),
            messages: def
                .messages
                .iter()
                .map(message_template)
                .collect::<Result<_, _>>()?,
            grpc: def.grpc.clone().unwrap_or_default(),
        })
    }

    pub fn to_script_value(&self, name: &str) -> Json {
        json!({
            "name": name,
            "method": self.method,
            "url": self.url,
            "query": pairs_to_json(&self.query),
            "headers": pairs_to_json(&self.headers),
            "body": self.body.editable_text(),
        })
    }

    pub fn apply_script_value(&mut self, value: &Json) {
        let Some(map) = value.as_object() else {
            return;
        };
        if let Some(method) = map.get("method") {
            self.method = json_text(method);
        }
        if let Some(url) = map.get("url") {
            self.url = json_text(url);
        }
        if let Some(query) = map.get("query").and_then(json_to_pairs) {
            self.query = query;
        }
        if let Some(headers) = map.get("headers").and_then(json_to_pairs) {
            self.headers = headers;
        }
        if let Some(body) = map.get("body") {
            self.apply_script_body(body);
        }
    }

    fn apply_script_body(&mut self, body: &Json) {
        let original = self.body.editable_text();
        match body {
            Json::Null => {
                if original.is_some() {
                    self.body = BodyTemplate::Empty;
                }
            }
            Json::Object(_) | Json::Array(_) => self.body = BodyTemplate::Json(body.clone()),
            other => {
                let text = json_text(other);
                if original.as_deref() == Some(text.as_str()) {
                    return;
                }
                let content_type = self.body.default_content_type();
                if let Some(content_type) = content_type {
                    headers::ensure(&mut self.headers, CONTENT_TYPE, content_type);
                }
                self.body = BodyTemplate::Raw { text, content_type };
            }
        }
    }
}

pub fn json_text(value: &Json) -> String {
    match value {
        Json::Null => String::new(),
        Json::String(text) => text.clone(),
        other => other.to_string(),
    }
}

pub fn pairs_to_json(pairs: &[(String, String)]) -> Json {
    Json::Array(
        pairs
            .iter()
            .map(|(key, value)| json!({ "key": key, "value": value }))
            .collect(),
    )
}

fn json_to_pairs(value: &Json) -> Option<Pairs> {
    Some(
        value
            .as_array()?
            .iter()
            .filter_map(|item| {
                Some((
                    json_text(item.get("key")?),
                    item.get("value").map(json_text).unwrap_or_default(),
                ))
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{Event, ScriptRunner, Services};
    use crate::vars::Vars;

    fn template(yaml: &str) -> RequestTemplate {
        RequestTemplate::new(
            &RequestDef::parse(yaml).unwrap(),
            &[],
            &WorkspaceConfig::default(),
        )
        .unwrap()
    }

    fn run_pre(template: &mut RequestTemplate, code: &str) {
        let runner = ScriptRunner::new(Vars::default(), Services::default()).unwrap();
        let request = runner
            .run(
                Event::PreRequest,
                code,
                json!({ "request": template.to_script_value("t") }),
            )
            .unwrap();
        template.apply_script_value(&request);
    }

    #[test]
    fn pre_script_edits_headers_and_json_body() {
        let mut t = template("url: x\nheaders:\n  A: '1'\nbody:\n  json:\n    a: 1\n");
        run_pre(
            &mut t,
            r#"pm.request.headers.add({ key: "X-Trace", value: "t" });
               pm.request.body.update(JSON.stringify({ b: 2 }));
               pm.request.method = "put";"#,
        );
        assert_eq!(t.method, "PUT");
        assert_eq!(headers::get(&t.headers, "X-Trace"), Some("t"));
        assert!(matches!(&t.body, BodyTemplate::Raw { text, .. } if text == "{\"b\":2}"));
        assert_eq!(
            headers::get(&t.headers, CONTENT_TYPE),
            Some(JSON_CONTENT_TYPE)
        );
    }

    #[test]
    fn untouched_body_keeps_its_structure() {
        let mut t = template("url: x\nbody:\n  form:\n    a: 1\n");
        run_pre(&mut t, "const unused = pm.request.body.raw;");
        assert!(matches!(t.body, BodyTemplate::Form(_)));
        run_pre(&mut t, r#"pm.request.body.raw = "a=2";"#);
        assert!(matches!(&t.body, BodyTemplate::Raw { text, .. } if text == "a=2"));
        assert_eq!(
            headers::get(&t.headers, CONTENT_TYPE),
            Some(FORM_CONTENT_TYPE)
        );
    }

    #[test]
    fn pre_script_edits_url_and_query() {
        let mut t = template("url: https://a.test/x\nquery:\n  page: 1\n");
        run_pre(
            &mut t,
            r#"pm.request.url.query.upsert({ key: "page", value: "2" });
               pm.request.url.addQueryParams("sort=name");
               pm.request.headers.remove("missing");"#,
        );
        assert_eq!(
            t.query,
            vec![("page".into(), "2".into()), ("sort".into(), "name".into())]
        );
        assert_eq!(t.url, "https://a.test/x");
    }
}

#[cfg(test)]
mod inheritance_tests {
    use super::*;
    use crate::workspace::Scripts;

    #[test]
    fn auth_is_inherited_from_the_nearest_folder() {
        let def = RequestDef::parse("url: x\nheaders:\n  - key: A\n    value: 1\n  - key: A\n    value: 2\n  - key: B\n    value: 3\n    disabled: true\n").unwrap();
        let outer = FolderConfig {
            auth: Some(Auth {
                bearer: Some("outer".into()),
                ..Auth::default()
            }),
            ..FolderConfig::default()
        };
        let inner = FolderConfig {
            auth: Some(Auth {
                bearer: Some("inner".into()),
                ..Auth::default()
            }),
            scripts: Scripts::default(),
            ..FolderConfig::default()
        };
        let config = WorkspaceConfig {
            auth: Some(Auth {
                bearer: Some("root".into()),
                ..Auth::default()
            }),
            ..WorkspaceConfig::default()
        };
        let t = RequestTemplate::new(&def, &[outer.clone(), inner], &config).unwrap();
        assert_eq!(t.auth.and_then(|a| a.bearer).as_deref(), Some("inner"));
        assert_eq!(
            t.headers,
            vec![("A".into(), "1".into()), ("A".into(), "2".into())]
        );
        let none = RequestDef::parse("url: x\nauth:\n  none: true\n").unwrap();
        assert!(RequestTemplate::new(&none, &[outer], &config)
            .unwrap()
            .auth
            .is_none());
    }
}
