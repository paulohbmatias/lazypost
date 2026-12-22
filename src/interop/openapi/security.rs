use indexmap::IndexMap;
use serde_json::Value;

use super::{object, text, Spec};
use crate::workspace::{ApiKeyAuth, ApiKeyLocation, Auth, AuthParams, BasicAuth, Entry};

const TOKEN: &str = "token";
const API_KEY: &str = "api_key";
const USERNAME: &str = "username";
const PASSWORD: &str = "password";
const CLIENT_ID: &str = "client_id";
const CLIENT_SECRET: &str = "client_secret";

fn schemes<'a>(spec: &Spec<'a>) -> IndexMap<&'a str, &'a Value> {
    let declared = if spec.is_swagger() {
        spec.root.get("securityDefinitions")
    } else {
        spec.root.pointer("/components/securitySchemes")
    };
    object(declared)
        .map(|(name, scheme)| (name.as_str(), spec.follow(scheme)))
        .collect()
}

fn var(name: &str) -> String {
    format!("{{{{{name}}}}}")
}

pub fn of(spec: &Spec, security: Option<&Value>) -> Option<Auth> {
    let options = security?.as_array()?;
    let none = || Auth {
        none: true,
        ..Auth::default()
    };
    if options.is_empty() {
        return Some(none());
    }
    let schemes = schemes(spec);
    let required = options
        .iter()
        .filter_map(Value::as_object)
        .find(|option| !option.is_empty());
    let Some(required) = required else {
        return Some(none());
    };
    if required.len() > 1 {
        spec.warn(format!(
            "several credentials are needed together ({}): only the first one was set",
            required.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    let (name, scopes) = required.iter().next()?;
    let scheme = schemes.get(name.as_str())?;
    auth(spec, name, scheme, scopes)
}

fn auth(spec: &Spec, name: &str, scheme: &Value, scopes: &Value) -> Option<Auth> {
    let kind = text(scheme, "type")?;
    let style = text(scheme, "scheme").unwrap_or_default().to_lowercase();
    let mut auth = Auth::default();
    match (kind.as_str(), style.as_str()) {
        ("basic", _) | ("http", "basic") => {
            auth.basic = Some(BasicAuth {
                username: var(USERNAME),
                password: var(PASSWORD),
            })
        }
        ("http", "digest") => {
            auth.digest = Some(params(&[
                ("username", var(USERNAME)),
                ("password", var(PASSWORD)),
            ]))
        }
        ("http", "bearer") | ("openIdConnect", _) => auth.bearer = Some(var(TOKEN)),
        ("apiKey", _) => {
            let location = match text(scheme, "in").as_deref() {
                Some("query") => ApiKeyLocation::Query,
                Some("cookie") => {
                    spec.warn(format!("{name}: send the key with a Cookie header"));
                    return None;
                }
                _ => ApiKeyLocation::Header,
            };
            auth.apikey = Some(ApiKeyAuth {
                name: text(scheme, "name")?,
                value: var(API_KEY),
                location,
            });
        }
        ("oauth2", _) => auth.oauth2 = Some(oauth2(scheme, scopes)),
        _ => {
            spec.warn(format!("{name}: {kind} {style} authentication was not set"));
            return None;
        }
    }
    Some(auth)
}

fn oauth2(scheme: &Value, scopes: &Value) -> AuthParams {
    let flows = scheme.get("flows");
    let (flow, details) = match object(flows).next() {
        Some((flow, details)) => (flow.clone(), details),
        None => (text(scheme, "flow").unwrap_or_default(), scheme),
    };
    let grant = match flow.as_str() {
        "authorizationCode" | "accessCode" => "authorization_code",
        "password" => "password_credentials",
        "implicit" => "implicit",
        _ => "client_credentials",
    };
    let scopes: Vec<&str> = scopes
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut list = vec![("grant_type", grant.to_string())];
    list.extend(text(details, "authorizationUrl").map(|url| ("authUrl", url)));
    list.extend(text(details, "tokenUrl").map(|url| ("accessTokenUrl", url)));
    list.push(("clientId", var(CLIENT_ID)));
    if grant != "implicit" {
        list.push(("clientSecret", var(CLIENT_SECRET)));
    }
    if grant == "password_credentials" {
        list.push(("username", var(USERNAME)));
        list.push(("password", var(PASSWORD)));
    }
    if !scopes.is_empty() {
        list.push(("scope", scopes.join(" ")));
    }
    params(&list)
}

fn params(pairs: &[(&str, String)]) -> AuthParams {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.clone().into()))
        .collect()
}

pub fn variables(spec: &Spec) -> Vec<Entry> {
    let mut names: Vec<&str> = Vec::new();
    let mut add = |wanted: &[&'static str]| {
        for name in wanted {
            if !names.contains(name) {
                names.push(name);
            }
        }
    };
    for scheme in schemes(spec).values() {
        let style = text(scheme, "scheme").unwrap_or_default().to_lowercase();
        match text(scheme, "type").as_deref() {
            Some("basic") => add(&[USERNAME, PASSWORD]),
            Some("http") if style != "bearer" => add(&[USERNAME, PASSWORD]),
            Some("http" | "openIdConnect") => add(&[TOKEN]),
            Some("apiKey") => add(&[API_KEY]),
            Some("oauth2") => {
                add(&[CLIENT_ID, CLIENT_SECRET]);
                let by_password = object(scheme.get("flows")).any(|(flow, _)| flow == "password")
                    || text(scheme, "flow").as_deref() == Some("password");
                if by_password {
                    add(&[USERNAME, PASSWORD]);
                }
            }
            _ => {}
        }
    }
    names.into_iter().map(|name| Entry::new(name, "")).collect()
}
