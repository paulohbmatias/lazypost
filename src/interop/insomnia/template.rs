use crate::interop::foreign::Foreign;

pub fn convert(foreign: &mut Foreign, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{").into_iter().chain(rest.find("{%")).min() {
        out.push_str(&rest[..start]);
        let is_tag = rest[start..].starts_with("{%");
        let close = if is_tag { "%}" } else { "}}" };
        let Some(length) = rest[start + 2..].find(close) else {
            out.push_str(&rest[start..]);
            return out;
        };
        let inner = rest[start + 2..start + 2 + length].trim();
        if is_tag {
            out.push_str(&tag(foreign, inner));
        } else {
            out.push_str(&variable(foreign, inner));
        }
        rest = &rest[start + 4 + length..];
    }
    out + rest
}

fn variable(foreign: &mut Foreign, expression: &str) -> String {
    let (name, filter) = match expression.split_once('|') {
        Some((name, filter)) => (name.trim(), Some(filter.trim())),
        None => (expression, None),
    };
    if let Some(filter) = filter {
        foreign.warn(format!("template filter '{filter}' was dropped"));
    }
    let name = name.strip_prefix("_.").unwrap_or(name);
    let name = name
        .strip_prefix("_['")
        .and_then(|rest| rest.strip_suffix("']"))
        .unwrap_or(name);
    format!("{{{{{name}}}}}")
}

fn tag(foreign: &mut Foreign, inner: &str) -> String {
    let mut words = inner.split_whitespace();
    let name = words.next().unwrap_or_default();
    let arguments = inner[name.len()..].trim();
    let converted = match name {
        "uuid" => "{{$guid}}",
        "timestamp" => "{{$timestamp}}",
        "now" if arguments.contains("unix") => "{{$timestamp}}",
        "now" if arguments.contains("millis") => "{{$timestampMs}}",
        "now" if arguments.is_empty() || arguments.contains("iso") => "{{$isoTimestamp}}",
        _ => {
            foreign.warn(format!(
                "template tag '{name}' has no equivalent and was kept as text"
            ));
            return format!("{{% {inner} %}}");
        }
    };
    converted.to_string()
}
