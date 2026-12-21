use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::blocking::{multipart, Client, RequestBuilder};
use reqwest::cookie::Jar;
use reqwest::redirect::Policy;
use reqwest::Method;

use super::headers::{self, AUTHORIZATION};
use super::resolve::{Handshake, PartValue, ResolvedBody, ResolvedRequest};
use super::response::HttpResponse;
use crate::auth;

const DEFAULT_TIMEOUT_SECS: f64 = 30.0;
const MAX_REDIRECTS: usize = 10;
const USER_AGENT: &str = concat!("lazypost/", env!("CARGO_PKG_VERSION"));

pub fn send(request: &ResolvedRequest, jar: &Arc<Jar>) -> Result<HttpResponse, String> {
    let client = build_client(request, jar)?;
    let started = Instant::now();
    let explicit = headers::contains(&request.headers, AUTHORIZATION);
    let response = match &request.handshake {
        Some(Handshake::Digest(params)) if !explicit => send_digest(&client, request, params)?,
        Some(Handshake::Ntlm(params)) if !explicit => send_ntlm(&client, request, params)?,
        _ => execute(&client, request, None)?,
    };
    Ok(response.finish(started))
}

fn send_digest(
    client: &Client,
    request: &ResolvedRequest,
    params: &auth::Params,
) -> Result<Raw, String> {
    let first = execute(client, request, None)?;
    let Some(challenge) = first.challenge(auth::parse_digest_challenge) else {
        return Ok(first);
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
    let header = auth::digest_authorization(params, &request.method, &uri, body, Some(&challenge))?;
    execute(client, request, Some(header))
}

fn send_ntlm(
    client: &Client,
    request: &ResolvedRequest,
    params: &auth::Params,
) -> Result<Raw, String> {
    let first = execute(client, request, Some(auth::ntlm_negotiate()))?;
    let Some(challenge) = first.challenge(auth::parse_ntlm_challenge) else {
        return Ok(first);
    };
    let credentials = auth::NtlmCredentials::from_params(params);
    execute(
        client,
        request,
        Some(auth::ntlm_authenticate(&credentials, &challenge)),
    )
}

struct Raw {
    status: reqwest::StatusCode,
    url: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Raw {
    fn challenge<T>(&self, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
        if self.status != reqwest::StatusCode::UNAUTHORIZED {
            return None;
        }
        self.headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("www-authenticate"))
            .find_map(|(_, value)| parse(value))
    }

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
    let mut builder = Client::builder();
    if matches!(request.handshake, Some(Handshake::Ntlm(_))) {
        builder = builder.http1_only().pool_max_idle_per_host(1);
    }
    builder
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

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};

    use super::*;
    use crate::workspace::Options;

    struct Received {
        authorization: Option<String>,
    }

    fn read_request(reader: &mut BufReader<TcpStream>) -> Option<Received> {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let mut authorization = None;
        let mut length = 0;
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).ok()?;
            if header.trim().is_empty() {
                break;
            }
            let (name, value) = header.split_once(':')?;
            if name.eq_ignore_ascii_case("authorization") {
                authorization = Some(value.trim().to_string());
            }
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().ok()?;
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).ok()?;
        Some(Received { authorization })
    }

    fn reply(stream: &mut TcpStream, status: &str, extra: &str, body: &str) {
        let response = format!(
            "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).unwrap();
    }

    fn ntlm_server(password: &'static str) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                std::thread::spawn(move || {
                    let mut writer = stream.try_clone().unwrap();
                    let mut reader = BufReader::new(stream);
                    let mut issued = None;
                    while let Some(request) = read_request(&mut reader) {
                        let header = request.authorization.unwrap_or_default();
                        match &issued {
                            None if header.starts_with("NTLM ") => {
                                let (challenge_header, challenge) =
                                    auth::ntlm_test_challenge([9; 8], &[0, 0, 0, 0]);
                                issued = Some(challenge);
                                let extra = format!("WWW-Authenticate: {challenge_header}\r\n");
                                reply(&mut writer, "401 Unauthorized", &extra, "");
                            }
                            Some(challenge) => {
                                match auth::ntlm_test_verify(&header, password, challenge) {
                                    Some(user) => reply(&mut writer, "200 OK", "", &user),
                                    None => reply(&mut writer, "401 Unauthorized", "", "bad"),
                                }
                                issued = None;
                            }
                            None => reply(
                                &mut writer,
                                "401 Unauthorized",
                                "WWW-Authenticate: NTLM\r\n",
                                "",
                            ),
                        }
                    }
                });
            }
        });
        port
    }

    fn ntlm_request(port: u16, password: &str) -> ResolvedRequest {
        let mut params = auth::Params::new();
        params.insert("username".into(), "maria".into());
        params.insert("password".into(), password.into());
        params.insert("domain".into(), "CORP".into());
        ResolvedRequest {
            method: "POST".into(),
            url: format!("http://127.0.0.1:{port}/secure"),
            headers: Vec::new(),
            body: ResolvedBody::Bytes(b"{}".to_vec()),
            options: Options::default(),
            handshake: Some(Handshake::Ntlm(params)),
        }
    }

    #[test]
    fn ntlm_completes_the_handshake_on_one_connection() {
        let port = ntlm_server("s3cret");
        let jar = Arc::new(Jar::default());
        let response = send(&ntlm_request(port, "s3cret"), &jar).unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(String::from_utf8_lossy(&response.body), "CORP\\maria");
        let rejected = send(&ntlm_request(port, "wrong"), &jar).unwrap();
        assert_eq!(rejected.status, 401);
    }
}
