use crate::settings::Settings;
use crate::tui::app::App;
use crate::tui::mode::Overlay;
use crate::tui::picker::{Picker, PickerItem, PickerKind};
use crate::tui::theme::{self, palette, PALETTES};

pub const THEME_VARIABLE: &str = "LAZYPOST_THEME";

impl App {
    pub fn apply_saved_theme(&mut self) {
        let wanted = std::env::var(THEME_VARIABLE)
            .ok()
            .filter(|name| !name.trim().is_empty())
            .or_else(|| Settings::load(self.settings_path.as_ref()).theme);
        if let Some(name) = wanted {
            if !theme::set_theme(&name) {
                self.fail(format!("unknown theme: {name}"));
            }
        }
    }

    pub fn open_theme_picker(&mut self) {
        let current = palette().name;
        let items: Vec<PickerItem> = PALETTES
            .iter()
            .map(|p| PickerItem {
                badge: (p.name == current).then(|| "●".to_string()),
                label: p.name.to_string(),
                detail: match (p.light, p.name == theme::DEFAULT_THEME) {
                    (true, _) => "light",
                    (false, true) => "dark, default",
                    (false, false) => "dark",
                }
                .to_string(),
                value: p.name.to_string(),
            })
            .collect();
        let mut picker = Picker::new(PickerKind::Theme, "Theme", items);
        if let Some(index) = picker
            .matches
            .iter()
            .position(|&i| PALETTES[i].name == current)
        {
            picker.cursor = index;
        }
        self.theme_before_preview = Some(current);
        self.overlay = Some(Overlay::Picker(picker));
    }

    pub fn preview_theme(&self, picker: &Picker) {
        if picker.kind == PickerKind::Theme {
            if let Some(item) = picker.selected() {
                theme::set_theme(&item.value);
            }
        }
    }

    pub fn cancel_theme_preview(&mut self) {
        if let Some(name) = self.theme_before_preview.take() {
            theme::set_theme(name);
        }
    }

    pub fn choose_theme(&mut self, name: &str) {
        if !theme::set_theme(name) {
            let names: Vec<_> = theme::theme_names().collect();
            return self.fail(format!("unknown theme: {name} (try {})", names.join(", ")));
        }
        let chosen = palette().name;
        let Some(path) = self.settings_path.clone() else {
            return self.notify(format!("theme: {chosen}"));
        };
        let mut settings = Settings::load(Some(&path));
        settings.theme = Some(chosen.to_string());
        match settings.save(&path) {
            Ok(()) => self.notify(format!("theme: {chosen}, saved to {}", path.display())),
            Err(error) => self.fail(format!("theme: {chosen}, not saved: {error:#}")),
        }
    }

    pub fn theme_command(&mut self, argument: &str) {
        if argument.is_empty() {
            self.open_theme_picker();
        } else {
            self.choose_theme(argument);
        }
    }
}
