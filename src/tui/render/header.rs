use std::path::PathBuf;

use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::Block;
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use super::strip::Strip;
use crate::tui::actions::{Action, OpenTab};
use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::icons::Icon;
use crate::tui::theme::{self, badge, bold, fg, palette};

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    frame.render_widget(Block::new().style(Style::new().bg(palette().mantle)), area);
    let mut left = Strip::default();
    left.target(
        Target::Perform(Action::MainMenu),
        vec![Span::styled(
            format!(" {} ", Icon::App.label("lazypost")),
            badge(palette().accent),
        )],
    );
    left.push(Span::raw(" "));
    selector(
        &mut left,
        Icon::Workspace,
        palette().accent,
        app.workspace.name(),
        Action::SwitchWorkspace,
    );
    left.push(Span::raw(" "));
    let (environment, color) = match app.env_name() {
        Some(name) => (name.to_string(), palette().green),
        None => ("no env".to_string(), palette().muted),
    };
    selector(
        &mut left,
        Icon::Environment,
        color,
        environment,
        Action::SelectEnvironment,
    );
    let left_width = left.width();
    left.render(frame, app, area);

    let mut right = Strip::default();
    right
        .button(Icon::Search, "Find", Action::FindRequest)
        .push(Span::raw(" "))
        .button(Icon::Run, "Run all", Action::RunAll)
        .push(Span::raw(" "))
        .icon_button(Icon::Import, Action::ImportClipboard)
        .icon_button(Icon::Variables, Action::ShowVariables)
        .icon_button(Icon::Theme, Action::SelectTheme)
        .icon_button(Icon::Help, Action::Help)
        .icon_button(Icon::Quit, Action::Quit);
    if left_width + right.width() < area.width {
        right.render_right(frame, app, area);
    }
}

fn selector(strip: &mut Strip, icon: Icon, color: Color, name: String, action: Action) {
    let base = Style::new().bg(palette().surface);
    strip.target(
        Target::Perform(action),
        vec![
            Span::styled(format!(" {} ", icon.glyph()), base.fg(color)),
            Span::styled(name, bold(palette().text).bg(palette().surface)),
            Span::styled(
                format!(" {} ", Icon::ChevronDown.glyph()),
                base.fg(palette().muted),
            ),
        ],
    );
}

struct TabView {
    label: Vec<Span<'static>>,
    close: Span<'static>,
    path: PathBuf,
}

impl TabView {
    fn width(&self) -> usize {
        self.label
            .iter()
            .chain([&self.close])
            .map(|span| span.content.width())
            .sum()
    }
}

pub fn render_tabs(frame: &mut Frame, area: Rect, app: &App) {
    frame.render_widget(Block::new().style(Style::new().bg(palette().mantle)), area);
    let tabs: Vec<TabView> = app
        .open_tabs()
        .iter()
        .map(|tab| tab_view(app, tab, Some(&tab.path) == app.selected.as_ref()))
        .collect();
    let available = usize::from(area.width).saturating_sub(8);
    let active = tabs
        .iter()
        .position(|tab| app.selected.as_ref() == Some(&tab.path))
        .unwrap_or(0);
    let mut first = 0;
    while first < active
        && tabs[first..=active]
            .iter()
            .map(TabView::width)
            .sum::<usize>()
            > available
    {
        first += 1;
    }
    let mut strip = Strip::default();
    if first > 0 {
        strip.target(
            Target::Perform(Action::PreviousRequestTab),
            vec![Span::styled(" ‹ ", fg(palette().muted))],
        );
    }
    let mut used = 0;
    for tab in tabs.into_iter().skip(first) {
        used += tab.width();
        if used > available {
            strip.target(
                Target::Perform(Action::NextRequestTab),
                vec![Span::styled(" › ", fg(palette().muted))],
            );
            break;
        }
        strip.target(Target::Tab(tab.path.clone()), tab.label);
        strip.target(Target::CloseTab(tab.path), vec![tab.close]);
    }
    strip.icon_button(Icon::Add, Action::NewRequest);
    strip.render(frame, app, area);
}

fn tab_view(app: &App, tab: &OpenTab, active: bool) -> TabView {
    let background = if active {
        palette().base
    } else {
        palette().mantle
    };
    let base = Style::new().bg(background);
    let (method, color) = match app.workspace.request(&tab.path) {
        Some(def) => {
            let verb = def.verb();
            (theme::method_label(&verb), theme::method(&verb))
        }
        None => ("ERR ".to_string(), palette().red),
    };
    let mut name_style = if active {
        base.fg(palette().text).add_modifier(Modifier::BOLD)
    } else {
        base.fg(palette().subtle)
    };
    if !tab.pinned {
        name_style = name_style.add_modifier(Modifier::ITALIC);
    }
    let method_style = if active {
        base.fg(color).add_modifier(Modifier::BOLD)
    } else {
        base.fg(color)
    };
    let mut spans = vec![
        Span::styled(if active { "▌" } else { " " }, base.fg(palette().accent)),
        Span::styled(method.trim_end().to_string(), method_style),
        Span::styled(" ", base),
        Span::styled(app.workspace.request_name(&tab.path), name_style),
    ];
    let editing = app
        .editor
        .as_ref()
        .is_some_and(|editor| editor.path() == tab.path && editor.is_modified());
    let marker = if editing {
        Some(Span::styled(" ●", base.fg(palette().yellow)))
    } else if app.running.contains_key(&tab.path) {
        Some(Span::styled(
            format!(" {}", app.spinner()),
            base.fg(palette().yellow),
        ))
    } else {
        app.results.get(&tab.path).map(|output| {
            let color = if output.is_success() {
                palette().green
            } else {
                palette().red
            };
            Span::styled(" •", base.fg(color))
        })
    };
    spans.extend(marker);
    let close = Span::styled(
        format!(" {} ", Icon::Close.glyph()),
        base.fg(palette().muted),
    );
    TabView {
        label: spans,
        close,
        path: tab.path.clone(),
    }
}
