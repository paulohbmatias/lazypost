use super::quote::{powershell as p, shell as q};
use super::snippet::{Content, Snippet};

fn item(name: &str, separator: &str, value: &str) -> String {
    let name = name
        .replace('\\', "\\\\")
        .replace(':', "\\:")
        .replace('=', "\\=")
        .replace('@', "\\@");
    q(&format!("{name}{separator}{value}"))
}

pub fn httpie(snippet: &Snippet) -> String {
    let mut parts = vec!["http --follow".to_string()];
    match &snippet.content {
        Content::Text(text) => parts.push(format!("--raw {}", q(text))),
        Content::Form(_) => parts.push("--multipart".into()),
        _ => parts.push("--ignore-stdin".into()),
    }
    parts.push(format!("{} {}", snippet.method, q(&snippet.url)));
    for (name, value) in &snippet.headers {
        parts.push(if value.is_empty() {
            q(&format!("{name};"))
        } else {
            q(&format!("{name}:{value}"))
        });
    }
    match &snippet.content {
        Content::File(path) => parts.push(q(&format!("@{path}"))),
        Content::Form(fields) => {
            for field in fields {
                let kind = field
                    .content_type
                    .as_ref()
                    .filter(|_| field.is_file)
                    .map(|kind| format!(";type={kind}"))
                    .unwrap_or_default();
                let separator = if field.is_file { "@" } else { "=" };
                parts.push(item(
                    &field.name,
                    separator,
                    &format!("{}{kind}", field.value),
                ));
            }
        }
        _ => {}
    }
    parts.join(" \\\n  ")
}

pub fn powershell(snippet: &Snippet) -> String {
    let mut out = vec![
        "$request = @{".to_string(),
        format!("    CustomMethod = {}", p(&snippet.method)),
        format!("    Uri = {}", p(&snippet.url)),
        "    SkipHttpErrorCheck = $true".into(),
        "    SkipHeaderValidation = $true".into(),
    ];
    if let Some(kind) = snippet.content_type() {
        out.push(format!("    ContentType = {}", p(kind)));
    }
    if snippet.other_headers().next().is_some() {
        out.push("    Headers = @{".into());
        for (name, value) in snippet.other_headers() {
            out.push(format!("        {} = {}", p(name), p(value)));
        }
        out.push("    }".into());
    }
    match &snippet.content {
        Content::None => {}
        Content::Text(text) => out.push(format!("    Body = {}", p(text))),
        Content::File(path) => out.push(format!("    InFile = {}", p(path))),
        Content::Form(fields) => {
            out.push("    Form = @{".into());
            for field in fields {
                let value = if field.is_file {
                    format!("Get-Item {}", p(&field.value))
                } else {
                    p(&field.value)
                };
                out.push(format!("        {} = {value}", p(&field.name)));
            }
            out.push("    }".into());
        }
    }
    out.extend([
        "}".into(),
        "$response = Invoke-WebRequest @request".into(),
        "$response.StatusCode".into(),
        "$response.Content".into(),
    ]);
    out.join("\n")
}
