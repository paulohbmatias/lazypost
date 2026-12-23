use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};

pub struct Guide {
    pub name: &'static str,
    pub file: &'static str,
    pub text: &'static str,
}

impl Guide {
    pub fn title(&self) -> &'static str {
        self.text
            .lines()
            .next()
            .unwrap_or_default()
            .trim_start_matches('#')
            .trim()
    }
}

macro_rules! guide {
    ($name:literal, $file:literal) => {
        Guide {
            name: $name,
            file: $file,
            text: include_str!(concat!("../../", $file)),
        }
    };
}

pub const GUIDES: &[Guide] = &[
    guide!("readme", "README.md"),
    guide!("keys", "docs/keys.md"),
    guide!("completion", "docs/completion.md"),
    guide!("format", "docs/format.md"),
    guide!("variables", "docs/variables.md"),
    guide!("scripting", "docs/scripting.md"),
    guide!("streaming", "docs/streaming.md"),
    guide!("import-export", "docs/import-export.md"),
    guide!("workspaces", "docs/workspaces.md"),
    guide!("themes", "docs/themes.md"),
    guide!("neovim", "docs/neovim.md"),
    guide!("cli", "docs/cli.md"),
    guide!("architecture", "docs/architecture.md"),
];

pub fn find(query: &str) -> Result<&'static Guide> {
    let query = query.trim().to_ascii_lowercase();
    if let Some(guide) = GUIDES.iter().find(|guide| guide.name == query) {
        return Ok(guide);
    }
    let matches: Vec<&Guide> = GUIDES
        .iter()
        .filter(|guide| guide.name.starts_with(&query))
        .collect();
    match matches.as_slice() {
        [guide] => Ok(guide),
        [] => bail!("no guide named '{query}'; run `lazypost docs` to list them"),
        several => bail!(
            "'{query}' matches {}",
            several
                .iter()
                .map(|guide| guide.name)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

pub fn installed_dir() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
        })?;
    let dir = data.join("doc/lazypost");
    dir.join("README.md").is_file().then_some(dir)
}

pub fn list() -> Result<i32> {
    let width = GUIDES
        .iter()
        .map(|guide| guide.name.len())
        .max()
        .unwrap_or(0);
    println!("Guides (lazypost docs NAME):\n");
    for guide in GUIDES {
        println!("  {:width$}  {}", guide.name, guide.title());
    }
    match installed_dir() {
        Some(dir) => println!("\nAlso installed as Markdown in {}", dir.display()),
        None => println!("\nlazypost docs --write DIR saves them as Markdown files"),
    }
    Ok(0)
}

pub fn show(query: &str) -> Result<i32> {
    let guide = find(query)?;
    if std::io::stdout().is_terminal() && page(guide.text).is_ok() {
        return Ok(0);
    }
    print!("{}", guide.text);
    Ok(0)
}

pub fn write(dir: &Path) -> Result<i32> {
    for guide in GUIDES {
        let path = dir.join(guide.file);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).with_context(|| parent.display().to_string())?;
        }
        fs::write(&path, guide.text).with_context(|| path.display().to_string())?;
        println!("wrote {}", path.display());
    }
    Ok(0)
}

fn page(text: &str) -> Result<()> {
    let pager = std::env::var("PAGER")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "less -R".to_string());
    let mut parts = pager.split_whitespace();
    let program = parts.next().context("empty PAGER")?;
    let mut child = Command::new(program)
        .args(parts)
        .stdin(Stdio::piped())
        .spawn()?;
    if let Some(stdin) = child.stdin.as_mut() {
        let _ = stdin.write_all(text.as_bytes());
    }
    child.wait()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_guide_has_a_title_and_unique_name() {
        let mut names: Vec<_> = GUIDES.iter().map(|guide| guide.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), GUIDES.len());
        for guide in GUIDES {
            assert!(guide.text.starts_with("# "), "{}", guide.file);
            assert!(!guide.title().is_empty());
        }
    }

    #[test]
    fn every_docs_file_is_bundled() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for entry in fs::read_dir(root.join("docs")).unwrap() {
            let name = format!("docs/{}", entry.unwrap().file_name().to_string_lossy());
            assert!(
                GUIDES.iter().any(|guide| guide.file == name),
                "{name} is not bundled"
            );
        }
    }

    #[test]
    fn finds_guides_by_name_or_prefix() {
        assert_eq!(find("keys").unwrap().file, "docs/keys.md");
        assert_eq!(find("Script").unwrap().name, "scripting");
        assert!(find("nope").is_err());
    }

    #[test]
    fn writes_the_readme_and_docs_with_working_links() {
        let dir = std::env::temp_dir().join(format!("lazypost-docs-{}", uuid::Uuid::new_v4()));
        write(&dir).unwrap();
        assert!(dir.join("README.md").is_file());
        assert!(dir.join("docs/keys.md").is_file());
        fs::remove_dir_all(dir).unwrap();
    }
}
