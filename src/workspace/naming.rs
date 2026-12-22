use serde_yaml::Value;

fn is_continuation(line: &str) -> bool {
    line.starts_with([' ', '\t'])
}

pub fn set_document_name(text: &str, name: &str) -> Result<String, String> {
    let value = serde_yaml::to_string(name).map_err(|error| error.to_string())?;
    let entry = format!("name: {}", value.trim_end());
    let mut lines: Vec<&str> = text.lines().collect();
    match lines.iter().position(|line| line.starts_with("name:")) {
        Some(index) => {
            let extra = lines[index + 1..]
                .iter()
                .take_while(|line| is_continuation(line))
                .count();
            lines.splice(index..=index + extra, [entry.as_str()]);
        }
        None => {
            let index = lines
                .iter()
                .position(|line| !line.starts_with('#') && *line != "---")
                .unwrap_or(lines.len());
            lines.insert(index, &entry);
        }
    }
    let renamed = lines.join("\n") + "\n";
    let document: Value = serde_yaml::from_str(&renamed).map_err(|error| error.to_string())?;
    if document.get("name").and_then(Value::as_str) == Some(name) {
        Ok(renamed)
    } else {
        Err("the file has an unexpected layout, edit its name: line".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_only_the_name_line() {
        let text = "# login\nmethod: GET\nname: >\n  Old\n  name\nurl: x\n";
        assert_eq!(
            set_document_name(text, "New: name").unwrap(),
            "# login\nmethod: GET\nname: 'New: name'\nurl: x\n"
        );
        assert_eq!(
            set_document_name("# note\nurl: x\n", "123").unwrap(),
            "# note\nname: '123'\nurl: x\n"
        );
        assert_eq!(set_document_name("", "Users").unwrap(), "name: Users\n");
        assert!(set_document_name("{url: x}", "Users").is_err());
    }
}
