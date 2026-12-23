use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Padding, Paragraph, Wrap};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use super::frame::scrollbar;
use crate::tui::app::App;
use crate::tui::complete::{shorten, Kind, Popup, Suggestion};
use crate::tui::hits::Target;
use crate::tui::icons::{self, IconSet};
use crate::tui::theme::{bold, fg, palette};

const MOST_ROWS: usize = 10;
const LABEL_WIDTH: usize = 44;
const DETAIL_WIDTH: usize = 40;
const DOC_WIDTH: u16 = 46;
const SMALLEST_DOC: u16 = 24;
const DOC_ROWS: u16 = 14;
const FRAME: u16 = 2;
const MARGINS: usize = 5;
const GAP: usize = 2;

fn look(kind: Kind) -> (&'static str, &'static str, Color) {
    let colors = palette();
    match kind {
        Kind::Field => ("\u{eb5f}", "◇", colors.accent),
        Kind::Value => ("\u{ea95}", "=", colors.orange),
        Kind::Learned => ("\u{ea82}", "↻", colors.green),
        Kind::Variable => ("\u{ea88}", "$", colors.yellow),
        Kind::Dynamic => ("\u{ea86}", "~", colors.magenta),
        Kind::Header => ("\u{ea93}", "#", colors.accent),
        Kind::Url => ("\u{eb01}", "↗", colors.cyan),
        Kind::File => ("\u{ea7b}", "·", colors.subtle),
        Kind::Folder => ("\u{ea83}", "▸", colors.accent),
        Kind::Method => ("\u{ea8c}", "ƒ", colors.magenta),
        Kind::Property => ("\u{eb65}", ".", colors.cyan),
        Kind::Local => ("\u{ea88}", "x", colors.green),
        Kind::Snippet => ("\u{eb66}", "✎", colors.yellow),
        Kind::Command => ("\u{ebc4}", ":", colors.accent),
    }
}

fn badge(kind: Kind) -> Span<'static> {
    let (nerd, unicode, color) = look(kind);
    let glyph = match icons::current() {
        IconSet::Nerd => nerd,
        IconSet::Unicode => unicode,
    };
    Span::styled(format!(" {glyph} "), fg(color))
}

fn block() -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(fg(palette().muted))
        .style(Style::new().bg(palette().mantle).fg(palette().text))
}

fn label(item: &Suggestion, columns: &[usize]) -> Vec<Span<'static>> {
    shorten(&item.label, LABEL_WIDTH)
        .chars()
        .enumerate()
        .map(|(index, c)| {
            let style = if columns.contains(&index) {
                bold(palette().accent)
            } else {
                fg(palette().text)
            };
            Span::styled(c.to_string(), style)
        })
        .collect()
}

struct Widths {
    label: usize,
    detail: usize,
}

impl Widths {
    fn of(popup: &Popup) -> Widths {
        let widest = |text: &dyn Fn(&Suggestion) -> String| {
            popup
                .rows()
                .map(|(item, _)| text(item).width())
                .max()
                .unwrap_or(0)
        };
        Widths {
            label: widest(&|item| shorten(&item.label, LABEL_WIDTH)),
            detail: widest(&|item| shorten(&item.detail, DETAIL_WIDTH)),
        }
    }

    fn total(&self) -> u16 {
        let gap = if self.detail > 0 { GAP } else { 0 };
        (self.label + gap + self.detail + MARGINS) as u16 + FRAME
    }
}

fn place(area: Rect, caret: Position, typed: usize, width: u16, rows: u16) -> Rect {
    let width = width.min(area.width);
    let below = area.bottom().saturating_sub(caret.y + 1);
    let above = caret.y.saturating_sub(area.y);
    let wanted = rows + FRAME;
    let is_below = below >= wanted || below >= above;
    let height = wanted.min(if is_below { below } else { above });
    let left = caret.x.saturating_sub(typed as u16 + FRAME + 2);
    Rect {
        x: left.min(area.right().saturating_sub(width)).max(area.x),
        y: if is_below {
            caret.y + 1
        } else {
            caret.y - height
        },
        width,
        height,
    }
}

fn beside(area: Rect, list: Rect) -> Option<(u16, u16)> {
    let right = area.right().saturating_sub(list.right());
    let left = list.x.saturating_sub(area.x);
    if right >= SMALLEST_DOC {
        Some((list.right(), right.min(DOC_WIDTH)))
    } else if left >= SMALLEST_DOC {
        let width = left.min(DOC_WIDTH);
        Some((list.x - width, width))
    } else {
        None
    }
}

fn render_doc(frame: &mut Frame, area: Rect, list: Rect, caret: Position, item: &Suggestion) {
    let Some((x, width)) = beside(area, list) else {
        return;
    };
    let mut lines: Vec<Line> = vec![Line::styled(item.kind.name(), fg(palette().muted))];
    lines.extend(
        item.doc
            .lines()
            .map(|line| Line::styled(line.to_string(), fg(palette().text))),
    );
    if item.doc.is_empty() {
        lines.push(Line::styled(item.label.clone(), fg(palette().text)));
    }
    let inner = usize::from(width.saturating_sub(FRAME + 2)).max(1);
    let rows: usize = lines
        .iter()
        .map(|line| line.width().div_ceil(inner).max(1))
        .sum();
    let is_below = list.y > caret.y;
    let room = if is_below {
        area.bottom() - list.y
    } else {
        list.bottom() - area.y
    };
    let height = (rows as u16 + FRAME).min(DOC_ROWS).min(room);
    let panel = Rect {
        x,
        width,
        height,
        y: if is_below {
            list.y
        } else {
            list.bottom() - height
        },
    };
    frame.render_widget(Clear, panel);
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block().padding(Padding::horizontal(1))),
        panel,
    );
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let (Some(popup), Some(caret)) = (app.assist.popup(), app.assist.position()) else {
        return;
    };
    let widths = Widths::of(popup);
    let rows = popup.len().min(MOST_ROWS);
    let list = place(area, caret, popup.typed(), widths.total(), rows as u16);
    if list.height <= FRAME {
        return;
    }
    app.assist.mark_seen();
    frame.render_widget(Clear, list);
    let block = block();
    let inner = block.inner(list);
    frame.render_widget(block, list);

    let visible = usize::from(inner.height);
    let selected = popup.selected();
    let offset = selected
        .unwrap_or(0)
        .saturating_sub(visible / 2)
        .min(popup.len().saturating_sub(visible));
    for (row, (item, columns)) in popup.rows().enumerate().skip(offset).take(visible) {
        let line_area = Rect {
            y: inner.y + (row - offset) as u16,
            height: 1,
            ..inner
        };
        let mut spans = vec![badge(item.kind)];
        spans.extend(label(item, columns));
        let detail = shorten(&item.detail, DETAIL_WIDTH);
        let used: usize = spans.iter().map(Span::width).sum();
        let space = usize::from(inner.width).saturating_sub(used + detail.width() + 1);
        spans.push(Span::raw(" ".repeat(space)));
        let is_active = selected == Some(row) || app.hits.hovers(line_area);
        let detail_color = if is_active {
            palette().text
        } else {
            palette().muted
        };
        spans.push(Span::styled(detail, fg(detail_color)));
        let style = if is_active {
            Style::new().bg(palette().visual)
        } else {
            Style::new()
        };
        frame.render_widget(Paragraph::new(Line::from(spans)).style(style), line_area);
        app.hits.add(line_area, Target::Suggestion(row));
    }
    scrollbar(frame, list, popup.len(), offset, visible);
    if selected.is_some() {
        render_doc(frame, area, list, caret, popup.current());
    }
}
