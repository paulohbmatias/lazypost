use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Result};

use super::args::ImportArgs;
use super::resolve_root;
use super::style::{paint, Tone};
use crate::interop::{self, ExportOptions, Report};
use crate::workspace::Workspace;

fn print(report: &Report, verb: &str) {
    println!("{} {}", paint(verb, Tone::Green), report.summary);
    for path in &report.created {
        println!("  {}", paint(path.display().to_string(), Tone::Dim));
    }
    for warning in &report.warnings {
        println!("  {} {warning}", paint("warning:", Tone::Yellow));
    }
}

pub fn import(args: ImportArgs) -> Result<i32> {
    let root = match args.into {
        Some(dir) => dir,
        None => resolve_root(None),
    };
    let root = std::path::absolute(&root)?;
    if args.sources.is_empty() && args.curl.is_none() {
        bail!("nothing to import: give files, - for standard input, or --curl");
    }
    if let Some(command) = &args.curl {
        print(&interop::import_text(command, &root, &root)?, "imported");
    }
    for source in &args.sources {
        let report = if source == "-" {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            interop::import_text(&text, &root, &root)?
        } else {
            interop::import_file(Path::new(source), &root, &root)?
        };
        print(&report, "imported");
    }
    Ok(0)
}

pub fn export_postman(
    root: &Path,
    output: Option<PathBuf>,
    envs: &[String],
    all_envs: bool,
    globals: bool,
) -> Result<i32> {
    let workspace = Workspace::load(root);
    if let Some(error) = &workspace.config_error {
        bail!("{error}");
    }
    let environments = if all_envs {
        workspace.environments.iter().collect()
    } else {
        envs.iter()
            .map(|name| {
                workspace
                    .environment(name)
                    .ok_or_else(|| anyhow!("environment '{name}' not found"))
            })
            .collect::<Result<Vec<_>>>()?
    };
    let options = ExportOptions {
        output: output.unwrap_or_else(|| interop::default_collection_path(&workspace)),
        environments,
        globals,
    };
    print(&interop::export_postman(&workspace, &options)?, "exported");
    Ok(0)
}
