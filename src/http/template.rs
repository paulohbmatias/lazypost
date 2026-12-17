use std::collections::BTreeMap;

use serde_json::{json, Map, Value as Json};

use super::headers::{self, CONTENT_TYPE};
use crate::vars::VarMap;
use crate::workspace::{to_var_map, Auth, Body, Options, RequestDef, WorkspaceConfig};

pub const JSON_CONTENT_TYPE: &str = "application/json";
pub const FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded";
pub const TEXT_CONTENT_TYPE: &str = "text/plain; charset=utf-8";

#[derive(Debug, Clone, PartialEq)]
pub enum BodyTemplate {
    Empty,
    Json(Json),
    Raw(String),
    Form(VarMap),
    Multipart(VarMap),
    File(String),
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
        if let Some(value) = &body.json {
            return serde_json::to_value(value)
                .map(BodyTemplate::Json)
                .map_err(|e| format!("body.json: {e}"));
        }
        if let Some(graphql) = &body.graphql {
            let variables = match &graphql.variables {
                Some(v) => {
                    serde_json::to_value(v).map_err(|e| format!("body.graphql.variables: {e}"))?
                }
                None => Json::Null,
            };
            let mut payload = json!({ "query": graphql.query, "variables": variables });
            if let Some(operation) = &graphql.operation_name {
                payload["operationName"] = Json::String(operation.clone());
            }
            return Ok(BodyTemplate::Json(payload));
        }
        Ok(match body {
            Body {
                raw: Some(text), ..
            } => BodyTemplate::Raw(text.clone()),
            Body {
                form: Some(map), ..
            } => BodyTemplate::Form(to_var_map(map)),
            Body {
                multipart: Some(map),
                ..
            } => BodyTemplate::Multipart(to_var_map(map)),
            Body {
                file: Some(path), ..
            } => BodyTemplate::File(path.clone()),
            _ => BodyTemplate::Empty,
        })
    }

    pub fn default_content_type(&self) -> Option<&'static str> {
        match self {
            BodyTemplate::Json(_) => Some(JSON_CONTENT_TYPE),
            BodyTemplate::Raw(_) => Some(TEXT_CONTENT_TYPE),
            BodyTemplate::Form(_) => Some(FORM_CONTENT_TYPE),
            BodyTemplate::File(_) => Some("application/octet-stream"),
            BodyTemplate::Empty | BodyTemplate::Multipart(_) => None,
        }
    }

    pub fn editable_text(&self) -> Option<String> {
        match self {
            BodyTemplate::Json(value) => serde_json::to_string_pretty(value).ok(),
            BodyTemplate::Raw(text) => Some(text.clone()),
            BodyTemplate::Form(map) => Some(
                map.iter()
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
    pub query: VarMap,
    pub headers: VarMap,
    pub body: BodyTemplate,
    pub auth: Option<Auth>,
    pub options: Options,
}

impl RequestTemplate {
    pub fn new(def: &RequestDef, config: &WorkspaceConfig) -> Result<RequestTemplate, String> {
        let body = match &def.body {
            Some(body) => BodyTemplate::from_body(body)?,
            None => BodyTemplate::Empty,
        };
        let mut headers = VarMap::new();
        for (name, value) in to_var_map(&config.headers)
            .into_iter()
            .chain(to_var_map(&def.headers))
        {
            headers::set_in_map(&mut headers, &name, value);
        }
        if let Some(content_type) = def.body.as_ref().and_then(|b| b.content_type.clone()) {
            headers::set_in_map(&mut headers, CONTENT_TYPE, content_type);
        }
        let auth = match &def.auth {
            Some(auth) if auth.none => None,
            Some(auth) => Some(auth.clone()),
            None => config.auth.clone(),
        };
        Ok(RequestTemplate {
            method: def.method.clone(),
            url: def.url.clone(),
            query: to_var_map(&def.query),
            headers,
            body,
            auth,
            options: config.options.overridden_by(&def.options),
        })
    }

    pub fn to_script_value(&self, name: &str) -> Json {
        json!({
            "name": name,
            "method": self.method,
            "url": self.url,
            "query": self.query,
            "headers": self.headers,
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
        replace_if_changed(&mut self.query, map.get("query"));
        replace_if_changed(&mut self.headers, map.get("headers"));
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
                if let Some(content_type) = self.body.default_content_type() {
                    let mut pairs: Vec<(String, String)> = self.headers.clone().into_iter().collect();
                    headers::ensure(&mut pairs, CONTENT_TYPE, content_type);
                    self.headers = pairs.into_iter().collect();
                }
                self.body = BodyTemplate::Raw(text);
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

fn object_to_var_map(object: &Map<String, Json>) -> VarMap {
    object.iter().map(|(key, value)| (key.clone(), json_text(value))).collect()
}

fn sorted(map: &VarMap) -> BTreeMap<&String, &String> {
    map.iter().collect()
}

fn replace_if_changed(target: &mut VarMap, value: Option<&Json>) {
    let Some(updated) = value.and_then(Json::as_object).map(object_to_var_map) else {
        return;
    };
    if sorted(target) != sorted(&updated) {
        *target = updated;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{Event, ScriptRunner, Services};
    use crate::vars::Vars;

    fn template(yaml: &str) -> RequestTemplate {
        RequestTemplate::new(
            &RequestDef::parse(yaml).unwrap(),
            &WorkspaceConfig::default(),
        )
        .unwrap()
    }

    fn run_pre(template: &mut RequestTemplate, code: &str) {
        let runner = ScriptRunner::new(Vars::default(), Services::default()).unwrap();
        let request = runner
            .run(Event::PreRequest, code, json!({ "request": template.to_script_value("t") }))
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
        assert_eq!(t.headers.get("X-Trace").map(String::as_str), Some("t"));
        assert_eq!(t.body, BodyTemplate::Raw("{\"b\":2}".into()));
        assert_eq!(t.headers.get(CONTENT_TYPE).map(String::as_str), Some(JSON_CONTENT_TYPE));
    }

    #[test]
    fn untouched_body_keeps_its_structure() {
        let mut t = template("url: x\nbody:\n  form:\n    a: 1\n");
        run_pre(&mut t, "const unused = pm.request.body.raw;");
        assert!(matches!(t.body, BodyTemplate::Form(_)));
        run_pre(&mut t, r#"pm.request.body.raw = "a=2";"#);
        assert_eq!(t.body, BodyTemplate::Raw("a=2".into()));
        assert_eq!(
            t.headers.get(CONTENT_TYPE).map(String::as_str),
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
        assert_eq!(t.query.get("page").map(String::as_str), Some("2"));
        assert_eq!(t.query.get("sort").map(String::as_str), Some("name"));
        assert_eq!(t.url, "https://a.test/x");
    }
}
