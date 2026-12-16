use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::http::RunOutput;

#[derive(Debug, Clone)]
pub struct ItemReport {
    pub status: Option<u16>,
    pub elapsed_ms: Option<u128>,
    pub passed: usize,
    pub failed: usize,
    pub error: Option<String>,
}

impl ItemReport {
    pub fn is_success(&self) -> bool {
        self.error.is_none() && self.failed == 0
    }
}

#[derive(Debug, Clone)]
pub enum ItemState {
    Pending,
    Running,
    Done(ItemReport),
}

#[derive(Debug, Clone)]
pub struct RunItem {
    pub path: PathBuf,
    pub name: String,
    pub method: String,
    pub state: ItemState,
}

#[derive(Debug)]
pub struct Runner {
    pub title: String,
    pub items: Vec<RunItem>,
    pub cursor: usize,
    started: Instant,
    finished: Option<Duration>,
    cancel: Arc<AtomicBool>,
}

impl Runner {
    pub fn new(title: String, items: Vec<RunItem>) -> Runner {
        Runner {
            title,
            items,
            cursor: 0,
            started: Instant::now(),
            finished: None,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn is_running(&self) -> bool {
        self.finished.is_none()
    }

    pub fn elapsed(&self) -> Duration {
        self.finished.unwrap_or_else(|| self.started.elapsed())
    }

    pub fn mark_running(&mut self, index: usize) {
        if let Some(item) = self.items.get_mut(index) {
            item.state = ItemState::Running;
        }
    }

    pub fn mark_done(&mut self, index: usize, output: &RunOutput) {
        if let Some(item) = self.items.get_mut(index) {
            item.state = ItemState::Done(ItemReport {
                status: output.response.as_ref().map(|r| r.status),
                elapsed_ms: output.response.as_ref().map(|r| r.elapsed_ms()),
                passed: output.passed(),
                failed: output.failed(),
                error: output.error.clone(),
            });
        }
    }

    pub fn finish(&mut self) {
        self.finished = Some(self.started.elapsed());
    }

    pub fn reports(&self) -> impl Iterator<Item = &ItemReport> {
        self.items.iter().filter_map(|item| match &item.state {
            ItemState::Done(report) => Some(report),
            _ => None,
        })
    }

    pub fn move_by(&mut self, delta: isize) {
        let last = self.items.len().saturating_sub(1) as isize;
        self.cursor = (self.cursor as isize + delta).clamp(0, last.max(0)) as usize;
    }
}
