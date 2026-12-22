use std::time::Instant;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use tokio::time::Instant as Deadline;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::Role;
use tokio_tungstenite::tungstenite::Message as Frame;
use tokio_tungstenite::WebSocketStream;

use super::recorder::{Head, Recorder};
use super::watch::{Signal, Watch};
use super::Input;
use crate::http::client::describe;
use crate::http::headers;
use crate::http::response::HttpResponse;
use crate::http::session::HttpSession;

pub struct Handshake {
    key: String,
}

impl Handshake {
    pub fn new() -> Handshake {
        Handshake {
            key: STANDARD.encode(uuid::Uuid::new_v4().as_bytes()),
        }
    }

    pub fn headers(&self) -> [(&'static str, String); 4] {
        [
            ("Connection", "Upgrade".into()),
            ("Upgrade", "websocket".into()),
            ("Sec-WebSocket-Version", "13".into()),
            ("Sec-WebSocket-Key", self.key.clone()),
        ]
    }

    fn check(&self, head: &Head) -> Result<(), String> {
        let expected = derive_accept_key(self.key.as_bytes());
        match headers::get(&head.headers, "sec-websocket-accept") {
            Some(accept) if accept == expected => Ok(()),
            _ => Err("the server did not complete the WebSocket handshake".into()),
        }
    }
}

pub struct Conversation<'a> {
    pub handshake: Handshake,
    pub head: Head,
    pub messages: &'a [String],
    pub started: Instant,
    pub limit: Option<usize>,
    pub deadline: Option<Deadline>,
}

pub async fn converse(
    conversation: Conversation<'_>,
    response: reqwest::Response,
    session: &HttpSession,
) -> Result<HttpResponse, String> {
    let Conversation {
        handshake,
        head,
        messages,
        started,
        limit,
        deadline,
    } = conversation;
    handshake.check(&head)?;
    let upgraded = response.upgrade().await.map_err(describe)?;
    let mut socket = WebSocketStream::from_raw_socket(upgraded, Role::Client, None).await;
    let mut recorder = Recorder::new(head, started, limit, session.live.clone());
    let mut watch = Watch::new(session, deadline);
    recorder.note("connected");
    for text in messages {
        if let Err(error) = socket.send(Frame::text(text.clone())).await {
            recorder.note(error.to_string());
            return Ok(recorder.finish());
        }
        recorder.sent(text);
    }
    let mut open = true;
    while !recorder.is_full() {
        tokio::select! {
            frame = socket.next() => match frame {
                Some(Ok(Frame::Text(text))) => recorder.received(None, text.as_str()),
                Some(Ok(Frame::Binary(bytes))) => {
                    recorder.received(Some("binary".into()), STANDARD.encode(&bytes));
                }
                Some(Ok(Frame::Close(reason))) => {
                    recorder.note(match reason {
                        Some(reason) => format!("closed by the server: {} {}", reason.code, reason.reason)
                            .trim_end()
                            .to_string(),
                        None => "closed by the server".into(),
                    });
                    open = false;
                    break;
                }
                Some(Ok(_)) => {}
                Some(Err(error)) => {
                    recorder.note(error.to_string());
                    open = false;
                    break;
                }
                None => {
                    recorder.note("closed by the server");
                    open = false;
                    break;
                }
            },
            signal = watch.next() => match signal {
                Signal::Tick => recorder.publish(),
                Signal::Stop | Signal::Input(Input::Finish) => {
                    recorder.note("closed");
                    break;
                }
                Signal::TimeOver => {
                    recorder.note("closed by the timeout");
                    break;
                }
                Signal::Input(Input::Message(text)) => {
                    match socket.send(Frame::text(text.clone())).await {
                        Ok(()) => recorder.sent(text),
                        Err(error) => recorder.note(error.to_string()),
                    }
                    recorder.publish();
                }
            },
        }
    }
    if open {
        let closing = tokio::time::timeout(std::time::Duration::from_secs(1), socket.close(None));
        let _ = closing.await;
    }
    Ok(recorder.finish())
}
