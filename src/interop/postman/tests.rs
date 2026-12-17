use std::path::{Path, PathBuf};

use serde_json::Value;

use super::*;
use crate::interop::{write_environment, write_tree, WriteMode};
use crate::workspace::Workspace;

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lazypost-{label}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn normalize(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted: Vec<(&String, &Value)> = map.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(b.0));
            Value::Object(
                sorted
                    .into_iter()
                    .map(|(k, v)| (k.clone(), normalize(v)))
                    .collect(),
            )
        }
        Value::Array(items) => {
            let mut items: Vec<Value> = items.iter().map(normalize).collect();
            let is_params = items.iter().all(|i| {
                i.get("key").is_some() && i.get("type").is_some_and(|t| t != "text" && t != "file")
            }) && items.iter().any(|i| {
                matches!(
                    i.get("type").and_then(Value::as_str),
                    Some("string" | "boolean" | "any")
                )
            });
            if is_params && !items.is_empty() {
                items.sort_by_key(|i| i["key"].as_str().unwrap_or_default().to_string());
            }
            Value::Array(items)
        }
        other => other.clone(),
    }
}

fn diff(path: &str, left: &Value, right: &Value, out: &mut Vec<String>) {
    match (left, right) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
                diff(
                    &format!("{path}.{key}"),
                    a.get(key).unwrap_or(&Value::Null),
                    b.get(key).unwrap_or(&Value::Null),
                    out,
                );
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (index, (x, y)) in a.iter().zip(b).enumerate() {
                diff(&format!("{path}[{index}]"), x, y, out);
            }
        }
        (a, b) if a != b => out.push(format!("{path}: {a} != {b}")),
        _ => {}
    }
}

fn validate(collection: &Value) {
    let schema = fixture("collection.schema.json");
    let validator = jsonschema::draft4::new(&schema).unwrap();
    let errors: Vec<String> = validator
        .iter_errors(collection)
        .map(|e| format!("{} at {}", e, e.instance_path))
        .collect();
    assert!(errors.is_empty(), "schema errors: {errors:#?}");
}

#[test]
fn collection_round_trip_is_lossless() {
    let original = fixture("full.postman_collection.json");
    validate(&original);
    let (tree, warnings) = import_collection(&original).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let dir = temp_dir("roundtrip");
    write_tree(&dir, &tree, WriteMode::Workspace).unwrap();
    let workspace = Workspace::load(&dir);
    assert!(workspace.config_error.is_none());
    assert!(
        workspace.requests.values().all(|r| r.def.is_ok()),
        "{:?}",
        workspace
            .requests
            .values()
            .filter_map(|r| r.def.as_ref().err())
            .collect::<Vec<_>>()
    );
    let (exported, warnings) = export_collection(&workspace);
    assert!(warnings.is_empty(), "{warnings:?}");
    validate(&exported);
    let mut differences = Vec::new();
    diff(
        "$",
        &normalize(&original),
        &normalize(&exported),
        &mut differences,
    );
    assert!(
        differences.is_empty(),
        "differences:\n{}",
        differences.join("\n")
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn imported_files_are_readable() {
    let (tree, _) = import_collection(&fixture("full.postman_collection.json")).unwrap();
    let dir = temp_dir("files");
    write_tree(&dir, &tree, WriteMode::Workspace).unwrap();
    let login = std::fs::read_to_string(dir.join("01-auth/01-login.yaml")).unwrap();
    if std::env::var_os("LAZYPOST_PRINT").is_some() {
        println!("{login}");
        println!(
            "{}",
            std::fs::read_to_string(dir.join("02-products/01-get-product.yaml")).unwrap()
        );
        println!(
            "{}",
            std::fs::read_to_string(dir.join("lazypost.yaml")).unwrap()
        );
    }
    assert!(
        login.starts_with("name: Login\nmethod: POST\nurl: '{{baseUrl}}/auth/login'"),
        "{login}"
    );
    let workspace = Workspace::load(&dir);
    let names: Vec<String> = workspace
        .order
        .iter()
        .map(|p| workspace.request_name(p))
        .collect();
    assert_eq!(
        names,
        [
            "Login",
            "Refresh (form)",
            "Get product",
            "Upload image",
            "Search (GraphQL)",
            "Import catalog",
            "Legacy XML",
            "Health"
        ]
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn environment_round_trip_keeps_secrets_out_of_git() {
    let original = fixture("staging.postman_environment.json");
    assert_eq!(detect(&original), Some(Kind::Environment));
    let imported = import_environment(&original).unwrap();
    let dir = temp_dir("env");
    let written = write_environment(&dir, &imported.name, &imported.entries).unwrap();
    assert_eq!(written.len(), 2);
    assert!(written[1]
        .to_string_lossy()
        .ends_with("Staging API.local.yaml"));
    let workspace = Workspace::load(&dir);
    let environment = workspace.environment("Staging API").unwrap();
    let exported = export_environment(environment);
    let pick = |v: &Value| {
        v["values"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| {
                (
                    i["key"].clone(),
                    i["value"].clone(),
                    i["type"].clone(),
                    i["enabled"].clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(pick(&original), pick(&exported));
    assert_eq!(exported["name"], "Staging API");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn imported_requests_match_the_editor_schema() {
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("schema/request.schema.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let (tree, _) = import_collection(&fixture("full.postman_collection.json")).unwrap();
    let dir = temp_dir("schema");
    write_tree(&dir, &tree, WriteMode::Workspace).unwrap();
    let workspace = Workspace::load(&dir);
    for (path, loaded) in &workspace.requests {
        let document: Value = serde_yaml::from_str(&loaded.source).unwrap();
        let errors: Vec<String> = validator
            .iter_errors(&document)
            .map(|e| format!("{e} at {}", e.instance_path))
            .collect();
        assert!(errors.is_empty(), "{}: {errors:#?}", path.display());
    }
    std::fs::remove_dir_all(dir).ok();
}
