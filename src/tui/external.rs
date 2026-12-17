use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

const EDITOR_VARIABLES: &[&str] = &["LAZYPOST_EDITOR", "palette().visual", "EDITOR"];
#[cfg(windows)]
const FALLBACKS: &[&str] = &["nvim", "vim", "notepad"];
#[cfg(not(windows))]
const FALLBACKS: &[&str] = &["nvim", "vim", "nano", "vi"];

pub fn open(path: &Path) -> Result<(), String> {
    for command in candidates() {
        let Some((program, args)) = command.split_first() else {
            continue;
        };
        match Command::new(program).args(args).arg(path).status() {
            Ok(_) => return Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("{program}: {error}")),
        }
    }
    Err("no editor found, set $EDITOR".into())
}

fn candidates() -> Vec<Vec<String>> {
    EDITOR_VARIABLES
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .filter(|value| !value.trim().is_empty())
        .map(|value| value.split_whitespace().map(str::to_string).collect())
        .chain(FALLBACKS.iter().map(|program| vec![program.to_string()]))
        .collect()
}
