use super::quote::single as q;
use super::snippet::{Content, Snippet};

pub fn render(snippet: &Snippet) -> String {
    let mut out = vec![
        "<?php".to_string(),
        String::new(),
        format!("$curl = curl_init({});", q(&snippet.url)),
        "curl_setopt_array($curl, [".into(),
        format!("    CURLOPT_CUSTOMREQUEST => {},", q(&snippet.method)),
        "    CURLOPT_RETURNTRANSFER => true,".into(),
        "    CURLOPT_FOLLOWLOCATION => true,".into(),
    ];
    if snippet.method == "HEAD" {
        out.push("    CURLOPT_NOBODY => true,".into());
    }
    if !snippet.headers.is_empty() {
        out.push("    CURLOPT_HTTPHEADER => [".into());
        for (name, value) in &snippet.headers {
            out.push(format!("        {},", q(&format!("{name}: {value}"))));
        }
        out.push("    ],".into());
    }
    match &snippet.content {
        Content::None => {}
        Content::Text(text) => out.push(format!("    CURLOPT_POSTFIELDS => {},", q(text))),
        Content::File(path) => out.push(format!(
            "    CURLOPT_POSTFIELDS => file_get_contents({}),",
            q(path)
        )),
        Content::Form(fields) => {
            out.push("    CURLOPT_POSTFIELDS => [".into());
            for field in fields {
                let value = if field.is_file {
                    let kind = field
                        .content_type
                        .as_ref()
                        .map(|kind| format!(", {}", q(kind)))
                        .unwrap_or_default();
                    format!("new CURLFile({}{kind})", q(&field.value))
                } else {
                    q(&field.value)
                };
                out.push(format!("        {} => {value},", q(&field.name)));
            }
            out.push("    ],".into());
        }
    }
    out.extend([
        "]);".into(),
        "$response = curl_exec($curl);".into(),
        "echo curl_getinfo($curl, CURLINFO_HTTP_CODE), PHP_EOL, $response, PHP_EOL;".into(),
    ]);
    out.join("\n")
}
