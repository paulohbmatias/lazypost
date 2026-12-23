use std::time::{Duration, Instant};

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};

use crate::tui::app::App;
use crate::tui::clipboard::Clipboard;
use crate::tui::editor::Editor;
use crate::tui::hits::{Surface, Target};
use crate::tui::menu;
use crate::tui::mode::{Mode, Overlay, Prompt};
use crate::tui::pane::Focus;

const MULTI_CLICK: Duration = Duration::from_millis(400);
const WHEEL_LINES: usize = 3;

#[derive(Debug, Clone, Copy)]
pub enum Drag {
    Text(Surface, Rect),
    ExplorerEdge,
    SplitEdge,
}

#[derive(Debug, Clone, Copy)]
pub struct Click {
    at: Position,
    when: Instant,
    count: u8,
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn wheel(kind: MouseEventKind) -> Option<isize> {
    match kind {
        MouseEventKind::ScrollDown => Some(1),
        MouseEventKind::ScrollUp => Some(-1),
        _ => None,
    }
}

impl App {
    pub fn handle_mouse(&mut self, event: MouseEvent) {
        let at = Position::new(event.column, event.row);
        self.hits.point(Some(at));
        if matches!(event.kind, MouseEventKind::Moved) {
            return;
        }
        self.ensure_settled();
        if let Some(direction) = wheel(event.kind) {
            self.scroll_at(at, direction);
        } else {
            match event.kind {
                MouseEventKind::Down(button) => {
                    if self.press_suggestion(at) {
                        return self.track_location();
                    }
                    if matches!(self.mode, Mode::Prompt(_)) {
                        return self.press_dialog(at);
                    }
                    if self.mode != Mode::Normal {
                        self.handle_key(key(KeyCode::Esc));
                    }
                    self.keys.pending = None;
                    match button {
                        MouseButton::Left => self.press(at),
                        MouseButton::Right => self.press_right(at),
                        MouseButton::Middle => self.press_middle(at),
                    }
                }
                MouseEventKind::Drag(MouseButton::Left) => self.drag(at),
                MouseEventKind::Up(_) => self.dragging = None,
                _ => {}
            }
        }
        self.track_location();
    }

    fn count_click(&mut self, at: Position) -> u8 {
        let count = match self.last_click {
            Some(last) if last.at == at && last.when.elapsed() < MULTI_CLICK => last.count % 3 + 1,
            _ => 1,
        };
        self.last_click = Some(Click {
            at,
            when: Instant::now(),
            count,
        });
        count
    }

    fn press(&mut self, at: Position) {
        let count = self.count_click(at);
        let Some((area, target)) = self.hits.at(at) else {
            return;
        };
        match target {
            Target::Perform(action) => self.perform(action, 1),
            Target::Explorer => self.focus_explorer(),
            Target::ExplorerRow(row) => self.press_row(row, count),
            Target::Tab(path) => {
                self.jumps.settle_in_explorer();
                self.select(&path);
                if count == 2 {
                    self.pin(&path);
                }
            }
            Target::CloseTab(path) => self.close_tab_at(&path),
            Target::RequestSection(tab) => {
                self.focus_detail(Focus::Request);
                self.request.tab = tab;
            }
            Target::ResponseSection(tab) => {
                self.focus_detail(Focus::Response);
                self.response.tab = tab;
            }
            Target::Pane(focus) => self.focus_detail(focus),
            Target::Text(surface) => self.press_text(surface, area, at, count),
            Target::ExplorerEdge => self.dragging = Some(Drag::ExplorerEdge),
            Target::SplitEdge => self.dragging = Some(Drag::SplitEdge),
            Target::Outside | Target::Dismiss => self.handle_key(key(KeyCode::Esc)),
            Target::Popup | Target::Accept | Target::Suggestion(_) => {}
            Target::PopupRow(row) => self.press_popup_row(row, count),
        }
    }

    fn press_dialog(&mut self, at: Position) {
        let accept = match self.mode {
            Mode::Prompt(Prompt::ConfirmDelete(_)) => KeyCode::Char('y'),
            _ => KeyCode::Enter,
        };
        match self.hits.at(at).map(|(_, target)| target) {
            Some(Target::Accept) => self.handle_key(key(accept)),
            Some(Target::Popup) => {}
            _ => self.handle_key(key(KeyCode::Esc)),
        }
    }

    fn press_row(&mut self, row: usize, count: u8) {
        self.focus_explorer();
        let rows = self.rows();
        let Some(clicked) = rows.get(row) else {
            return;
        };
        self.jumps.settle_in_explorer();
        self.tree.move_to(row, rows.len());
        self.sync_selection();
        if clicked.is_dir {
            if count == 1 || count == 2 {
                self.tree.toggle(&clicked.path);
            }
        } else if count == 2 {
            self.pin(&clicked.path);
        }
    }

    fn press_popup_row(&mut self, row: usize, count: u8) {
        let activates = match self.overlay.as_mut() {
            Some(Overlay::Picker(picker)) => {
                picker.cursor = row;
                true
            }
            Some(Overlay::Menu(menu)) => {
                menu.cursor = row;
                menu.selected().is_some()
            }
            Some(Overlay::Variables { cursor }) => {
                *cursor = row;
                count == 2
            }
            Some(Overlay::Runner) => {
                if let Some(runner) = self.runner.as_mut() {
                    runner.cursor = row;
                }
                count == 2
            }
            _ => false,
        };
        if activates {
            self.handle_key(key(KeyCode::Enter));
        }
    }

    fn press_text(&mut self, surface: Surface, area: Rect, at: Position, count: u8) {
        if let Surface::Pane(focus) = surface {
            self.focus_detail(focus);
        }
        let offset = (usize::from(at.x - area.x), usize::from(at.y - area.y));
        self.with_editor(surface, |editor, _| editor.click(offset.0, offset.1));
        let keys = match count {
            2 => "viw",
            3 => "V",
            _ => "",
        };
        self.with_editor(surface, |editor, clipboard| {
            for c in keys.chars() {
                editor.handle(key(KeyCode::Char(c)), clipboard);
            }
        });
        self.dragging = Some(Drag::Text(surface, area));
    }

    fn press_right(&mut self, at: Position) {
        if self.overlay.is_some() {
            return self.handle_key(key(KeyCode::Esc));
        }
        match self.hits.at(at).map(|(_, target)| target) {
            Some(Target::ExplorerRow(row)) => {
                self.focus_explorer();
                let len = self.rows().len();
                self.tree.move_to(row, len);
                self.sync_selection();
                self.open_context_menu(Some(at));
            }
            Some(Target::Tab(path) | Target::CloseTab(path)) => {
                self.jumps.settle_in_explorer();
                self.select(&path);
                let name = self.workspace.request_name(&path);
                self.open_menu(name, menu::TAB, Some(at));
            }
            Some(Target::Text(Surface::Pane(focus)) | Target::Pane(focus)) => {
                self.focus_detail(focus);
                self.open_context_menu(Some(at));
            }
            Some(Target::RequestSection(_)) => {
                self.focus_detail(Focus::Request);
                self.open_context_menu(Some(at));
            }
            Some(Target::ResponseSection(_)) => {
                self.focus_detail(Focus::Response);
                self.open_context_menu(Some(at));
            }
            _ => self.open_menu("lazypost".to_string(), menu::MAIN, Some(at)),
        }
    }

    fn press_middle(&mut self, at: Position) {
        if let Some((_, Target::Tab(path) | Target::CloseTab(path))) = self.hits.at(at) {
            self.close_tab_at(&path);
        }
    }

    fn drag(&mut self, at: Position) {
        match self.dragging {
            Some(Drag::Text(surface, area)) => {
                let x = at.x.clamp(area.x, area.right().saturating_sub(1)) - area.x;
                let y = at.y.clamp(area.y, area.bottom().saturating_sub(1)) - area.y;
                self.with_editor(surface, |editor, _| {
                    editor.drag(usize::from(x), usize::from(y))
                });
            }
            Some(Drag::ExplorerEdge) => self.sizes.drag_explorer(at.x),
            Some(Drag::SplitEdge) => self.sizes.drag_split(at.y),
            None => {}
        }
    }

    fn scroll_at(&mut self, at: Position, direction: isize) {
        let step = if direction > 0 {
            KeyCode::Down
        } else {
            KeyCode::Up
        };
        let target = self.hits.at(at).map(|(_, target)| target);
        if let Some(Target::Suggestion(_)) = target {
            return self.assist.move_by(direction);
        }
        self.assist.close();
        if let Some(Target::Text(surface)) = target {
            let lines = direction * WHEEL_LINES as isize;
            self.with_editor(surface, |editor, _| editor.scroll_lines(lines));
            return;
        }
        match (&self.overlay, target) {
            (Some(Overlay::Help { .. } | Overlay::Runner | Overlay::Variables { .. }), _) => {
                for _ in 0..WHEEL_LINES {
                    self.handle_key(key(step));
                }
            }
            (Some(_), _) => self.handle_key(key(step)),
            (None, Some(Target::Explorer | Target::ExplorerRow(_))) => {
                self.tree
                    .scroll_by(direction * WHEEL_LINES as isize, self.rows().len());
            }
            (None, Some(Target::Tab(_) | Target::CloseTab(_))) => self.cycle_open_tab(direction),
            _ => {}
        }
    }

    pub fn with_editor<R>(
        &mut self,
        surface: Surface,
        work: impl FnOnce(&mut Editor, &mut Clipboard) -> R,
    ) -> Option<R> {
        match surface {
            Surface::Value => match self.overlay.as_mut() {
                Some(Overlay::Value(view)) => Some(work(&mut view.editor, &mut self.clipboard)),
                _ => None,
            },
            Surface::Pane(Focus::Tree) => None,
            Surface::Pane(Focus::Request) if self.editor.is_some() => self
                .editor
                .as_mut()
                .map(|editor| work(editor, &mut self.clipboard)),
            Surface::Pane(focus) => {
                self.reader(focus);
                self.readers
                    .borrow_mut()
                    .editor_mut(focus)
                    .map(|editor| work(editor, &mut self.clipboard))
            }
        }
    }
}
