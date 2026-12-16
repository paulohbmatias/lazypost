use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use chrono::{SecondsFormat, Utc};
use rand::Rng;
use rhai::{Dynamic, Engine, EvalAltResult, FnPtr, NativeCallContext};

use super::convert::{error_message, parse_json, to_text};
use super::{SharedHost, TestResult};

pub fn register(engine: &mut Engine, host: &SharedHost) {
    register_output(engine, host);
    register_variables(engine, host);
    register_tests(engine, host);
    register_utilities(engine);
}

fn register_output(engine: &mut Engine, host: &SharedHost) {
    let h = host.clone();
    engine.on_print(move |text| h.borrow_mut().logs.push(text.to_string()));
    let h = host.clone();
    engine.on_debug(move |text, _, _| h.borrow_mut().logs.push(text.to_string()));
    let h = host.clone();
    engine.register_fn("log", move |value: Dynamic| {
        h.borrow_mut().logs.push(to_text(&value))
    });
}

fn register_variables(engine: &mut Engine, host: &SharedHost) {
    let h = host.clone();
    engine.register_fn("get", move |name: &str| -> Dynamic {
        h.borrow()
            .vars
            .get(name)
            .map(|v| Dynamic::from(v.to_string()))
            .unwrap_or(Dynamic::UNIT)
    });
    let h = host.clone();
    engine.register_fn("has", move |name: &str| h.borrow().vars.get(name).is_some());
    let h = host.clone();
    engine.register_fn("set", move |name: &str, value: Dynamic| {
        h.borrow_mut().set(name, Some(to_text(&value)));
    });
    let h = host.clone();
    engine.register_fn("unset", move |name: &str| h.borrow_mut().set(name, None));
    engine.register_fn("env", |name: &str| -> Dynamic {
        std::env::var(name)
            .map(Dynamic::from)
            .unwrap_or(Dynamic::UNIT)
    });
}

fn register_tests(engine: &mut Engine, host: &SharedHost) {
    let h = host.clone();
    engine.register_fn("test", move |name: &str, passed: bool| {
        h.borrow_mut()
            .tests
            .push(TestResult::new(name, passed, None));
    });
    let h = host.clone();
    engine.register_fn(
        "test",
        move |context: NativeCallContext, name: &str, body: FnPtr| {
            let result = match body.call_within_context::<Dynamic>(&context, ()) {
                Ok(value) => TestResult::new(name, value.as_bool().unwrap_or(true), None),
                Err(error) => TestResult::new(name, false, Some(error_message(&error))),
            };
            h.borrow_mut().tests.push(result);
        },
    );
    engine.register_fn(
        "assert",
        |condition: bool| -> Result<(), Box<EvalAltResult>> {
            if condition {
                Ok(())
            } else {
                Err("assertion failed".into())
            }
        },
    );
    engine.register_fn(
        "assert",
        |condition: bool, message: &str| -> Result<(), Box<EvalAltResult>> {
            if condition {
                Ok(())
            } else {
                Err(message.into())
            }
        },
    );
    engine.register_fn(
        "assert_eq",
        |actual: Dynamic, expected: Dynamic| -> Result<(), Box<EvalAltResult>> {
            let same = actual.type_name() == expected.type_name()
                && to_text(&actual) == to_text(&expected);
            if same {
                Ok(())
            } else {
                Err(format!("expected {expected:?}, got {actual:?}").into())
            }
        },
    );
}

fn register_utilities(engine: &mut Engine) {
    engine.register_fn("json", parse_json);
    engine.register_fn("to_json", |value: Dynamic| to_text(&value));
    engine.register_fn("uuid", || uuid::Uuid::new_v4().to_string());
    engine.register_fn("now", || Utc::now().timestamp_millis());
    engine.register_fn("now_iso", || {
        Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
    });
    engine.register_fn("rand_int", |low: i64, high: i64| -> i64 {
        if high <= low {
            low
        } else {
            rand::thread_rng().gen_range(low..high)
        }
    });
    engine.register_fn("base64", |text: &str| STANDARD.encode(text));
    engine.register_fn(
        "unbase64",
        |text: &str| -> Result<String, Box<EvalAltResult>> {
            let bytes = STANDARD
                .decode(text)
                .map_err(|e| format!("invalid base64: {e}"))?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        },
    );
    engine.register_fn("url_encode", |text: &str| {
        url::form_urlencoded::byte_serialize(text.as_bytes()).collect::<String>()
    });
}
