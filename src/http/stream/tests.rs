use std::io::Write;
use std::net::TcpListener;
use std::sync::mpsc::channel;
use std::time::Duration;

use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};

use super::events::Parser;
use super::*;
use crate::http::cancel::runtime;
use crate::http::client::send;
use crate::http::resolve::{ResolvedBody, ResolvedRequest};
use crate::http::session::HttpSession;
use crate::workspace::Options;

const PROTO: &str = r#"
syntax = "proto3";
package shop;

message Order { string id = 1; int32 amount = 2; }
message Receipt { string id = 1; bool paid = 2; }

service Orders {
  rpc Pay(Order) returns (Receipt);
  rpc Watch(Order) returns (stream Receipt);
  rpc Chat(stream Order) returns (stream Receipt);
}
"#;

fn request(url: String) -> ResolvedRequest {
    ResolvedRequest {
        method: "GET".into(),
        url,
        headers: Vec::new(),
        body: ResolvedBody::Empty,
        options: Options {
            timeout: Some(10.0),
            ..Options::default()
        },
        handshake: None,
        stream: StreamInput::default(),
    }
}

fn texts(response: &HttpResponse, kind: MessageKind) -> Vec<&str> {
    response
        .messages
        .iter()
        .filter(|message| message.kind == kind)
        .map(|message| message.text.as_str())
        .collect()
}

#[test]
fn parses_events_split_in_any_place() {
    let text =
        "event: tick\r\ndata: one\r\ndata: two\r\n\r\n: note\n\ndata: {\"a\":1}\n\ndata: last";
    for size in 1..8 {
        let mut parser = Parser::new("text/event-stream; charset=utf-8");
        let mut found: Vec<_> = text
            .as_bytes()
            .chunks(size)
            .flat_map(|chunk| parser.push(chunk))
            .collect();
        found.extend(parser.finish());
        assert_eq!(
            found,
            [
                (Some("tick".to_string()), "one\ntwo".to_string()),
                (None, "{\"a\":1}".to_string()),
                (None, "last".to_string()),
            ]
        );
    }
}

fn event_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = std::io::Read::read(&mut stream, &mut [0; 4096]);
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
            );
            for number in 1..200 {
                let event = format!("event: tick\ndata: {number}\n\n");
                if stream.write_all(event.as_bytes()).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(40));
            }
        }
    });
    port
}

#[test]
fn stops_events_by_count_and_by_timeout() {
    let port = event_server();
    let mut limited = request(format!("http://127.0.0.1:{port}/"));
    limited.options.max_messages = Some(3);
    let response = send(&limited, &HttpSession::default()).unwrap();
    assert_eq!(texts(&response, MessageKind::Received), ["1", "2", "3"]);
    assert_eq!(response.messages[0].event.as_deref(), Some("tick"));

    let mut timed = request(format!("http://127.0.0.1:{port}/"));
    timed.options.timeout = Some(0.4);
    let response = send(&timed, &HttpSession::default()).unwrap();
    assert!(texts(&response, MessageKind::Received).len() > 1);
    assert_eq!(
        texts(&response, MessageKind::Note),
        ["stopped by the timeout"]
    );
}

#[test]
fn publishes_live_updates_until_told_to_finish() {
    let port = event_server();
    let (updates, received) = channel();
    let (live, input) = Live::new(move |response| {
        let _ = updates.send(response.messages.len());
    });
    let session = HttpSession::default().with_live(Some(live));
    let worker = std::thread::spawn(move || {
        let mut open = request(format!("http://127.0.0.1:{port}/"));
        open.options.timeout = None;
        send(&open, &session).unwrap()
    });
    let wait = Duration::from_secs(5);
    let first = received.recv_timeout(wait).unwrap();
    let second = received.recv_timeout(wait).unwrap();
    assert!(second > first);
    input.send(Input::Finish).unwrap();
    assert!(worker.join().unwrap().messages.len() >= second);
}

fn echo_server() -> u16 {
    let listener = runtime()
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    runtime().spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
                while let Some(Ok(frame)) = socket.next().await {
                    match frame {
                        tokio_tungstenite::tungstenite::Message::Text(text) if text == "bye" => {
                            let _ = socket.close(None).await;
                        }
                        frame if frame.is_text() => socket.send(frame).await.unwrap(),
                        _ => {}
                    }
                }
            });
        }
    });
    port
}

#[test]
fn talks_over_a_websocket() {
    let port = echo_server();
    let mut hello = request(format!("ws://127.0.0.1:{port}/chat"));
    hello.stream.messages = vec!["{\"hello\":1}".into(), "bye".into()];
    let response = send(&hello, &HttpSession::default()).unwrap();
    assert_eq!(response.status, 101);
    assert_eq!(
        texts(&response, MessageKind::Sent),
        ["{\"hello\":1}", "bye"]
    );
    assert_eq!(texts(&response, MessageKind::Received), ["{\"hello\":1}"]);
    assert_eq!(
        texts(&response, MessageKind::Note),
        ["connected", "closed by the server"]
    );
}

#[test]
fn sends_typed_messages_to_an_open_websocket() {
    let port = echo_server();
    let (live, input) = Live::new(|_| {});
    let session = HttpSession::default().with_live(Some(live));
    input.send(Input::Message("typed".into())).unwrap();
    let mut open = request(format!("ws://127.0.0.1:{port}/"));
    open.options.max_messages = Some(1);
    let response = send(&open, &session).unwrap();
    assert_eq!(texts(&response, MessageKind::Received), ["typed"]);
}

#[test]
fn reports_a_refused_websocket_as_a_normal_response() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = std::io::Read::read(&mut stream, &mut [0; 4096]);
        let _ = stream.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 2\r\n\r\nno");
    });
    let response = send(
        &request(format!("ws://127.0.0.1:{port}/")),
        &HttpSession::default(),
    )
    .unwrap();
    assert_eq!((response.status, response.text.as_str()), (403, "no"));
}

mod rpc {
    use prost::Message as _;
    use prost_reflect::{DescriptorPool, DynamicMessage, Value};

    use super::*;

    struct Shop {
        dir: PathBuf,
        port: u16,
    }

    impl Drop for Shop {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn framed(bytes: &[u8]) -> Bytes {
        let mut out = vec![0];
        out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
        out.extend_from_slice(bytes);
        out.into()
    }

    fn receipt(pool: &DescriptorPool, order: &[u8]) -> Bytes {
        let order_type = pool.get_message_by_name("shop.Order").unwrap();
        let order = DynamicMessage::decode(order_type, order).unwrap();
        let receipt_type = pool.get_message_by_name("shop.Receipt").unwrap();
        let mut receipt = DynamicMessage::new(receipt_type);
        receipt.set_field_by_name("id", order.get_field_by_name("id").unwrap().into_owned());
        let paid = order.get_field_by_name("amount").unwrap().as_i32() > Some(0);
        receipt.set_field_by_name("paid", Value::Bool(paid));
        framed(&receipt.encode_to_vec())
    }

    async fn answer(
        pool: DescriptorPool,
        file: Vec<u8>,
        request: http::Request<h2::RecvStream>,
        mut respond: h2::server::SendResponse<Bytes>,
    ) {
        let path = request.uri().path().to_string();
        let mut body = request.into_body();
        let reply = |code: &str| {
            let mut trailers = http::HeaderMap::new();
            trailers.insert("grpc-status", code.parse().unwrap());
            if code != "0" {
                trailers.insert("grpc-message", "card%20declined".parse().unwrap());
            }
            trailers
        };
        let head = http::Response::builder()
            .header("content-type", "application/grpc")
            .body(())
            .unwrap();
        if path.starts_with("/grpc.reflection.v1.") {
            let refused = http::Response::builder()
                .header("grpc-status", "12")
                .body(())
                .unwrap();
            respond.send_response(refused, true).unwrap();
            return;
        }
        let mut stream = respond.send_response(head, false).unwrap();
        let mut pending: Vec<u8> = Vec::new();
        let mut code = "0";
        while let Some(Ok(bytes)) = body.data().await {
            let _ = body.flow_control().release_capacity(bytes.len());
            pending.extend_from_slice(&bytes);
            while pending.len() >= 5 {
                let length = u32::from_be_bytes(pending[1..5].try_into().unwrap()) as usize;
                if pending.len() < 5 + length {
                    break;
                }
                let message: Vec<u8> = pending.drain(..5 + length).skip(5).collect();
                if path.contains("reflection") {
                    let mut set = vec![0x0a, 0];
                    prost::encoding::encode_varint(file.len() as u64, &mut set);
                    set.remove(1);
                    set.extend_from_slice(&file);
                    let mut reply = vec![0x22];
                    prost::encoding::encode_varint(set.len() as u64, &mut reply);
                    reply.extend_from_slice(&set);
                    stream.send_data(framed(&reply), false).unwrap();
                    continue;
                }
                let receipt = receipt(&pool, &message);
                let times = if path.ends_with("Watch") { 3 } else { 1 };
                for _ in 0..times {
                    stream.send_data(receipt.clone(), false).unwrap();
                }
                if path.ends_with("Pay") && !receipt.ends_with(&[0x10, 1]) {
                    code = "9";
                }
            }
        }
        stream.send_trailers(reply(code)).unwrap();
    }

    fn shop() -> Shop {
        let dir = std::env::temp_dir().join(format!("lazypost-grpc-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("shop.proto"), PROTO).unwrap();
        let set = protox::compile([dir.join("shop.proto")], [&dir]).unwrap();
        let file = set.file[0].encode_to_vec();
        let pool = DescriptorPool::from_file_descriptor_set(set).unwrap();
        let listener = runtime()
            .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        runtime().spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (pool, file) = (pool.clone(), file.clone());
                tokio::spawn(async move {
                    let mut connection = h2::server::handshake(stream).await.unwrap();
                    while let Some(Ok((request, respond))) = connection.accept().await {
                        tokio::spawn(answer(pool.clone(), file.clone(), request, respond));
                    }
                });
            }
        });
        Shop { dir, port }
    }

    fn call(shop: &Shop, method: &str, messages: &[&str], with_proto: bool) -> ResolvedRequest {
        let mut call = request(format!("grpc://127.0.0.1:{}/{method}", shop.port));
        call.stream.messages = messages.iter().map(|text| text.to_string()).collect();
        if with_proto {
            call.stream.protos = vec![shop.dir.join("shop.proto")];
        }
        call
    }

    #[test]
    fn calls_a_method_with_a_proto_file_or_reflection() {
        let shop = shop();
        for with_proto in [true, false] {
            let order = [r#"{"id":"a1","amount":5}"#];
            let request = call(&shop, "shop.Orders/Pay", &order, with_proto);
            let response = send(&request, &HttpSession::default()).unwrap();
            assert_eq!((response.status, response.reason.as_str()), (200, "OK"));
            assert_eq!(
                response.json,
                Some(serde_json::json!({ "id": "a1", "paid": true }))
            );
        }
    }

    #[test]
    fn shows_the_status_of_a_failed_call() {
        let shop = shop();
        let request = call(&shop, "shop.Orders/Pay", &["{}"], true);
        let response = send(&request, &HttpSession::default()).unwrap();
        assert_eq!(response.reason, "FAILED_PRECONDITION");
        let headers = &response.headers;
        assert_eq!(crate::http::headers::get(headers, "grpc-status"), Some("9"));

        let wrong = call(&shop, "shop.Orders/Pay", &[r#"{"nope":1}"#], true);
        let error = send(&wrong, &HttpSession::default()).unwrap_err();
        assert!(error.contains("nope"), "{error}");
        let unknown = call(&shop, "shop.Orders/Refund", &[], true);
        let error = send(&unknown, &HttpSession::default()).unwrap_err();
        assert!(error.contains("Pay, Watch, Chat"), "{error}");
    }

    #[test]
    fn says_when_the_server_is_unreachable() {
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        let request = request(format!("grpc://127.0.0.1:{port}/shop.Orders/Pay"));
        let error = send(&request, &HttpSession::default()).unwrap_err();
        assert!(!error.contains("grpc.protos"), "{error}");
        assert!(error.contains("Connect"), "{error}");
    }

    #[test]
    fn streams_in_both_directions() {
        let shop = shop();
        let watch = call(&shop, "shop.Orders/Watch", &[r#"{"id":"w"}"#], true);
        let response = send(&watch, &HttpSession::default()).unwrap();
        assert_eq!(texts(&response, MessageKind::Received).len(), 3);

        let orders = [r#"{"id":"a"}"#, r#"{"id":"b"}"#];
        let chat = call(&shop, "shop.Orders/Chat", &orders, true);
        let response = send(&chat, &HttpSession::default()).unwrap();
        assert_eq!(texts(&response, MessageKind::Received).len(), 2);

        let (live, input) = Live::new(|_| {});
        let session = HttpSession::default().with_live(Some(live));
        for id in ["x", "y", "z"] {
            let text = format!(r#"{{"id":"{id}","amount":1}}"#);
            input.send(Input::Message(text)).unwrap();
        }
        input.send(Input::Finish).unwrap();
        let typed = call(&shop, "shop.Orders/Chat", &[], true);
        let response = send(&typed, &session).unwrap();
        assert_eq!(
            texts(&response, MessageKind::Received).last(),
            Some(&r#"{"id":"z","paid":true}"#)
        );
    }

    #[test]
    fn lists_the_methods_when_the_address_has_none() {
        let shop = shop();
        let response = send(&call(&shop, "", &[], true), &HttpSession::default()).unwrap();
        assert_eq!(
            response.json.unwrap()["shop.Orders"]["Chat"],
            "stream shop.Order -> stream shop.Receipt"
        );
    }
}
