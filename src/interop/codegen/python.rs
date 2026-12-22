use super::quote::double as q;
use super::snippet::{Content, Snippet};

pub fn render(snippet: &Snippet) -> String {
    let mut out = vec!["import requests".to_string(), String::new()];
    let mut arguments = vec![q(&snippet.method), q(&snippet.url)];
    if !snippet.headers.is_empty() {
        out.push("headers = {".into());
        for (name, value) in &snippet.headers {
            out.push(format!("    {}: {},", q(name), q(value)));
        }
        out.push("}".into());
        arguments.push("headers=headers".into());
    }
    match &snippet.content {
        Content::None => {}
        Content::Text(text) => {
            out.push(format!("data = {}", q(text)));
            arguments.push("data=data.encode()".into());
        }
        Content::File(path) => {
            out.push(format!("data = open({}, \"rb\")", q(path)));
            arguments.push("data=data".into());
        }
        Content::Form(fields) => {
            out.push("files = [".into());
            for field in fields {
                let content_type = field
                    .content_type
                    .as_ref()
                    .map(|kind| format!(", {}", q(kind)))
                    .unwrap_or_default();
                let value = if field.is_file {
                    let file = file_name(&field.value);
                    format!(
                        "({}, open({}, \"rb\"){content_type})",
                        q(file),
                        q(&field.value)
                    )
                } else {
                    format!("(None, {}{content_type})", q(&field.value))
                };
                out.push(format!("    ({}, {value}),", q(&field.name)));
            }
            out.push("]".into());
            arguments.push("files=files".into());
        }
    }
    out.push(String::new());
    out.push("response = requests.request(".into());
    for argument in arguments {
        out.push(format!("    {argument},"));
    }
    out.push(")".into());
    out.push("print(response.status_code)".into());
    out.push("print(response.text)".into());
    out.join("\n")
}

pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}
