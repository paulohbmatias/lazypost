use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Position;

use crate::settings::Settings;
use crate::tui::app::App;
use crate::tui::editor::EditorMode;
use crate::tui::hits::Surface;
use crate::tui::icons::{self, Icon, IconSet};
use crate::tui::menu::{self, Menu, MenuItem};
use crate::tui::mode::{Mode, Overlay, Prompt};
use crate::tui::pane::Focus;
use crate::tui::picker::{Picker, PickerItem, PickerKind};

impl App {
    pub fn open_menu(&mut self, title: String, items: &'static [MenuItem], at: Option<Position>) {
        self.overlay = Some(Overlay::Menu(Menu::new(title, items, at)));
    }

    pub fn open_context_menu(&mut self, at: Option<Position>) {
        let (title, items) = match self.focus {
            Focus::Tree => match self.cursor_row() {
                Some(row) if row.is_dir => (row.name, menu::FOLDER),
                Some(row) => (row.name, menu::REQUEST),
                None => ("lazypost".to_string(), menu::MAIN),
            },
            Focus::Request => ("Request".to_string(), menu::REQUEST_PANE),
            Focus::Response => ("Response".to_string(), menu::RESPONSE_PANE),
        };
        self.open_menu(title, items, at);
    }

    pub fn copy_selection(&mut self) {
        let surface = Surface::Pane(self.focus);
        let copies = self.clipboard.copies();
        let selecting = self.with_editor(surface, |editor, clipboard| {
            let selecting = matches!(editor.mode(), EditorMode::Visual { .. });
            if selecting {
                editor.handle(
                    KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE),
                    clipboard,
                );
            }
            selecting
        });
        if self.clipboard.copies() != copies {
            self.notify(self.clipboard.describe_last());
        } else if selecting != Some(true) {
            self.notify("select something first: drag the mouse, or v and a motion");
        }
    }

    pub fn prompt_save_response(&mut self) {
        let has_body = self
            .result()
            .is_some_and(|output| output.response.is_some());
        if has_body {
            self.enter_line_mode(Mode::Prompt(Prompt::SaveResponse), "");
        } else {
            self.notify("no response to save");
        }
    }

    pub fn apply_saved_interface(&mut self) {
        let env = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let settings = Settings::load(self.settings_path.as_ref());
        self.mouse = settings.mouse.unwrap_or(true);
        self.assist.automatic = settings.complete.unwrap_or(true);
        let wanted = env(icons::ICONS_VARIABLE).or(settings.icons);
        match wanted.as_deref().map(IconSet::named) {
            Some(Some(set)) => icons::set_icons(set),
            Some(None) => {
                icons::set_icons(IconSet::detect(env));
                self.fail("unknown icon set: use nerd or unicode");
            }
            None => icons::set_icons(IconSet::detect(env)),
        }
    }

    pub fn open_icon_picker(&mut self) {
        let sample = [
            Icon::App,
            Icon::Folder,
            Icon::Send,
            Icon::Environment,
            Icon::Copy,
            Icon::Search,
        ];
        let items = IconSet::ALL
            .iter()
            .map(|set| {
                let glyphs: Vec<&str> = sample.iter().map(|icon| icon.glyph_in(*set)).collect();
                PickerItem {
                    badge: (*set == icons::current()).then(|| "●".to_string()),
                    label: format!("{:<8} {}", set.name(), glyphs.join("  ")),
                    detail: match set {
                        IconSet::Nerd => "needs a Nerd Font; boxes mean yours is not one",
                        IconSet::Unicode => "works with any font",
                    }
                    .to_string(),
                    value: set.name().to_string(),
                }
            })
            .collect();
        self.overlay = Some(Overlay::Picker(Picker::new(
            PickerKind::Icons,
            "Icons",
            items,
        )));
    }

    pub fn icons_command(&mut self, argument: &str) {
        if argument.is_empty() {
            return self.open_icon_picker();
        }
        let Some(set) = IconSet::named(argument) else {
            return self.fail(format!("unknown icon set: {argument} (nerd or unicode)"));
        };
        icons::set_icons(set);
        self.remember_setting(format!("icons: {}", set.name()), |settings| {
            settings.icons = Some(set.name().to_string());
        });
    }

    pub fn set_mouse(&mut self, enabled: bool) {
        self.mouse = enabled;
        let text = if enabled { "mouse on" } else { "mouse off" };
        self.remember_setting(text.to_string(), |settings| settings.mouse = Some(enabled));
    }

    pub fn set_complete(&mut self, enabled: bool) {
        self.assist.automatic = enabled;
        let text = if enabled {
            "suggestions while you type"
        } else {
            "suggestions only with <C-Space>"
        };
        self.remember_setting(text.to_string(), |settings| {
            settings.complete = Some(enabled)
        });
    }

    fn remember_setting(&mut self, text: String, change: impl FnOnce(&mut Settings)) {
        let Some(path) = self.settings_path.clone() else {
            return self.notify(text);
        };
        let mut settings = Settings::load(Some(&path));
        change(&mut settings);
        match settings.save(&path) {
            Ok(()) => self.notify(text),
            Err(error) => self.fail(format!("{text}, not saved: {error:#}")),
        }
    }
}
