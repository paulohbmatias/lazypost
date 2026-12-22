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
    #[arg(
        long,
        value_name = "FILE",
        help = "Select this request on start (its workspace is used when no folder is given)"
    )]
    pub open: Option<PathBuf>,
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
    #[command(about = "Import Postman, Insomnia, OpenAPI, Swagger or curl (format is detected)")]
    Import(ImportArgs),
    #[command(
        subcommand,
        about = "Export the workspace to Postman, or a request to curl or code"
    )]
    Export(ExportFormat),
    #[command(about = "Read the guides: list them, show one, or save them as Markdown")]
    Docs {
        #[arg(help = "Guide name or prefix, such as keys or scripting")]
        name: Option<String>,
        #[arg(long, value_name = "DIR", help = "Write README.md and docs/ into DIR")]
        write: Option<PathBuf>,
    },
    #[command(about = "Print a request as a curl command (same as `export curl`)")]
    Curl {
        #[arg(help = "Request file")]
        file: PathBuf,
        #[arg(short, long, help = "Environment name")]
        env: Option<String>,
    },
}

#[derive(Debug, clap::Args)]
pub struct ImportArgs {
    #[arg(help = "Files to import, or - to read standard input")]
    pub sources: Vec<String>,
    #[arg(long, value_name = "COMMAND", help = "Import this curl command")]
    pub curl: Option<String>,
    #[arg(
        long,
        value_name = "DIR",
        help = "Workspace or folder to import into (default: the current workspace); a collection becomes the workspace when DIR has no lazypost.yaml"
    )]
    pub into: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub enum ExportFormat {
    #[command(
        about = "Write a Postman Collection v2.1 file, plus environment and globals files if asked"
    )]
    Postman {
        #[arg(help = "Workspace folder")]
        dir: Option<PathBuf>,
        #[arg(
            short,
            long,
            value_name = "FILE",
            help = "Collection file (default: <name>.postman_collection.json in the workspace)"
        )]
        output: Option<PathBuf>,
        #[arg(
            short,
            long = "env",
            value_name = "NAME",
            help = "Also export this environment (repeatable)"
        )]
        envs: Vec<String>,
        #[arg(long, help = "Also export every environment")]
        all_envs: bool,
        #[arg(long, help = "Also export globals.yaml as a Postman globals file")]
        globals: bool,
    },
    #[command(about = "Print a request as code in another language")]
    Code {
        #[arg(help = "Request file")]
        file: PathBuf,
        #[arg(
            short,
            long,
            value_name = "NAME",
            help = "curl, httpie, powershell, python, javascript, axios, go, java, csharp, php, ruby or rust"
        )]
        lang: String,
        #[arg(short, long, help = "Environment name")]
        env: Option<String>,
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
    #[arg(help = "Workspace folder, or a request file or folder inside one to run only that")]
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
    #[arg(
        short,
        long,
        value_name = "FILE",
        help = "Run once per row of this CSV or JSON file; columns become variables"
    )]
    pub data: Option<PathBuf>,
    #[arg(
        short = 'n',
        long,
        value_name = "N",
        help = "How many times to run (default: once, or once per data row)"
    )]
    pub iterations: Option<usize>,
    #[arg(long, value_name = "FILE", help = "Write a JUnit XML report")]
    pub junit: Option<PathBuf>,
}
