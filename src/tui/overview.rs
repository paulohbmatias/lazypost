use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use serde_yaml::Value;
use unicode_width::UnicodeWidthStr;

use super::highlight::{json_line, script_line, with_placeholders};
use super::theme::{bold, fg, palette};
use crate::vars::Vars;
use crate::workspace::{
    scalar_to_string, Auth, Body, Entry, GrpcSource, KeyValues, RequestDef, PARAM_AUTH_TYPES,
};

const MAX_KEY_WIDTH: usize = 28;
const INDENT: &str = "   ";

pub fn lines(def: &RequestDef, vars: &Vars) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    if let Some(description) = &def.description {
        for line in description.lines() {
            out.push(Line::styled(
                format!(" {line}"),
                fg(palette().muted).add_modifier(Modifier::ITALIC),
            ));
        }
        out.push(Line::default());
    }
    table_section(&mut out, "Path variables", &def.path_vars, vars);
    table_section(&mut out, "Query", &def.query, vars);
    table_section(&mut out, "Headers", &def.headers, vars);
    if let Some(body) = &def.body {
        body_section(&mut out, body, vars);
    }
    messages_section(&mut out, &def.messages, vars);
    grpc_section(&mut out, def.grpc.as_ref(), vars);
    auth_section(&mut out, def.auth.as_ref(), vars);
    scripts_section(&mut out, def);
    table_section(&mut out, "Variables", &def.vars, vars);
    options_section(&mut out, def);
    if out.last().is_some_and(|line| line.width() == 0) {
        out.pop();
    }
    out
}

fn heading(out: &mut Vec<Line<'static>>, title: &str, detail: Option<String>) {
    let mut spans = vec![
        Span::styled("▍", fg(palette().accent)),
        Span::styled(title.to_string(), bold(palette().text)),
    ];
    if let Some(detail) = detail {
        spans.push(Span::styled(format!("  {detail}"), fg(palette().muted)));
    }
    out.push(Line::from(spans));
}

fn table_section(out: &mut Vec<Line<'static>>, title: &str, values: &KeyValues, vars: &Vars) {
    let entries = values.entries();
    if entries.is_empty() {
        return;
    }
    let enabled = entries.iter().filter(|e| !e.disabled).count();
    let detail = if enabled == entries.len() {
        entries.len().to_string()
    } else {
        format!("{enabled} of {}", entries.len())
    };
    heading(out, title, Some(detail));
    let rows: Vec<(String, String, bool, Option<String>)> = entries
        .iter()
        .map(|entry| {
            (
                entry.key.clone(),
                entry_value(entry),
                entry.disabled,
                entry.description.clone(),
            )
        })
        .collect();
    table(out, &rows, vars);
    out.push(Line::default());
}

fn table(
    out: &mut Vec<Line<'static>>,
    rows: &[(String, String, bool, Option<String>)],
    vars: &Vars,
) {
    let width = rows
        .iter()
        .map(|row| row.0.width())
        .max()
        .unwrap_or(0)
        .min(MAX_KEY_WIDTH);
    for (key, value, disabled, description) in rows {
        let padding = " ".repeat(width.saturating_sub(key.width()) + 2);
        let mut spans = vec![Span::raw(INDENT)];
        if *disabled {
            let off = fg(palette().muted).add_modifier(Modifier::CROSSED_OUT);
            spans.push(Span::styled(key.clone(), off));
            spans.push(Span::raw(padding));
            spans.push(Span::styled(value.clone(), off));
            spans.push(Span::styled("  off", fg(palette().muted)));
        } else {
            spans.push(Span::styled(key.clone(), fg(palette().accent)));
            spans.push(Span::raw(padding));
            spans.extend(with_placeholders(value, fg(palette().text), Some(vars)));
        }
        if let Some(description) = description {
            spans.push(Span::styled(
                format!("  {description}"),
                fg(palette().muted).add_modifier(Modifier::ITALIC),
            ));
        }
        out.push(Line::from(spans));
    }
}

fn body_section(out: &mut Vec<Line<'static>>, body: &Body, vars: &Vars) {
    let (kind, lines): (&str, Vec<Line<'static>>) = if let Some(json) = &body.json {
        ("json", json_lines(json))
    } else if let Some(raw) = &body.raw {
        let language = body.language.as_deref().unwrap_or("text");
        let lines = raw
            .lines()
            .map(|line| match language {
                "json" => indented(json_line(line)),
                "javascript" => indented(script_line(line)),
                _ => indented(with_placeholders(line, fg(palette().text), Some(vars))),
            })
            .collect();
        (language, lines)
    } else if let Some(form) = body.form.as_ref().or(body.multipart.as_ref()) {
        let kind = if body.form.is_some() {
            "form"
        } else {
            "multipart"
        };
        heading(out, "Body", Some(kind.to_string()));
        let rows: Vec<_> = form
            .entries()
            .iter()
            .map(|entry| {
                let value = if entry.kind.as_deref() == Some("file") {
                    format!("@{}", entry_value(entry))
                } else {
                    entry_value(entry)
                };
                (
                    entry.key.clone(),
                    value,
                    entry.disabled,
                    entry.description.clone(),
                )
            })
            .collect();
        table(out, &rows, vars);
        out.push(Line::default());
        return;
    } else if let Some(file) = &body.file {
        (
            "file",
            vec![indented(with_placeholders(
                file,
                fg(palette().text),
                Some(vars),
            ))],
        )
    } else if let Some(graphql) = &body.graphql {
        let mut lines: Vec<Line<'static>> = graphql
            .query
            .lines()
            .map(|line| indented(vec![Span::styled(line.to_string(), fg(palette().text))]))
            .collect();
        if let Some(variables) = &graphql.variables {
            lines.push(Line::default());
            lines.push(Line::styled(
                format!("{INDENT}variables"),
                fg(palette().muted),
            ));
            lines.extend(json_lines(variables));
        }
        ("graphql", lines)
    } else {
        ("empty", Vec::new())
    };
    let mut detail = kind.to_string();
    if let Some(content_type) = &body.content_type {
        detail.push_str(&format!(" · {content_type}"));
    }
    if body.disabled {
        detail.push_str(" · disabled");
    }
    heading(out, "Body", Some(detail));
    out.extend(lines);
    out.push(Line::default());
}

fn messages_section(out: &mut Vec<Line<'static>>, messages: &[Value], vars: &Vars) {
    if messages.is_empty() {
        return;
    }
    heading(out, "Messages", Some(messages.len().to_string()));
    for message in messages {
        match message {
            Value::Mapping(_) | Value::Sequence(_) => out.extend(json_lines(message)),
            text => out.push(indented(with_placeholders(
                &scalar_to_string(text),
                fg(palette().text),
                Some(vars),
            ))),
        }
    }
    out.push(Line::default());
}

fn grpc_section(out: &mut Vec<Line<'static>>, source: Option<&GrpcSource>, vars: &Vars) {
    let Some(source) = source else {
        return;
    };
    heading(out, "gRPC", None);
    let protos = source.protos.iter().map(|path| ("proto", path));
    let imports = source.import_paths.iter().map(|path| ("import path", path));
    let rows: Vec<_> = protos
        .chain(imports)
        .map(|(key, path)| (key.to_string(), path.clone(), false, None))
        .collect();
    table(out, &rows, vars);
    out.push(Line::default());
}

fn auth_section(out: &mut Vec<Line<'static>>, auth: Option<&Auth>, vars: &Vars) {
    let Some(auth) = auth else {
        return;
    };
    let Some(kind) = auth.kind() else {
        return;
    };
    let rows: Vec<(String, String, bool, Option<String>)> = match kind {
        "noauth" => Vec::new(),
        "bearer" => vec![row("token", auth.bearer.clone().unwrap_or_default())],
        "basic" => auth
            .basic
            .as_ref()
            .map(|basic| {
                vec![
                    row("username", basic.username.clone()),
                    row("password", mask(&basic.password)),
                ]
            })
            .unwrap_or_default(),
        "apikey" => auth
            .apikey
            .as_ref()
            .map(|key| {
                vec![
                    row("name", key.name.clone()),
                    row("value", key.value.clone()),
                    row("in", format!("{:?}", key.location).to_lowercase()),
                ]
            })
            .unwrap_or_default(),
        other if PARAM_AUTH_TYPES.contains(&other) => auth
            .params(other)
            .map(|params| {
                params
                    .iter()
                    .map(|(key, value)| {
                        let text = scalar(value);
                        let shown = if is_secret(key) { mask(&text) } else { text };
                        row(key, shown)
                    })
                    .collect()
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let label = if kind == "noauth" { "none" } else { kind };
    heading(out, "Auth", Some(label.to_string()));
    table(out, &rows, vars);
    out.push(Line::default());
}

fn scripts_section(out: &mut Vec<Line<'static>>, def: &RequestDef) {
    let scripts = [
        ("pre-request", def.scripts.pre.as_deref()),
        ("post-response", def.scripts.post.as_deref()),
    ];
    if scripts.iter().all(|(_, code)| code.is_none()) {
        return;
    }
    heading(out, "Scripts", None);
    for (label, code) in scripts {
        let Some(code) = code else {
            continue;
        };
        let count = code.lines().count();
        let plural = if count == 1 { "" } else { "s" };
        out.push(Line::from(vec![
            Span::raw(INDENT),
            Span::styled(label.to_string(), fg(palette().accent)),
            Span::styled(format!("  {count} line{plural}"), fg(palette().muted)),
        ]));
        for line in code.lines() {
            let mut spans = vec![Span::raw(format!("{INDENT}  "))];
            spans.extend(script_line(line));
            out.push(Line::from(spans));
        }
    }
    out.push(Line::default());
}

fn options_section(out: &mut Vec<Line<'static>>, def: &RequestDef) {
    let options = &def.options;
    let mut rows = Vec::new();
    if let Some(timeout) = options.timeout {
        rows.push(row("timeout", format!("{timeout} s")));
    }
    if let Some(follow) = options.follow_redirects {
        rows.push(row("follow redirects", follow.to_string()));
    }
    if let Some(insecure) = options.insecure {
        rows.push(row("insecure", insecure.to_string()));
    }
    if rows.is_empty() {
        return;
    }
    heading(out, "Options", None);
    for (key, value, _, _) in rows {
        out.push(Line::from(vec![
            Span::raw(INDENT),
            Span::styled(format!("{key}  "), fg(palette().accent)),
            Span::styled(value, fg(palette().text)),
        ]));
    }
    out.push(Line::default());
}

fn row(key: &str, value: String) -> (String, String, bool, Option<String>) {
    (key.to_string(), value, false, None)
}

fn indented(spans: Vec<Span<'static>>) -> Line<'static> {
    let mut all = vec![Span::raw(INDENT)];
    all.extend(spans);
    Line::from(all)
}

fn json_lines(value: &Value) -> Vec<Line<'static>> {
    let text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.lines().map(|line| indented(json_line(line))).collect()
}

fn entry_value(entry: &Entry) -> String {
    scalar(&entry.value)
}

fn scalar(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn is_secret(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    ["secret", "password", "private"]
        .iter()
        .any(|word| key.contains(word))
}

fn mask(text: &str) -> String {
    if text.is_empty() || text.contains("{{") {
        text.to_string()
    } else {
        "•".repeat(text.chars().count().min(12))
    }
}
