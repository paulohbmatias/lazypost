use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};

const EDITOR_VARIABLES: &[&str] = &["LAZYPOST_EDITOR", "VISUAL", "EDITOR"];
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

pub struct Neovim {
    program: String,
    server: String,
    plugin: bool,
}

impl Neovim {
    pub fn detect() -> Option<Neovim> {
        let set = |name: &str| {
            std::env::var(name)
                .ok()
                .filter(|value| !value.trim().is_empty())
        };
        if set("LAZYPOST_EDITOR").is_some() {
            return None;
        }
        Some(Neovim {
            server: set("NVIM")?,
            program: set("LAZYPOST_NVIM_PROGRAM").unwrap_or_else(|| "nvim".to_string()),
            plugin: set("LAZYPOST_NVIM_PLUGIN").is_some(),
        })
    }

    pub fn open(&self, path: &Path) -> Result<(), String> {
        let mut command = Command::new(&self.program);
        command.arg("--server").arg(&self.server);
        if self.plugin {
            command.arg("--remote-expr").arg(edit_expression(path));
        } else {
            command.arg("--remote").arg(path);
        }
        let output = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| format!("{}: {error}", self.program))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "neovim: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }
}

fn edit_expression(path: &Path) -> String {
    let quoted = path.display().to_string().replace('\'', "''");
    format!("v:lua.require'lazypost'.edit('{quoted}')")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_expression_quotes_the_path_for_vimscript() {
        assert_eq!(
            edit_expression(Path::new("/tmp/it's/login.yaml")),
            "v:lua.require'lazypost'.edit('/tmp/it''s/login.yaml')"
        );
    }
}
