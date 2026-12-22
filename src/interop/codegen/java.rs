use super::python::file_name;
use super::quote::double as q;
use super::snippet::{Content, Snippet};

const NEEDS_BODY: [&str; 3] = ["POST", "PUT", "PATCH"];

fn media(kind: Option<&str>) -> String {
    kind.map_or("null".into(), |kind| {
        format!("MediaType.parse({})", q(kind))
    })
}

pub fn render(snippet: &Snippet) -> String {
    let mut imports = vec!["okhttp3.*"];
    let mut setup = Vec::new();
    let body = match &snippet.content {
        Content::None if NEEDS_BODY.contains(&snippet.method.as_str()) => {
            "RequestBody.create(new byte[0], null)"
        }
        Content::None => "null",
        Content::Text(text) => {
            imports.push("java.nio.charset.StandardCharsets");
            setup.push(format!(
                "RequestBody body = RequestBody.create({}.getBytes(StandardCharsets.UTF_8), {});",
                q(text),
                media(snippet.content_type())
            ));
            "body"
        }
        Content::File(path) => {
            imports.push("java.io.File");
            setup.push(format!(
                "RequestBody body = RequestBody.create(new File({}), {});",
                q(path),
                media(snippet.content_type())
            ));
            "body"
        }
        Content::Form(fields) => {
            setup.push("RequestBody body = new MultipartBody.Builder()".into());
            setup.push("    .setType(MultipartBody.FORM)".into());
            for field in fields {
                let kind = media(field.content_type.as_deref());
                let (name, value) = (q(&field.name), q(&field.value));
                setup.push(if field.is_file {
                    if !imports.contains(&"java.io.File") {
                        imports.push("java.io.File");
                    }
                    format!(
                        "    .addFormDataPart({name}, {}, RequestBody.create(new File({value}), {kind}))",
                        q(file_name(&field.value))
                    )
                } else if field.content_type.is_some() {
                    format!("    .addFormDataPart({name}, null, RequestBody.create({value}, {kind}))")
                } else {
                    format!("    .addFormDataPart({name}, {value})")
                });
            }
            setup.push("    .build();".into());
            "body"
        }
    };
    let mut out: Vec<String> = imports
        .iter()
        .map(|name| format!("import {name};"))
        .collect();
    out.extend([
        String::new(),
        "public class Main {".into(),
        "    public static void main(String[] args) throws Exception {".into(),
        "        OkHttpClient client = new OkHttpClient();".into(),
    ]);
    out.extend(setup.iter().map(|line| format!("        {line}")));
    out.push("        Request request = new Request.Builder()".into());
    out.push(format!("            .url({})", q(&snippet.url)));
    out.push(format!(
        "            .method({}, {body})",
        q(&snippet.method)
    ));
    for (name, value) in &snippet.headers {
        out.push(format!("            .addHeader({}, {})", q(name), q(value)));
    }
    out.extend([
        "            .build();".into(),
        "        try (Response response = client.newCall(request).execute()) {".into(),
        "            System.out.println(response.code());".into(),
        "            System.out.println(response.body().string());".into(),
        "        }".into(),
        "    }".into(),
        "}".into(),
    ]);
    out.join("\n")
}
