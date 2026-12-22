use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use super::*;
use crate::tui::actions::Action;
use crate::tui::editor::EditorMode;
use crate::tui::hits::{Surface, Target};
use crate::tui::mode::{Mode, Prompt};
use crate::tui::pane::ResponseTab;

impl Harness {
    fn mouse(&mut self, kind: MouseEventKind, column: u16, row: u16) -> &mut Harness {
        self.app.handle_mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        });
        self
    }

    fn area(&mut self, target: &Target) -> Rect {
        self.screen();
        self.app
            .hits
            .find(target)
            .unwrap_or_else(|| panic!("{target:?} is not on the screen"))
    }

    fn click_with(&mut self, button: MouseButton, target: &Target) -> &mut Harness {
        let area = self.area(target);
        self.mouse(MouseEventKind::Down(button), area.x, area.y);
        self.mouse(MouseEventKind::Up(button), area.x, area.y)
    }

    fn click(&mut self, target: &Target) -> &mut Harness {
        self.click_with(MouseButton::Left, target)
    }

    fn row_of(&mut self, name: &str) -> usize {
        self.app
            .rows()
            .iter()
            .position(|row| row.name == name)
            .unwrap()
    }
}

#[test]
fn clicks_choose_requests_tabs_sections_and_buttons() {
    let mut h = Harness::new();
    let login = h.row_of("Login");
    h.click(&Target::ExplorerRow(login));
    assert_eq!(h.selected(), "02-auth/01-login.yaml");
    assert!(h.app.tabs.is_empty());
    h.click(&Target::ExplorerRow(login));
    assert_eq!(h.app.tabs.len(), 1);

    let teapot = h.row_of("I'm a teapot");
    h.click(&Target::ExplorerRow(teapot));
    let first = h.app.tabs[0].clone();
    h.click(&Target::Tab(first.clone()));
    assert_eq!(h.selected(), "02-auth/01-login.yaml");
    h.click(&Target::CloseTab(first));
    assert!(h.app.tabs.is_empty());

    h.click(&Target::ResponseSection(ResponseTab::Headers));
    assert_eq!(h.app.focus, Focus::Response);
    assert!(h.app.response.tab == ResponseTab::Headers);

    h.click(&Target::Perform(Action::SelectEnvironment));
    h.click(&Target::PopupRow(0));
    assert_eq!(h.app.env_name(), None);

    h.click(&Target::Perform(Action::Help));
    assert!(h.app.overlay.is_some());
    h.screen();
    h.mouse(MouseEventKind::Down(MouseButton::Left), 0, 0);
    assert!(h.app.overlay.is_none());
}

#[test]
fn dragging_selects_text_and_resizes_the_panes() {
    let mut h = Harness::new();
    h.app.request.tab = RequestTab::Source;
    let text = h.area(&Target::Text(Surface::Pane(Focus::Request)));
    h.mouse(MouseEventKind::Down(MouseButton::Left), text.x, text.y);
    h.mouse(MouseEventKind::Drag(MouseButton::Left), text.x + 3, text.y);
    h.mouse(MouseEventKind::Up(MouseButton::Left), text.x + 3, text.y);
    assert_eq!(
        h.app.editor_mode(),
        Some(EditorMode::Visual { line: false })
    );
    h.app.perform(Action::CopySelection, 1);
    assert_eq!(h.app.clipboard.last_copied(), Some("name"));

    let edge = h.area(&Target::ExplorerEdge);
    h.mouse(MouseEventKind::Down(MouseButton::Left), edge.x, 10);
    h.mouse(MouseEventKind::Drag(MouseButton::Left), 49, 10);
    h.mouse(MouseEventKind::Up(MouseButton::Left), 49, 10);
    assert_eq!(h.app.sizes.explorer(), Some(50));
    let before = h.area(&Target::SplitEdge);
    h.mouse(
        MouseEventKind::Down(MouseButton::Left),
        before.x + 9,
        before.y,
    );
    h.mouse(MouseEventKind::Drag(MouseButton::Left), before.x + 9, 25);
    let after = h.area(&Target::SplitEdge);
    assert!(after.y > before.y && after.y.abs_diff(25) <= 1, "{after:?}");
    h.app.save_session();
    assert_eq!(App::new(&h.root).sizes.explorer(), Some(50));
}

#[test]
fn the_wheel_scrolls_without_changing_the_request() {
    let mut h = Harness::new();
    for number in 0..60 {
        std::fs::write(
            h.root.join(format!("zz-{number:02}.yaml")),
            "url: http://localhost\n",
        )
        .unwrap();
    }
    h.app.reload(false);
    let selected = h.selected();
    assert!(!h.screen().contains("zz-30"));
    for _ in 0..12 {
        h.mouse(MouseEventKind::ScrollDown, 5, 10);
        h.screen();
    }
    assert!(h.screen().contains("zz-30"));
    assert_eq!(h.selected(), selected);
    h.keys("j");
    assert!(!h.screen().contains("zz-40"));
}

#[test]
fn right_click_opens_a_menu_and_dialogs_have_buttons() {
    let mut h = Harness::new();
    let login = h.row_of("Login");
    h.click_with(MouseButton::Right, &Target::ExplorerRow(login));
    let screen = h.screen();
    assert!(screen.contains("Duplicate"), "{screen}");
    let row = match &h.app.overlay {
        Some(Overlay::Menu(menu)) => menu
            .items
            .iter()
            .position(|item| item.action() == Some(Action::DeleteRequest))
            .unwrap(),
        other => panic!("{other:?}"),
    };
    h.click(&Target::PopupRow(row));
    assert!(matches!(h.app.mode, Mode::Prompt(Prompt::ConfirmDelete(_))));
    let file = h.root.join("02-auth/01-login.yaml");
    h.click(&Target::Dismiss);
    assert!(h.app.mode == Mode::Normal && file.exists());
    h.keys("d").click(&Target::Accept);
    assert!(!file.exists());
}

#[test]
fn renames_duplicates_and_moves_files() {
    let mut h = Harness::new();
    let login = h.root.join("02-auth/01-login.yaml");
    h.app.select(&login);
    h.app.pin(&login);
    h.keys("c");
    h.press(KeyCode::Char('u'), KeyModifiers::CONTROL)
        .keys("Sign in")
        .press(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(h.app.workspace.request_name(&login), "Sign in");
    assert!(std::fs::read_to_string(&login)
        .unwrap()
        .starts_with("name: Sign in\nmethod: POST\n"));

    h.keys("D");
    assert_eq!(h.selected(), "02-auth/01-login-copy.yaml");
    assert!(h.screen().contains("Sign in copy"));

    h.app.select(&login);
    h.keys("m");
    h.press(KeyCode::Char('u'), KeyModifiers::CONTROL)
        .keys("users/sign-in")
        .press(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(h.selected(), "users/sign-in.yaml");
    assert!(!login.exists());
    let moved = h.root.join("users").join("sign-in.yaml");
    assert_eq!(
        h.app.workspace.relative(&h.app.tabs[0]),
        "users/sign-in.yaml"
    );

    h.keys(":move ../outside")
        .press(KeyCode::Enter, KeyModifiers::NONE);
    assert!(moved.exists());
    h.keys(":mkdir reports/daily")
        .press(KeyCode::Enter, KeyModifiers::NONE);
    assert!(h.root.join("reports/daily/folder.yaml").is_file());
}
