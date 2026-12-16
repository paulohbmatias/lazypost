use chrono::{SecondsFormat, Utc};
use rand::Rng;

pub fn resolve(name: &str) -> Option<String> {
    if let Some(var) = name.strip_prefix("env.") {
        return std::env::var(var).ok();
    }
    let value = match name {
        "uuid" | "guid" => uuid::Uuid::new_v4().to_string(),
        "timestamp" => Utc::now().timestamp().to_string(),
        "timestampMs" => Utc::now().timestamp_millis().to_string(),
        "isoTimestamp" => Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
        "randomInt" => rand::thread_rng().gen_range(0..1000).to_string(),
        _ => return None,
    };
    Some(value)
}

pub fn is_dynamic(name: &str) -> bool {
    name.starts_with("env.") || resolve(name).is_some()
}
