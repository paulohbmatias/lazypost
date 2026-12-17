use chrono::{DateTime, Utc};

use super::support::{
    digest, flag, form_decode, has_authorization, header_value, hmac, host_with_port, parse_form,
    percent_decode, percent_encode, raw_query_pairs, remove_header, set_query, upsert_header,
    value, value_or, HashKind,
};
use super::{Params, Signable};

const ALGORITHM: &str = "AWS4-HMAC-SHA256";
const BODY_HASH_HEADER: &str = "X-Amz-Content-Sha256";
const IGNORED_HEADERS: [&str; 7] = [
    "authorization",
    "connection",
    "x-amzn-trace-id",
    "user-agent",
    "expect",
    "presigned-expires",
    "range",
];
const REMOVED_QUERY_PARAMS: [&str; 6] = [
    "X-Amz-Security-Token",
    "X-Amz-Date",
    "X-Amz-Algorithm",
    "X-Amz-Credential",
    "X-Amz-SignedHeaders",
    "X-Amz-Signature",
];

struct Credentials<'a> {
    access_key: &'a str,
    secret_key: &'a str,
    session_token: Option<&'a str>,
    region: &'a str,
    service: &'a str,
}

pub(super) fn sign(
    params: &Params,
    request: &mut Signable,
    now: DateTime<Utc>,
) -> Result<(), String> {
    if has_authorization(request.headers) {
        return Ok(());
    }
    let credentials = Credentials {
        access_key: value_or(params, "accessKey", ""),
        secret_key: value_or(params, "secretKey", ""),
        session_token: value(params, "sessionToken"),
        region: value_or(params, "region", "us-east-1"),
        service: value_or(params, "service", "execute-api"),
    };
    for name in ["X-Amz-Date", "X-Amz-Security-Token", BODY_HASH_HEADER] {
        remove_header(request.headers, name);
    }
    let kept: Vec<(String, String)> = raw_query_pairs(request.url)
        .into_iter()
        .filter(|(key, _)| !REMOVED_QUERY_PARAMS.contains(&form_decode(key).as_str()))
        .collect();
    set_query(request.url, &kept);

    let datetime = now.format("%Y%m%dT%H%M%SZ").to_string();
    let host = host_with_port(request.url);
    upsert_header(request.headers, "Host", host);

    if flag(params, "addAuthDataToQuery", false) {
        sign_query(&credentials, request, &datetime);
    } else {
        sign_headers(&credentials, request, &datetime);
    }
    Ok(())
}

fn sign_headers(credentials: &Credentials, request: &mut Signable, datetime: &str) {
    match request.body.filter(|body| !body.is_empty()) {
        Some(body) => upsert_header(
            request.headers,
            BODY_HASH_HEADER,
            hex::encode(digest(HashKind::Sha256, body)),
        ),
        None if credentials.service == "s3" => upsert_header(
            request.headers,
            BODY_HASH_HEADER,
            hex::encode(digest(HashKind::Sha256, b"")),
        ),
        None => {}
    }
    if let Some(token) = credentials.session_token {
        upsert_header(request.headers, "X-Amz-Security-Token", token.to_string());
    }
    upsert_header(request.headers, "X-Amz-Date", datetime.to_string());
    let body_hash = header_value(request.headers, BODY_HASH_HEADER)
        .map(str::to_string)
        .unwrap_or_else(|| hex::encode(digest(HashKind::Sha256, b"")));
    let query = parse_form(request.url.query().unwrap_or_default());
    let (signed_headers, signature) = signature(credentials, request, &query, datetime, &body_hash);
    let authorization = format!(
        "{ALGORITHM} Credential={}/{}, SignedHeaders={signed_headers}, Signature={signature}",
        credentials.access_key,
        scope(credentials, datetime)
    );
    request
        .headers
        .push(("Authorization".to_string(), authorization));
}

fn sign_query(credentials: &Credentials, request: &mut Signable, datetime: &str) {
    let mut query = parse_form(request.url.query().unwrap_or_default());
    let mut added: Vec<(String, String)> = Vec::new();
    if let Some(token) = credentials.session_token {
        added.push(("X-Amz-Security-Token".to_string(), token.to_string()));
    }
    if credentials.service == "s3" && !query.iter().any(|(key, _)| key == "X-Amz-Expires") {
        added.push(("X-Amz-Expires".to_string(), "86400".to_string()));
    }
    added.push(("X-Amz-Date".to_string(), datetime.to_string()));
    added.push(("X-Amz-Algorithm".to_string(), ALGORITHM.to_string()));
    added.push((
        "X-Amz-Credential".to_string(),
        format!(
            "{}/{}",
            credentials.access_key,
            scope(credentials, datetime)
        ),
    ));
    added.push((
        "X-Amz-SignedHeaders".to_string(),
        signed_header_names(request.headers),
    ));
    query.extend(added.iter().cloned());
    let body_hash = if credentials.service == "s3" {
        "UNSIGNED-PAYLOAD".to_string()
    } else {
        hex::encode(digest(HashKind::Sha256, b""))
    };
    let (_, signature) = signature(credentials, request, &query, datetime, &body_hash);
    added.push(("X-Amz-Signature".to_string(), signature));
    let mut pairs = raw_query_pairs(request.url);
    for (key, value) in added {
        if !pairs
            .iter()
            .any(|(existing, _)| form_decode(existing) == key)
        {
            pairs.push((percent_encode(&key), percent_encode(&value)));
        }
    }
    set_query(request.url, &pairs);
}

fn scope(credentials: &Credentials, datetime: &str) -> String {
    format!(
        "{}/{}/{}/aws4_request",
        &datetime[..8],
        credentials.region,
        credentials.service
    )
}

fn signature(
    credentials: &Credentials,
    request: &Signable,
    query: &[(String, String)],
    datetime: &str,
    body_hash: &str,
) -> (String, String) {
    let signed_headers = signed_header_names(request.headers);
    let canonical = [
        request.method.to_ascii_uppercase(),
        canonical_path(request.url.path(), credentials.service),
        canonical_query(query, credentials.service == "s3"),
        format!("{}\n", canonical_headers(request.headers)),
        signed_headers.clone(),
        body_hash.to_string(),
    ]
    .join("\n");
    let string_to_sign = [
        ALGORITHM.to_string(),
        datetime.to_string(),
        scope(credentials, datetime),
        hex::encode(digest(HashKind::Sha256, canonical.as_bytes())),
    ]
    .join("\n");
    let date_key = hmac(
        HashKind::Sha256,
        format!("AWS4{}", credentials.secret_key).as_bytes(),
        &datetime.as_bytes()[..8],
    );
    let region_key = hmac(HashKind::Sha256, &date_key, credentials.region.as_bytes());
    let service_key = hmac(
        HashKind::Sha256,
        &region_key,
        credentials.service.as_bytes(),
    );
    let signing_key = hmac(HashKind::Sha256, &service_key, b"aws4_request");
    let signature = hex::encode(hmac(
        HashKind::Sha256,
        &signing_key,
        string_to_sign.as_bytes(),
    ));
    (signed_headers, signature)
}

fn grouped_headers(headers: &[(String, String)]) -> Vec<(String, String)> {
    let mut grouped: Vec<(String, String)> = Vec::new();
    for (name, value) in headers {
        let lower = name.to_ascii_lowercase();
        if IGNORED_HEADERS.contains(&lower.as_str()) {
            continue;
        }
        let trimmed = value.split_whitespace().collect::<Vec<_>>().join(" ");
        match grouped.iter_mut().find(|(existing, _)| *existing == lower) {
            Some(entry) => {
                entry.1.push(',');
                entry.1.push_str(&trimmed);
            }
            None => grouped.push((lower, trimmed)),
        }
    }
    grouped.sort_by(|a, b| a.0.cmp(&b.0));
    grouped
}

fn canonical_headers(headers: &[(String, String)]) -> String {
    grouped_headers(headers)
        .into_iter()
        .map(|(name, value)| format!("{name}:{value}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn signed_header_names(headers: &[(String, String)]) -> String {
    grouped_headers(headers)
        .into_iter()
        .map(|(name, _)| name)
        .collect::<Vec<_>>()
        .join(";")
}

fn canonical_query(query: &[(String, String)], first_value_only: bool) -> String {
    let mut keys: Vec<(String, Vec<String>)> = Vec::new();
    for (key, value) in query {
        if key.is_empty() {
            continue;
        }
        let encoded = percent_encode(key);
        match keys.iter_mut().find(|(existing, _)| *existing == encoded) {
            Some(entry) => entry.1.push(value.clone()),
            None => keys.push((encoded, vec![value.clone()])),
        }
    }
    keys.sort_by(|a, b| a.0.cmp(&b.0));
    let mut pieces = Vec::new();
    for (key, values) in keys {
        if values.len() == 1 || first_value_only {
            pieces.push(format!("{key}={}", percent_encode(&values[0])));
        } else {
            let mut encoded: Vec<String> =
                values.iter().map(|value| percent_encode(value)).collect();
            encoded.sort();
            pieces.extend(encoded.into_iter().map(|value| format!("{key}={value}")));
        }
    }
    pieces.join("&")
}

fn canonical_path(raw: &str, service: &str) -> String {
    if raw == "/" {
        return raw.to_string();
    }
    let s3 = service == "s3";
    let mut path = raw.to_string();
    if !s3 {
        while path.contains("//") {
            path = path.replace("//", "/");
        }
    }
    let mut pieces: Vec<String> = Vec::new();
    for piece in path.split('/') {
        if !s3 && piece == ".." {
            pieces.pop();
        } else if s3 || piece != "." {
            let piece = if s3 {
                percent_decode(&piece.replace('+', " "))
            } else {
                piece.to_string()
            };
            pieces.push(percent_encode(&piece));
        }
    }
    let mut joined = pieces.join("/");
    if !joined.starts_with('/') {
        joined.insert(0, '/');
    }
    if s3 {
        joined = joined.replace("%2F", "/");
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::super::support::has_header;
    use super::super::testing::{instant, params, Fixture};

    const ACCESS: &str = "AKIDEXAMPLE";
    const SECRET: &str = "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY";

    fn suite_params() -> crate::auth::Params {
        params(&[
            ("accessKey", ACCESS),
            ("secretKey", SECRET),
            ("region", "us-east-1"),
            ("service", "service"),
        ])
    }

    fn expected(signed: &str, signature: &str) -> String {
        format!(
            "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/service/aws4_request, SignedHeaders={signed}, Signature={signature}"
        )
    }

    #[test]
    fn get_vanilla() {
        let mut fixture =
            Fixture::new("GET", "https://example.amazonaws.com/").at(instant("20150830T123600Z"));
        fixture.sign("awsv4", &suite_params()).unwrap();
        assert_eq!(
            fixture.header("Authorization"),
            Some(
                expected(
                    "host;x-amz-date",
                    "5fa00fa31553b73ebf1942676e86291e8372ff2a2260956d9b8aae1d763fbf31"
                )
                .as_str()
            )
        );
        assert_eq!(fixture.header("X-Amz-Date"), Some("20150830T123600Z"));
        assert_eq!(fixture.header("Host"), Some("example.amazonaws.com"));
        assert!(!has_header(&fixture.headers, "X-Amz-Content-Sha256"));
    }

    #[test]
    fn get_vanilla_query_order_key_case() {
        let mut fixture = Fixture::new(
            "GET",
            "https://example.amazonaws.com/?Param2=value2&Param1=value1",
        )
        .at(instant("20150830T123600Z"));
        fixture.sign("awsv4", &suite_params()).unwrap();
        assert_eq!(
            fixture.header("Authorization"),
            Some(
                expected(
                    "host;x-amz-date",
                    "b97d918cfa904a5beff61c982a1b6f458b799221646efd99d3219ec94cdf2500"
                )
                .as_str()
            )
        );
    }

    #[test]
    fn post_vanilla() {
        let mut fixture =
            Fixture::new("POST", "https://example.amazonaws.com/").at(instant("20150830T123600Z"));
        fixture.sign("awsv4", &suite_params()).unwrap();
        assert_eq!(
            fixture.header("Authorization"),
            Some(
                expected(
                    "host;x-amz-date",
                    "5da7c1a2acd57cee7505fc6676e4e544621c30862966e37dddb68e92efbe5d6b"
                )
                .as_str()
            )
        );
    }

    #[test]
    fn session_token_is_signed_header() {
        let mut params = suite_params();
        params.insert(
            "sessionToken".into(),
            "AQoDYXdzEPT//////////wEXAMPLEtc764bNrC9SAPBSM22wDOk4x4HIZ8j4FZTwdQWLWsKWHGBuFqwAeMicRXmxfpSPfIeoIYRqTflfKD8YUuwthAx7mSEI/qkPpKPi/kMcGdQrmGdeehM4IC1NtBmUpp2wUE8phUZampKsburEDy0KPkyQDYwT7WZ0wq5VSXDvp75YU9HFvlRd8Tx6q6fE8YQcHNVXAkiY9q6d+xo0rKwT38xVqr7ZD0u0iPPkUL64lIZbqBAz+scqKmlzm8FDrypNC9Yjc8fPOLn9FX9KSYvKTr4rvx3iSIlTJabIQwj2ICCR/oLxBA==".into(),
        );
        let mut fixture =
            Fixture::new("GET", "https://example.amazonaws.com/").at(instant("20150830T123600Z"));
        fixture.sign("awsv4", &params).unwrap();
        assert_eq!(
            fixture.header("Authorization"),
            Some(
                expected(
                    "host;x-amz-date;x-amz-security-token",
                    "c8db8b9676d526f735dac5330f17623554c6cad1e2980d321903e9a3884c051b"
                )
                .as_str()
            )
        );
    }

    #[test]
    fn body_hash_header_is_signed_when_body_present() {
        let mut fixture = Fixture::new("POST", "https://example.amazonaws.com/")
            .with_header("Content-Type", "application/x-www-form-urlencoded")
            .with_body("Param1=value1")
            .at(instant("20150830T123600Z"));
        fixture.sign("awsv4", &suite_params()).unwrap();
        assert_eq!(
            fixture.header("X-Amz-Content-Sha256"),
            Some("9095672bbd1f56dfc5b65f3e153adc8731a4a654192329106275f4c7b24d0b6e")
        );
        assert!(fixture
            .header("Authorization")
            .unwrap()
            .contains("SignedHeaders=content-type;host;x-amz-content-sha256;x-amz-date,"));
    }

    #[test]
    fn s3_adds_empty_payload_hash() {
        let mut fixture = Fixture::new("GET", "https://bucket.s3.amazonaws.com/a%20b/c")
            .at(instant("20150830T123600Z"));
        fixture
            .sign(
                "awsv4",
                &params(&[
                    ("accessKey", ACCESS),
                    ("secretKey", SECRET),
                    ("service", "s3"),
                ]),
            )
            .unwrap();
        assert_eq!(
            fixture.header("X-Amz-Content-Sha256"),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
    }

    #[test]
    fn query_mode_appends_presigned_params() {
        let mut fixture = Fixture::new(
            "GET",
            "https://example.amazonaws.com/?Param1=value1&X-Amz-Signature=old",
        )
        .at(instant("20150830T123600Z"));
        let mut params = suite_params();
        params.insert("addAuthDataToQuery".into(), "true".into());
        fixture.sign("awsv4", &params).unwrap();
        let query = fixture.url.query().unwrap().to_string();
        assert!(query.starts_with("Param1=value1&X-Amz-Date=20150830T123600Z&X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=AKIDEXAMPLE%2F20150830%2Fus-east-1%2Fservice%2Faws4_request&X-Amz-SignedHeaders=host&X-Amz-Signature="));
        assert!(!query.contains("old"));
        assert!(fixture.header("Authorization").is_none());
    }

    #[test]
    fn keeps_existing_authorization() {
        let mut fixture =
            Fixture::new("GET", "https://example.amazonaws.com/").with_header("authorization", "x");
        fixture.sign("awsv4", &suite_params()).unwrap();
        assert_eq!(fixture.headers.len(), 1);
    }

    #[test]
    fn canonical_path_normalizes_like_aws4() {
        assert_eq!(
            super::canonical_path("/a//b/./c/../d%20e", "service"),
            "/a/b/d%2520e"
        );
        assert_eq!(super::canonical_path("/a%20b/c+d", "s3"), "/a%20b/c%20d");
    }
}
