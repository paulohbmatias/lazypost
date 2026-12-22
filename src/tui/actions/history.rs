use std::path::{Path, PathBuf};

use similar::TextDiff;

use crate::http::{format_size, RunOutput};
use crate::tui::app::App;
use crate::tui::mode::Overlay;
use crate::tui::pane::ResponseTab;
use crate::tui::picker::{Picker, PickerItem, PickerKind};
use crate::tui::reader::ValueView;
use crate::workspace::History;

const CONTEXT_LINES: usize = 3;
const TIME_FORMAT: &str = "%d/%m %H:%M:%S";

impl App {
    pub fn open_history_picker(&mut self, kind: PickerKind) {
        let Some(path) = self.current_request() else {
            return self.notify("no request selected");
        };
        self.select(&path);
        let shown = self.result().and_then(|output| output.finished_at);
        let items: Vec<PickerItem> = History::load(&self.workspace.root, &path)
            .into_iter()
            .enumerate()
            .map(|(index, saved)| (index, saved.restore()))
            .filter(|(_, output)| {
                kind == PickerKind::History || !same_moment(output.finished_at, shown)
            })
            .map(|(index, output)| PickerItem {
                badge: output
                    .response
                    .as_ref()
                    .map(|response| response.status.to_string()),
                label: moment(&output),
                detail: describe(&output),
                value: index.to_string(),
            })
            .collect();
        if items.is_empty() {
            return self.notify(match kind {
                PickerKind::History => "this request has not been sent yet",
                _ => "nothing to compare with, send the request again",
            });
        }
        let title = match kind {
            PickerKind::History => "Previous responses",
            _ => "Compare the response with",
        };
        self.overlay = Some(Overlay::Picker(Picker::new(kind, title, items)));
    }

    pub fn show_past_response(&mut self, value: &str) {
        let Some((path, output)) = self.past(value) else {
            return;
        };
        self.notify(format!(
            "showing the response from {}, send again for a new one",
            moment(&output)
        ));
        self.response.viewport.reset();
        self.results.insert(path, output);
    }

    pub fn compare_with_past(&mut self, value: &str) {
        let Some((_, past)) = self.past(value) else {
            return;
        };
        let Some(shown) = self.result() else {
            return self.notify("no response to compare");
        };
        let (older, newer) = if past.finished_at <= shown.finished_at {
            (&past, shown)
        } else {
            (shown, &past)
        };
        let headers = self.response.tab == ResponseTab::Headers;
        let texts = [comparable(older, headers), comparable(newer, headers)];
        let names = [moment(older), moment(newer)];
        if texts[0] == texts[1] {
            return self.notify("the two responses are equal");
        }
        let diff = TextDiff::from_lines(&texts[0], &texts[1])
            .unified_diff()
            .context_radius(CONTEXT_LINES)
            .header(&names[0], &names[1])
            .to_string();
        let title = format!("{} → {}", names[0], names[1]);
        let view = ValueView::diff(title, diff.trim_end());
        self.overlay = Some(Overlay::Value(Box::new(view)));
    }

    pub fn clear_history(&mut self) {
        let Some(path) = self.current_request() else {
            return self.notify("no request selected");
        };
        match History::clear(&self.workspace.root, &path) {
            Ok(()) => self.notify("previous responses forgotten"),
            Err(error) => self.fail(format!("could not clear the history: {error}")),
        }
    }

    fn past(&self, value: &str) -> Option<(PathBuf, RunOutput)> {
        let path: &Path = self.selected.as_deref()?;
        let index: usize = value.parse().ok()?;
        let saved = History::load(&self.workspace.root, path)
            .into_iter()
            .nth(index)?;
        Some((path.to_path_buf(), saved.restore()))
    }
}

fn same_moment(
    left: Option<chrono::DateTime<chrono::Local>>,
    right: Option<chrono::DateTime<chrono::Local>>,
) -> bool {
    left.map(|at| at.timestamp_micros()) == right.map(|at| at.timestamp_micros())
}

fn moment(output: &RunOutput) -> String {
    output.finished_at.map_or("unknown time".to_string(), |at| {
        at.format(TIME_FORMAT).to_string()
    })
}

fn describe(output: &RunOutput) -> String {
    let mut parts = Vec::new();
    if let Some(response) = &output.response {
        parts.push(format!("{} ms", response.elapsed_ms()));
        parts.push(format_size(response.body.len()));
    }
    if !output.tests.is_empty() {
        parts.push(format!("tests {}/{}", output.passed(), output.tests.len()));
    }
    parts.extend(output.error.clone());
    parts.join(" · ")
}

fn comparable(output: &RunOutput, headers: bool) -> String {
    let mut text = String::new();
    match &output.response {
        Some(response) => {
            text.push_str(&format!("{} {}\n", response.status, response.reason));
            if headers {
                for (name, value) in &response.headers {
                    text.push_str(&format!("{name}: {value}\n"));
                }
            } else {
                for line in &response.lines {
                    text.push_str(line);
                    text.push('\n');
                }
            }
        }
        None => text.push_str(output.error.as_deref().unwrap_or("no response")),
    }
    text
}
