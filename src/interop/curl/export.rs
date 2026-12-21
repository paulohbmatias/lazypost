use crate::http::{Handshake, PartValue, ResolvedBody, ResolvedRequest};

pub fn to_curl(request: &ResolvedRequest) -> String {
    let mut parts = vec!["curl".to_string()];
    let has_body = request.body != ResolvedBody::Empty;
    match request.method.as_str() {
        "HEAD" if !has_body => parts.push("--head".into()),
        "GET" if !has_body => {}
        "POST" if has_body => {}
        method => parts.push(format!("--request {method}")),
    }
    parts.push(quote(&request.url));
    for (name, value) in &request.headers {
        let header = if value.is_empty() {
            format!("{name};")
        } else {
            format!("{name}: {value}")
        };
        parts.push(format!("--header {}", quote(&header)));
    }
    if let Some(handshake) = &request.handshake {
        let params = handshake.params();
        let username = params
            .get("username")
            .map(String::as_str)
            .unwrap_or_default();
        let password = params
            .get("password")
            .map(String::as_str)
            .unwrap_or_default();
        let domain = params.get("domain").map(String::as_str).unwrap_or_default();
        let username = match handshake {
            Handshake::Ntlm(_) if !domain.is_empty() && !username.contains('\\') => {
                format!("{domain}\\{username}")
            }
            _ => username.to_string(),
        };
        parts.push(match handshake {
            Handshake::Digest(_) => "--digest".into(),
            Handshake::Ntlm(_) => "--ntlm".into(),
        });
        parts.push(format!(
            "--user {}",
            quote(&format!("{username}:{password}"))
        ));
    }
    match &request.body {
        ResolvedBody::Empty => {}
        ResolvedBody::Bytes(bytes) => parts.push(format!(
            "--data-raw {}",
            quote(&String::from_utf8_lossy(bytes))
        )),
        ResolvedBody::File(path) => parts.push(format!(
            "--data-binary {}",
            quote(&format!("@{}", path.display()))
        )),
        ResolvedBody::Multipart(fields) => {
            for part in fields {
                let (option, mut value) = match &part.value {
                    PartValue::Text(text) if part.content_type.is_none() => {
                        ("--form-string", format!("{}={text}", part.name))
                    }
                    PartValue::Text(text) => ("--form", format!("{}={text}", part.name)),
                    PartValue::File(path) => {
                        ("--form", format!("{}=@{}", part.name, path.display()))
                    }
                };
                if let Some(content_type) = &part.content_type {
                    value.push_str(&format!(";type={content_type}"));
                }
                parts.push(format!("{option} {}", quote(&value)));
            }
        }
    }
    if request.options.insecure.unwrap_or(false) {
        parts.push("--insecure".into());
    }
    if request.options.follow_redirects.unwrap_or(true) {
        parts.push("--location".into());
    }
    if let Some(timeout) = request.options.timeout {
        parts.push(format!("--max-time {timeout}"));
    }
    parts.join(" \\\n  ")
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interop::curl::parse;
    use crate::workspace::Options;

    fn request(method: &str, body: ResolvedBody) -> ResolvedRequest {
        ResolvedRequest {
            method: method.into(),
            url: "https://api.test/users?a=1".into(),
            headers: vec![("Content-Type".into(), "application/json".into())],
            body,
            options: Options::default(),
            handshake: None,
        }
    }

    #[test]
    fn renders_method_headers_and_body() {
        let output = to_curl(&request(
            "PUT",
            ResolvedBody::Bytes(br#"{"name":"o'neil"}"#.to_vec()),
        ));
        assert_eq!(
            output,
            "curl \\\n  --request PUT \\\n  'https://api.test/users?a=1' \\\n  --header 'Content-Type: application/json' \\\n  --data-raw '{\"name\":\"o'\\''neil\"}' \\\n  --location"
        );
    }

    #[test]
    fn exported_commands_import_back_unchanged() {
        let original = request("PATCH", ResolvedBody::Bytes(b"{\"a\":\"it's\"}".to_vec()));
        let imported = parse(&to_curl(&original)).unwrap().remove(0).request;
        assert_eq!(imported.method, "PATCH");
        assert_eq!(imported.url, "https://api.test/users");
        assert_eq!(imported.query.pairs(), vec![("a".into(), "1".into())]);
        assert_eq!(
            imported.body.unwrap().raw.as_deref(),
            Some("{\"a\":\"it's\"}")
        );
    }
}
