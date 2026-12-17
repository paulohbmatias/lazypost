mod auth;
mod cli;
mod http;
mod interop;
mod script;
mod settings;
mod tui;
mod vars;
mod workspace;

use clap::Parser;

fn main() {
    let args = cli::Args::parse();
    let result = match args.command {
        Some(command) => cli::execute(command),
        None => tui::run(cli::resolve_root(args.dir)).map(|_| 0),
    };
    match result {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("lazypost: {error:#}");
            std::process::exit(2);
        }
    }
}
