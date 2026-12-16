use crate::http::{Part, ResolvedBody, ResolvedRequest};

pub fn to_curl(request: &ResolvedRequest) -> String {
    let mut parts = vec!["curl".to_string()];
    if request.method != "GET" {
        parts.push(format!("-X {}", request.method));
    }
    parts.push(quote(&request.url));
    for (name, value) in &request.headers {
        parts.push(format!("-H {}", quote(&format!("{name}: {value}"))));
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
            for (name, part) in fields {
                let value = match part {
                    Part::Text(text) => format!("{name}={text}"),
                    Part::File(path) => format!("{name}=@{}", path.display()),
                };
                parts.push(format!("-F {}", quote(&value)));
            }
        }
    }
    if request.options.insecure.unwrap_or(false) {
        parts.push("-k".into());
    }
    if request.options.follow_redirects.unwrap_or(true) {
        parts.push("-L".into());
    }
    parts.join(" \\\n  ")
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::Options;

    #[test]
    fn renders_method_headers_and_body() {
        let request = ResolvedRequest {
            method: "POST".into(),
            url: "https://api.test/users".into(),
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: ResolvedBody::Bytes(br#"{"name":"o'neil"}"#.to_vec()),
            options: Options::default(),
        };
        assert_eq!(
            to_curl(&request),
            "curl \\\n  -X POST \\\n  'https://api.test/users' \\\n  -H 'Content-Type: application/json' \\\n  --data-raw '{\"name\":\"o'\\''neil\"}' \\\n  -L"
        );
    }
}
