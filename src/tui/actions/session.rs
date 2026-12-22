use crate::http::{RunOutput, SavedOutput};
use crate::tui::app::App;
use crate::tui::pane::Tab;
use crate::workspace::{
    load_responses, relative_key, resolve_key, save_responses, History, Session,
};

impl App {
    pub fn restore_session(&mut self) {
        let root = self.workspace.root.clone();
        let session = Session::load(&root);
        let requests = &self.workspace.requests;
        self.tabs = session
            .tabs
            .iter()
            .map(|key| resolve_key(&root, key))
            .filter(|path| requests.contains_key(path))
            .collect();
        for key in &session.collapsed {
            self.tree.set_collapsed(&resolve_key(&root, key), true);
        }
        if let Some(tab) = session.request_tab.as_deref().and_then(Tab::named) {
            self.request.tab = tab;
        }
        if let Some(tab) = session.response_tab.as_deref().and_then(Tab::named) {
            self.response.tab = tab;
        }
        self.show_explorer = !session.hide_explorer;
        self.wrap = session.wrap;
        self.sizes.restore(session.explorer_width, session.split);
        self.saved = load_responses(&root);
        for (key, saved) in &self.saved {
            let path = resolve_key(&root, key);
            if self.workspace.requests.contains_key(&path) {
                self.results.insert(path, saved.clone().restore());
            }
        }
        let active = session
            .active
            .map(|key| resolve_key(&root, &key))
            .filter(|path| self.workspace.requests.contains_key(path));
        if let Some(path) = active {
            self.select(&path);
        }
        self.session_written = self.session_text();
    }

    pub fn save_session(&mut self) {
        let Some(text) = self.session_text() else {
            return;
        };
        if self.session_written.as_ref() == Some(&text) {
            return;
        }
        match self.session().save(&self.workspace.root) {
            Ok(()) => self.session_written = Some(text),
            Err(error) => self.fail(format!("could not save the session: {error}")),
        }
    }

    pub fn remember_result(&mut self, path: &std::path::Path, output: &RunOutput) {
        let Some(key) = relative_key(&self.workspace.root, path) else {
            return;
        };
        let saved = SavedOutput::capture(output);
        if let Err(error) = History::add(&self.workspace.root, path, saved.clone()) {
            self.fail(format!("could not save the history: {error}"));
        }
        self.saved.shift_remove(&key);
        self.saved.insert(key, saved);
        let requests = &self.workspace.requests;
        let root = &self.workspace.root;
        self.saved
            .retain(|key, _| requests.contains_key(&resolve_key(root, key)));
        if let Err(error) = save_responses(&self.workspace.root, &self.saved) {
            self.fail(format!("could not save the response: {error}"));
        }
    }

    pub fn remember_results(&mut self) {
        let root = &self.workspace.root;
        self.saved = self
            .results
            .iter()
            .filter_map(|(path, output)| {
                Some((relative_key(root, path)?, SavedOutput::capture(output)))
            })
            .collect();
        self.saved.sort_keys();
        if let Err(error) = save_responses(root, &self.saved) {
            self.fail(format!("could not save the responses: {error}"));
        }
    }

    fn session(&self) -> Session {
        let root = &self.workspace.root;
        let mut collapsed: Vec<String> = self
            .tree
            .collapsed()
            .filter_map(|path| relative_key(root, path))
            .collect();
        collapsed.sort();
        Session {
            tabs: self
                .tabs
                .iter()
                .filter_map(|path| relative_key(root, path))
                .collect(),
            active: self
                .selected
                .as_ref()
                .and_then(|path| relative_key(root, path)),
            collapsed,
            request_tab: Some(self.request.tab.title().to_lowercase()),
            response_tab: Some(self.response.tab.title().to_lowercase()),
            hide_explorer: !self.show_explorer,
            wrap: self.wrap,
            explorer_width: self.sizes.explorer(),
            split: self.sizes.split(),
        }
    }

    fn session_text(&self) -> Option<String> {
        serde_yaml::to_string(&self.session()).ok()
    }
}
