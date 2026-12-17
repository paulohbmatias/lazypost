use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::blocking::{multipart, Client, RequestBuilder};
use reqwest::cookie::Jar;
use reqwest::redirect::Policy;
use reqwest::Method;

use super::headers::{self, AUTHORIZATION};
use super::resolve::{PartValue, ResolvedBody, ResolvedRequest};
use super::response::HttpResponse;
use crate::auth;

const DEFAULT_TIMEOUT_SECS: f64 = 30.0;
const MAX_REDIRECTS: usize = 10;
const USER_AGENT: &str = concat!("lazypost/", env!("CARGO_PKG_VERSION"));

pub fn send(request: &ResolvedRequest, jar: &Arc<Jar>) -> Result<HttpResponse, String> {
    let client = build_client(request, jar)?;
    let started = Instant::now();
    let first = execute(&client, request, None)?;
    let Some(digest) = &request.digest else {
        return Ok(first.finish(started));
    };
    if first.status != 401 || headers::contains(&request.headers, AUTHORIZATION) {
        return Ok(first.finish(started));
    }
    let challenge = first
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("www-authenticate"))
        .find_map(|(_, value)| auth::parse_digest_challenge(value));
    let Some(challenge) = challenge else {
        return Ok(first.finish(started));
    };
    let url = reqwest::Url::parse(&request.url).map_err(|e| e.to_string())?;
    let uri = match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().to_string(),
    };
    let body = match &request.body {
        ResolvedBody::Bytes(bytes) => Some(bytes.as_slice()),
        ResolvedBody::Empty => Some(&[][..]),
        _ => None,
    };
    let header = auth::digest_authorization(
        &digest.params,
        &request.method,
        &uri,
        body,
        Some(&challenge),
    )?;
    Ok(execute(&client, request, Some(header))?.finish(started))
}

struct Raw {
    status: reqwest::StatusCode,
    url: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Raw {
    fn finish(self, started: Instant) -> HttpResponse {
        HttpResponse::new(
            self.status.as_u16(),
            self.status
                .canonical_reason()
                .unwrap_or_default()
                .to_string(),
            self.url,
            self.headers,
            self.body,
            started.elapsed(),
        )
    }
}

fn execute(
    client: &Client,
    request: &ResolvedRequest,
    authorization: Option<String>,
) -> Result<Raw, String> {
    let method = Method::from_bytes(request.method.as_bytes())
        .map_err(|_| format!("invalid method '{}'", request.method))?;
    let mut builder = client.request(method, &request.url);
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    if let Some(value) = authorization {
        builder = builder.header(AUTHORIZATION, value);
    }
    let builder = attach_body(builder, &request.body)?;
    let response = builder.send().map_err(describe)?;
    let status = response.status();
    let url = response.url().to_string();
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| {
            (
                name.to_string(),
                String::from_utf8_lossy(value.as_bytes()).into_owned(),
            )
        })
        .collect();
    let body = response.bytes().map_err(describe)?.to_vec();
    Ok(Raw {
        status,
        url,
        headers,
        body,
    })
}

fn build_client(request: &ResolvedRequest, jar: &Arc<Jar>) -> Result<Client, String> {
    let options = &request.options;
    let redirect = if options.follow_redirects.unwrap_or(true) {
        Policy::limited(MAX_REDIRECTS)
    } else {
        Policy::none()
    };
    Client::builder()
        .cookie_provider(jar.clone())
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs_f64(
            options.timeout.unwrap_or(DEFAULT_TIMEOUT_SECS).max(0.1),
        ))
        .danger_accept_invalid_certs(options.insecure.unwrap_or(false))
        .redirect(redirect)
        .build()
        .map_err(describe)
}

fn attach_body(builder: RequestBuilder, body: &ResolvedBody) -> Result<RequestBuilder, String> {
    Ok(match body {
        ResolvedBody::Empty => builder,
        ResolvedBody::Bytes(bytes) => builder.body(bytes.clone()),
        ResolvedBody::File(path) => {
            builder.body(std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?)
        }
        ResolvedBody::Multipart(parts) => {
            let mut form = multipart::Form::new();
            for part in parts {
                let mut piece = match &part.value {
                    PartValue::Text(value) => multipart::Part::text(value.clone()),
                    PartValue::File(path) => multipart::Part::file(path)
                        .map_err(|e| format!("{}: {e}", path.display()))?,
                };
                if let Some(content_type) = &part.content_type {
                    piece = piece
                        .mime_str(content_type)
                        .map_err(|e| format!("{}: {e}", part.name))?;
                }
                form = form.part(part.name.clone(), piece);
            }
            builder.multipart(form)
        }
    })
}

fn describe(error: impl Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        let text = cause.to_string();
        if !message.contains(&text) {
            message.push_str(": ");
            message.push_str(&text);
        }
        source = cause.source();
    }
    message
}
