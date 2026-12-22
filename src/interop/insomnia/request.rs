use serde_json::Value;

use super::{children, string, template};
use crate::interop::foreign::Foreign;
use crate::workspace::{
    ApiKeyAuth, ApiKeyLocation, Auth, AuthParams, BasicAuth, Body, Entry, GraphQl, KeyValues,
    RequestDef, Scripts,
};

pub fn convert(foreign: &mut Foreign, name: &str, node: &Value) -> RequestDef {
    let method = string(node, "method").unwrap_or_else(|| "GET".into());
    let url = string(node, "url").unwrap_or_default();
    let mut request = RequestDef::new(name, &method, &template::convert(foreign, &url));
    request.description = string(node, "description").or_else(|| {
        node.get("meta")
            .and_then(|meta| string(meta, "description"))
    });
    request.query = entries(foreign, node, "parameters");
    request.path_vars = entries(foreign, node, "pathParameters");
    request.body = body(foreign, node.get("body"));
    let implied = request.body.as_ref().is_some_and(|body| {
        body.form.is_some() || body.multipart.is_some() || body.graphql.is_some()
    });
    request.headers = KeyValues::from_entries(
        entries(foreign, node, "headers")
            .entries()
            .into_iter()
            .filter(|entry| !(implied && entry.key.eq_ignore_ascii_case("content-type")))
            .collect(),
    );
    request.auth = auth(foreign, node.get("authentication"));
    request.scripts = scripts(node);
    let settings = node.get("settings").unwrap_or(node);
    let redirects =
        string(settings, "settingFollowRedirects").or_else(|| string(settings, "followRedirects"));
    request.options.follow_redirects = match redirects.as_deref() {
        Some("off") => Some(false),
        Some("on") => Some(true),
        _ => None,
    };
    request
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn entry(foreign: &mut Foreign, item: &Value) -> Option<Entry> {
    let key = string(item, "name")?;
    let value = string(item, "value").unwrap_or_default();
    let is_file = string(item, "type").as_deref() == Some("file");
    let value = if is_file {
        string(item, "fileName").unwrap_or_default()
    } else {
        value
    };
    Some(Entry {
        disabled: flag(item, "disabled"),
        description: string(item, "description"),
        kind: is_file.then(|| "file".to_string()),
        ..Entry::new(
            template::convert(foreign, &key),
            template::convert(foreign, &value),
        )
    })
}

fn entries(foreign: &mut Foreign, node: &Value, key: &str) -> KeyValues {
    KeyValues::from_entries(
        children(node, key)
            .filter_map(|item| entry(foreign, item))
            .collect(),
    )
}

fn body(foreign: &mut Foreign, body: Option<&Value>) -> Option<Body> {
    let body = body?;
    let media = string(body, "mimeType").unwrap_or_default();
    let text = string(body, "text");
    if media == "application/x-www-form-urlencoded" {
        return Some(Body {
            form: Some(entries(foreign, body, "params")),
            ..Body::default()
        });
    }
    if media == "multipart/form-data" {
        return Some(Body {
            multipart: Some(entries(foreign, body, "params")),
            ..Body::default()
        });
    }
    if let Some(file) = string(body, "fileName") {
        return Some(Body {
            file: Some(template::convert(foreign, &file)),
            ..Body::default()
        });
    }
    let text = template::convert(foreign, &text?);
    if media == "application/graphql" {
        let document: Value = serde_json::from_str(&text).unwrap_or_default();
        let query = string(&document, "query").unwrap_or(text);
        return Some(Body {
            graphql: Some(GraphQl {
                query,
                variables: document
                    .get("variables")
                    .filter(|variables| !variables.is_null())
                    .and_then(|variables| serde_yaml::to_value(variables).ok()),
                operation_name: string(&document, "operationName"),
            }),
            ..Body::default()
        });
    }
    let language = [("json", "json"), ("xml", "xml"), ("html", "html")]
        .into_iter()
        .find(|(part, _)| media.contains(part))
        .map(|(_, language)| language.to_string());
    Some(Body {
        raw: Some(text),
        language,
        ..Body::default()
    })
}

pub fn auth(foreign: &mut Foreign, value: Option<&Value>) -> Option<Auth> {
    let value = value.filter(|value| !flag(value, "disabled"))?;
    let kind = string(value, "type")?;
    let mut get = |key: &str| {
        let text = string(value, key).unwrap_or_default();
        template::convert(foreign, &text)
    };
    let mut auth = Auth::default();
    match kind.as_str() {
        "none" => auth.none = true,
        "bearer" => {
            let prefix = get("prefix");
            let token = get("token");
            if prefix.is_empty() || prefix.eq_ignore_ascii_case("bearer") {
                auth.bearer = Some(token);
            } else {
                auth.apikey = Some(ApiKeyAuth {
                    name: "Authorization".into(),
                    value: format!("{prefix} {token}"),
                    location: ApiKeyLocation::Header,
                });
            }
        }
        "basic" => {
            auth.basic = Some(BasicAuth {
                username: get("username"),
                password: get("password"),
            })
        }
        "apikey" => {
            auth.apikey = Some(ApiKeyAuth {
                name: get("key"),
                value: get("value"),
                location: match get("addTo").as_str() {
                    "queryParams" => ApiKeyLocation::Query,
                    _ => ApiKeyLocation::Header,
                },
            })
        }
        "digest" | "ntlm" => {
            let params = params(&[("username", get("username")), ("password", get("password"))]);
            match kind.as_str() {
                "digest" => auth.digest = Some(params),
                _ => auth.ntlm = Some(params),
            }
        }
        "iam" => {
            auth.awsv4 = Some(params(&[
                ("accessKey", get("accessKeyId")),
                ("secretKey", get("secretAccessKey")),
                ("sessionToken", get("sessionToken")),
                ("region", get("region")),
                ("service", get("service")),
            ]))
        }
        "hawk" => {
            auth.hawk = Some(params(&[
                ("authId", get("id")),
                ("authKey", get("key")),
                ("algorithm", get("algorithm")),
            ]))
        }
        "oauth2" => {
            let pkce = flag(value, "usePkce");
            let grant = match get("grantType").as_str() {
                "authorization_code" if pkce => "authorization_code_with_pkce".to_string(),
                "password" => "password_credentials".to_string(),
                other => other.to_string(),
            };
            auth.oauth2 = Some(params(&[
                ("grant_type", grant),
                ("authUrl", get("authorizationUrl")),
                ("accessTokenUrl", get("accessTokenUrl")),
                ("clientId", get("clientId")),
                ("clientSecret", get("clientSecret")),
                ("username", get("username")),
                ("password", get("password")),
                ("scope", get("scope")),
                ("audience", get("audience")),
            ]))
        }
        other => {
            let warning = format!("{other} authentication was not imported");
            foreign.warn(warning);
            return None;
        }
    }
    Some(auth)
}

fn params(pairs: &[(&str, String)]) -> AuthParams {
    pairs
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| (name.to_string(), value.clone().into()))
        .collect()
}

pub fn scripts(node: &Value) -> Scripts {
    let scripts = node.get("scripts").unwrap_or(&Value::Null);
    let read = |old: &str, new: &str| {
        string(node, old)
            .or_else(|| string(scripts, new))
            .map(|code| code.replace("insomnia.", "pm."))
    };
    Scripts {
        pre: read("preRequestScript", "preRequest"),
        post: read("afterResponseScript", "afterResponse"),
    }
}
