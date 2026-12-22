use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Clear;
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::icons::Icon;
use crate::tui::input::keymap::shortcut;
use crate::tui::menu::{Menu, MenuItem};
use crate::tui::render::frame::{popup_block, rule};
use crate::tui::render::layout::sized;
use crate::tui::theme::{bold, fg, palette};

const ICON_WIDTH: usize = 3;
const GAP: usize = 3;
const FRAME: usize = 4;

fn shortcut_of(item: &MenuItem) -> String {
    item.action().and_then(shortcut).unwrap_or_default()
}

fn placed(area: Rect, at: Option<Position>, width: u16, height: u16) -> Rect {
    let mut popup = sized(area, width, height);
    if let Some(at) = at {
        popup.x = at.x.min(area.right().saturating_sub(popup.width));
        popup.y = at.y.min(area.bottom().saturating_sub(popup.height));
    }
    popup
}

pub fn render(frame: &mut Frame, area: Rect, app: &App, menu: &Menu) {
    let widest = |measure: fn(&MenuItem) -> usize| menu.items.iter().map(measure).max();
    let labels = widest(|item| match item {
        MenuItem::Entry(_, label) => label.width(),
        MenuItem::Separator => 0,
    });
    let shortcuts = widest(|item| shortcut_of(item).width());
    let (labels, shortcuts) = (labels.unwrap_or(0), shortcuts.unwrap_or(0));
    let inner_width = (ICON_WIDTH + labels + GAP + shortcuts).max(menu.title.width() + 2);
    let popup = placed(
        area,
        menu.at,
        (inner_width + FRAME) as u16,
        menu.items.len() as u16 + 2,
    );
    frame.render_widget(Clear, popup);
    app.hits.add(popup, Target::Popup);
    let block = popup_block(&menu.title);
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    for (index, (row, item)) in inner.rows().zip(menu.items).enumerate() {
        let MenuItem::Entry(action, label) = item else {
            rule(frame, row);
            continue;
        };
        app.hits.add(row, Target::PopupRow(index));
        let background = if index == menu.cursor {
            Style::new().bg(palette().visual)
        } else if app.hits.hovers(row) {
            Style::new().bg(palette().surface)
        } else {
            Style::new()
        };
        let shortcut = shortcut_of(item);
        let gap = inner_width - ICON_WIDTH - label.width() - shortcut.width();
        let line = Line::from(vec![
            Span::styled(
                format!("{:<ICON_WIDTH$}", action.icon().map_or("", Icon::glyph)),
                fg(palette().accent),
            ),
            Span::styled(*label, bold(palette().text)),
            Span::raw(" ".repeat(gap)),
            Span::styled(shortcut, fg(palette().muted)),
        ]);
        frame.render_widget(line.style(background), row);
    }
}
