use super::super::picker::{Picker, PickerItem, PickerKind};
use crate::interop::codegen::{Language, LANGUAGES};
use crate::tui::app::App;
use crate::tui::mode::Overlay;
use crate::tui::pane::{Focus, ResponseTab};

impl App {
    pub fn copy_content(&mut self) {
        let text = match self.focus {
            Focus::Tree => return self.copy_path(),
            Focus::Response if self.response.tab == ResponseTab::Body => self
                .result()
                .and_then(|r| r.response.as_ref())
                .map(|r| r.text.clone()),
            focus => Some(self.content(focus).full_text()),
        };
        match text {
            Some(text) => {
                self.copy(text, "content");
                if self.reader_has_focus() {
                    self.reader(self.focus).editor.flash_all();
                }
            }
            None => self.notify("nothing to copy"),
        }
    }

    pub fn copy_curl(&mut self) {
        self.copy_code("curl");
    }

    pub fn open_language_picker(&mut self) {
        if self.current_request().is_none() {
            return self.notify("no request selected");
        }
        let items = LANGUAGES
            .iter()
            .map(|language| PickerItem {
                badge: None,
                label: language.label.to_string(),
                detail: String::new(),
                value: language.id.to_string(),
            })
            .collect();
        self.overlay = Some(Overlay::Picker(Picker::new(
            PickerKind::Language,
            "Copy as code",
            items,
        )));
    }

    pub fn copy_code(&mut self, name: &str) {
        let language = match Language::find(name) {
            Ok(language) => language,
            Err(error) => return self.fail(error),
        };
        let mut warnings = Vec::new();
        self.copy_resolved(&format!("{} code", language.label), |request| {
            let code = language.generate(request);
            warnings = code.warnings;
            code.text
        });
        if !warnings.is_empty() {
            self.fail(format!(
                "copied {} code, {}",
                language.label,
                warnings.join("; ")
            ));
        }
    }

    pub fn copy_url(&mut self) {
        self.copy_resolved("url", |request| request.url.clone());
    }

    pub fn copy_path(&mut self) {
        match self
            .cursor_row()
            .map(|r| r.path)
            .or_else(|| self.selected.clone())
        {
            Some(path) => self.copy(path.display().to_string(), "path"),
            None => self.notify("nothing to copy"),
        }
    }

    fn copy_resolved(
        &mut self,
        what: &str,
        render: impl FnOnce(&crate::http::ResolvedRequest) -> String,
    ) {
        let Some(path) = self.current_request() else {
            self.notify("no request selected");
            return;
        };
        let (resolved, missing) = self
            .job(&path)
            .preview_with_token(&self.state, self.worker.session());
        match resolved {
            Ok(request) => {
                self.copy(render(&request), what);
                if !missing.is_empty() {
                    self.fail(format!(
                        "copied {what}, but these vars are missing: {}",
                        missing.join(", ")
                    ));
                }
            }
            Err(error) => self.fail(error),
        }
    }

    fn copy(&mut self, text: String, what: &str) {
        match self.clipboard.copy(text) {
            Ok(
                super::super::clipboard::Copied::System | super::super::clipboard::Copied::Internal,
            ) => self.notify(format!("copied {what}")),
            Ok(super::super::clipboard::Copied::Terminal) => {
                self.notify(format!("copied {what} through the terminal"))
            }
            Err(error) => self.fail(format!("clipboard: {error}")),
        }
    }
}
