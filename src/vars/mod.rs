mod dynamic;
mod faker;
mod template;

use indexmap::IndexMap;

pub use template::placeholders;

pub type VarMap = IndexMap<String, String>;

pub const RUNTIME_LAYER: &str = "runtime";
pub const LOCAL_LAYER: &str = "local";
const GENERATED: &str = "new value each time";
const PROCESS: &str = "process environment";
const MAX_DEPTH: usize = 8;

#[derive(Debug, Clone, Default)]
pub struct Vars {
    layers: Vec<(String, VarMap)>,
}

#[derive(Debug, Clone)]
pub struct ResolvedVar {
    pub name: String,
    pub value: String,
    pub source: String,
}

impl Vars {
    pub fn new(layers: Vec<(String, VarMap)>) -> Vars {
        Vars { layers }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.layers
            .iter()
            .rev()
            .find_map(|(_, map)| map.get(name).map(String::as_str))
    }

    pub fn is_known(&self, name: &str) -> bool {
        match name.strip_prefix('$') {
            Some(dynamic_name) => dynamic::is_dynamic(dynamic_name),
            None => self.get(name).is_some(),
        }
    }

    pub fn find(&self, name: &str) -> Option<ResolvedVar> {
        let (value, source) = match name.strip_prefix('$') {
            Some(dynamic_name) => {
                let source = if dynamic_name.starts_with("env.") {
                    PROCESS
                } else {
                    GENERATED
                };
                (dynamic::resolve(dynamic_name)?, source.to_string())
            }
            None => self
                .layers
                .iter()
                .rev()
                .find_map(|(source, map)| Some((map.get(name)?.clone(), source.clone())))?,
        };
        Some(ResolvedVar {
            name: name.to_string(),
            value,
            source,
        })
    }

    pub fn set(&mut self, name: &str, value: String) {
        self.layer_mut(RUNTIME_LAYER)
            .insert(name.to_string(), value);
    }

    pub fn set_local(&mut self, name: &str, value: String) {
        self.layer_mut(LOCAL_LAYER).insert(name.to_string(), value);
    }

    pub fn unset(&mut self, name: &str) {
        self.layer_mut(RUNTIME_LAYER).shift_remove(name);
        self.layer_mut(LOCAL_LAYER).shift_remove(name);
    }

    pub fn runtime_names(&self) -> Vec<String> {
        self.layers
            .iter()
            .filter(|(layer, _)| layer == RUNTIME_LAYER)
            .flat_map(|(_, map)| map.keys().cloned())
            .collect()
    }

    pub fn resolved(&self) -> VarMap {
        self.entries()
            .into_iter()
            .map(|var| (var.name, var.value))
            .collect()
    }

    pub fn entries(&self) -> Vec<ResolvedVar> {
        let mut merged: IndexMap<&str, ResolvedVar> = IndexMap::new();
        for (source, map) in &self.layers {
            for (name, value) in map {
                merged.insert(
                    name,
                    ResolvedVar {
                        name: name.clone(),
                        value: value.clone(),
                        source: source.clone(),
                    },
                );
            }
        }
        let mut entries: Vec<ResolvedVar> = merged.into_values().collect();
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        entries
    }

    pub fn interpolate(&self, text: &str, missing: &mut Vec<String>) -> String {
        self.interpolate_at(text, missing, 0)
    }

    fn interpolate_at(&self, text: &str, missing: &mut Vec<String>, depth: usize) -> String {
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        for placeholder in placeholders(text) {
            out.push_str(&text[last..placeholder.start]);
            match self.lookup(placeholder.name) {
                Some(value) if depth < MAX_DEPTH => {
                    out.push_str(&self.interpolate_at(&value, missing, depth + 1))
                }
                Some(value) => out.push_str(&value),
                None => {
                    missing.push(placeholder.name.to_string());
                    out.push_str(&text[placeholder.start..placeholder.end]);
                }
            }
            last = placeholder.end;
        }
        out.push_str(&text[last..]);
        out
    }

    fn lookup(&self, name: &str) -> Option<String> {
        match name.strip_prefix('$') {
            Some(dynamic_name) => dynamic::resolve(dynamic_name),
            None => self.get(name).map(str::to_string),
        }
    }

    fn layer_mut(&mut self, layer: &str) -> &mut VarMap {
        let index = match self.layers.iter().position(|(name, _)| name == layer) {
            Some(index) => index,
            None => {
                self.layers.push((layer.to_string(), VarMap::new()));
                self.layers.len() - 1
            }
        };
        &mut self.layers[index].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars() -> Vars {
        let mut base = VarMap::new();
        base.insert("host".into(), "example.com".into());
        base.insert("url".into(), "https://{{host}}/api".into());
        Vars::new(vec![("env".into(), base)])
    }

    #[test]
    fn resolves_nested_placeholders() {
        let mut missing = Vec::new();
        let out = vars().interpolate("{{ url }}/users/{{id}}", &mut missing);
        assert_eq!(out, "https://example.com/api/users/{{id}}");
        assert_eq!(missing, vec!["id".to_string()]);
    }

    #[test]
    fn runtime_layer_overrides_lower_layers() {
        let mut vars = vars();
        vars.set("host", "localhost".into());
        assert_eq!(vars.get("host"), Some("localhost"));
        assert_eq!(
            vars.entries()
                .iter()
                .find(|v| v.name == "host")
                .unwrap()
                .source,
            RUNTIME_LAYER
        );
    }

    #[test]
    fn dynamic_variables_are_known() {
        let vars = vars();
        assert!(vars.is_known("$uuid"));
        assert!(!vars.is_known("$nope"));
        let mut missing = Vec::new();
        assert_eq!(vars.interpolate("{{$uuid}}", &mut missing).len(), 36);
    }
}
