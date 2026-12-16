use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::blocking::{multipart, Client, RequestBuilder};
use reqwest::cookie::Jar;
use reqwest::redirect::Policy;
use reqwest::Method;

use super::resolve::{Part, ResolvedBody, ResolvedRequest};
use super::response::HttpResponse;

const DEFAULT_TIMEOUT_SECS: f64 = 30.0;
const MAX_REDIRECTS: usize = 10;
const USER_AGENT: &str = concat!("lazypost/", env!("CARGO_PKG_VERSION"));

pub fn send(request: &ResolvedRequest, jar: &Arc<Jar>) -> Result<HttpResponse, String> {
    let client = build_client(request, jar)?;
    let method = Method::from_bytes(request.method.as_bytes())
        .map_err(|_| format!("invalid method '{}'", request.method))?;
    let mut builder = client.request(method, &request.url);
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    let builder = attach_body(builder, &request.body)?;

    let started = Instant::now();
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
    Ok(HttpResponse::new(
        status.as_u16(),
        status.canonical_reason().unwrap_or_default().to_string(),
        url,
        headers,
        body,
        started.elapsed(),
    ))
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
            for (name, part) in parts {
                form = match part {
                    Part::Text(value) => form.text(name.clone(), value.clone()),
                    Part::File(path) => form
                        .file(name.clone(), path)
                        .map_err(|e| format!("{}: {e}", path.display()))?,
                };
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
