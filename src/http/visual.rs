use handlebars::Handlebars;
use serde_json::Value;

const WIDTH: usize = 96;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Visual {
    pub html: String,
    pub data: Value,
    pub lines: Vec<String>,
}

impl Visual {
    pub fn render(template: &str, data: Value) -> Result<Visual, String> {
        let mut engine = Handlebars::new();
        engine.set_strict_mode(false);
        let html = engine
            .render_template(template, &data)
            .map_err(|error| format!("pm.visualizer template: {error}"))?;
        Ok(Visual::new(html, data))
    }

    pub fn new(html: String, data: Value) -> Visual {
        let lines = html2text::from_read(html.as_bytes(), WIDTH)
            .unwrap_or_else(|_| html.clone())
            .lines()
            .map(|line| line.trim_end().to_string())
            .collect();
        Visual { html, data, lines }
    }

    pub fn page(&self) -> String {
        let data = self.data.to_string().replace("</", "<\\/");
        format!(
            "<!doctype html><meta charset=\"utf-8\"><title>lazypost</title>\
             <script>const pm = {{ getData: (callback) => callback(null, {data}) }};</script>\n{}",
            self.html
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renders_a_table_as_text_and_as_a_page() {
        let visual = Visual::render(
            "<table><tr><th>Name</th><th>Age</th></tr>{{#each users}}<tr><td>{{name}}</td><td>{{age}}</td></tr>{{/each}}</table>",
            json!({ "users": [{ "name": "Ana <b>", "age": 31 }] }),
        )
        .unwrap();
        let text = visual.lines.join("\n");
        assert!(text.contains("Ana <b>"), "{text}");
        assert!(text.contains("31"), "{text}");
        assert!(visual.html.contains("Ana &lt;b&gt;"));
        assert!(visual.page().contains("getData"));
    }

    #[test]
    fn data_cannot_close_the_script_tag() {
        let visual = Visual::render("x", json!({ "a": "</script><img>" })).unwrap();
        assert_eq!(visual.page().matches("</script>").count(), 1);
    }

    #[test]
    fn reports_broken_templates() {
        assert!(Visual::render("{{#each a}}", json!({})).is_err());
    }
}
