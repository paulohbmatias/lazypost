mod call;
mod reflection;
mod schema;
mod wire;

use std::time::Instant;

use reqwest::Client;
use tokio::time::{timeout_at, Instant as Deadline};
use url::Url;

use self::call::Channel;
use self::wire::Status;
use super::recorder::{Head, Recorder};
use super::watch::Watch;
use super::{http_address, MessageKind};
use crate::http::resolve::{ResolvedBody, ResolvedRequest};
use crate::http::response::HttpResponse;
use crate::http::session::HttpSession;

const RESERVED: [&str; 4] = ["content-type", "content-length", "te", "host"];
const JSON_HEADER: (&str, &str) = ("content-type", "application/json");

pub async fn invoke(
    client: &Client,
    request: &ResolvedRequest,
    session: &HttpSession,
    connect_by: Deadline,
    deadline: Option<Deadline>,
) -> Result<HttpResponse, String> {
    let started = Instant::now();
    let url = Url::parse(&http_address(&request.url)).map_err(|error| error.to_string())?;
    let metadata: Vec<(String, String)> = request
        .headers
        .iter()
        .filter(|(name, _)| !RESERVED.contains(&name.to_lowercase().as_str()))
        .cloned()
        .collect();
    let channel = Channel {
        client,
        origin: url.origin().ascii_serialization(),
        metadata: &metadata,
    };
    let path = url.path();
    let target = path.trim_matches('/').rsplit_once('/');
    let discovery = async {
        if request.stream.protos.is_empty() {
            let service = target.map(|(service, _)| service);
            reflection::discover(&channel, service).await
        } else {
            schema::from_files(&request.stream)
        }
    };
    let pool = session
        .cancel
        .guard(async {
            timeout_at(connect_by, discovery)
                .await
                .unwrap_or_else(|_| Err("the server did not describe its services in time".into()))
        })
        .await?;
    let head = Head {
        status: 200,
        reason: "OK".into(),
        url: request.url.clone(),
        headers: vec![(JSON_HEADER.0.into(), JSON_HEADER.1.into())],
    };
    let Some((service, method)) = target else {
        let services = serde_json::to_vec(&schema::describe(&pool)).unwrap_or_default();
        return Ok(HttpResponse::from_head(head, services, started.elapsed()));
    };
    let method = schema::find_method(&pool, service, method)?;
    let is_stream = method.is_client_streaming() || method.is_server_streaming();
    let messages = messages(request, method.is_client_streaming())?;
    let mut recorder = Recorder::new(
        head,
        started,
        request.options.max_messages,
        session.live.clone().filter(|_| is_stream),
    );
    let deadline = if is_stream {
        deadline
    } else {
        Some(connect_by)
    };
    let mut watch = Watch::new(session, deadline);
    let outcome = channel
        .talk(path, &method, &messages, &mut recorder, &mut watch)
        .await;
    if let Err(error) = outcome {
        if !recorder.has_received() {
            return Err(error);
        }
        recorder.note(error);
    }
    Ok(conclude(recorder.finish(), is_stream))
}

fn messages(request: &ResolvedRequest, is_stream: bool) -> Result<Vec<String>, String> {
    let body = match &request.body {
        ResolvedBody::Empty => None,
        ResolvedBody::Bytes(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        _ => return Err("a gRPC message is JSON: use body.json or messages".into()),
    };
    let mut messages: Vec<String> = body
        .into_iter()
        .chain(request.stream.messages.clone())
        .collect();
    if !is_stream {
        if messages.len() > 1 {
            return Err("this method takes only one message".into());
        }
        if messages.is_empty() {
            messages.push("{}".into());
        }
    }
    Ok(messages)
}

fn conclude(response: HttpResponse, is_stream: bool) -> HttpResponse {
    let status = Status::read(&response.headers);
    let (code, reason, failure) = match &status {
        Some(status) if status.code == 0 => (200, "OK".to_string(), None),
        Some(status) => (
            status.http_status(),
            status.name().to_string(),
            Some(status.message.clone()).filter(|message| !message.is_empty()),
        ),
        None if response.status == 200 => (200, "OK".to_string(), None),
        None => (response.status, response.reason.clone(), None),
    };
    let head = Head {
        status: code,
        reason,
        url: response.url.clone(),
        headers: response
            .headers
            .iter()
            .filter(|(name, _)| !name.eq_ignore_ascii_case("content-type"))
            .cloned()
            .chain([(JSON_HEADER.0.into(), JSON_HEADER.1.into())])
            .collect(),
    };
    if is_stream {
        let mut messages = response.messages;
        if let Some(failure) = failure {
            let at = response.elapsed;
            messages.push(super::Message::new(MessageKind::Note, failure, at));
        }
        return HttpResponse::streamed(head, messages, Vec::new(), response.elapsed);
    }
    let body = response
        .messages
        .iter()
        .find(|message| message.kind == MessageKind::Received)
        .map(|message| message.text.clone())
        .or(failure)
        .unwrap_or_default();
    HttpResponse::from_head(head, body.into_bytes(), response.elapsed)
}
