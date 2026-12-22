use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use tokio::sync::mpsc::UnboundedSender;

use crate::http::{
    next_step, Cancel, HttpResponse, HttpSession, Input, Iteration, Job, Live, RunOutput, MAX_STEPS,
};
use crate::workspace::{State, COOKIES_FILE, STATE_DIR};

pub enum WorkerEvent {
    Finished {
        job: Job,
        output: Box<RunOutput>,
    },
    Live {
        path: PathBuf,
        response: Box<HttpResponse>,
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
        let session = HttpSession::new(root)
            .with_saved_cookies(&saved_cookies(root))
            .with_sign_in(Arc::new(move |url: &str| {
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

    pub fn run(&self, job: Job, state: State, cancel: Cancel) -> UnboundedSender<Input> {
        let sender = self.sender.clone();
        let updates = self.sender.clone();
        let path = job.path.clone();
        let (live, input) = Live::new(move |response| {
            let _ = updates.send(WorkerEvent::Live {
                path: path.clone(),
                response: Box::new(response),
            });
        });
        let session = self.session.with_cancel(cancel).with_live(Some(live));
        thread::spawn(move || {
            let output = job.execute(&state, &session, &Iteration::default());
            let _ = sender.send(WorkerEvent::Finished {
                job,
                output: Box::new(output),
            });
        });
        input
    }

    pub fn run_batch(
        &self,
        jobs: Vec<Job>,
        iterations: Vec<Iteration>,
        mut state: State,
        cancel: Cancel,
    ) {
        let sender = self.sender.clone();
        let session = self.session.with_cancel(cancel.clone());
        thread::spawn(move || {
            let names: Vec<String> = jobs.iter().map(|job| job.name.clone()).collect();
            let mut current = (!jobs.is_empty() && !iterations.is_empty()).then_some((0, 0));
            let mut steps = 0;
            while let Some((round, item)) = current {
                if cancel.is_cancelled() || steps == MAX_STEPS {
                    break;
                }
                steps += 1;
                let job = jobs[item].clone();
                let index = round * jobs.len() + item;
                let _ = sender.send(WorkerEvent::BatchItemStarted { index });
                let output = job.execute(&state, &session, &iterations[round]);
                state.apply(&output.changes, job.environment.as_deref());
                current = next_step(
                    &names,
                    iterations.len(),
                    (round, item),
                    output.next.as_ref(),
                );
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

fn saved_cookies(root: &Path) -> String {
    std::fs::read_to_string(root.join(STATE_DIR).join(COOKIES_FILE)).unwrap_or_default()
}
