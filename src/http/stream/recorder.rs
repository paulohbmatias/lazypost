use std::time::{Duration, Instant};

use super::message::{Message, MessageKind};
use super::Live;
use crate::http::response::HttpResponse;

const MAX_MESSAGES: usize = 5_000;
const MAX_BODY: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Head {
    pub status: u16,
    pub reason: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
}

pub struct Recorder {
    pub head: Head,
    messages: Vec<Message>,
    body: Vec<u8>,
    received: usize,
    limit: Option<usize>,
    started: Instant,
    live: Option<Live>,
    dirty: bool,
}

impl Recorder {
    pub fn new(head: Head, started: Instant, limit: Option<usize>, live: Option<Live>) -> Recorder {
        Recorder {
            head,
            messages: Vec::new(),
            body: Vec::new(),
            received: 0,
            limit,
            started,
            live,
            dirty: true,
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    pub fn add(&mut self, message: Message) {
        if message.kind == MessageKind::Received {
            self.received += 1;
        }
        if self.messages.len() == MAX_MESSAGES {
            self.messages.remove(0);
        }
        self.messages.push(message);
        self.dirty = true;
    }

    pub fn received(&mut self, event: Option<String>, text: impl Into<String>) {
        let message = Message::new(MessageKind::Received, text, self.elapsed());
        self.add(Message { event, ..message });
    }

    pub fn sent(&mut self, text: impl Into<String>) {
        self.add(Message::new(MessageKind::Sent, text, self.elapsed()));
    }

    pub fn note(&mut self, text: impl Into<String>) {
        self.add(Message::new(MessageKind::Note, text, self.elapsed()));
    }

    pub fn append_body(&mut self, bytes: &[u8]) {
        let room = MAX_BODY.saturating_sub(self.body.len());
        self.body.extend_from_slice(&bytes[..bytes.len().min(room)]);
    }

    pub fn has_received(&self) -> bool {
        self.received > 0
    }

    pub fn is_full(&self) -> bool {
        self.limit.is_some_and(|limit| self.received >= limit)
    }

    fn response(&self, body: Vec<u8>) -> HttpResponse {
        HttpResponse::streamed(
            self.head.clone(),
            self.messages.clone(),
            body,
            self.elapsed(),
        )
    }

    pub fn publish(&mut self) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        if let Some(live) = &self.live {
            (live.publish)(self.response(Vec::new()));
        }
    }

    pub fn finish(mut self) -> HttpResponse {
        let body = std::mem::take(&mut self.body);
        self.response(body)
    }
}
