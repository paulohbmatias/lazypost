use std::fs;
use std::path::Path;

use super::{Kind, Suggestion};

const LIMIT: usize = 300;

pub struct Listing {
    pub name: String,
    pub items: Vec<Suggestion>,
}

fn size(bytes: u64) -> String {
    crate::http::format_size(usize::try_from(bytes).unwrap_or(usize::MAX))
}

pub fn list(base: &Path, typed: &str, only_folders: bool) -> Listing {
    let split = typed.rfind(['/', '\\']).map_or(0, |index| index + 1);
    let (folder, name) = typed.split_at(split);
    let mut entries: Vec<(bool, String, u64)> = fs::read_dir(base.join(folder))
        .into_iter()
        .flatten()
        .flatten()
        .take(LIMIT)
        .filter_map(|entry| {
            let metadata = fs::metadata(entry.path()).ok()?;
            let label = entry.file_name().into_string().ok()?;
            let hidden = label.starts_with('.') && !name.starts_with('.');
            let wanted = !hidden && (metadata.is_dir() || !only_folders);
            wanted.then_some((metadata.is_dir(), label, metadata.len()))
        })
        .collect();
    entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let items = entries
        .into_iter()
        .map(|(is_dir, label, bytes)| {
            if is_dir {
                Suggestion::new(Kind::Folder, format!("{label}/"))
            } else {
                Suggestion::new(Kind::File, label).detail(size(bytes))
            }
        })
        .collect();
    Listing {
        name: name.to_string(),
        items,
    }
}
