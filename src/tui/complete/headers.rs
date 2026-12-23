pub const MEDIA_TYPES: &[&str] = &[
    "application/json",
    "application/x-www-form-urlencoded",
    "multipart/form-data",
    "text/plain",
    "text/html",
    "text/csv",
    "text/event-stream",
    "application/xml",
    "application/graphql",
    "application/octet-stream",
    "application/pdf",
    "application/problem+json",
    "application/merge-patch+json",
    "application/json-patch+json",
    "application/vnd.api+json",
    "application/javascript",
    "image/png",
    "image/jpeg",
    "image/svg+xml",
];

const ENCODINGS: &[&str] = &["gzip", "br", "deflate", "gzip, deflate, br", "identity"];

pub struct Header {
    pub name: &'static str,
    pub doc: &'static str,
    pub values: &'static [&'static str],
}

const fn header(name: &'static str, doc: &'static str, values: &'static [&'static str]) -> Header {
    Header { name, doc, values }
}

pub const HEADERS: &[Header] = &[
    header("Accept", "Formats you want back.", MEDIA_TYPES),
    header(
        "Accept-Charset",
        "Character sets you want back.",
        &["utf-8"],
    ),
    header("Accept-Encoding", "Compressions you accept.", ENCODINGS),
    header(
        "Accept-Language",
        "Languages you want back.",
        &["en-US", "pt-BR", "es-ES", "pt-BR,pt;q=0.9,en;q=0.8"],
    ),
    header(
        "Authorization",
        "Credentials. Prefer the auth field, which fills it in.",
        &["Bearer ", "Basic "],
    ),
    header(
        "Cache-Control",
        "How caches may answer.",
        &["no-cache", "no-store", "max-age=0", "only-if-cached"],
    ),
    header(
        "Connection",
        "Keep the connection open or not.",
        &["keep-alive", "close"],
    ),
    header(
        "Content-Disposition",
        "Name of the uploaded content.",
        &["attachment", "inline"],
    ),
    header("Content-Encoding", "Compression of the body.", ENCODINGS),
    header(
        "Content-Language",
        "Language of the body.",
        &["en-US", "pt-BR", "es-ES"],
    ),
    header("Content-Type", "Format of the body.", MEDIA_TYPES),
    header(
        "Cookie",
        "Cookies as name=value; :cookies manages the saved ones.",
        &[],
    ),
    header(
        "Expect",
        "Wait for the server before sending the body.",
        &["100-continue"],
    ),
    header("Forwarded", "Address of the client behind a proxy.", &[]),
    header("From", "E-mail of who makes the request.", &[]),
    header("Host", "Host name, when it is not the one in the URL.", &[]),
    header(
        "Idempotency-Key",
        "Same key, same operation: safe retries.",
        &["{{$uuid}}"],
    ),
    header("If-Match", "Only if the ETag is this one.", &[]),
    header(
        "If-Modified-Since",
        "Only if it changed after this date.",
        &[],
    ),
    header("If-None-Match", "Only if the ETag is another one.", &[]),
    header(
        "If-Unmodified-Since",
        "Only if it did not change after this date.",
        &[],
    ),
    header("Origin", "Site that makes the request, for CORS.", &[]),
    header("Pragma", "Old form of Cache-Control.", &["no-cache"]),
    header(
        "Prefer",
        "Optional behavior asked from the server.",
        &["return=representation", "return=minimal", "respond-async"],
    ),
    header("Range", "Only a part of the resource.", &["bytes=0-1023"]),
    header("Referer", "Page the request comes from.", &[]),
    header(
        "Sec-WebSocket-Protocol",
        "Subprotocols of a WebSocket.",
        &["graphql-transport-ws"],
    ),
    header("Traceparent", "W3C trace context.", &[]),
    header(
        "User-Agent",
        "Program that makes the request.",
        &["{{$randomUserAgent}}"],
    ),
    header("X-Api-Key", "API key, in many services.", &[]),
    header(
        "X-Correlation-Id",
        "Follows the request across services.",
        &["{{$uuid}}"],
    ),
    header("X-Csrf-Token", "Token against forged requests.", &[]),
    header(
        "X-Forwarded-For",
        "Address of the client behind a proxy.",
        &[],
    ),
    header(
        "X-Forwarded-Proto",
        "Protocol used by the client.",
        &["https", "http"],
    ),
    header(
        "X-Http-Method-Override",
        "Real method, when only POST passes.",
        &["PUT", "PATCH", "DELETE"],
    ),
    header(
        "X-Request-Id",
        "Identifies this request in the logs.",
        &["{{$uuid}}"],
    ),
    header(
        "X-Requested-With",
        "Marks a call made by JavaScript.",
        &["XMLHttpRequest"],
    ),
];

pub fn find(name: &str) -> Option<&'static Header> {
    HEADERS
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case(name))
}
