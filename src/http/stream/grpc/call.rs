use std::pin::pin;

use bytes::Bytes;
use futures_util::stream;
use http_body_util::BodyExt;
use prost_reflect::MethodDescriptor;
use reqwest::{Body, Client};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use super::schema;
use super::wire::{frame, Status, Unframer};
use crate::http::client::{describe, header_list};
use crate::http::stream::recorder::Recorder;
use crate::http::stream::watch::{Signal, Watch};
use crate::http::stream::Input;

const CONTENT_TYPE: &str = "application/grpc";

pub struct Channel<'a> {
    pub client: &'a Client,
    pub origin: String,
    pub metadata: &'a [(String, String)],
}

pub enum Failure {
    Unreachable(String),
    Refused(String),
}

impl From<String> for Failure {
    fn from(error: String) -> Failure {
        Failure::Refused(error)
    }
}

impl Channel<'_> {
    fn request(&self, path: &str, body: Body) -> reqwest::RequestBuilder {
        let mut builder = self
            .client
            .post(format!("{}{path}", self.origin))
            .header("content-type", CONTENT_TYPE)
            .header("te", "trailers")
            .body(body);
        for (name, value) in self.metadata {
            builder = builder.header(name.as_str(), value.as_str());
        }
        builder
    }

    pub async fn ask(&self, path: &str, message: &[u8]) -> Result<Bytes, Failure> {
        let response = self
            .request(path, Body::from(frame(message)))
            .send()
            .await
            .map_err(|error| Failure::Unreachable(describe(error)))?;
        let mut headers = header_list(response.headers());
        let mut body: http::Response<Body> = response.into();
        let mut unframer = Unframer::default();
        while let Some(piece) = body.body_mut().frame().await {
            let piece = piece.map_err(describe)?;
            match piece.into_data() {
                Ok(bytes) => {
                    unframer.push(&bytes);
                    if let Some(message) = unframer.pop() {
                        return message.map_err(Failure::Refused);
                    }
                }
                Err(piece) => {
                    if let Ok(trailers) = piece.into_trailers() {
                        headers.extend(header_list(&trailers));
                    }
                }
            }
        }
        Err(Failure::Refused(match Status::read(&headers) {
            Some(status) if status.message.is_empty() => status.name().to_string(),
            Some(status) => format!("{}: {}", status.name(), status.message),
            None => "no answer".into(),
        }))
    }

    pub async fn talk(
        &self,
        path: &str,
        method: &MethodDescriptor,
        messages: &[String],
        recorder: &mut Recorder,
        watch: &mut Watch,
    ) -> Result<(), String> {
        let (sender, receiver) = unbounded_channel::<Bytes>();
        let mut outgoing = Outgoing {
            sender: Some(sender),
            method,
        };
        for text in messages {
            outgoing.send(text)?;
            recorder.sent(text);
        }
        let stays_open =
            method.is_client_streaming() && messages.is_empty() && watch.is_interactive();
        if stays_open {
            recorder.note("connected: :send sends a message, :finish ends the sending side");
        } else {
            outgoing.sender = None;
        }
        let body = Body::wrap_stream(stream::unfold(receiver, |mut receiver| async {
            let bytes = receiver.recv().await?;
            Some((Ok::<_, std::io::Error>(bytes), receiver))
        }));
        let mut sending = pin!(self.request(path, body).send());
        let response = loop {
            tokio::select! {
                response = &mut sending => break response.map_err(describe)?,
                signal = watch.next() => if outgoing.react(signal, recorder) {
                    return Ok(());
                },
            }
        };
        recorder.head.status = response.status().as_u16();
        recorder.head.headers = header_list(response.headers());
        let mut incoming: http::Response<Body> = response.into();
        let mut unframer = Unframer::default();
        while !recorder.is_full() {
            tokio::select! {
                piece = incoming.body_mut().frame() => {
                    let Some(piece) = piece else { break };
                    match piece.map_err(describe)?.into_data() {
                        Ok(bytes) => unframer.push(&bytes),
                        Err(piece) => if let Ok(trailers) = piece.into_trailers() {
                            recorder.head.headers.extend(header_list(&trailers));
                        },
                    }
                    while let Some(message) = unframer.pop() {
                        let json = schema::decode(method.output(), &message?)?;
                        recorder.received(None, json.to_string());
                    }
                }
                signal = watch.next() => if outgoing.react(signal, recorder) {
                    return Ok(());
                },
            }
        }
        Ok(())
    }
}

struct Outgoing<'a> {
    sender: Option<UnboundedSender<Bytes>>,
    method: &'a MethodDescriptor,
}

impl Outgoing<'_> {
    fn send(&self, text: &str) -> Result<(), String> {
        let message = schema::encode(self.method.input(), text)?;
        self.sender
            .as_ref()
            .and_then(|sender| sender.send(frame(&message)).ok())
            .ok_or_else(|| "nothing else can be sent in this call".into())
    }

    fn react(&mut self, signal: Signal, recorder: &mut Recorder) -> bool {
        match signal {
            Signal::Tick => recorder.publish(),
            Signal::Stop => {
                recorder.note("stopped");
                return true;
            }
            Signal::TimeOver => {
                recorder.note("stopped by the timeout");
                return true;
            }
            Signal::Input(Input::Finish) => {
                let was_open = self.sender.take().is_some();
                if !was_open {
                    recorder.note("stopped");
                    return true;
                }
                recorder.note("sending finished");
            }
            Signal::Input(Input::Message(text)) => match self.send(&text) {
                Ok(()) => recorder.sent(text),
                Err(error) => recorder.note(error),
            },
        }
        false
    }
}
