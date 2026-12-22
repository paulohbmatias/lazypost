mod events;
pub mod grpc;
mod message;
mod recorder;
mod watch;
mod websocket;

use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio::sync::Mutex;

pub use events::{is_event_stream, Events};
pub use message::{Message, MessageKind};
pub use recorder::Head;
pub use websocket::{converse, Conversation, Handshake as WebSocketHandshake};

use super::response::HttpResponse;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StreamInput {
    pub messages: Vec<String>,
    pub protos: Vec<PathBuf>,
    pub import_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Message(String),
    Finish,
}

type Publish = Arc<dyn Fn(HttpResponse) + Send + Sync>;

#[derive(Clone)]
pub struct Live {
    publish: Publish,
    input: Arc<Mutex<UnboundedReceiver<Input>>>,
}

impl Live {
    pub fn new(
        publish: impl Fn(HttpResponse) + Send + Sync + 'static,
    ) -> (Live, UnboundedSender<Input>) {
        let (sender, receiver) = unbounded_channel();
        let live = Live {
            publish: Arc::new(publish),
            input: Arc::new(Mutex::new(receiver)),
        };
        (live, sender)
    }
}

pub fn http_address(url: &str) -> String {
    match url.split_once("://") {
        Some(("ws" | "grpc", rest)) => format!("http://{rest}"),
        Some(("wss" | "grpcs", rest)) => format!("https://{rest}"),
        _ => url.to_string(),
    }
}

#[cfg(test)]
mod tests;
