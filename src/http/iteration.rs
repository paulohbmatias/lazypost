use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use crate::vars::VarMap;

#[derive(Debug, Clone)]
pub struct Iteration {
    pub index: usize,
    pub count: usize,
    pub data: Map<String, Value>,
}

impl Default for Iteration {
    fn default() -> Iteration {
        Iteration {
            index: 0,
            count: 1,
            data: Map::new(),
        }
    }
}

impl Iteration {
    pub fn plan(rows: Vec<Map<String, Value>>, times: Option<usize>) -> Vec<Iteration> {
        let count = times.unwrap_or(rows.len()).max(1);
        (0..count)
            .map(|index| Iteration {
                index,
                count,
                data: rows
                    .get(index)
                    .or_else(|| rows.last())
                    .cloned()
                    .unwrap_or_default(),
            })
            .collect()
    }

    pub fn vars(&self) -> VarMap {
        self.data
            .iter()
            .map(|(name, value)| (name.clone(), text_of(value)))
            .collect()
    }

    pub fn label(&self) -> String {
        format!("{}/{}", self.index + 1, self.count)
    }
}

pub fn load_rows(path: &Path) -> Result<Vec<Map<String, Value>>, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let text = text.trim_start_matches('\u{feff}');
    let is_json = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    let rows = if is_json {
        json_rows(text)
    } else {
        csv_rows(text)
    }
    .map_err(|error| format!("{}: {error}", path.display()))?;
    if rows.is_empty() {
        return Err(format!("{} has no rows", path.display()));
    }
    Ok(rows)
}

fn json_rows(text: &str) -> Result<Vec<Map<String, Value>>, String> {
    let rows: Vec<Value> = serde_json::from_str(text)
        .map_err(|error| format!("expected a JSON array of objects: {error}"))?;
    rows.into_iter()
        .enumerate()
        .map(|(index, row)| match row {
            Value::Object(map) => Ok(map),
            _ => Err(format!("row {} is not an object", index + 1)),
        })
        .collect()
}

fn csv_rows(text: &str) -> Result<Vec<Map<String, Value>>, String> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter(text))
        .trim(csv::Trim::Headers)
        .from_reader(text.as_bytes());
    let headers = reader.headers().map_err(|e| e.to_string())?.clone();
    reader
        .records()
        .map(|record| {
            let record = record.map_err(|e| e.to_string())?;
            Ok(headers
                .iter()
                .zip(record.iter())
                .map(|(name, value)| (name.to_string(), Value::String(value.to_string())))
                .collect())
        })
        .collect()
}

fn delimiter(text: &str) -> u8 {
    let header = text.lines().next().unwrap_or("");
    let count = |candidate: u8| header.bytes().filter(|byte| *byte == candidate).count();
    b"\t;,"
        .iter()
        .copied()
        .max_by_key(|candidate| count(*candidate))
        .unwrap_or(b',')
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_csv_with_quotes_and_any_common_delimiter() {
        let rows = csv_rows("name, city\n\"Ana, B\",Recife\nLia,Natal\n").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["name"], "Ana, B");
        assert_eq!(rows[1]["city"], "Natal");
        let rows = csv_rows("a;b\n1;2\n").unwrap();
        assert_eq!(rows[0]["b"], "2");
        assert!(csv_rows("a,b\n1\n").is_err());
    }

    #[test]
    fn json_keeps_types_and_rejects_other_shapes() {
        let rows = json_rows(r#"[{"id": 7, "ok": true}]"#).unwrap();
        assert_eq!(rows[0]["id"], 7);
        let plan = Iteration::plan(rows, None);
        assert_eq!(plan[0].vars()["id"], "7");
        assert!(json_rows("[1]").is_err());
        assert!(json_rows("{}").is_err());
    }

    #[test]
    fn repeats_the_last_row_when_there_are_more_iterations() {
        let rows = csv_rows("a\n1\n2\n").unwrap();
        let values: Vec<String> = Iteration::plan(rows, Some(3))
            .iter()
            .map(|iteration| iteration.vars()["a"].clone())
            .collect();
        assert_eq!(values, ["1", "2", "2"]);
        assert_eq!(Iteration::plan(Vec::new(), Some(4)).len(), 4);
        assert_eq!(Iteration::plan(Vec::new(), None).len(), 1);
    }
}
