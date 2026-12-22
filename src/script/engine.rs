use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Function, Module, Object, Runtime};
use serde_json::{json, Value};

use super::host::{Host, NextRequest};
use super::modules::{self, PRELUDE};
use crate::http::{Cancel, Iteration};
use crate::vars::{Scope, Vars};

const MEMORY_LIMIT: usize = 256 * 1024 * 1024;
const SCRIPT_TIMEOUT: Duration = Duration::from_secs(60);

pub type SendFn = Box<dyn Fn(&Value) -> Value>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    PreRequest,
    Test,
}

impl Event {
    fn name(self) -> &'static str {
        match self {
            Event::PreRequest => "prerequest",
            Event::Test => "test",
        }
    }
}

#[derive(Default)]
pub struct Services {
    pub request_name: String,
    pub environment: Option<String>,
    pub send: Option<SendFn>,
    pub cancel: Cancel,
    pub iteration: Iteration,
}

pub struct ScriptRunner {
    runtime: Runtime,
    host: Rc<RefCell<Host>>,
    services: Rc<Services>,
    deadline: Rc<Cell<Instant>>,
    timeout: Cell<Duration>,
}

impl ScriptRunner {
    pub fn new(vars: Vars, services: Services) -> Result<ScriptRunner, String> {
        let runtime = Runtime::new().map_err(|e| e.to_string())?;
        runtime.set_memory_limit(MEMORY_LIMIT);
        let deadline = Rc::new(Cell::new(Instant::now() + SCRIPT_TIMEOUT));
        let watched = deadline.clone();
        let cancel = services.cancel.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || {
            cancel.is_cancelled() || Instant::now() > watched.get()
        })));
        Ok(ScriptRunner {
            runtime,
            host: Rc::new(RefCell::new(Host::new(vars))),
            services: Rc::new(services),
            deadline,
            timeout: Cell::new(SCRIPT_TIMEOUT),
        })
    }

    #[cfg(test)]
    pub fn set_timeout(&self, timeout: Duration) {
        self.timeout.set(timeout);
    }

    pub fn run(&self, event: Event, code: &str, bindings: Value) -> Result<Value, String> {
        self.deadline.set(Instant::now() + self.timeout.get());
        let context = Context::full(&self.runtime).map_err(|e| e.to_string())?;
        let bindings = self.with_info(event, bindings);
        context.with(|ctx| self.install(&ctx, &bindings))?;
        context.with(|ctx| evaluate::<()>(&ctx, &wrap(code)))?;
        loop {
            self.drain_jobs()?;
            let ticked = context.with(|ctx| evaluate::<bool>(&ctx, "__lp.tick()"))?;
            if !ticked && !self.runtime.is_job_pending() {
                break;
            }
        }
        let finished = context.with(|ctx| evaluate::<String>(&ctx, "__lp.finish()"))?;
        let outcome: Value = serde_json::from_str(&finished).map_err(|e| e.to_string())?;
        match outcome.get("error").and_then(Value::as_str) {
            Some(error) => Err(error.to_string()),
            None => Ok(outcome.get("request").cloned().unwrap_or(Value::Null)),
        }
    }

    pub fn vars(&self) -> Vars {
        self.host.borrow().vars.clone()
    }

    pub fn skip_requested(&self) -> bool {
        self.host.borrow().skip_request
    }

    pub fn finish(self) -> Host {
        let host = self.host.clone();
        drop(self);
        host.take()
    }

    fn with_info(&self, event: Event, mut bindings: Value) -> Value {
        if let Some(map) = bindings.as_object_mut() {
            map.insert(
                "info".into(),
                json!({
                    "eventName": event.name(),
                    "requestName": self.services.request_name,
                    "requestId": uuid::Uuid::new_v4().to_string(),
                    "environment": self.services.environment,
                    "iteration": self.services.iteration.index,
                    "iterationCount": self.services.iteration.count,
                    "data": self.services.iteration.data,
                }),
            );
        }
        bindings
    }

    fn drain_jobs(&self) -> Result<(), String> {
        while self.runtime.is_job_pending() {
            if self.runtime.execute_pending_job().is_err() {
                return Err("a pending promise job failed".into());
            }
        }
        Ok(())
    }

    fn install<'js>(&self, ctx: &Ctx<'js>, bindings: &Value) -> Result<(), String> {
        let host = Object::new(ctx.clone()).map_err(|e| e.to_string())?;
        self.register(ctx, &host).map_err(|e| e.to_string())?;
        let globals = ctx.globals();
        globals.set("__host", host).map_err(|e| e.to_string())?;
        globals
            .set("__bindings", bindings.to_string())
            .map_err(|e| e.to_string())?;
        Module::evaluate(ctx.clone(), "lazypost", PRELUDE)
            .and_then(|promise| promise.finish::<()>())
            .catch(ctx)
            .map_err(|error| describe(&error))
    }

    fn register<'js>(&self, ctx: &Ctx<'js>, object: &Object<'js>) -> rquickjs::Result<()> {
        let h = self.host.clone();
        object.set(
            "get",
            Function::new(ctx.clone(), move |scope: String, name: String| {
                h.borrow().get(Scope::named(&scope), &name)
            })?,
        )?;
        let h = self.host.clone();
        object.set(
            "set",
            Function::new(
                ctx.clone(),
                move |scope: String, name: String, value: String| {
                    h.borrow_mut().set(Scope::named(&scope), &name, value)
                },
            )?,
        )?;
        let h = self.host.clone();
        object.set(
            "unset",
            Function::new(ctx.clone(), move |scope: String, name: String| {
                h.borrow_mut().unset(Scope::named(&scope), &name)
            })?,
        )?;
        let h = self.host.clone();
        object.set(
            "clear",
            Function::new(ctx.clone(), move |scope: String| {
                h.borrow_mut().clear(Scope::named(&scope))
            })?,
        )?;
        let h = self.host.clone();
        object.set(
            "all",
            Function::new(ctx.clone(), move |scope: String| {
                h.borrow().all(Scope::named(&scope))
            })?,
        )?;
        let h = self.host.clone();
        object.set(
            "visualize",
            Function::new(
                ctx.clone(),
                move |template: Option<String>, data: String| {
                    h.borrow_mut().visualize(template, &data)
                },
            )?,
        )?;
        let h = self.host.clone();
        object.set(
            "interpolate",
            Function::new(ctx.clone(), move |text: String| {
                h.borrow().vars.interpolate(&text, &mut Vec::new())
            })?,
        )?;
        let h = self.host.clone();
        object.set(
            "log",
            Function::new(ctx.clone(), move |level: String, text: String| {
                h.borrow_mut().log(&level, &text)
            })?,
        )?;
        let h = self.host.clone();
        object.set(
            "test",
            Function::new(
                ctx.clone(),
                move |name: String, passed: bool, message: Option<String>| {
                    h.borrow_mut().test(&name, passed, message)
                },
            )?,
        )?;
        let h = self.host.clone();
        let cancel = self.services.cancel.clone();
        object.set(
            "sleep",
            Function::new(ctx.clone(), move |millis: f64| {
                let duration = h.borrow_mut().sleep_for(millis);
                cancel.sleep(duration);
            })?,
        )?;
        let h = self.host.clone();
        object.set(
            "next",
            Function::new(ctx.clone(), move |name: Option<String>| {
                h.borrow_mut().next_request =
                    Some(name.map(NextRequest::Named).unwrap_or(NextRequest::Stop));
            })?,
        )?;
        let h = self.host.clone();
        object.set(
            "skip",
            Function::new(ctx.clone(), move || h.borrow_mut().skip_request = true)?,
        )?;
        let services = self.services.clone();
        let deadline = self.deadline.clone();
        let timeout = self.timeout.get();
        object.set(
            "send",
            Function::new(ctx.clone(), move |payload: String| {
                let result = match (&services.send, serde_json::from_str::<Value>(&payload)) {
                    (Some(send), Ok(request)) => send(&request),
                    (None, _) => json!({ "error": "pm.sendRequest is not available here" }),
                    (_, Err(error)) => json!({ "error": error.to_string() }),
                };
                deadline.set(Instant::now() + timeout);
                result.to_string()
            })?,
        )?;
        object.set(
            "uuid",
            Function::new(ctx.clone(), || uuid::Uuid::new_v4().to_string())?,
        )?;
        object.set(
            "env",
            Function::new(ctx.clone(), |name: String| std::env::var(name).ok())?,
        )?;
        object.set(
            "module",
            Function::new(ctx.clone(), |name: String| {
                modules::source(&name).map(str::to_string)
            })?,
        )?;
        Ok(())
    }
}

fn wrap(code: &str) -> String {
    format!("__lp.run(async function () {{\n{code}\n}});")
}

fn evaluate<'js, T: rquickjs::FromJs<'js>>(ctx: &Ctx<'js>, code: &str) -> Result<T, String> {
    ctx.eval::<T, _>(code)
        .catch(ctx)
        .map_err(|error| describe(&error))
}

fn describe(error: &CaughtError) -> String {
    let CaughtError::Exception(exception) = error else {
        return error.to_string();
    };
    let message = exception.message().unwrap_or_default();
    if message.contains("interrupted") {
        return "script timed out".to_string();
    }
    let name: String = exception
        .get("name")
        .unwrap_or_else(|_| "Error".to_string());
    let location = exception
        .stack()
        .and_then(|stack| user_location(&stack))
        .map(|(line, column)| format!(" (line {line}, column {column})"))
        .unwrap_or_default();
    format!("{name}: {message}{location}")
}

fn user_location(stack: &str) -> Option<(usize, usize)> {
    let frame = stack.lines().find(|line| line.contains("eval_script:"))?;
    let position = frame.split("eval_script:").nth(1)?.trim_end_matches(')');
    let mut parts = position.split(':');
    let line: usize = parts.next()?.parse().ok()?;
    let column: usize = parts.next()?.parse().ok()?;
    (line > 1).then(|| (line - 1, column))
}
