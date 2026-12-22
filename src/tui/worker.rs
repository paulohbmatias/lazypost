use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use crate::http::{next_index, Cancel, HttpSession, Job, RunOutput, MAX_STEPS};
use crate::vars::VarMap;

pub enum WorkerEvent {
    Finished {
        job: Job,
        output: Box<RunOutput>,
    },
    BatchItemStarted {
        index: usize,
    },
    BatchItemFinished {
        index: usize,
        job: Job,
        output: Box<RunOutput>,
    },
    BatchFinished,
    SignIn(String),
}

pub struct Worker {
    sender: Sender<WorkerEvent>,
    receiver: Receiver<WorkerEvent>,
    session: HttpSession,
}

impl Worker {
    pub fn new(root: &Path) -> Worker {
        let (sender, receiver) = mpsc::channel();
        let requests = sender.clone();
        let session = HttpSession::new(root).with_sign_in(Arc::new(move |url: &str| {
            let _ = requests.send(WorkerEvent::SignIn(url.to_string()));
        }));
        Worker {
            sender,
            receiver,
            session,
        }
    }

    pub fn session(&self) -> &HttpSession {
        &self.session
    }

    pub fn run(&self, job: Job, runtime: VarMap, cancel: Cancel) {
        let sender = self.sender.clone();
        let session = self.session.with_cancel(cancel);
        thread::spawn(move || {
            let output = job.execute(&runtime, &session);
            let _ = sender.send(WorkerEvent::Finished {
                job,
                output: Box::new(output),
            });
        });
    }

    pub fn run_batch(&self, jobs: Vec<Job>, mut runtime: VarMap, cancel: Cancel) {
        let sender = self.sender.clone();
        let session = self.session.with_cancel(cancel.clone());
        thread::spawn(move || {
            let names: Vec<String> = jobs.iter().map(|job| job.name.clone()).collect();
            let mut current = (!jobs.is_empty()).then_some(0);
            let mut steps = 0;
            while let Some(index) = current {
                if cancel.is_cancelled() || steps == MAX_STEPS {
                    break;
                }
                steps += 1;
                let job = jobs[index].clone();
                let _ = sender.send(WorkerEvent::BatchItemStarted { index });
                let output = job.execute(&runtime, &session);
                apply_changes(&mut runtime, &output);
                current = next_index(&names, index, output.next.as_ref());
                let _ = sender.send(WorkerEvent::BatchItemFinished {
                    index,
                    job,
                    output: Box::new(output),
                });
            }
            let _ = sender.send(WorkerEvent::BatchFinished);
        });
    }

    pub fn drain(&self) -> Vec<WorkerEvent> {
        self.receiver.try_iter().collect()
    }
}

fn apply_changes(runtime: &mut VarMap, output: &RunOutput) {
    for (key, value) in &output.changes {
        match value {
            Some(value) => {
                runtime.insert(key.clone(), value.clone());
            }
            None => {
                runtime.shift_remove(key);
            }
        }
    }
}
