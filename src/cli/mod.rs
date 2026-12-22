mod args;
mod docs;
mod run;
mod style;
mod transfer;

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};

use args::ExportFormat;
pub use args::{Args, Command};

use crate::http::{HttpSession, Job};
use crate::interop::curl::to_curl;
use crate::workspace::{scaffold, State, Workspace};

pub fn resolve_root(dir: Option<PathBuf>) -> PathBuf {
    match dir {
        Some(dir) => dir,
        None => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            Workspace::find_root(&cwd)
        }
    }
}

fn run_target(dir: Option<PathBuf>) -> (PathBuf, Option<PathBuf>) {
    let Some(target) = dir else {
        return (resolve_root(None), None);
    };
    if target.join(crate::workspace::CONFIG_FILE).is_file() {
        return (target, None);
    }
    let start = if target.is_file() {
        target.parent().map(Path::to_path_buf).unwrap_or_default()
    } else {
        target.clone()
    };
    let root = Workspace::find_root(&absolute(&start));
    if root.join(crate::workspace::CONFIG_FILE).is_file() {
        (root, Some(absolute(&target)))
    } else {
        (target, None)
    }
}

fn absolute(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

pub fn execute(command: Command) -> Result<i32> {
    match command {
        Command::Run(args) => {
            let (root, scope) = run_target(args.dir.clone());
            run::run(args, &root, scope.as_deref())
        }
        Command::Init { dir } => init(&dir.unwrap_or_else(|| PathBuf::from("."))),
        Command::Curl { file, env } => curl(&file, env),
        Command::Docs { name, write } => match (name, write) {
            (_, Some(dir)) => docs::write(&dir),
            (Some(name), None) => docs::show(&name),
            (None, None) => docs::list(),
        },
        Command::Import(args) => transfer::import(args),
        Command::Export(ExportFormat::Curl { file, env }) => curl(&file, env),
        Command::Export(ExportFormat::Postman {
            dir,
            output,
            envs,
            all_envs,
            globals,
        }) => transfer::export_postman(&resolve_root(dir), output, &envs, all_envs, globals),
    }
}

fn init(dir: &Path) -> Result<i32> {
    for path in scaffold(dir)? {
        println!("created {}", path.display());
    }
    println!("\nopen it with: lazypost {}", dir.display());
    Ok(0)
}

fn curl(file: &Path, env: Option<String>) -> Result<i32> {
    let file = std::path::absolute(file)?;
    let start = file.parent().ok_or_else(|| anyhow!("invalid path"))?;
    let workspace = Workspace::load(&Workspace::find_root(start));
    workspace.requests.get(&file).ok_or_else(|| {
        anyhow!(
            "{} is not a request of {}",
            file.display(),
            workspace.root.display()
        )
    })?;
    let state = State::load(&workspace.root);
    let env_name = env.or_else(|| workspace.initial_env(&state));
    let job = Job::new(&workspace, &file, env_name.as_deref());
    let (resolved, missing) =
        job.preview_with_token(&state.vars, &HttpSession::new(&workspace.root));
    if !missing.is_empty() {
        eprintln!("missing vars: {}", missing.join(", "));
    }
    println!("{}", to_curl(&resolved.map_err(|e| anyhow!(e))?));
    Ok(0)
}
