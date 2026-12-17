use std::time::Duration;

use crate::vars::Vars;

const SLEEP_BUDGET: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub message: Option<String>,
}

pub type VarChange = (String, Option<String>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextRequest {
    Named(String),
    Stop,
}

#[derive(Debug, Default)]
pub struct Host {
    pub vars: Vars,
    pub changes: Vec<VarChange>,
    pub logs: Vec<String>,
    pub tests: Vec<TestResult>,
    pub next_request: Option<NextRequest>,
    pub skip_request: bool,
    slept: Duration,
}

impl Host {
    pub fn new(vars: Vars) -> Host {
        Host {
            vars,
            ..Host::default()
        }
    }

    pub fn set(&mut self, name: &str, value: String, persist: bool) {
        if persist {
            self.vars.set(name, value.clone());
            self.changes.push((name.to_string(), Some(value)));
        } else {
            self.vars.set_local(name, value);
        }
    }

    pub fn unset(&mut self, name: &str) {
        self.vars.unset(name);
        self.changes.push((name.to_string(), None));
    }

    pub fn clear(&mut self) {
        for name in self.vars.runtime_names() {
            self.unset(&name);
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

    pub fn sleep_for(&mut self, millis: f64) -> Duration {
        let wanted = Duration::from_secs_f64((millis.max(0.0)) / 1000.0);
        let allowed = wanted.min(SLEEP_BUDGET.saturating_sub(self.slept));
        self.slept += allowed;
        allowed
    }
}
