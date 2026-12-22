use super::python::file_name;
use super::quote::double as q;
use super::snippet::{Content, Snippet};

pub fn render(snippet: &Snippet) -> String {
    let mut out = vec![
        "using System.Net.Http.Headers;".to_string(),
        String::new(),
        "using var client = new HttpClient();".into(),
        format!(
            "using var request = new HttpRequestMessage(new HttpMethod({}), {});",
            q(&snippet.method),
            q(&snippet.url)
        ),
    ];
    for (name, value) in snippet.other_headers() {
        out.push(format!(
            "request.Headers.TryAddWithoutValidation({}, {});",
            q(name),
            q(value)
        ));
    }
    let mut set_type = true;
    match &snippet.content {
        Content::None => set_type = false,
        Content::Text(text) => {
            out.push(format!("request.Content = new StringContent({});", q(text)))
        }
        Content::File(path) => out.push(format!(
            "request.Content = new ByteArrayContent(await File.ReadAllBytesAsync({}));",
            q(path)
        )),
        Content::Form(fields) => {
            set_type = false;
            out.push("var form = new MultipartFormDataContent();".into());
            for (index, field) in fields.iter().enumerate() {
                let part = format!("part{}", index + 1);
                let (name, value) = (q(&field.name), q(&field.value));
                out.push(if field.is_file {
                    format!(
                        "var {part} = new ByteArrayContent(await File.ReadAllBytesAsync({value}));"
                    )
                } else {
                    format!("var {part} = new StringContent({value});")
                });
                if let Some(kind) = &field.content_type {
                    out.push(format!(
                        "{part}.Headers.ContentType = MediaTypeHeaderValue.Parse({});",
                        q(kind)
                    ));
                }
                out.push(if field.is_file {
                    format!("form.Add({part}, {name}, {});", q(file_name(&field.value)))
                } else {
                    format!("form.Add({part}, {name});")
                });
            }
            out.push("request.Content = form;".into());
        }
    }
    if let Some(kind) = snippet.content_type().filter(|_| set_type) {
        out.push(format!(
            "request.Content.Headers.ContentType = MediaTypeHeaderValue.Parse({});",
            q(kind)
        ));
    }
    out.extend([
        String::new(),
        "using var response = await client.SendAsync(request);".into(),
        "Console.WriteLine((int)response.StatusCode);".into(),
        "Console.WriteLine(await response.Content.ReadAsStringAsync());".into(),
    ]);
    out.join("\n")
}
