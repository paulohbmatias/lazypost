use std::fmt::Write;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};

use crate::http::RunOutput;

struct Suite {
    name: String,
    file: String,
    timestamp: Option<String>,
    elapsed: Duration,
    cases: Vec<Case>,
    logs: String,
}

struct Case {
    name: String,
    outcome: Outcome,
}

enum Outcome {
    Passed,
    Skipped,
    Failed(String),
    Broken(String),
}

#[derive(Default)]
pub struct JunitReport {
    name: String,
    suites: Vec<Suite>,
}

impl JunitReport {
    pub fn new(name: String) -> JunitReport {
        JunitReport {
            name,
            suites: Vec::new(),
        }
    }

    pub fn add(&mut self, name: &str, file: String, output: &RunOutput) {
        let name = match &output.iteration {
            Some(iteration) => format!("{name} [{iteration}]"),
            None => name.to_string(),
        };
        let mut cases: Vec<Case> = output
            .tests
            .iter()
            .map(|test| Case {
                name: test.name.clone(),
                outcome: if test.passed {
                    Outcome::Passed
                } else {
                    Outcome::Failed(test.message.clone().unwrap_or_else(|| "failed".into()))
                },
            })
            .collect();
        let request = match &output.error {
            Some(error) => Some(Outcome::Broken(error.clone())),
            None if output.skipped => Some(Outcome::Skipped),
            None if cases.is_empty() => Some(Outcome::Passed),
            None => None,
        };
        if let Some(outcome) = request {
            cases.insert(
                0,
                Case {
                    name: "request".into(),
                    outcome,
                },
            );
        }
        self.suites.push(Suite {
            name,
            file,
            timestamp: output
                .finished_at
                .map(|at| at.format("%Y-%m-%dT%H:%M:%S").to_string()),
            elapsed: output
                .response
                .as_ref()
                .map(|response| response.elapsed)
                .unwrap_or_default(),
            cases,
            logs: output.logs.join("\n"),
        });
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("could not create {}", dir.display()))?;
        }
        std::fs::write(path, self.to_xml())
            .with_context(|| format!("could not write {}", path.display()))
    }

    fn to_xml(&self) -> String {
        let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        let elapsed: Duration = self.suites.iter().map(|suite| suite.elapsed).sum();
        let _ = writeln!(
            xml,
            "<testsuites name=\"{}\" {} time=\"{:.3}\">",
            escape(&self.name),
            counts(self.suites.iter().flat_map(|suite| &suite.cases)),
            elapsed.as_secs_f64()
        );
        for suite in &self.suites {
            suite.write(&mut xml);
        }
        xml.push_str("</testsuites>\n");
        xml
    }
}

impl Suite {
    fn write(&self, xml: &mut String) {
        let timestamp = self
            .timestamp
            .as_ref()
            .map(|at| format!(" timestamp=\"{at}\""))
            .unwrap_or_default();
        let _ = writeln!(
            xml,
            "  <testsuite name=\"{}\" file=\"{}\" {} time=\"{:.3}\"{timestamp}>",
            escape(&self.name),
            escape(&self.file),
            counts(self.cases.iter()),
            self.elapsed.as_secs_f64()
        );
        let share = self.elapsed.as_secs_f64() / self.cases.len().max(1) as f64;
        for case in &self.cases {
            let open = format!(
                "    <testcase name=\"{}\" classname=\"{}\" time=\"{share:.3}\"",
                escape(&case.name),
                escape(&self.name)
            );
            let _ = match &case.outcome {
                Outcome::Passed => writeln!(xml, "{open}/>"),
                Outcome::Skipped => writeln!(xml, "{open}><skipped/></testcase>"),
                Outcome::Failed(message) => {
                    writeln!(xml, "{open}>{}</testcase>", problem("failure", message))
                }
                Outcome::Broken(message) => {
                    writeln!(xml, "{open}>{}</testcase>", problem("error", message))
                }
            };
        }
        if !self.logs.is_empty() {
            let _ = writeln!(xml, "    <system-out>{}</system-out>", escape(&self.logs));
        }
        xml.push_str("  </testsuite>\n");
    }
}

fn problem(tag: &str, message: &str) -> String {
    let text = escape(message);
    let first = escape(message.lines().next().unwrap_or(""));
    format!("<{tag} message=\"{first}\">{text}</{tag}>")
}

fn counts<'a>(cases: impl Iterator<Item = &'a Case>) -> String {
    let (mut total, mut failures, mut errors, mut skipped) = (0, 0, 0, 0);
    for case in cases {
        total += 1;
        match case.outcome {
            Outcome::Passed => {}
            Outcome::Failed(_) => failures += 1,
            Outcome::Broken(_) => errors += 1,
            Outcome::Skipped => skipped += 1,
        }
    }
    format!("tests=\"{total}\" failures=\"{failures}\" errors=\"{errors}\" skipped=\"{skipped}\"")
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' | '\t' => out.push(c),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::TestResult;

    #[test]
    fn reports_failures_errors_and_skips() {
        let mut report = JunitReport::new("Shop".into());
        report.add(
            "Login",
            "auth/login.yaml".into(),
            &RunOutput {
                tests: vec![
                    TestResult {
                        name: "is \"ok\"".into(),
                        passed: true,
                        message: None,
                    },
                    TestResult {
                        name: "has token".into(),
                        passed: false,
                        message: Some("expected <a> & b".into()),
                    },
                ],
                iteration: Some("1/2".into()),
                ..RunOutput::default()
            },
        );
        report.add(
            "Down",
            "down.yaml".into(),
            &RunOutput {
                error: Some("refused".into()),
                ..RunOutput::default()
            },
        );
        report.add(
            "Later",
            "later.yaml".into(),
            &RunOutput {
                skipped: true,
                ..RunOutput::default()
            },
        );
        let xml = report.to_xml();
        assert!(xml.contains(
            "<testsuites name=\"Shop\" tests=\"4\" failures=\"1\" errors=\"1\" skipped=\"1\""
        ));
        assert!(xml.contains("name=\"Login [1/2]\""));
        assert!(xml.contains("is &quot;ok&quot;"));
        assert!(xml.contains("<failure message=\"expected &lt;a&gt; &amp; b\">"));
        assert!(xml.contains("<error message=\"refused\">"));
        assert!(xml.contains("<skipped/>"));
    }
}
