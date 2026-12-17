use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use reqwest::cookie::Jar;

use crate::http::{next_index, Job, RunOutput, MAX_STEPS};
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
}

pub struct Worker {
    sender: Sender<WorkerEvent>,
    receiver: Receiver<WorkerEvent>,
    jar: Arc<Jar>,
}

impl Worker {
    pub fn new() -> Worker {
        let (sender, receiver) = mpsc::channel();
        Worker {
            sender,
            receiver,
            jar: Arc::new(Jar::default()),
        }
    }

    pub fn clear_cookies(&mut self) {
        self.jar = Arc::new(Jar::default());
    }

    pub fn run(&self, job: Job, runtime: VarMap) {
        let sender = self.sender.clone();
        let jar = self.jar.clone();
        thread::spawn(move || {
            let output = job.execute(&runtime, &jar);
            let _ = sender.send(WorkerEvent::Finished {
                job,
                output: Box::new(output),
            });
        });
    }

    pub fn run_batch(&self, jobs: Vec<Job>, mut runtime: VarMap, cancel: Arc<AtomicBool>) {
        let sender = self.sender.clone();
        let jar = self.jar.clone();
        thread::spawn(move || {
            let names: Vec<String> = jobs.iter().map(|job| job.name.clone()).collect();
            let mut current = (!jobs.is_empty()).then_some(0);
            let mut steps = 0;
            while let Some(index) = current {
                if cancel.load(Ordering::Relaxed) || steps == MAX_STEPS {
                    break;
                }
                steps += 1;
                let job = jobs[index].clone();
                let _ = sender.send(WorkerEvent::BatchItemStarted { index });
                let output = job.execute(&runtime, &jar);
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
