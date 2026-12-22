use super::python::file_name;
use super::quote::double as q;
use super::snippet::{Content, Snippet};

fn body(snippet: &Snippet, out: &mut Vec<String>) -> Option<&'static str> {
    match &snippet.content {
        Content::None => return None,
        Content::Text(text) => out.push(format!("const body = {};", q(text))),
        Content::File(path) => {
            out.push(format!("const body = await readFile({});", q(path)));
        }
        Content::Form(fields) => {
            out.push("const body = new FormData();".into());
            for field in fields {
                let kind = field
                    .content_type
                    .as_ref()
                    .map(|kind| format!(", {{ type: {} }}", q(kind)))
                    .unwrap_or_default();
                let value = match (field.is_file, kind.is_empty()) {
                    (true, _) => format!(
                        "new Blob([await readFile({})]{kind}), {}",
                        q(&field.value),
                        q(file_name(&field.value))
                    ),
                    (false, true) => q(&field.value),
                    (false, false) => format!("new Blob([{}]{kind})", q(&field.value)),
                };
                out.push(format!("body.append({}, {value});", q(&field.name)));
            }
        }
    }
    Some("body")
}

fn reads_files(snippet: &Snippet) -> bool {
    match &snippet.content {
        Content::File(_) => true,
        Content::Form(fields) => fields.iter().any(|field| field.is_file),
        _ => false,
    }
}

fn headers(snippet: &Snippet, out: &mut Vec<String>) {
    if snippet.headers.is_empty() {
        return;
    }
    out.push("  headers: {".into());
    for (name, value) in &snippet.headers {
        out.push(format!("    {}: {},", q(name), q(value)));
    }
    out.push("  },".into());
}

pub fn fetch(snippet: &Snippet) -> String {
    let mut out = Vec::new();
    if reads_files(snippet) {
        out.push("import { readFile } from \"node:fs/promises\";".into());
        out.push(String::new());
    }
    let body = body(snippet, &mut out);
    out.push(format!(
        "const response = await fetch({}, {{",
        q(&snippet.url)
    ));
    out.push(format!("  method: {},", q(&snippet.method)));
    headers(snippet, &mut out);
    out.extend(body.map(|name| format!("  {name},")));
    out.push("});".into());
    out.push("console.log(response.status);".into());
    out.push("console.log(await response.text());".into());
    out.join("\n")
}

pub fn axios(snippet: &Snippet) -> String {
    let mut out = vec!["import axios from \"axios\";".to_string()];
    if reads_files(snippet) {
        out.push("import { readFile } from \"node:fs/promises\";".into());
    }
    out.push(String::new());
    let body = body(snippet, &mut out);
    out.push("const response = await axios.request({".into());
    out.push(format!("  method: {},", q(&snippet.method)));
    out.push(format!("  url: {},", q(&snippet.url)));
    headers(snippet, &mut out);
    out.extend(body.map(|name| format!("  data: {name},")));
    out.push("  validateStatus: () => true,".into());
    out.push("});".into());
    out.push("console.log(response.status);".into());
    out.push("console.log(response.data);".into());
    out.join("\n")
}
