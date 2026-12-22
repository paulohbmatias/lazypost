use std::path::PathBuf;

use crate::tui::app::App;
use crate::tui::mode::Overlay;
use crate::tui::pane::Focus;
use crate::tui::picker::{Picker, PickerItem, PickerKind};

const NO_ENVIRONMENT: &str = "";

impl App {
    pub fn open_request_picker(&mut self) {
        let items = self
            .workspace
            .order
            .iter()
            .map(|path| PickerItem {
                badge: self
                    .workspace
                    .request(path)
                    .map(|d| d.method.to_uppercase()),
                label: self.workspace.request_name(path),
                detail: self.workspace.relative(path),
                value: path.display().to_string(),
            })
            .collect();
        self.overlay = Some(Overlay::Picker(Picker::new(
            PickerKind::Request,
            "Find request",
            items,
        )));
    }

    pub fn open_environment_picker(&mut self) {
        let mut items = vec![PickerItem {
            badge: None,
            label: "none".to_string(),
            detail: "no environment".to_string(),
            value: NO_ENVIRONMENT.to_string(),
        }];
        items.extend(self.workspace.environments.iter().map(|env| PickerItem {
            badge: (Some(env.name.as_str()) == self.env_name()).then(|| "●".to_string()),
            label: env.name.clone(),
            detail: format!("{} vars", env.vars.len()),
            value: env.name.clone(),
        }));
        self.overlay = Some(Overlay::Picker(Picker::new(
            PickerKind::Environment,
            "Select environment",
            items,
        )));
    }

    pub fn choose(&mut self, kind: PickerKind, value: String) {
        self.overlay = None;
        match kind {
            PickerKind::Request => {
                let path = PathBuf::from(value);
                self.focus = Focus::Tree;
                self.select(&path);
                self.focus = self.detail_focus;
            }
            PickerKind::Environment => {
                self.set_environment(Some(value).filter(|v| v != NO_ENVIRONMENT))
            }
            PickerKind::Workspace => self.switch_workspace(&PathBuf::from(value)),
            PickerKind::History => self.show_past_response(&value),
            PickerKind::Compare => self.compare_with_past(&value),
            PickerKind::Language => self.copy_code(&value),
            PickerKind::Icons => self.icons_command(&value),
            PickerKind::Theme => {
                self.theme_before_preview = None;
                self.choose_theme(&value);
            }
        }
    }

    pub fn set_environment(&mut self, name: Option<String>) {
        if let Some(name) = &name {
            if self.workspace.environment(name).is_none() {
                self.fail(format!("unknown environment: {name}"));
                return;
            }
        }
        self.notify(format!(
            "environment: {}",
            name.as_deref().unwrap_or("none")
        ));
        self.state.env = name;
        self.save_state();
    }
}
