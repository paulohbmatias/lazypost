use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use url::Url;

use super::*;
use crate::http::resolve::ResolvedBody;
use crate::workspace::Options;

type Form = HashMap<String, String>;

#[derive(Clone, Default)]
struct Provider {
    calls: Arc<Mutex<Vec<(Form, String)>>>,
}

impl Provider {
    fn start(&self, lifetime: i64) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let calls = self.calls.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let (form, authorization) = read_form(&stream);
                let grant = form.get("grant_type").cloned().unwrap_or_default();
                let mut calls = calls.lock().unwrap();
                calls.push((form, authorization));
                let (status, body) = if grant == "password" {
                    (
                        "400 Bad Request",
                        r#"{"error":"invalid_grant","error_description":"bad password"}"#.into(),
                    )
                } else {
                    (
                        "200 OK",
                        format!(
                            r#"{{"access_token":"{grant}-{}","refresh_token":"r1","expires_in":{lifetime}}}"#,
                            calls.len()
                        ),
                    )
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        format!("http://127.0.0.1:{port}/token")
    }

    fn call(&self, index: usize) -> (Form, String) {
        self.calls.lock().unwrap()[index].clone()
    }

    fn count(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
}

fn read_form(stream: &TcpStream) -> (Form, String) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let (mut length, mut authorization) = (0, String::new());
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let Some((name, value)) = line.trim().split_once(": ") else {
            if line.trim().is_empty() {
                break;
            }
            continue;
        };
        match name.to_lowercase().as_str() {
            "content-length" => length = value.parse().unwrap(),
            "authorization" => authorization = value.to_string(),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let form = url::form_urlencoded::parse(&body).into_owned().collect();
    (form, authorization)
}

fn request(pairs: &[(&str, &str)]) -> ResolvedRequest {
    let params: Params = pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    assert!(is_requested(&params));
    ResolvedRequest {
        method: "GET".into(),
        url: "https://api.test/me".into(),
        headers: Vec::new(),
        body: ResolvedBody::Empty,
        options: Options::default(),
        handshake: Some(Handshake::OAuth2(params)),
        stream: Default::default(),
    }
}

fn bearer(request: &ResolvedRequest) -> &str {
    &request.headers[0].1
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn visit(url: &str) -> String {
    let url = Url::parse(url).unwrap();
    let address = (url.host_str().unwrap(), url.port().unwrap());
    let mut stream = TcpStream::connect(address).unwrap();
    let query = url.query().map(|q| format!("?{q}")).unwrap_or_default();
    write!(
        stream,
        "GET {}{query} HTTP/1.1\r\nHost: x\r\n\r\n",
        url.path()
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

fn browser(
    visits: Arc<Mutex<Form>>,
    fields: &'static [(&'static str, &'static str)],
) -> HttpSession {
    HttpSession::default().with_sign_in(Arc::new(move |url: &str| {
        let query: Form = Url::parse(url)
            .unwrap()
            .query_pairs()
            .into_owned()
            .collect();
        let mut callback = Url::parse(&query["redirect_uri"]).unwrap();
        callback
            .query_pairs_mut()
            .append_pair("state", &query["state"])
            .extend_pairs(fields);
        *visits.lock().unwrap() = query;
        std::thread::spawn(move || {
            let mut bare = callback.clone();
            bare.set_query(None);
            assert!(visit(bare.as_str()).contains("location.hash"));
            visit(callback.as_str());
        });
    }))
}

#[test]
fn client_credentials_are_cached_until_they_expire() {
    let provider = Provider::default();
    let url = provider.start(3600);
    let pairs = [
        ("grant_type", "client_credentials"),
        ("accessTokenUrl", url.as_str()),
        ("clientId", "app"),
        ("clientSecret", "s3cret"),
        ("scope", "read write"),
        (
            "tokenRequestParams",
            r#"[{"key":"tenant","value":"t1"},{"key":"off","value":"x","enabled":false}]"#,
        ),
    ];
    let session = HttpSession::default();
    let mut first = request(&pairs);
    assert!(!apply_cached(&mut first, &session.tokens));
    authorize(&mut first, &session).unwrap();
    assert_eq!(bearer(&first), "Bearer client_credentials-1");
    let mut second = request(&pairs);
    assert!(apply_cached(&mut second, &session.tokens));
    assert_eq!(bearer(&second), bearer(&first));
    assert_eq!(provider.count(), 1);
    let (form, authorization) = provider.call(0);
    assert_eq!(form["scope"], "read write");
    assert_eq!(form["tenant"], "t1");
    assert!(!form.contains_key("off") && !form.contains_key("client_id"));
    assert_eq!(authorization, "Basic YXBwOnMzY3JldA==");
}

#[test]
fn an_expired_token_is_refreshed() {
    let provider = Provider::default();
    let url = provider.start(1);
    let pairs = [
        ("accessTokenUrl", url.as_str()),
        ("clientId", "app"),
        ("clientSecret", "s3cret"),
        ("client_authentication", "body"),
    ];
    let session = HttpSession::default();
    authorize(&mut request(&pairs), &session).unwrap();
    let mut renewed = request(&pairs);
    authorize(&mut renewed, &session).unwrap();
    assert_eq!(bearer(&renewed), "Bearer refresh_token-2");
    let (form, authorization) = provider.call(1);
    assert_eq!(form["refresh_token"], "r1");
    assert_eq!(form["client_secret"], "s3cret");
    assert_eq!(authorization, "");
}

#[test]
fn explains_a_refused_password() {
    let url = Provider::default().start(3600);
    let pairs = [
        ("grant_type", "password_credentials"),
        ("accessTokenUrl", url.as_str()),
        ("username", "maria"),
        ("password", "nope"),
    ];
    let error = authorize(&mut request(&pairs), &HttpSession::default()).unwrap_err();
    assert_eq!(
        error,
        "OAuth 2: the token endpoint answered 400: invalid_grant: bad password"
    );
}

#[test]
fn signs_in_with_the_browser_and_pkce() {
    let provider = Provider::default();
    let url = provider.start(3600);
    let redirect = format!("http://localhost:{}/callback", free_port());
    let pairs = [
        ("grant_type", "authorization_code_with_pkce"),
        ("authUrl", "https://login.test/authorize"),
        ("accessTokenUrl", url.as_str()),
        ("clientId", "app"),
        ("redirect_uri", redirect.as_str()),
        (
            "code_verifier",
            "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
        ),
    ];
    let visits = Arc::new(Mutex::new(Form::new()));
    let mut signed = request(&pairs);
    authorize(&mut signed, &browser(visits.clone(), &[("code", "c0de")])).unwrap();
    assert_eq!(bearer(&signed), "Bearer authorization_code-1");
    let query = visits.lock().unwrap().clone();
    assert_eq!(
        query["code_challenge"],
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    assert_eq!(query["code_challenge_method"], "S256");
    let (form, _) = provider.call(0);
    assert_eq!(form["code"], "c0de");
    assert_eq!(form["client_id"], "app");
    assert_eq!(form["redirect_uri"], redirect);
}

#[test]
fn implicit_grant_and_refusals() {
    let redirect = format!("http://127.0.0.1:{}/cb", free_port());
    let pairs = [
        ("grant_type", "implicit"),
        ("authUrl", "https://login.test/authorize"),
        ("clientId", "app"),
        ("redirect_uri", redirect.as_str()),
    ];
    let mut signed = request(&pairs);
    let session = browser(
        Arc::default(),
        &[("access_token", "tok"), ("expires_in", "60")],
    );
    authorize(&mut signed, &session).unwrap();
    assert_eq!(bearer(&signed), "Bearer tok");
    let denied = browser(Arc::default(), &[("error", "access_denied")]);
    let error = authorize(&mut request(&pairs), &denied).unwrap_err();
    assert_eq!(error, "OAuth 2: access_denied");
    let headless = authorize(&mut request(&pairs), &HttpSession::default()).unwrap_err();
    assert!(headless.contains("from the lazypost app"));
}

#[test]
fn refuses_a_redirect_it_cannot_receive() {
    let pairs = [
        ("authUrl", "https://login.test/authorize"),
        ("accessTokenUrl", "https://login.test/token"),
        ("clientId", "app"),
        ("redirect_uri", "https://oauth.pstmn.io/v1/callback"),
    ];
    let session = HttpSession::default().with_sign_in(Arc::new(|_: &str| {}));
    let error = authorize(&mut request(&pairs), &session).unwrap_err();
    assert!(error.contains("redirect_uri such as"));
}
