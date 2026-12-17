use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Local};
use reqwest::cookie::Jar;
use serde_json::json;

use super::client;
use super::resolve::{ResolvedRequest, Resolver};
use super::response::HttpResponse;
use super::script_request;
use super::template::RequestTemplate;
use crate::script::{Event, NextRequest, ScriptRunner, Services, TestResult, VarChange};
use crate::vars::{VarMap, Vars, RUNTIME_LAYER};
use crate::workspace::{to_var_map, FolderConfig, RequestDef, Workspace, WorkspaceConfig};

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
            config: workspace.config.clone(),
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

    pub fn vars(&self, runtime: &VarMap) -> Vars {
        let mut layers = self.layers.clone();
        layers.push((RUNTIME_LAYER.to_string(), runtime.clone()));
        if let Ok(def) = &self.def {
            if !def.vars.is_empty() {
                layers.push(("request".to_string(), to_var_map(&def.vars)));
            }
        }
        Vars::new(layers)
    }

    pub fn base_dir(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("."))
    }

    pub fn preview(&self, runtime: &VarMap) -> (Result<ResolvedRequest, String>, Vec<String>) {
        let template = match &self.def {
            Ok(def) => RequestTemplate::new(def, &self.folders, &self.config),
            Err(e) => Err(e.clone()),
        };
        let vars = self.vars(runtime);
        let mut resolver = Resolver::new(&vars, self.base_dir());
        let resolved = template.and_then(|t| resolver.resolve(&t));
        (resolved, resolver.missing())
    }

    pub fn execute(&self, runtime: &VarMap, jar: &Arc<Jar>) -> RunOutput {
        let mut output = RunOutput::default();
        let services = Services {
            request_name: self.name.clone(),
            environment: self.environment.clone(),
            send: Some(script_request::sender(
                jar.clone(),
                self.config.options.clone(),
            )),
        };
        let runner = match ScriptRunner::new(self.vars(runtime), services) {
            Ok(runner) => runner,
            Err(error) => {
                output.error = Some(format!("script engine: {error}"));
                return output;
            }
        };
        if let Err(error) = self.run_stages(&runner, jar, &mut output) {
            output.error = Some(error);
        }
        let host = runner.finish();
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
        jar: &Arc<Jar>,
        output: &mut RunOutput,
    ) -> Result<(), String> {
        let def = self
            .def
            .as_ref()
            .map_err(|e| format!("invalid request file: {e}"))?;
        let mut template = RequestTemplate::new(def, &self.folders, &self.config)?;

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
        let resolved = resolved?;
        output.sent = Some(resolved.clone());

        let response = client::send(&resolved, jar)?;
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
