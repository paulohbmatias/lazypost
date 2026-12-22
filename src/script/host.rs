use std::time::Duration;

use serde_json::Value;

use crate::vars::{Scope, Vars, VAULT_PREFIX};

const SLEEP_BUDGET: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarChange {
    pub scope: Scope,
    pub name: String,
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextRequest {
    Named(String),
    Stop,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Visualization {
    pub template: String,
    pub data: Value,
}

#[derive(Debug, Default)]
pub struct Host {
    pub vars: Vars,
    pub changes: Vec<VarChange>,
    pub logs: Vec<String>,
    pub tests: Vec<TestResult>,
    pub next_request: Option<NextRequest>,
    pub skip_request: bool,
    pub visualization: Option<Visualization>,
    slept: Duration,
}

impl Host {
    pub fn new(vars: Vars) -> Host {
        Host {
            vars,
            ..Host::default()
        }
    }

    pub fn get(&self, scope: Scope, name: &str) -> Option<String> {
        self.vars
            .scoped(scope)
            .get(&stored_name(scope, name))
            .map(str::to_string)
    }

    pub fn all(&self, scope: Scope) -> String {
        serde_json::to_string(&self.vars.scoped(scope).resolved()).unwrap_or_default()
    }

    pub fn set(&mut self, scope: Scope, name: &str, value: String) {
        match scope {
            Scope::All => self.vars.set_local(name, value),
            Scope::Vault | Scope::Runtime => self.store(scope, name, value),
            _ => {
                if self.vars.holds(Scope::Runtime, name) {
                    self.forget(Scope::Runtime, name);
                }
                self.store(scope, name, value);
            }
        }
    }

    fn store(&mut self, scope: Scope, name: &str, value: String) {
        let name = stored_name(scope, name);
        self.vars.set(scope, &name, value.clone());
        self.changes.push(VarChange {
            scope,
            name,
            value: Some(value),
        });
    }

    pub fn unset(&mut self, scope: Scope, name: &str) {
        match scope {
            Scope::All => self.vars.unset_local(name),
            Scope::Runtime => {
                self.vars.unset_local(name);
                for scope in Scope::STORED {
                    self.forget(scope, name);
                }
            }
            Scope::Environment => {
                self.forget(Scope::Runtime, name);
                self.forget(scope, name);
            }
            _ => self.forget(scope, name),
        }
    }

    fn forget(&mut self, scope: Scope, name: &str) {
        let name = stored_name(scope, name);
        if !self.vars.holds(scope, &name) {
            return;
        }
        self.vars.unset(scope, &name);
        self.changes.push(VarChange {
            scope,
            name,
            value: None,
        });
    }

    pub fn clear(&mut self, scope: Scope) {
        for name in self.vars.stored_names(scope) {
            self.unset(scope, &name);
        }
    }

    pub fn log(&mut self, level: &str, text: &str) {
        let line = match level {
            "log" | "info" | "debug" => text.to_string(),
            other => format!("{other}: {text}"),
        };
        self.logs.push(line);
    }

    pub fn test(&mut self, name: &str, passed: bool, message: Option<String>) {
        self.tests.push(TestResult {
            name: name.to_string(),
            passed,
            message,
        });
    }

    pub fn visualize(&mut self, template: Option<String>, data: &str) {
        self.visualization = template.map(|template| Visualization {
            template,
            data: serde_json::from_str(data).unwrap_or(Value::Null),
        });
    }

    pub fn sleep_for(&mut self, millis: f64) -> Duration {
        let wanted = Duration::from_secs_f64((millis.max(0.0)) / 1000.0);
        let allowed = wanted.min(SLEEP_BUDGET.saturating_sub(self.slept));
        self.slept += allowed;
        allowed
    }
}

fn stored_name(scope: Scope, name: &str) -> String {
    match scope {
        Scope::Vault if !name.starts_with(VAULT_PREFIX) => format!("{VAULT_PREFIX}{name}"),
        _ => name.to_string(),
    }
}
