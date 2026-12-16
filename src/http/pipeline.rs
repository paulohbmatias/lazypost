use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Local};
use reqwest::cookie::Jar;

use super::client;
use super::resolve::{ResolvedRequest, Resolver};
use super::response::HttpResponse;
use super::template::RequestTemplate;
use crate::script::{ScriptRunner, TestResult, VarChange};
use crate::vars::{VarMap, Vars, RUNTIME_LAYER};
use crate::workspace::{to_var_map, RequestDef, WorkspaceConfig};

#[derive(Debug, Clone)]
pub struct Job {
    pub path: PathBuf,
    pub def: Result<RequestDef, String>,
    pub config: WorkspaceConfig,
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
    label: &'static str,
    code: &'a str,
}

fn stages<'a>(collection: Option<&'a String>, request: Option<&'a String>) -> Vec<Stage<'a>> {
    [("collection", collection), ("request", request)]
        .into_iter()
        .filter_map(|(label, code)| {
            code.filter(|c| !c.trim().is_empty())
                .map(|code| Stage { label, code })
        })
        .collect()
}

impl Job {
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
            Ok(def) => RequestTemplate::new(def, &self.config),
            Err(e) => Err(e.clone()),
        };
        let vars = self.vars(runtime);
        let mut resolver = Resolver::new(&vars, self.base_dir());
        let resolved = template.and_then(|t| resolver.resolve(&t));
        (resolved, resolver.missing())
    }

    pub fn execute(&self, runtime: &VarMap, jar: &Arc<Jar>) -> RunOutput {
        let mut output = RunOutput::default();
        let runner = ScriptRunner::new(self.vars(runtime));
        if let Err(error) = self.run_stages(&runner, jar, &mut output) {
            output.error = Some(error);
        }
        let host = runner.finish();
        output.tests = host.tests;
        output.logs = host.logs;
        output.changes = host.changes;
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
        let mut template = RequestTemplate::new(def, &self.config)?;

        for stage in stages(self.config.scripts.pre.as_ref(), def.scripts.pre.as_ref()) {
            let scope = runner
                .run(stage.code, vec![("request", template.to_script_value())])
                .map_err(|e| format!("{} pre-script: {e}", stage.label))?;
            if let Some(request) = scope.get("request") {
                template.apply_script_value(request);
            }
        }

        let vars = runner.vars();
        let mut resolver = Resolver::new(&vars, self.base_dir());
        let resolved = resolver.resolve(&template);
        output.missing = resolver.missing();
        let resolved = resolved?;
        output.sent = Some(resolved.clone());

        let response = client::send(&resolved, jar)?;
        let response_value = response.to_script_value();
        let request_value = resolved.to_script_value();
        output.response = Some(response);

        for stage in stages(self.config.scripts.post.as_ref(), def.scripts.post.as_ref()) {
            runner
                .run(
                    stage.code,
                    vec![
                        ("response", response_value.clone()),
                        ("request", request_value.clone()),
                    ],
                )
                .map_err(|e| format!("{} post-script: {e}", stage.label))?;
        }
        Ok(())
    }
}
