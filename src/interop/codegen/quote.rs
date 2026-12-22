pub fn double(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

pub fn single(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

pub fn shell(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

pub fn powershell(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

pub fn rust(text: &str) -> String {
    let escaped: String = text
        .chars()
        .map(|ch| match ch {
            '"' | '\\' => format!("\\{ch}"),
            '\n' => "\\n".into(),
            '\r' => "\\r".into(),
            '\t' => "\\t".into(),
            ch if ch.is_control() => ch.escape_unicode().to_string(),
            ch => ch.to_string(),
        })
        .collect();
    format!("\"{escaped}\"")
}
