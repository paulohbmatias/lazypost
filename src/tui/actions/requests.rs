use std::fs;
use std::path::{Path, PathBuf};

use crate::http::{Cancel, RunOutput};
use crate::tui::app::App;
use crate::tui::browser;
use crate::tui::mode::{Mode, Overlay, Prompt};
use crate::tui::runner::{ItemState, RunItem, Runner};
use crate::tui::worker::WorkerEvent;
use crate::workspace::{file_stem, request_template, ENVS_DIR};

impl App {
    pub fn run_current(&mut self) {
        match self.current_request() {
            Some(path) => self.run_path(path),
            None => self.notify("no request selected"),
        }
    }

    pub fn run_path(&mut self, path: PathBuf) {
        if !self.save_before_run() {
            return;
        }
        if self.running.contains_key(&path) {
            self.notify("request is already running, <C-c> cancels it");
            return;
        }
        self.pin(&path);
        self.jumps.settle_in_explorer();
        let cancel = Cancel::default();
        self.running.insert(path.clone(), cancel.clone());
        self.worker
            .run(self.job(&path), self.state.vars.clone(), cancel);
    }

    pub fn cancel_current(&mut self) {
        let running = self
            .current_request()
            .and_then(|path| self.running.get(&path));
        if let Some(cancel) = running {
            cancel.cancel();
            return;
        }
        match self.runner.as_ref().filter(|runner| runner.is_running()) {
            Some(runner) => {
                runner.cancel();
                self.notify("run cancelled");
            }
            None => self.notify("nothing is running, :q quits"),
        }
    }

    fn sign_in(&mut self, url: &str) {
        if browser::open(url) {
            self.notify("sign in with the browser to go on, <C-c> gives up");
        } else {
            match self.clipboard.copy(url.to_string()) {
                Ok(_) => {
                    self.notify("sign-in address copied: open it in a browser, <C-c> gives up")
                }
                Err(_) => self.notify(format!("open this in a browser: {url}")),
            }
        }
    }

    pub fn run_folder(&mut self) {
        let folder = match self.cursor_row() {
            Some(row) if row.is_dir => row.path,
            Some(row) => row.path.parent().map(Path::to_path_buf).unwrap_or_default(),
            None => return,
        };
        let title = match self.workspace.relative(&folder) {
            rel if rel.is_empty() => self.workspace.name(),
            rel => rel,
        };
        self.start_batch(title, self.workspace.requests_under(&folder));
    }

    pub fn run_all(&mut self) {
        self.start_batch(self.workspace.name(), self.workspace.order.clone());
    }

    fn start_batch(&mut self, title: String, paths: Vec<PathBuf>) {
        if !self.save_before_run() {
            return;
        }
        if self.runner.as_ref().is_some_and(Runner::is_running) {
            self.overlay = Some(Overlay::Runner);
            self.notify("a run is already in progress, x cancels it");
            return;
        }
        if paths.is_empty() {
            self.notify("no requests to run");
            return;
        }
        let items = paths
            .iter()
            .map(|path| RunItem {
                path: path.clone(),
                name: self.workspace.request_name(path),
                method: self
                    .workspace
                    .request(path)
                    .map(|d| d.method.to_uppercase())
                    .unwrap_or_default(),
                state: ItemState::Pending,
            })
            .collect();
        let runner = Runner::new(title, items);
        let jobs = paths.iter().map(|path| self.job(path)).collect();
        self.worker
            .run_batch(jobs, self.state.vars.clone(), runner.cancel_flag());
        self.runner = Some(runner);
        self.overlay = Some(Overlay::Runner);
    }

    pub fn process_worker_events(&mut self) {
        for event in self.worker.drain() {
            match event {
                WorkerEvent::Finished { job, output } => {
                    let cancelled = self
                        .running
                        .remove(&job.path)
                        .is_some_and(|cancel| cancel.is_cancelled());
                    if cancelled && output.response.is_none() {
                        self.notify(format!(
                            "{}: cancelled",
                            self.workspace.request_name(&job.path)
                        ));
                        continue;
                    }
                    self.notify(summary(&self.workspace.request_name(&job.path), &output));
                    self.store_result(job.path, *output);
                }
                WorkerEvent::BatchItemStarted { index } => {
                    if let Some(runner) = self.runner.as_mut() {
                        runner.mark_running(index);
                    }
                }
                WorkerEvent::BatchItemFinished { index, job, output } => {
                    if let Some(runner) = self.runner.as_mut() {
                        runner.mark_done(index, &output);
                    }
                    self.store_result(job.path, *output);
                }
                WorkerEvent::SignIn(url) => self.sign_in(&url),
                WorkerEvent::BatchFinished => {
                    if let Some(runner) = self.runner.as_mut() {
                        runner.finish();
                    }
                }
            }
        }
    }

    fn store_result(&mut self, path: PathBuf, output: RunOutput) {
        if self.state.apply(&output.changes) {
            self.save_state();
        }
        if self.selected.as_ref() == Some(&path) {
            self.response.viewport.reset();
        }
        self.remember_result(&path, &output);
        self.results.insert(path, output);
    }

    pub fn edit_current(&mut self) {
        match self.current_request() {
            Some(path) => {
                self.pin(&path);
                self.pending_edit = Some(path);
            }
            None => self.notify("no request selected"),
        }
    }

    pub fn edit_environment(&mut self) {
        let Some(name) = self.env_name().map(str::to_string) else {
            self.notify("no environment selected, <leader>s picks one");
            return;
        };
        let path = self
            .workspace
            .environment(&name)
            .and_then(|env| env.files.first().cloned())
            .unwrap_or_else(|| {
                self.workspace
                    .root
                    .join(ENVS_DIR)
                    .join(format!("{name}.yaml"))
            });
        self.open_inline(path);
    }

    pub fn prompt_new_request(&mut self) {
        let folder = match self.cursor_row() {
            Some(row) if row.is_dir => Some(row.path),
            Some(row) => row.path.parent().map(Path::to_path_buf),
            None => None,
        };
        let prefix = folder
            .map(|f| self.workspace.relative(&f))
            .filter(|rel| !rel.is_empty())
            .map(|rel| format!("{rel}/"))
            .unwrap_or_default();
        self.enter_line_mode(Mode::Prompt(Prompt::NewRequest), &prefix);
    }

    pub fn create_request(&mut self, relative: &str) {
        let relative = relative.trim().trim_start_matches(['/', '\\']);
        if relative.is_empty() || relative.ends_with('/') {
            self.fail("type a file name, like users/create");
            return;
        }
        let file = if relative.ends_with(".yaml") || relative.ends_with(".yml") {
            relative.to_string()
        } else {
            format!("{relative}.yaml")
        };
        let path = self.workspace.root.join(&file);
        if path.exists() {
            self.fail(format!("{file} already exists"));
            return;
        }
        let created = path
            .parent()
            .map(fs::create_dir_all)
            .transpose()
            .and_then(|_| fs::write(&path, request_template(&title_from_path(&path))));
        if let Err(error) = created {
            self.fail(format!("could not create {file}: {error}"));
            return;
        }
        self.reload(false);
        self.select(&path);
        self.open_inline(path);
    }

    pub fn prompt_delete(&mut self) {
        match self.cursor_row() {
            Some(row) if !row.is_dir => self.mode = Mode::Prompt(Prompt::ConfirmDelete(row.path)),
            Some(_) => self.notify("only request files can be deleted here"),
            None => {}
        }
    }

    pub fn delete_request(&mut self, path: &Path) {
        match fs::remove_file(path) {
            Ok(()) => {
                self.results.remove(path);
                let rel = self.workspace.relative(path);
                self.reload(false);
                self.notify(format!("deleted {rel}"));
            }
            Err(error) => self.fail(format!("could not delete: {error}")),
        }
    }
}

fn summary(name: &str, output: &RunOutput) -> String {
    let mut text = match (&output.response, &output.error) {
        (Some(response), _) => format!(
            "{name}: {} {} · {} ms",
            response.status,
            response.reason,
            response.elapsed_ms()
        ),
        (None, Some(error)) => format!("{name}: {error}"),
        (None, None) => name.to_string(),
    };
    if !output.tests.is_empty() {
        text.push_str(&format!(
            " · tests {}/{}",
            output.passed(),
            output.tests.len()
        ));
    }
    text
}

fn title_from_path(path: &Path) -> String {
    let stem = file_stem(path);
    let words = stem.replace(['-', '_'], " ");
    let mut chars = words.trim().chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "New request".to_string(),
    }
}
