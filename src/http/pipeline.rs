use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use serde_json::json;

use super::client;
use super::iteration::Iteration;
use super::oauth2;
use super::resolve::{ResolvedRequest, Resolver};
use super::response::HttpResponse;
use super::script_request;
use super::session::HttpSession;
use super::template::RequestTemplate;
use super::visual::Visual;
use crate::script::{Event, NextRequest, ScriptRunner, Services, TestResult, VarChange};
use crate::vars::{Scope, VarMap, Vars, COLLECTION_LAYER, DATA_LAYER, GLOBALS_LAYER};
use crate::workspace::{to_var_map, FolderConfig, RequestDef, State, Workspace, WorkspaceConfig};

#[derive(Debug, Clone)]
pub struct Job {
    pub path: PathBuf,
    pub name: String,
    pub environment: Option<String>,
    pub def: Result<RequestDef, String>,
    pub config: WorkspaceConfig,
    pub folders: Vec<FolderConfig>,
    pub layers: Vec<(String, VarMap)>,
}

#[derive(Debug, Clone, Default)]
pub struct RunOutput {
    pub sent: Option<ResolvedRequest>,
    pub response: Option<HttpResponse>,
    pub tests: Vec<TestResult>,
    pub logs: Vec<String>,
    pub changes: Vec<VarChange>,
    pub missing: Vec<String>,
    pub error: Option<String>,
    pub skipped: bool,
    pub next: Option<NextRequest>,
    pub finished_at: Option<DateTime<Local>>,
    pub visual: Option<Visual>,
    pub iteration: Option<String>,
}

impl RunOutput {
    pub fn passed(&self) -> usize {
        self.tests.iter().filter(|t| t.passed).count()
    }

    pub fn failed(&self) -> usize {
        self.tests.len() - self.passed()
    }

    pub fn is_success(&self) -> bool {
        self.error.is_none() && self.failed() == 0
    }
}

struct Stage<'a> {
    label: String,
    code: &'a str,
}

impl Job {
    pub fn new(workspace: &Workspace, path: &Path, env: Option<&str>) -> Job {
        let folders: Vec<FolderConfig> =
            workspace.folder_chain(path).into_iter().cloned().collect();
        let mut config = workspace.config.clone();
        config.options = config.options.anchored(&workspace.root);
        let mut layers = workspace.base_layers(env);
        let folder_layers = folders.iter().filter(|f| !f.vars.is_empty()).map(|folder| {
            (
                format!("folder:{}", folder.name.as_deref().unwrap_or("")),
                to_var_map(&folder.vars),
            )
        });
        let position = layers.len().saturating_sub(1);
        layers.splice(position..position, folder_layers);
        Job {
            path: path.to_path_buf(),
            name: workspace.request_name(path),
            environment: env.map(str::to_string),
            def: workspace
                .requests
                .get(path)
                .map(|loaded| loaded.def.clone())
                .unwrap_or_else(|| Err("request not found".into())),
            config,
            folders,
            layers,
        }
    }

    fn stages<'a>(
        &'a self,
        def: &'a RequestDef,
        pick: fn(&crate::workspace::Scripts) -> Option<&String>,
    ) -> Vec<Stage<'a>> {
        let collection = std::iter::once(("collection".to_string(), pick(&self.config.scripts)));
        let folders = self.folders.iter().map(|folder| {
            (
                format!("folder {}", folder.name.as_deref().unwrap_or("")),
                pick(&folder.scripts),
            )
        });
        let request = std::iter::once(("request".to_string(), pick(&def.scripts)));
        collection
            .chain(folders)
            .chain(request)
            .filter_map(|(label, code)| {
                code.filter(|c| !c.trim().is_empty())
                    .map(|code| Stage { label, code })
            })
            .collect()
    }

    pub fn vars(&self, state: &State) -> Vars {
        self.vars_in(state, &Iteration::default())
    }

    fn vars_in(&self, state: &State, iteration: &Iteration) -> Vars {
        let mut layers = layered(self.layers.clone(), state, self.environment.as_deref());
        if let Ok(def) = &self.def {
            if !def.vars.is_empty() {
                layers.push(("request".to_string(), to_var_map(&def.vars)));
            }
        }
        if !iteration.data.is_empty() {
            layers.push((DATA_LAYER.to_string(), iteration.vars()));
        }
        Vars::new(layers)
    }

    pub fn base_dir(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("."))
    }

    fn template(&self, def: &RequestDef) -> Result<RequestTemplate, String> {
        let mut template = RequestTemplate::new(def, &self.folders, &self.config)?;
        let own = def.options.anchored(self.base_dir());
        template.options = self.config.options.overridden_by(&own);
        Ok(template)
    }

    pub fn preview(&self, state: &State) -> (Result<ResolvedRequest, String>, Vec<String>) {
        let template = match &self.def {
            Ok(def) => self.template(def),
            Err(e) => Err(e.clone()),
        };
        let vars = self.vars(state);
        let mut resolver = Resolver::new(&vars, self.base_dir());
        let resolved = template.and_then(|t| resolver.resolve(&t));
        (resolved, resolver.missing())
    }

    pub fn preview_with_token(
        &self,
        state: &State,
        session: &HttpSession,
    ) -> (Result<ResolvedRequest, String>, Vec<String>) {
        let (mut resolved, missing) = self.preview(state);
        if let Ok(request) = &mut resolved {
            oauth2::apply_cached(request, &session.tokens);
        }
        (resolved, missing)
    }

    pub fn execute(
        &self,
        state: &State,
        session: &HttpSession,
        iteration: &Iteration,
    ) -> RunOutput {
        let mut output = RunOutput {
            iteration: (iteration.count > 1).then(|| iteration.label()),
            ..RunOutput::default()
        };
        let services = Services {
            request_name: self.name.clone(),
            environment: self.environment.clone(),
            send: Some(script_request::sender(
                session.with_live(None),
                self.config.options.clone(),
            )),
            cancel: session.cancel.clone(),
            iteration: iteration.clone(),
        };
        let runner = match ScriptRunner::new(self.vars_in(state, iteration), services) {
            Ok(runner) => runner,
            Err(error) => {
                output.error = Some(format!("script engine: {error}"));
                return output;
            }
        };
        if let Err(error) = self.run_stages(&runner, session, &mut output) {
            output.error = Some(error);
        }
        let host = runner.finish();
        match host
            .visualization
            .map(|v| Visual::render(&v.template, v.data))
        {
            Some(Ok(visual)) => output.visual = Some(visual),
            Some(Err(error)) => {
                output.error.get_or_insert(error);
            }
            None => {}
        }
        output.tests = host.tests;
        output.logs = host.logs;
        output.changes = host.changes;
        output.next = host.next_request;
        output.finished_at = Some(Local::now());
        output
    }

    fn run_stages(
        &self,
        runner: &ScriptRunner,
        session: &HttpSession,
        output: &mut RunOutput,
    ) -> Result<(), String> {
        let def = self
            .def
            .as_ref()
            .map_err(|e| format!("invalid request file: {e}"))?;
        let mut template = self.template(def)?;

        for stage in self.stages(def, |s| s.pre.as_ref()) {
            let bindings = json!({ "request": template.to_script_value(&self.name) });
            let request = runner
                .run(Event::PreRequest, stage.code, bindings)
                .map_err(|e| format!("{} pre-script: {e}", stage.label))?;
            template.apply_script_value(&request);
            if runner.skip_requested() {
                output.skipped = true;
                return Ok(());
            }
        }

        let vars = runner.vars();
        let mut resolver = Resolver::new(&vars, self.base_dir());
        let resolved = resolver.resolve(&template);
        output.missing = resolver.missing();
        let mut resolved = resolved?;
        output.sent = Some(resolved.clone());
        oauth2::authorize(&mut resolved, session)?;
        output.sent = Some(resolved.clone());

        let response = client::send(&resolved, session)?;
        let bindings = json!({
            "request": resolved.to_script_value(&self.name),
            "response": response.to_script_value(),
        });
        output.response = Some(response);

        for stage in self.stages(def, |s| s.post.as_ref()) {
            runner
                .run(Event::Test, stage.code, bindings.clone())
                .map_err(|e| format!("{} post-script: {e}", stage.label))?;
        }
        Ok(())
    }
}

pub fn layered(
    files: Vec<(String, VarMap)>,
    state: &State,
    env: Option<&str>,
) -> Vec<(String, VarMap)> {
    let mut layers = Vec::with_capacity(files.len() + 5);
    let saved = |scope: Scope| {
        scope
            .layer()
            .map(|layer| (layer.to_string(), state.stored(scope, env)))
    };
    for (name, map) in files {
        let after = match name.as_str() {
            GLOBALS_LAYER => Some(Scope::Globals),
            COLLECTION_LAYER => Some(Scope::Collection),
            _ => None,
        };
        layers.push((name, map));
        layers.extend(after.and_then(saved));
    }
    layers.extend(saved(Scope::Environment));
    layers.extend(saved(Scope::Runtime));
    layers.extend(saved(Scope::Vault));
    layers
}
