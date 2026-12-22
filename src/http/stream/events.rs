use std::time::Instant;

use tokio::time::Instant as Deadline;

use super::recorder::{Head, Recorder};
use super::watch::{Signal, Watch};
use super::Input;
use crate::http::client::describe;
use crate::http::response::HttpResponse;
use crate::http::session::HttpSession;

const EVENT_STREAM: &str = "text/event-stream";
const LINE_STREAMS: [&str; 4] = [
    "application/x-ndjson",
    "application/ndjson",
    "application/jsonl",
    "application/stream+json",
];

pub fn is_event_stream(content_type: &str) -> bool {
    let media = media_type(content_type);
    media == EVENT_STREAM || LINE_STREAMS.contains(&media.as_str())
}

fn media_type(content_type: &str) -> String {
    content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase()
}

#[derive(Debug, Default)]
pub struct Parser {
    by_line: bool,
    pending: Vec<u8>,
    event: Option<String>,
    data: Vec<String>,
}

impl Parser {
    pub fn new(content_type: &str) -> Parser {
        Parser {
            by_line: media_type(content_type) != EVENT_STREAM,
            ..Parser::default()
        }
    }

    pub fn push(&mut self, bytes: &[u8]) -> Vec<(Option<String>, String)> {
        self.pending.extend_from_slice(bytes);
        let mut found = Vec::new();
        while let Some(end) = self.pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            found.extend(self.line(line.trim_end_matches(['\n', '\r'])));
        }
        found
    }

    pub fn finish(&mut self) -> Option<(Option<String>, String)> {
        let rest = std::mem::take(&mut self.pending);
        let line = String::from_utf8_lossy(&rest).into_owned();
        self.line(line.trim_end_matches('\r'))
            .or_else(|| self.dispatch())
    }

    fn line(&mut self, line: &str) -> Option<(Option<String>, String)> {
        if self.by_line {
            return (!line.trim().is_empty()).then(|| (None, line.to_string()));
        }
        if line.is_empty() {
            return self.dispatch();
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" => self.event = Some(value.to_string()),
            "data" => self.data.push(value.to_string()),
            _ => {}
        }
        None
    }

    fn dispatch(&mut self) -> Option<(Option<String>, String)> {
        let event = self.event.take();
        if self.data.is_empty() {
            return None;
        }
        Some((event, std::mem::take(&mut self.data).join("\n")))
    }
}

pub struct Events<'a> {
    pub head: Head,
    pub content_type: &'a str,
    pub started: Instant,
    pub limit: Option<usize>,
    pub deadline: Option<Deadline>,
}

impl Events<'_> {
    pub async fn read(
        self,
        mut response: reqwest::Response,
        session: &HttpSession,
    ) -> HttpResponse {
        let mut parser = Parser::new(self.content_type);
        let mut recorder = Recorder::new(self.head, self.started, self.limit, session.live.clone());
        let mut watch = Watch::new(session, self.deadline);
        while !recorder.is_full() {
            tokio::select! {
                chunk = response.chunk() => match chunk {
                    Ok(Some(bytes)) => {
                        recorder.append_body(&bytes);
                        for (event, text) in parser.push(&bytes) {
                            if !recorder.is_full() {
                                recorder.received(event, text);
                            }
                        }
                    }
                    Ok(None) => {
                        if let Some((event, text)) = parser.finish() {
                            recorder.received(event, text);
                        }
                        break;
                    }
                    Err(error) => {
                        recorder.note(describe(error));
                        break;
                    }
                },
                signal = watch.next() => match signal {
                    Signal::Tick => recorder.publish(),
                    Signal::Stop => {
                        recorder.note("stopped");
                        break;
                    }
                    Signal::TimeOver => {
                        recorder.note("stopped by the timeout");
                        break;
                    }
                    Signal::Input(Input::Finish) => break,
                    Signal::Input(Input::Message(_)) => {
                        recorder.note("this stream only receives: nothing was sent");
                    }
                },
            }
        }
        recorder.finish()
    }
}
