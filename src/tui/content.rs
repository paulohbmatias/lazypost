use ratatui::style::Modifier;
use ratatui::text::{Line, Span};

use super::app::{App, PreviewCache};
use super::highlight::{json_line, with_placeholders, yaml_document};
use super::pane::{Focus, RequestTab, ResponseTab};
use super::theme::{bold, fg, palette};
use crate::http::{ResolvedRequest, RunOutput};
use crate::workspace::Protocol;

const MESSAGE_HEAD: usize = 12;

pub enum Content<'a> {
    Styled(Vec<Line<'static>>),
    Json(&'a [String]),
    Plain(&'a [String]),
    Messages(&'a [String]),
}

impl Content<'_> {
    pub fn len(&self) -> usize {
        match self {
            Content::Styled(lines) => lines.len(),
            Content::Json(lines) | Content::Plain(lines) | Content::Messages(lines) => lines.len(),
        }
    }

    pub fn line(&self, index: usize) -> Line<'static> {
        match self {
            Content::Styled(lines) => lines[index].clone(),
            Content::Json(lines) => Line::from(json_line(&lines[index])),
            Content::Messages(lines) => message_line(&lines[index]),
            Content::Plain(lines) => Line::styled(lines[index].clone(), fg(palette().text)),
        }
    }

    pub fn text(&self, index: usize) -> String {
        match self {
            Content::Styled(lines) => lines[index]
                .spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect(),
            Content::Json(lines) | Content::Plain(lines) | Content::Messages(lines) => {
                lines[index].clone()
            }
        }
    }

    pub fn full_text(&self) -> String {
        (0..self.len())
            .map(|i| self.text(i))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl App {
    pub fn content(&self, focus: Focus) -> Content<'_> {
        match focus {
            Focus::Response => self.response_content(),
            _ => self.request_content(),
        }
    }

    pub fn result(&self) -> Option<&RunOutput> {
        self.selected
            .as_ref()
            .and_then(|path| self.results.get(path))
    }

    fn request_content(&self) -> Content<'_> {
        let Some(path) = &self.selected else {
            return Content::Styled(welcome_lines(self.workspace.order.is_empty()));
        };
        match self.request.tab {
            RequestTab::Overview => match self.workspace.requests.get(path).map(|l| &l.def) {
                Some(Ok(def)) => {
                    Content::Styled(super::overview::lines(def, &self.vars_for(Some(path))))
                }
                Some(Err(error)) => Content::Styled(error_lines("invalid request", error)),
                None => Content::Styled(Vec::new()),
            },
            RequestTab::Source => {
                let Some(loaded) = self.workspace.requests.get(path) else {
                    return Content::Styled(Vec::new());
                };
                let vars = self.vars_for(Some(path));
                let mut lines = Vec::new();
                if let Err(error) = &loaded.def {
                    lines.extend(error_lines("invalid request", error));
                    lines.push(Line::default());
                }
                lines.extend(yaml_document(&loaded.source, Some(&vars)));
                Content::Styled(lines)
            }
            RequestTab::Preview => Content::Styled(self.preview_lines(path)),
        }
    }

    fn preview_lines(&self, path: &std::path::Path) -> Vec<Line<'static>> {
        if let Some(cache) = self.preview.borrow().as_ref() {
            if cache.path == path && cache.generation == self.generation {
                return cache.lines.clone();
            }
        }
        let (resolved, missing) = self
            .job(path)
            .preview_with_token(&self.state, self.worker.session());
        let vars = self.vars_for(Some(path));
        let mut lines = Vec::new();
        if let Some(description) = self
            .workspace
            .request(path)
            .and_then(|d| d.description.clone())
        {
            lines.extend(description.lines().map(|l| {
                Line::styled(
                    l.to_string(),
                    fg(palette().muted).add_modifier(Modifier::ITALIC),
                )
            }));
            lines.push(Line::default());
        }
        if !missing.is_empty() {
            lines.push(Line::styled(
                format!("missing vars: {}", missing.join(", ")),
                bold(palette().red),
            ));
            lines.push(Line::default());
        }
        match resolved {
            Ok(request) => lines.extend(request_lines(&request, Some(&vars))),
            Err(error) => lines.extend(error_lines("cannot resolve request", &error)),
        }
        lines.push(Line::default());
        lines.push(Line::styled(
            "scripts are not applied in the preview",
            fg(palette().muted).add_modifier(Modifier::ITALIC),
        ));
        *self.preview.borrow_mut() = Some(PreviewCache {
            path: path.to_path_buf(),
            generation: self.generation,
            lines: lines.clone(),
        });
        lines
    }

    fn response_content(&self) -> Content<'_> {
        let is_running = self
            .selected
            .as_ref()
            .is_some_and(|p| self.running.contains_key(p));
        let Some(output) = self.result() else {
            let text = if is_running {
                format!("{} sending…", self.spinner())
            } else if self.selected.is_some() {
                "press <CR> or r to send this request".to_string()
            } else {
                String::new()
            };
            return Content::Styled(vec![Line::styled(text, fg(palette().muted))]);
        };
        match self.response.tab {
            ResponseTab::Body => match &output.response {
                Some(response) if response.is_stream() => Content::Messages(&response.lines),
                Some(response) if response.is_json() => Content::Json(&response.lines),
                Some(response) => Content::Plain(&response.lines),
                None => Content::Styled(
                    output
                        .error
                        .as_deref()
                        .map(|e| error_lines("request failed", e))
                        .unwrap_or_default(),
                ),
            },
            ResponseTab::Headers => Content::Styled(
                output
                    .response
                    .as_ref()
                    .map(|r| header_lines(&r.headers))
                    .unwrap_or_default(),
            ),
            ResponseTab::Visual => match &output.visual {
                Some(visual) => Content::Plain(&visual.lines),
                None => Content::Styled(vec![Line::styled(
                    "nothing to show, call pm.visualizer.set(template, data) in a post script",
                    fg(palette().muted),
                )]),
            },
            ResponseTab::Tests => Content::Styled(test_lines(output)),
            ResponseTab::Console => Content::Styled(console_lines(output)),
            ResponseTab::Sent => Content::Styled(
                output
                    .sent
                    .as_ref()
                    .map(|request| request_lines(request, None))
                    .unwrap_or_default(),
            ),
        }
    }
}

fn message_line(text: &str) -> Line<'static> {
    let color = match text.chars().next() {
        Some('→') => palette().accent,
        Some('←') => palette().green,
        Some('·') => return Line::styled(text.to_string(), fg(palette().muted)),
        _ => return Line::from(json_line(text)),
    };
    let split = text
        .char_indices()
        .nth(MESSAGE_HEAD)
        .map_or(text.len(), |(index, _)| index);
    let (head, body) = text.split_at(split);
    let mut spans = vec![Span::styled(head.to_string(), fg(color))];
    spans.extend(json_line(body));
    Line::from(spans)
}

fn welcome_lines(empty: bool) -> Vec<Line<'static>> {
    let mut lines = vec![
        Line::styled("lazypost", bold(palette().accent)),
        Line::styled(
            "requests are YAML files, scripts are Postman JavaScript",
            fg(palette().subtle),
        ),
        Line::default(),
    ];
    if empty {
        lines.push(Line::styled(
            "this folder has no requests yet",
            fg(palette().yellow),
        ));
        lines.push(Line::styled(
            "press a to create one, or run `lazypost init` for examples",
            fg(palette().subtle),
        ));
    } else {
        lines.push(Line::styled(
            "pick a request in the explorer, ? shows every key",
            fg(palette().subtle),
        ));
    }
    lines
}

pub fn error_lines(title: &str, error: &str) -> Vec<Line<'static>> {
    let mut lines = vec![Line::styled(title.to_string(), bold(palette().red))];
    lines.extend(
        error
            .split('\n')
            .map(|part| Line::styled(format!("  {part}"), fg(palette().red))),
    );
    lines
}

fn section(title: &str) -> Line<'static> {
    Line::styled(title.to_string(), bold(palette().magenta))
}

fn header_lines(headers: &[(String, String)]) -> Vec<Line<'static>> {
    headers
        .iter()
        .map(|(name, value)| {
            Line::from(vec![
                Span::styled(name.clone(), fg(palette().accent)),
                Span::styled(": ", fg(palette().subtle)),
                Span::styled(value.clone(), fg(palette().text)),
            ])
        })
        .collect()
}

fn request_lines(
    request: &ResolvedRequest,
    vars: Option<&crate::vars::Vars>,
) -> Vec<Line<'static>> {
    let verb = Protocol::verb(&request.url, &request.method);
    let mut first = vec![
        Span::styled(verb.clone(), bold(super::theme::method(&verb))),
        Span::raw(" "),
    ];
    first.extend(with_placeholders(&request.url, fg(palette().text), vars));
    let mut lines = vec![Line::from(first), Line::default(), section("Headers")];
    lines.extend(header_lines(&request.headers));
    let body = request.body_text();
    if !body.is_empty() {
        lines.push(Line::default());
        lines.push(section("Body"));
        for text in body.lines() {
            lines.push(Line::from(with_placeholders(
                text,
                fg(palette().text),
                vars,
            )));
        }
    }
    if !request.stream.messages.is_empty() {
        lines.push(Line::default());
        lines.push(section("Messages"));
        for text in &request.stream.messages {
            lines.push(Line::from(with_placeholders(
                text,
                fg(palette().text),
                vars,
            )));
        }
    }
    lines
}

fn test_lines(output: &RunOutput) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if let Some(iteration) = &output.iteration {
        lines.push(Line::styled(
            format!("iteration {iteration}"),
            fg(palette().muted),
        ));
        lines.push(Line::default());
    }
    if let Some(error) = &output.error {
        lines.extend(error_lines("error", error));
        lines.push(Line::default());
    }
    if !output.missing.is_empty() {
        lines.push(Line::styled(
            format!("missing vars: {}", output.missing.join(", ")),
            fg(palette().yellow),
        ));
        lines.push(Line::default());
    }
    if output.tests.is_empty() {
        lines.push(Line::styled(
            "no tests, call test(name, condition) in a post script",
            fg(palette().muted),
        ));
    }
    for test in &output.tests {
        let (mark, color) = if test.passed {
            ("✓ ", palette().green)
        } else {
            ("✗ ", palette().red)
        };
        let mut spans = vec![
            Span::styled(mark, bold(color)),
            Span::styled(test.name.clone(), fg(palette().text)),
        ];
        if let Some(message) = &test.message {
            spans.push(Span::styled(format!(": {message}"), fg(palette().red)));
        }
        lines.push(Line::from(spans));
    }
    lines
}

fn console_lines(output: &RunOutput) -> Vec<Line<'static>> {
    if output.logs.is_empty() {
        return vec![Line::styled(
            "no logs, call log(value) in a script",
            fg(palette().muted),
        )];
    }
    output
        .logs
        .iter()
        .flat_map(|log| {
            log.lines()
                .map(|l| Line::styled(l.to_string(), fg(palette().text)))
                .collect::<Vec<_>>()
        })
        .collect()
}
