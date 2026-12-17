use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_yaml::Value;

use super::yaml::scalar_to_string;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub key: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub value: Value,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postman: Option<Value>,
}

impl Entry {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Entry {
        Entry {
            key: key.into(),
            value: Value::String(value.into()),
            disabled: false,
            description: None,
            kind: None,
            content_type: None,
            postman: None,
        }
    }

    pub fn text(&self) -> String {
        scalar_to_string(&self.value)
    }

    pub fn is_file(&self) -> bool {
        self.kind.as_deref() == Some("file")
    }

    fn is_plain(&self) -> bool {
        !self.disabled
            && self.description.is_none()
            && self.kind.is_none()
            && self.content_type.is_none()
            && self.postman.is_none()
            && !matches!(
                self.value,
                Value::Mapping(_) | Value::Sequence(_) | Value::Null
            )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum KeyValues {
    Map(IndexMap<String, Value>),
    List(Vec<Entry>),
}

impl Default for KeyValues {
    fn default() -> KeyValues {
        KeyValues::Map(IndexMap::new())
    }
}

impl KeyValues {
    pub fn from_entries(entries: Vec<Entry>) -> KeyValues {
        let mut keys: Vec<&str> = entries.iter().map(|e| e.key.as_str()).collect();
        let count = keys.len();
        keys.sort_unstable();
        keys.dedup();
        if keys.len() == count && entries.iter().all(Entry::is_plain) {
            return KeyValues::Map(entries.into_iter().map(|e| (e.key, e.value)).collect());
        }
        KeyValues::List(entries)
    }

    pub fn entries(&self) -> Vec<Entry> {
        match self {
            KeyValues::Map(map) => map
                .iter()
                .map(|(key, value)| {
                    let mut entry = Entry::new(key.clone(), String::new());
                    entry.value = value.clone();
                    entry
                })
                .collect(),
            KeyValues::List(list) => list.clone(),
        }
    }

    pub fn enabled(&self) -> Vec<Entry> {
        self.entries().into_iter().filter(|e| !e.disabled).collect()
    }

    pub fn pairs(&self) -> Vec<(String, String)> {
        self.enabled()
            .into_iter()
            .map(|e| {
                let text = e.text();
                (e.key, text)
            })
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        match self {
            KeyValues::Map(map) => map.is_empty(),
            KeyValues::List(list) => list.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_and_list_forms() {
        let map: KeyValues = serde_yaml::from_str("a: 1\nb: x\n").unwrap();
        assert_eq!(
            map.pairs(),
            vec![("a".into(), "1".into()), ("b".into(), "x".into())]
        );
        let list: KeyValues = serde_yaml::from_str(
            "- key: a\n  value: 1\n- key: a\n  value: 2\n- key: b\n  value: 3\n  disabled: true\n",
        )
        .unwrap();
        assert_eq!(
            list.pairs(),
            vec![("a".into(), "1".into()), ("a".into(), "2".into())]
        );
        assert_eq!(list.entries().len(), 3);
    }

    #[test]
    fn plain_entries_collapse_to_a_map() {
        let compact = KeyValues::from_entries(vec![Entry::new("a", "1"), Entry::new("b", "2")]);
        assert!(matches!(compact, KeyValues::Map(_)));
        let mut disabled = Entry::new("c", "3");
        disabled.disabled = true;
        assert!(matches!(
            KeyValues::from_entries(vec![Entry::new("a", "1"), disabled]),
            KeyValues::List(_)
        ));
        assert!(matches!(
            KeyValues::from_entries(vec![Entry::new("a", "1"), Entry::new("a", "2")]),
            KeyValues::List(_)
        ));
    }
}
