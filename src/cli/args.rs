use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "lazypost",
    version,
    about = "Postman in the terminal: YAML requests, Postman-compatible JavaScript and LazyVim-style keys",
    args_conflicts_with_subcommands = true
)]
pub struct Args {
    #[command(subcommand)]
    pub command: Option<Command>,
    #[arg(
        help = "Workspace folder (default: nearest folder with lazypost.yaml, or the current one)"
    )]
    pub dir: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    #[command(about = "Run requests headlessly and report tests (exit code 1 on failure)")]
    Run(RunArgs),
    #[command(about = "Create an example workspace")]
    Init {
        #[arg(help = "Target folder (default: current folder)")]
        dir: Option<PathBuf>,
    },
    #[command(about = "Print a request as a curl command")]
    Curl {
        #[arg(help = "Request file")]
        file: PathBuf,
        #[arg(short, long, help = "Environment name")]
        env: Option<String>,
    },
}

#[derive(Debug, clap::Args)]
pub struct RunArgs {
    #[arg(help = "Workspace folder")]
    pub dir: Option<PathBuf>,
    #[arg(short, long, help = "Environment name")]
    pub env: Option<String>,
    #[arg(
        short = 'r',
        long = "request",
        help = "Only run requests whose path or name contains this text (repeatable)"
    )]
    pub filters: Vec<String>,
    #[arg(
        long = "var",
        value_name = "KEY=VALUE",
        help = "Set a runtime variable (repeatable)"
    )]
    pub vars: Vec<String>,
    #[arg(short, long, help = "Print script logs")]
    pub verbose: bool,
    #[arg(long, help = "Load and save runtime variables in .lazypost/state.yaml")]
    pub state: bool,
    #[arg(long, help = "Stop at the first failure")]
    pub bail: bool,
}
