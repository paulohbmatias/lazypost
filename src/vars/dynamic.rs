use super::faker;
use chrono::{SecondsFormat, Utc};

const NAMES: [&str; 5] = ["uuid", "guid", "timestamp", "timestampMs", "isoTimestamp"];

pub fn names() -> impl Iterator<Item = &'static str> {
    NAMES.into_iter().chain(faker::NAMES.iter().copied())
}

pub fn resolve(name: &str) -> Option<String> {
    if let Some(var) = name.strip_prefix("env.") {
        return std::env::var(var).ok();
    }
    let value = match name {
        "uuid" | "guid" => uuid::Uuid::new_v4().to_string(),
        "timestamp" => Utc::now().timestamp().to_string(),
        "timestampMs" => Utc::now().timestamp_millis().to_string(),
        "isoTimestamp" => Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
        _ => return faker::generate(name),
    };
    Some(value)
}

pub fn is_dynamic(name: &str) -> bool {
    name.starts_with("env.") || resolve(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_name_generates_a_value() {
        assert!(names().count() > 90);
        for name in names() {
            assert!(
                resolve(name).is_some_and(|value| !value.is_empty()),
                "{name}"
            );
        }
    }
}
