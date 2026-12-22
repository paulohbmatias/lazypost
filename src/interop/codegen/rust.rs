use super::quote::rust as q;
use super::snippet::{Content, Snippet};

pub fn render(snippet: &Snippet) -> String {
    let mut out = vec![
        "fn main() -> Result<(), Box<dyn std::error::Error>> {".to_string(),
        "    let client = reqwest::blocking::Client::new();".into(),
    ];
    let mut body = None;
    match &snippet.content {
        Content::None => {}
        Content::Text(text) => body = Some(format!(".body({})", q(text))),
        Content::File(path) => {
            body = Some(format!(".body(std::fs::File::open({})?)", q(path)));
        }
        Content::Form(fields) => {
            out.push("    let form = reqwest::blocking::multipart::Form::new()".into());
            for (index, field) in fields.iter().enumerate() {
                let end = if index + 1 == fields.len() { ";" } else { "" };
                let (name, value) = (q(&field.name), q(&field.value));
                let mime = field
                    .content_type
                    .as_ref()
                    .map(|kind| format!(".mime_str({})?", q(kind)));
                let line = match (field.is_file, mime) {
                    (false, None) => format!(".text({name}, {value})"),
                    (is_file, mime) => {
                        let source = if is_file {
                            format!("file({value})?")
                        } else {
                            format!("text({value})")
                        };
                        format!(
                            ".part({name}, reqwest::blocking::multipart::Part::{source}{})",
                            mime.unwrap_or_default()
                        )
                    }
                };
                out.push(format!("        {line}{end}"));
            }
            if fields.is_empty() {
                out.push("        ;".into());
            }
            body = Some(".multipart(form)".into());
        }
    }
    out.push("    let response = client".into());
    out.push(format!(
        "        .request(reqwest::Method::from_bytes(b{})?, {})",
        q(&snippet.method),
        q(&snippet.url)
    ));
    for (name, value) in &snippet.headers {
        out.push(format!("        .header({}, {})", q(name), q(value)));
    }
    out.extend(body.map(|body| format!("        {body}")));
    out.extend([
        "        .send()?;".into(),
        "    println!(\"{}\", response.status());".into(),
        "    println!(\"{}\", response.text()?);".into(),
        "    Ok(())".into(),
        "}".into(),
    ]);
    out.join("\n")
}
