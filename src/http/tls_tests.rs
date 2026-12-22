use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};

use super::client;
use super::resolve::{ResolvedBody, ResolvedRequest};
use super::session::HttpSession;
use crate::workspace::{ClientCertificate, Options};

fn fixture(name: &str) -> String {
    format!("{}/src/http/testdata/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn certificate(name: &str) -> CertificateDer<'static> {
    CertificateDer::from_pem_file(fixture(name)).unwrap()
}

#[allow(deprecated)]
fn mutual_tls_server() -> u16 {
    let mut roots = RootCertStore::empty();
    roots.add(certificate("ca.pem")).unwrap();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider.clone())
        .build()
        .unwrap();
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(verifier)
        .with_single_cert(
            vec![certificate("server.pem")],
            PrivateKeyDer::from_pem_file(fixture("server.key")).unwrap(),
        )
        .unwrap();
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let session = ServerConnection::new(config.clone()).unwrap();
            let mut stream = StreamOwned::new(session, stream);
            if stream.read(&mut [0; 4096]).is_ok() {
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\nmutual",
                );
                stream.conn.send_close_notify();
                let _ = stream.flush();
            }
        }
    });
    port
}

fn get(url: String, options: Options) -> ResolvedRequest {
    ResolvedRequest {
        method: "GET".into(),
        url,
        headers: Vec::new(),
        body: ResolvedBody::Empty,
        options,
        handshake: None,
        stream: Default::default(),
    }
}

fn read_head(stream: &mut TcpStream) -> String {
    let mut buffer = [0; 4096];
    let size = stream.read(&mut buffer).unwrap();
    String::from_utf8_lossy(&buffer[..size]).into_owned()
}

#[test]
fn presents_the_client_certificate_and_trusts_the_custom_ca() {
    let url = format!("https://localhost:{}/", mutual_tls_server());
    let session = HttpSession::default();
    let trusted = Options {
        ca: Some(fixture("ca.pem")),
        proxy: Some("none".into()),
        ..Options::default()
    };
    let client = Options {
        certificate: Some(ClientCertificate {
            pfx: Some(fixture("client.pfx")),
            passphrase: Some("s3cret".into()),
            hosts: vec!["localhost".into()],
            ..ClientCertificate::default()
        }),
        ..trusted.clone()
    };
    let response = client::send(&get(url.clone(), client.clone()), &session).unwrap();
    assert_eq!(response.body, b"mutual");
    assert!(client::send(&get(url.clone(), trusted), &session).is_err());
    let untrusted = Options { ca: None, ..client };
    assert!(client::send(&get(url, untrusted), &session).is_err());
}

#[test]
fn sends_through_the_proxy() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let proxy = std::thread::spawn(move || {
        let mut stream = listener.accept().unwrap().0;
        let head = read_head(&mut stream);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nvia")
            .unwrap();
        head
    });
    let options = Options {
        proxy: Some(format!("http://127.0.0.1:{port}")),
        ..Options::default()
    };
    let request = get("http://api.invalid/users".into(), options);
    let response = client::send(&request, &HttpSession::default()).unwrap();
    assert_eq!(response.body, b"via");
    assert!(proxy
        .join()
        .unwrap()
        .starts_with("GET http://api.invalid/users HTTP/1.1"));
}

#[test]
fn cancelling_stops_a_request_the_server_never_answers() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let session = HttpSession::default();
    let cancel = session.cancel.clone();
    std::thread::spawn(move || {
        let _open = listener.accept().unwrap();
        cancel.cancel();
        std::thread::sleep(Duration::from_secs(5));
    });
    let started = Instant::now();
    let request = get(format!("http://127.0.0.1:{port}/"), Options::default());
    assert_eq!(client::send(&request, &session).unwrap_err(), "cancelled");
    assert!(started.elapsed() < Duration::from_secs(3));
}
