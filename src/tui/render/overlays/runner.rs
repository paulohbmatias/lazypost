use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, List, ListItem, ListState};
use ratatui::Frame;

use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::render::frame::{popup_block, popup_rows};
use crate::tui::render::layout::centered;
use crate::tui::runner::{ItemState, Runner};
use crate::tui::theme::{self, bold, fg, palette};

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let Some(runner) = &app.runner else {
        return;
    };
    let popup = centered(area, 80, 70);
    frame.render_widget(Clear, popup);
    app.hits.add(popup, Target::Popup);
    let items: Vec<ListItem> = runner
        .items
        .iter()
        .map(|item| ListItem::new(item_line(app, item)))
        .collect();
    let block = popup_block(&format!("Run · {}", runner.plan.title))
        .title(header(app, runner).right_aligned())
        .title_bottom(Line::styled(
            " <CR> open · x cancel · r run again · q close ",
            fg(palette().muted),
        ));
    let rows = block.inner(popup);
    let list = List::new(items)
        .block(block)
        .highlight_style(theme::selection(true));
    let mut state = ListState::default().with_selected(Some(runner.cursor));
    frame.render_stateful_widget(list, popup, &mut state);
    popup_rows(app, rows, state.offset(), runner.items.len());
}

fn header(app: &App, runner: &Runner) -> Line<'static> {
    let reports: Vec<_> = runner.reports().collect();
    let failed = reports.iter().filter(|r| !r.is_success()).count();
    let passed_tests: usize = reports.iter().map(|r| r.passed).sum();
    let failed_tests: usize = reports.iter().map(|r| r.failed).sum();
    let state = if runner.is_running() {
        format!("{} ", app.spinner())
    } else {
        String::new()
    };
    Line::from(vec![
        Span::styled(
            format!(" {state}{}/{} ", reports.len(), runner.items.len()),
            fg(palette().text),
        ),
        Span::styled(
            format!("✓ {} ", reports.len() - failed),
            fg(palette().green),
        ),
        Span::styled(
            format!("✗ {failed} "),
            fg(if failed > 0 {
                palette().red
            } else {
                palette().muted
            }),
        ),
        Span::styled(
            format!("· tests {passed_tests}/{} ", passed_tests + failed_tests),
            fg(palette().subtle),
        ),
        Span::styled(
            format!("· {:.1} s ", runner.elapsed().as_secs_f64()),
            fg(palette().muted),
        ),
    ])
}

fn item_line(app: &App, item: &crate::tui::runner::RunItem) -> Line<'static> {
    let mut spans = Vec::new();
    match &item.state {
        ItemState::Pending => spans.push(Span::styled("·  ", fg(palette().muted))),
        ItemState::Running => spans.push(Span::styled(
            format!("{}  ", app.spinner()),
            fg(palette().yellow),
        )),
        ItemState::Done(report) if report.is_success() => {
            spans.push(Span::styled("✓  ", bold(palette().green)))
        }
        ItemState::Done(_) => spans.push(Span::styled("✗  ", bold(palette().red))),
    }
    spans.push(Span::styled(
        theme::method_label(&item.method),
        bold(theme::method(&item.method)),
    ));
    spans.push(Span::styled(
        format!(" {:<32}", item.name),
        fg(palette().text),
    ));
    if let ItemState::Done(report) = &item.state {
        if let Some(status) = report.status {
            spans.push(Span::styled(
                format!("{status} "),
                fg(theme::status(status)),
            ));
        }
        if let Some(ms) = report.elapsed_ms {
            spans.push(Span::styled(format!("{ms:>6} ms "), fg(palette().subtle)));
        }
        let total = report.passed + report.failed;
        if total > 0 {
            let color = if report.failed == 0 {
                palette().green
            } else {
                palette().red
            };
            spans.push(Span::styled(
                format!(" tests {}/{total} ", report.passed),
                fg(color),
            ));
        }
        if let Some(error) = &report.error {
            spans.push(Span::styled(format!(" {error}"), fg(palette().red)));
        }
    }
    Line::from(spans)
}
