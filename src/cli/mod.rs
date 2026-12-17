mod args;
mod run;
mod style;

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};

pub use args::{Args, Command};

use crate::export::to_curl;
use crate::http::Job;
use crate::workspace::{scaffold, to_var_map, State, Workspace};

pub fn resolve_root(dir: Option<PathBuf>) -> PathBuf {
    match dir {
        Some(dir) => dir,
        None => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            Workspace::find_root(&cwd)
        }
    }
}

pub fn execute(command: Command) -> Result<i32> {
    match command {
        Command::Run(args) => {
            let root = resolve_root(args.dir.clone());
            run::run(args, &root)
        }
        Command::Init { dir } => init(&dir.unwrap_or_else(|| PathBuf::from("."))),
        Command::Curl { file, env } => curl(&file, env),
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
    let loaded = workspace.requests.get(&file).ok_or_else(|| {
        anyhow!(
            "{} is not a request of {}",
            file.display(),
            workspace.root.display()
        )
    })?;
    let state = State::load(&workspace.root);
    let env_name = env.or_else(|| workspace.initial_env(&state));
    let env_vars = env_name
        .as_ref()
        .and_then(|name| workspace.environment(name).map(|e| e.vars.clone()))
        .unwrap_or_default();
    let job = Job {
        path: file.clone(),
        name: workspace.request_name(&file),
        environment: env_name.clone(),
        def: loaded.def.clone(),
        config: workspace.config.clone(),
        layers: vec![
            ("collection".into(), to_var_map(&workspace.config.vars)),
            ("env".into(), env_vars),
        ],
    };
    let (resolved, missing) = job.preview(&state.vars);
    if !missing.is_empty() {
        eprintln!("missing vars: {}", missing.join(", "));
    }
    println!("{}", to_curl(&resolved.map_err(|e| anyhow!(e))?));
    Ok(0)
}
