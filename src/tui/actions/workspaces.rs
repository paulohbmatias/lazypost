use std::path::{Path, PathBuf};

use crate::settings::Settings;
use crate::tui::app::App;
use crate::tui::mode::Overlay;
use crate::tui::picker::{Picker, PickerItem, PickerKind};
use crate::workspace::{WorkspaceConfig, CONFIG_FILE};

impl App {
    pub fn remember_workspace(&mut self) {
        let Some(path) = self.settings_path.clone() else {
            return;
        };
        let mut settings = Settings::load(Some(&path));
        settings.remember_workspace(&self.workspace.root);
        if let Err(error) = settings.save(&path) {
            self.fail(format!("could not save the recent workspaces: {error:#}"));
        }
    }

    pub fn open_workspace_picker(&mut self) {
        let settings = Settings::load(self.settings_path.as_ref());
        let current = self
            .workspace
            .root
            .canonicalize()
            .unwrap_or_else(|_| self.workspace.root.clone());
        let items: Vec<PickerItem> = settings
            .recent_workspaces()
            .map(|root| PickerItem {
                badge: same_dir(root, &current).then(|| "●".to_string()),
                label: workspace_name(root),
                detail: root.display().to_string(),
                value: root.display().to_string(),
            })
            .collect();
        if items.is_empty() {
            return self.notify("no recent workspaces yet: :workspace PATH opens one");
        }
        self.overlay = Some(Overlay::Picker(Picker::new(
            PickerKind::Workspace,
            "Workspaces",
            items,
        )));
    }

    pub fn workspace_command(&mut self, argument: &str) {
        if argument.is_empty() {
            return self.open_workspace_picker();
        }
        let path = PathBuf::from(argument);
        let path = if path.is_absolute() {
            path
        } else {
            std::env::current_dir().unwrap_or_default().join(path)
        };
        self.switch_workspace(&path);
    }

    pub fn switch_workspace(&mut self, root: &Path) {
        if !root.is_dir() {
            return self.fail(format!("not a folder: {}", root.display()));
        }
        if self.has_unsaved_changes() {
            return self.fail("save or discard the editor changes first (:w or :q!)");
        }
        if !self.running.is_empty() || self.runner.as_ref().is_some_and(|r| r.is_running()) {
            return self.fail("wait for the running requests to finish");
        }
        self.save_session();
        let settings_path = self.settings_path.take();
        let mouse = self.mouse;
        *self = App::new(root);
        self.settings_path = settings_path;
        self.mouse = mouse;
        self.remember_workspace();
        if self.notice.is_none() {
            self.notify(format!(
                "workspace: {} ({} requests)",
                self.workspace.name(),
                self.workspace.order.len()
            ));
        }
    }
}

fn same_dir(a: &Path, b: &Path) -> bool {
    a.canonicalize().ok().as_deref().unwrap_or(a) == b
}

fn workspace_name(root: &Path) -> String {
    std::fs::read_to_string(root.join(CONFIG_FILE))
        .ok()
        .and_then(|text| serde_yaml::from_str::<WorkspaceConfig>(&text).ok())
        .and_then(|config| config.name)
        .unwrap_or_else(|| {
            root.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| root.display().to_string())
        })
}
