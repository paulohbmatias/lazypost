use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{anyhow, bail, Result};
use reqwest::cookie::Jar;

use super::args::RunArgs;
use super::style::{paint, status, Tone};
use crate::http::{next_index, Job, RunOutput, MAX_STEPS};
use crate::workspace::{State, Workspace};

pub fn run(args: RunArgs, root: &Path) -> Result<i32> {
    let workspace = Workspace::load(root);
    if let Some(error) = &workspace.config_error {
        bail!("{error}");
    }
    let mut state = if args.state {
        State::load(&workspace.root)
    } else {
        State::default()
    };
    let env_name = args.env.clone().or_else(|| workspace.initial_env(&state));
    let env_vars = match &env_name {
        Some(name) => {
            let env = workspace
                .environment(name)
                .ok_or_else(|| anyhow!("environment '{name}' not found"))?;
            if let Some(error) = &env.error {
                bail!("{error}");
            }
            env.vars.clone()
        }
        None => Default::default(),
    };
    for pair in &args.vars {
        let (key, value) = pair
            .split_once('=')
            .ok_or_else(|| anyhow!("--var expects KEY=VALUE, got '{pair}'"))?;
        state.vars.insert(key.trim().to_string(), value.to_string());
    }

    let paths: Vec<_> = workspace
        .order
        .iter()
        .filter(|path| matches_filters(&workspace, path, &args.filters))
        .cloned()
        .collect();
    if paths.is_empty() {
        bail!("no requests found in {}", workspace.root.display());
    }

    println!(
        "{} {} {}",
        paint("lazypost", Tone::Bold),
        paint(workspace.name(), Tone::Cyan),
        paint(
            format!("env: {}", env_name.as_deref().unwrap_or("none")),
            Tone::Dim
        )
    );

    let layers = vec![
        (
            "collection".to_string(),
            crate::workspace::to_var_map(&workspace.config.vars),
        ),
        ("env".to_string(), env_vars),
    ];
    let jar = Arc::new(Jar::default());
    let started = Instant::now();
    let mut summary = Summary::default();

    let names: Vec<String> = paths.iter().map(|path| workspace.request_name(path)).collect();
    let mut current = Some(0);
    let mut steps = 0;
    while let Some(index) = current {
        if steps == MAX_STEPS {
            println!("{}", paint(format!("stopped after {MAX_STEPS} requests"), Tone::Yellow));
            break;
        }
        steps += 1;
        let path = &paths[index];
        let job = Job {
            path: path.clone(),
            name: names[index].clone(),
            environment: env_name.clone(),
            def: workspace.requests[path].def.clone(),
            config: workspace.config.clone(),
            layers: layers.clone(),
        };
        let output = job.execute(&state.vars, &jar);
        state.apply(&output.changes);
        print_output(&job, &output, args.verbose);
        summary.add(&output);
        if args.bail && !output.is_success() {
            break;
        }
        current = next_index(&names, index, output.next.as_ref());
    }

    if args.state {
        state.save(&workspace.root)?;
    }
    summary.print(started.elapsed().as_millis());
    Ok(if summary.is_success() { 0 } else { 1 })
}

fn matches_filters(workspace: &Workspace, path: &Path, filters: &[String]) -> bool {
    if filters.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {}",
        workspace.relative(path),
        workspace.request_name(path)
    )
    .to_lowercase();
    filters.iter().any(|f| haystack.contains(&f.to_lowercase()))
}

fn print_output(job: &Job, output: &RunOutput, verbose: bool) {
    let mark = if output.skipped {
        paint("-", Tone::Dim)
    } else if output.is_success() {
        paint("✓", Tone::Green)
    } else {
        paint("✗", Tone::Red)
    };
    let method = job
        .def
        .as_ref()
        .map(|d| d.method.to_uppercase())
        .unwrap_or_else(|_| "?".into());
    let mut line = format!(
        "{mark} {} {}",
        paint(format!("{method:<7}"), Tone::Bold),
        job.name
    );
    if output.skipped {
        line.push_str(&format!("  {}", paint("skipped", Tone::Dim)));
    }
    if let Some(response) = &output.response {
        line.push_str(&format!(
            "  {} {}",
            paint(
                format!("{} {}", response.status, response.reason),
                status(response.status)
            ),
            paint(format!("{} ms", response.elapsed_ms()), Tone::Dim)
        ));
    }
    println!("{line}");
    if !output.missing.is_empty() {
        println!(
            "    {}",
            paint(
                format!("missing vars: {}", output.missing.join(", ")),
                Tone::Yellow
            )
        );
    }
    for test in &output.tests {
        match (&test.passed, &test.message) {
            (true, _) => println!("    {} {}", paint("✓", Tone::Green), test.name),
            (false, Some(message)) => println!(
                "    {} {}: {}",
                paint("✗", Tone::Red),
                test.name,
                paint(message, Tone::Red)
            ),
            (false, None) => println!("    {} {}", paint("✗", Tone::Red), test.name),
        }
    }
    if let Some(error) = &output.error {
        println!("    {}", paint(format!("error: {error}"), Tone::Red));
    }
    if verbose {
        for log in &output.logs {
            println!("    {} {log}", paint("│", Tone::Dim));
        }
    }
}

#[derive(Default)]
struct Summary {
    requests: usize,
    failed_requests: usize,
    passed_tests: usize,
    failed_tests: usize,
}

impl Summary {
    fn add(&mut self, output: &RunOutput) {
        self.requests += 1;
        self.passed_tests += output.passed();
        self.failed_tests += output.failed();
        if !output.is_success() {
            self.failed_requests += 1;
        }
    }

    fn is_success(&self) -> bool {
        self.failed_requests == 0
    }

    fn print(&self, elapsed_ms: u128) {
        let tone = if self.is_success() {
            Tone::Green
        } else {
            Tone::Red
        };
        println!(
            "\n{} requests, {} failed · tests {} passed, {} failed · {} ms",
            self.requests,
            paint(self.failed_requests.to_string(), tone),
            self.passed_tests,
            self.failed_tests,
            elapsed_ms
        );
    }
}
