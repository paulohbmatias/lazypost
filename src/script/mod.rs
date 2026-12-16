mod api;
mod convert;

use std::cell::RefCell;
use std::rc::Rc;

use rhai::{Dynamic, Engine, Scope};

pub use convert::{json_to_dynamic, map_to_var_map, pairs_to_map, to_text, var_map_to_map};

use crate::vars::Vars;

const MAX_OPERATIONS: u64 = 50_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub message: Option<String>,
}

impl TestResult {
    pub fn new(name: &str, passed: bool, message: Option<String>) -> TestResult {
        TestResult {
            name: name.to_string(),
            passed,
            message,
        }
    }
}

pub type VarChange = (String, Option<String>);

#[derive(Debug, Default)]
pub struct Host {
    pub vars: Vars,
    pub changes: Vec<VarChange>,
    pub logs: Vec<String>,
    pub tests: Vec<TestResult>,
}

impl Host {
    fn set(&mut self, name: &str, value: Option<String>) {
        match &value {
            Some(value) => self.vars.set(name, value.clone()),
            None => self.vars.unset(name),
        }
        self.changes.push((name.to_string(), value));
    }
}

pub type SharedHost = Rc<RefCell<Host>>;

pub struct ScriptRunner {
    engine: Engine,
    host: SharedHost,
}

impl ScriptRunner {
    pub fn new(vars: Vars) -> ScriptRunner {
        let host = Rc::new(RefCell::new(Host {
            vars,
            ..Host::default()
        }));
        let mut engine = Engine::new();
        engine.set_max_operations(MAX_OPERATIONS);
        engine.set_max_call_levels(64);
        api::register(&mut engine, &host);
        ScriptRunner { engine, host }
    }

    pub fn run(
        &self,
        code: &str,
        bindings: Vec<(&str, Dynamic)>,
    ) -> Result<Scope<'static>, String> {
        let mut scope = Scope::new();
        for (name, value) in bindings {
            scope.push(name.to_string(), value);
        }
        self.engine
            .run_with_scope(&mut scope, code)
            .map_err(|error| error.to_string())?;
        Ok(scope)
    }

    pub fn vars(&self) -> Vars {
        self.host.borrow().vars.clone()
    }

    pub fn finish(self) -> Host {
        drop(self.engine);
        std::mem::take(&mut *self.host.borrow_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vars::VarMap;

    fn runner() -> ScriptRunner {
        let mut env = VarMap::new();
        env.insert("user".into(), "maria".into());
        ScriptRunner::new(Vars::new(vec![("env".into(), env)]))
    }

    #[test]
    fn variables_round_trip() {
        let runner = runner();
        runner
            .run(
                r#"set("token", "abc"); set("n", 3); unset("user");"#,
                vec![],
            )
            .unwrap();
        let host = runner.finish();
        assert_eq!(host.vars.get("token"), Some("abc"));
        assert_eq!(host.vars.get("n"), Some("3"));
        assert_eq!(host.changes.len(), 3);
    }

    #[test]
    fn tests_capture_bindings_and_failures() {
        let runner = runner();
        let mut response = rhai::Map::new();
        response.insert("status".into(), Dynamic::from(201_i64));
        runner
            .run(
                r#"
                test("created", response.status == 201);
                test("closure", || assert(response.status == 200, "not ok"));
                test("throws", || { throw "boom"; });
                "#,
                vec![("response", Dynamic::from(response))],
            )
            .unwrap();
        let tests = runner.finish().tests;
        assert_eq!(tests[0], TestResult::new("created", true, None));
        assert_eq!(
            tests[1],
            TestResult::new("closure", false, Some("not ok".into()))
        );
        assert_eq!(tests[2].message.as_deref(), Some("boom"));
    }

    #[test]
    fn logs_and_json_helpers() {
        let runner = runner();
        runner
            .run(
                r#"let v = json("{\"a\": [1, 2]}"); log(v.a.len()); print(to_json(v));"#,
                vec![],
            )
            .unwrap();
        assert_eq!(
            runner.finish().logs,
            vec!["2".to_string(), r#"{"a":[1,2]}"#.to_string()]
        );
    }
}
