use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde_json::Value;

use super::cache::Token;
use crate::auth::Params;
use crate::http::client;
use crate::http::resolve::{ResolvedBody, ResolvedRequest};
use crate::http::session::HttpSession;
use crate::workspace::Options;

type Pairs = Vec<(String, String)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grant {
    ClientCredentials,
    Password,
    AuthorizationCode { pkce: bool },
    Implicit,
}

pub struct Settings<'a> {
    params: &'a Params,
    options: &'a Options,
    pub session: &'a HttpSession,
}

struct Extra {
    key: String,
    value: String,
    place: String,
}

impl<'a> Settings<'a> {
    pub fn new(params: &'a Params, options: &'a Options, session: &'a HttpSession) -> Settings<'a> {
        Settings {
            params,
            options,
            session,
        }
    }

    pub fn get(&self, key: &str) -> Option<&'a str> {
        self.params
            .get(key)
            .map(String::as_str)
            .filter(|value| !value.is_empty())
    }

    pub fn require(&self, key: &str) -> Result<&'a str, String> {
        self.get(key).ok_or_else(|| format!("{key} is not set"))
    }

    pub fn grant(&self) -> Result<Grant, String> {
        let default = if self.get("authUrl").is_some() {
            "authorization_code"
        } else {
            "client_credentials"
        };
        match self.get("grant_type").unwrap_or(default) {
            "client_credentials" => Ok(Grant::ClientCredentials),
            "password" | "password_credentials" => Ok(Grant::Password),
            "authorization_code" => Ok(Grant::AuthorizationCode { pkce: false }),
            "authorization_code_with_pkce" => Ok(Grant::AuthorizationCode { pkce: true }),
            "implicit" => Ok(Grant::Implicit),
            other => Err(format!("unknown grant_type '{other}'")),
        }
    }

    pub fn client_credentials(&self) -> Result<Token, String> {
        let mut fields = vec![pair("grant_type", "client_credentials")];
        self.push(&mut fields, &["scope", "audience", "resource"]);
        self.request_token(fields)
    }

    pub fn password(&self) -> Result<Token, String> {
        let mut fields = vec![
            pair("grant_type", "password"),
            pair("username", self.require("username")?),
            pair("password", self.get("password").unwrap_or_default()),
        ];
        self.push(&mut fields, &["scope", "audience", "resource"]);
        self.request_token(fields)
    }

    pub fn exchange_code(
        &self,
        code: &str,
        redirect_uri: &str,
        verifier: Option<&str>,
    ) -> Result<Token, String> {
        let mut fields = vec![
            pair("grant_type", "authorization_code"),
            pair("code", code),
            pair("redirect_uri", redirect_uri),
        ];
        if let Some(verifier) = verifier {
            fields.push(pair("code_verifier", verifier));
        }
        self.request_token(fields)
    }

    pub fn refresh(&self, refresh_token: &str) -> Result<Token, String> {
        let url = match self.get("refreshTokenUrl") {
            Some(url) => url,
            None => self.require("accessTokenUrl")?,
        };
        let mut fields = vec![
            pair("grant_type", "refresh_token"),
            pair("refresh_token", refresh_token),
        ];
        self.push(&mut fields, &["scope"]);
        let mut token = self.post(url, fields, "refreshRequestParams")?;
        token
            .refresh_token
            .get_or_insert_with(|| refresh_token.to_string());
        Ok(token)
    }

    pub fn authorization_params(&self) -> Pairs {
        self.extras("authRequestParams")
            .into_iter()
            .map(|extra| (extra.key, extra.value))
            .collect()
    }

    fn push(&self, fields: &mut Pairs, keys: &[&str]) {
        fields.extend(
            keys.iter()
                .filter_map(|key| self.get(key).map(|value| pair(key, value))),
        );
    }

    fn request_token(&self, fields: Pairs) -> Result<Token, String> {
        self.post(
            self.require("accessTokenUrl")?,
            fields,
            "tokenRequestParams",
        )
    }

    fn post(&self, url: &str, mut fields: Pairs, extras: &str) -> Result<Token, String> {
        let mut url = url::Url::parse(url).map_err(|error| format!("'{url}': {error}"))?;
        let mut headers = vec![
            pair("Content-Type", "application/x-www-form-urlencoded"),
            pair("Accept", "application/json"),
        ];
        let id = self.get("clientId").unwrap_or_default();
        match self.get("clientSecret") {
            Some(secret) if self.get("client_authentication") != Some("body") => {
                let credentials = STANDARD.encode(format!("{id}:{secret}"));
                headers.push(pair("Authorization", &format!("Basic {credentials}")));
            }
            Some(secret) => {
                fields.push(pair("client_id", id));
                fields.push(pair("client_secret", secret));
            }
            None if !id.is_empty() => fields.push(pair("client_id", id)),
            None => {}
        }
        for extra in self.extras(extras) {
            match extra.place.as_str() {
                "request_header" => headers.push((extra.key, extra.value)),
                "request_url" => {
                    url.query_pairs_mut().append_pair(&extra.key, &extra.value);
                }
                _ => fields.push((extra.key, extra.value)),
            }
        }
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(fields)
            .finish();
        let response = client::send(
            &ResolvedRequest {
                method: "POST".into(),
                url: url.to_string(),
                headers,
                body: ResolvedBody::Bytes(body.into_bytes()),
                options: self.options.clone(),
                handshake: None,
                stream: Default::default(),
            },
            self.session,
        )?;
        read_token(response.status, &response.body)
    }

    fn extras(&self, key: &str) -> Vec<Extra> {
        let items: Vec<Value> = self
            .get(key)
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default();
        items
            .iter()
            .filter(|item| item.get("enabled").and_then(Value::as_bool) != Some(false))
            .filter_map(|item| {
                let text = |name: &str| item.get(name).and_then(Value::as_str);
                Some(Extra {
                    key: text("key")?.to_string(),
                    value: text("value").unwrap_or_default().to_string(),
                    place: text("send_as").unwrap_or("request_body").to_string(),
                })
            })
            .collect()
    }
}

fn pair(key: &str, value: &str) -> (String, String) {
    (key.to_string(), value.to_string())
}

fn read_token(status: u16, body: &[u8]) -> Result<Token, String> {
    let text = String::from_utf8_lossy(body);
    let value = serde_json::from_str::<Value>(&text).unwrap_or_else(|_| {
        url::form_urlencoded::parse(text.as_bytes())
            .map(|(key, value)| (key.into_owned(), Value::String(value.into_owned())))
            .collect::<serde_json::Map<_, _>>()
            .into()
    });
    if let Some(token) = Token::from_response(&value).filter(|_| status < 400) {
        return Ok(token);
    }
    let reason: Vec<&str> = ["error", "error_description"]
        .iter()
        .filter_map(|key| value.get(key).and_then(Value::as_str))
        .collect();
    if reason.is_empty() {
        Err(format!(
            "the token endpoint answered {status} without a token"
        ))
    } else {
        Err(format!(
            "the token endpoint answered {status}: {}",
            reason.join(": ")
        ))
    }
}
