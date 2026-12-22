use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use rand::distributions::Alphanumeric;
use rand::Rng;
use serde_json::Value;
use sha2::{Digest, Sha256};
use url::Url;

use super::cache::Token;
use super::grant::Settings;
use crate::http::cancel::CANCELLED;

const DEFAULT_REDIRECT: &str = "http://localhost:8765/callback";
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(300);
const CLIENT_TIMEOUT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(50);
const VERIFIER_LENGTH: usize = 64;
const STATE_LENGTH: usize = 32;
const DONE_PAGE: &str = "<!doctype html><meta charset=utf-8><title>lazypost</title><p>Signed in. You can close this tab and go back to lazypost.";
const FAILED_PAGE: &str = "<!doctype html><meta charset=utf-8><title>lazypost</title><p>Sign-in failed. The reason is in lazypost.";
const FRAGMENT_PAGE: &str = "<!doctype html><meta charset=utf-8><title>lazypost</title><script>if(location.hash.length>1)location.replace(location.pathname+'?'+location.hash.slice(1))</script>";

type Answer = HashMap<String, String>;

pub fn authorization_code(settings: &Settings, pkce: bool) -> Result<Token, String> {
    let verifier = pkce.then(|| {
        settings
            .get("code_verifier")
            .map_or_else(|| random(VERIFIER_LENGTH), str::to_string)
    });
    let mut query = vec![("response_type".to_string(), "code".to_string())];
    if let Some(verifier) = &verifier {
        let plain = settings
            .get("challengeAlgorithm")
            .is_some_and(|name| name.eq_ignore_ascii_case("plain"));
        let (method, challenge) = if plain {
            ("plain", verifier.clone())
        } else {
            (
                "S256",
                URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())),
            )
        };
        query.push(("code_challenge".into(), challenge));
        query.push(("code_challenge_method".into(), method.into()));
    }
    let redirect = redirect_uri(settings);
    let answer = sign_in(settings, &redirect, query, "code")?;
    settings.exchange_code(&answer["code"], &redirect, verifier.as_deref())
}

pub fn implicit(settings: &Settings) -> Result<Token, String> {
    let query = vec![("response_type".to_string(), "token".to_string())];
    let answer = sign_in(settings, &redirect_uri(settings), query, "access_token")?;
    let fields: serde_json::Map<String, Value> = answer
        .into_iter()
        .map(|(key, value)| (key, Value::String(value)))
        .collect();
    Token::from_response(&fields.into()).ok_or_else(|| "the answer has no access token".into())
}

fn redirect_uri(settings: &Settings) -> String {
    settings
        .get("redirect_uri")
        .unwrap_or(DEFAULT_REDIRECT)
        .to_string()
}

fn random(length: usize) -> String {
    rand::thread_rng()
        .sample_iter(Alphanumeric)
        .take(length)
        .map(char::from)
        .collect()
}

fn sign_in(
    settings: &Settings,
    redirect: &str,
    mut query: Vec<(String, String)>,
    wanted: &str,
) -> Result<Answer, String> {
    let open = settings
        .session
        .sign_in
        .as_ref()
        .ok_or("this grant needs a browser: sign in once from the lazypost app")?;
    let mut url = Url::parse(settings.require("authUrl")?)
        .map_err(|error| format!("invalid authUrl: {error}"))?;
    let callback =
        Url::parse(redirect).map_err(|error| format!("invalid redirect_uri: {error}"))?;
    let listener = listen(&callback)?;
    let state = settings
        .get("state")
        .map_or_else(|| random(STATE_LENGTH), str::to_string);
    query.push((
        "client_id".into(),
        settings.require("clientId")?.to_string(),
    ));
    query.push(("redirect_uri".into(), redirect.to_string()));
    query.push(("state".into(), state.clone()));
    if let Some(scope) = settings.get("scope") {
        query.push(("scope".into(), scope.to_string()));
    }
    query.extend(settings.authorization_params());
    url.query_pairs_mut().extend_pairs(query);
    open(url.as_str());
    wait_for_answer(settings, &listener, &callback, &state, wanted)
}

fn listen(callback: &Url) -> Result<TcpListener, String> {
    let local = matches!(
        callback.host_str(),
        Some("localhost" | "127.0.0.1" | "[::1]")
    );
    if callback.scheme() != "http" || !local {
        return Err(format!(
            "lazypost can only receive the answer on this computer: use a redirect_uri such as {DEFAULT_REDIRECT}, registered in the provider"
        ));
    }
    let port = callback.port_or_known_default().unwrap_or(80);
    let host = if callback.host_str() == Some("[::1]") {
        "::1"
    } else {
        "127.0.0.1"
    };
    let listener = TcpListener::bind((host, port))
        .map_err(|error| format!("could not listen on port {port}: {error}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| error.to_string())?;
    Ok(listener)
}

fn wait_for_answer(
    settings: &Settings,
    listener: &TcpListener,
    callback: &Url,
    state: &str,
    wanted: &str,
) -> Result<Answer, String> {
    let deadline = Instant::now() + SIGN_IN_TIMEOUT;
    while Instant::now() < deadline {
        if settings.session.cancel.is_cancelled() {
            return Err(CANCELLED.to_string());
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(answer) = read_answer(stream, callback, state, wanted) {
                    return answer;
                }
            }
            Err(_) => std::thread::sleep(POLL),
        }
    }
    Err("nobody signed in within 5 minutes".into())
}

fn read_answer(
    mut stream: TcpStream,
    callback: &Url,
    state: &str,
    wanted: &str,
) -> Option<Result<Answer, String>> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(CLIENT_TIMEOUT)).ok()?;
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut header = String::new();
    while reader.read_line(&mut header).ok()? > 0 && !header.trim().is_empty() {
        header.clear();
    }
    let target = line.split_whitespace().nth(1)?;
    let url = callback.join(target).ok()?;
    if url.path() != callback.path() {
        reply(&mut stream, "404 Not Found", "");
        return None;
    }
    let answer: Answer = url.query_pairs().into_owned().collect();
    if answer.is_empty() {
        reply(&mut stream, "200 OK", FRAGMENT_PAGE);
        return None;
    }
    let outcome = check_answer(answer, state, wanted);
    let page = if outcome.is_ok() {
        DONE_PAGE
    } else {
        FAILED_PAGE
    };
    reply(&mut stream, "200 OK", page);
    Some(outcome)
}

fn check_answer(answer: Answer, state: &str, wanted: &str) -> Result<Answer, String> {
    if answer.get("state").map(String::as_str) != Some(state) {
        return Err("the answer has a different state, sign in again".into());
    }
    if let Some(error) = answer.get("error") {
        let description = answer
            .get("error_description")
            .map(|text| format!(": {text}"))
            .unwrap_or_default();
        return Err(format!("{error}{description}"));
    }
    if !answer.contains_key(wanted) {
        return Err(format!("the answer has no {wanted}"));
    }
    Ok(answer)
}

fn reply(stream: &mut TcpStream, status: &str, page: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
}
