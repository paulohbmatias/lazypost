use std::io::{self, Write};

use serde_json::Value;

use super::api::ANY;
use super::infer::Type;
use crate::tui::complete::shorten;

pub const PREVIEW_WIDTH: usize = 40;
const EXCERPT: usize = 400;
const WIDEST_CHAR: usize = 4;
const MOST_FIELDS: usize = 3;

struct Clipped {
    bytes: Vec<u8>,
    room: usize,
}

impl Write for Clipped {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.room == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        let kept = data.len().min(self.room);
        self.bytes.extend_from_slice(&data[..kept]);
        self.room -= kept;
        Ok(kept)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn clipped(limit: usize, write: impl FnOnce(&mut Clipped) -> serde_json::Result<()>) -> String {
    let mut output = Clipped {
        bytes: Vec::new(),
        room: (limit + 1) * WIDEST_CHAR,
    };
    let is_whole = write(&mut output).is_ok();
    let text = String::from_utf8_lossy(&output.bytes);
    if is_whole && text.chars().count() <= limit {
        return text.into_owned();
    }
    let kept: String = text.chars().take(limit).collect();
    format!("{kept}…")
}

pub fn preview(value: &Value) -> String {
    match value {
        Value::Array(items) if items.len() == 1 => "[1 item]".to_string(),
        Value::Array(items) => format!("[{} items]", items.len()),
        Value::Object(fields) if fields.len() > MOST_FIELDS => {
            format!("{{{} fields}}", fields.len())
        }
        other => {
            let text = clipped(PREVIEW_WIDTH, |output| serde_json::to_writer(output, other));
            shorten(&text, PREVIEW_WIDTH)
        }
    }
}

pub fn excerpt(value: &Value) -> String {
    let text = clipped(EXCERPT, |output| {
        serde_json::to_writer_pretty(output, value)
    });
    format!("In the last response:\n{text}")
}

pub fn describe(value: &Type) -> String {
    match value {
        Type::Json(value) => preview(value),
        Type::Api(name) if name == ANY => String::new(),
        Type::Api(name) => name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn small_values_are_shown_whole() {
        assert_eq!(preview(&json!("maria")), "\"maria\"");
        assert_eq!(preview(&json!({ "id": 7 })), "{\"id\":7}");
        assert_eq!(preview(&json!([1])), "[1 item]");
        assert_eq!(preview(&json!([1, 2])), "[2 items]");
        assert_eq!(
            preview(&json!({ "a": 1, "b": 2, "c": 3, "d": 4 })),
            "{4 fields}"
        );
        assert_eq!(
            excerpt(&json!({ "id": 7 })),
            "In the last response:\n{\n  \"id\": 7\n}"
        );
    }

    #[test]
    fn huge_values_are_cut_without_being_written_whole() {
        let huge = json!({ "text": "é".repeat(2_000_000) });
        assert_eq!(preview(&huge).chars().count(), PREVIEW_WIDTH);
        assert!(preview(&huge).ends_with('…'));
        let text = excerpt(&huge);
        assert!(text.ends_with('…') && !text.contains('\u{fffd}'));
        assert!(text.chars().count() < EXCERPT + 40);
        let mut output = Clipped {
            bytes: Vec::new(),
            room: 100,
        };
        assert!(serde_json::to_writer(&mut output, &huge).is_err());
        assert_eq!(output.bytes.len(), 100);
    }
}
