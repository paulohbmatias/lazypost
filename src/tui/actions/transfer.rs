use std::path::{Path, PathBuf};

use serde_json::json;

use crate::interop::postman::{Exporter, SCHEMA};
use crate::interop::{self, ExportOptions, Report};
use crate::tui::app::App;

impl App {
    pub fn cursor_folder(&self) -> PathBuf {
        match self.cursor_row() {
            Some(row) if row.is_dir => row.path,
            Some(row) => row
                .path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| self.workspace.root.clone()),
            None => self.workspace.root.clone(),
        }
    }

    pub fn import_command(&mut self, argument: &str) {
        let argument = argument.trim();
        if argument.is_empty() {
            return self.import_clipboard();
        }
        let path = self.workspace.root.join(argument);
        let target = self.cursor_folder();
        let result = interop::import_file(&path, &self.workspace.root, &target);
        self.finish_import(result);
    }

    pub fn import_clipboard(&mut self) {
        let text = match self.clipboard.paste() {
            Ok(text) if !text.trim().is_empty() => text,
            Ok(_) => return self.fail("the clipboard is empty"),
            Err(error) => return self.fail(format!("clipboard: {error}")),
        };
        self.import_text(&text);
    }

    pub fn import_text(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let target = self.cursor_folder();
        let result = interop::import_text(text, &self.workspace.root, &target);
        self.finish_import(result);
    }

    fn finish_import(&mut self, result: anyhow::Result<Report>) {
        let report = match result {
            Ok(report) => report,
            Err(error) => return self.fail(format!("import failed: {error}")),
        };
        self.reload(false);
        let first_request = report.created.iter().find_map(|path| {
            if self.workspace.requests.contains_key(path) {
                Some(path.clone())
            } else {
                self.workspace.requests_under(path).into_iter().next()
            }
        });
        if let Some(path) = first_request {
            self.select(&path);
        }
        let mut message = format!("imported {}", report.summary);
        if !report.warnings.is_empty() {
            message.push_str(&format!(
                " ({} warnings: {})",
                report.warnings.len(),
                report.warnings.join("; ")
            ));
        }
        self.notify(message);
    }

    pub fn export_command(&mut self, argument: &str) {
        let argument = argument.trim();
        let output = if argument.is_empty() {
            interop::default_collection_path(&self.workspace)
        } else {
            self.workspace.root.join(argument)
        };
        let environments = self
            .env_name()
            .and_then(|name| self.workspace.environment(name))
            .into_iter()
            .collect();
        let options = ExportOptions {
            output,
            environments,
            globals: !self.workspace.globals.is_empty(),
        };
        match interop::export_postman(&self.workspace, &options) {
            Ok(report) => {
                let files: Vec<String> = report
                    .created
                    .iter()
                    .map(|p| self.workspace.relative(p))
                    .collect();
                let mut message = format!("exported to {}", files.join(", "));
                if !report.warnings.is_empty() {
                    message.push_str(&format!(" ({})", report.warnings.join("; ")));
                }
                self.notify(message);
            }
            Err(error) => self.fail(format!("export failed: {error}")),
        }
    }

    pub fn copy_postman(&mut self) {
        let Some(path) = self.current_request() else {
            return self.notify("no request selected");
        };
        let Some(def) = self.workspace.request(&path).cloned() else {
            return self.fail("the request file has errors");
        };
        let name = def.display_name(&path);
        let item = Exporter::new(&self.workspace).request(&def, &name);
        let collection = json!({
            "info": { "name": name, "schema": SCHEMA },
            "item": [item],
        });
        match serde_json::to_string_pretty(&collection) {
            Ok(text) => match self.clipboard.copy(text).map(|_| ()) {
                Ok(()) => self.notify(
                    "copied as a Postman collection: paste it in Postman > Import > Raw text",
                ),
                Err(error) => self.fail(format!("clipboard: {error}")),
            },
            Err(error) => self.fail(error.to_string()),
        }
    }
}
