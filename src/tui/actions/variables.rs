use crate::tui::app::App;
use crate::tui::mode::Overlay;
use crate::tui::reader::ValueView;
use crate::vars::{placeholders, Vars};

const UNDEFINED: &str = "(not defined)";

impl App {
    fn environment_label(&self) -> String {
        match self.env_name() {
            Some(name) => format!("env {name}"),
            None => "no environment".to_string(),
        }
    }

    pub fn variable_view(&self, name: &str) -> Result<ValueView, String> {
        let vars = self.vars_for(self.selected.as_deref());
        let Some(variable) = vars.find(name) else {
            return Err(format!(
                "{{{{{name}}}}} is not defined ({})",
                self.environment_label()
            ));
        };
        let value = vars.interpolate(&variable.value, &mut Vec::new());
        if value.is_empty() {
            return Err(format!("{name} is empty ({})", variable.source));
        }
        let title = if value == variable.value {
            format!("{name} · {}", variable.source)
        } else {
            format!("{name} · {} · {}", variable.source, variable.value)
        };
        Ok(ValueView::new(title, &value))
    }

    pub fn open_variable(&mut self, name: &str) {
        match self.variable_view(name) {
            Ok(view) => self.overlay = Some(Overlay::Value(Box::new(view))),
            Err(message) => self.fail(message),
        }
    }

    pub fn show_used_variables(&mut self) {
        let Some(path) = self.current_request() else {
            return self.notify("no request selected");
        };
        let source = self
            .workspace
            .requests
            .get(&path)
            .map(|loaded| loaded.source.clone())
            .unwrap_or_default();
        let vars = self.vars_for(Some(&path));
        let names = used_names(&source, &vars);
        if names.is_empty() {
            return self.notify("this request uses no variables");
        }
        let width = names
            .iter()
            .map(|name| name.chars().count())
            .max()
            .unwrap_or(0);
        let lines: Vec<String> = names
            .iter()
            .map(|name| {
                let value = vars.find(name).map_or(UNDEFINED.to_string(), |variable| {
                    vars.interpolate(&variable.value, &mut Vec::new())
                });
                format!("{name:<width$}  {value}")
            })
            .collect();
        let title = format!("Variables used · {}", self.environment_label());
        let view = ValueView::new(title, &lines.join("\n"));
        self.overlay = Some(Overlay::Value(Box::new(view)));
    }
}

fn used_names(source: &str, vars: &Vars) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut texts = vec![source.to_string()];
    while let Some(text) = texts.pop() {
        for placeholder in placeholders(&text) {
            if names.iter().any(|name| name == placeholder.name) {
                continue;
            }
            names.push(placeholder.name.to_string());
            texts.extend(vars.get(placeholder.name).map(str::to_string));
        }
    }
    names
}
