use super::quote::single as q;
use super::snippet::{Content, Snippet};

pub fn render(snippet: &Snippet) -> String {
    let mut out = vec![
        "require 'net/http'".to_string(),
        String::new(),
        format!("uri = URI({})", q(&snippet.url)),
        format!(
            "request = Net::HTTPGenericRequest.new({}, {}, {}, uri)",
            q(&snippet.method),
            !matches!(snippet.content, Content::None),
            snippet.method != "HEAD"
        ),
    ];
    for (name, value) in &snippet.headers {
        out.push(format!("request[{}] = {}", q(name), q(value)));
    }
    match &snippet.content {
        Content::None => {}
        Content::Text(text) => out.push(format!("request.body = {}", q(text))),
        Content::File(path) => out.push(format!("request.body = File.binread({})", q(path))),
        Content::Form(fields) => {
            out.push("request.set_form([".into());
            for field in fields {
                let value = if field.is_file {
                    format!("File.open({}, 'rb')", q(&field.value))
                } else {
                    q(&field.value)
                };
                let kind = field
                    .content_type
                    .as_ref()
                    .map(|kind| format!(", {{ content_type: {} }}", q(kind)))
                    .unwrap_or_default();
                out.push(format!("  [{}, {value}{kind}],", q(&field.name)));
            }
            out.push("], 'multipart/form-data')".into());
        }
    }
    out.extend([
        String::new(),
        "response = Net::HTTP.start(uri.host, uri.port, use_ssl: uri.scheme == 'https') do |http|"
            .into(),
        "  http.request(request)".into(),
        "end".into(),
        "puts response.code, response.body".into(),
    ]);
    out.join("\n")
}
