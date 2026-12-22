use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use tokio::runtime::Runtime;
use tokio::sync::Notify;

pub const CANCELLED: &str = "cancelled";
const POLL: Duration = Duration::from_millis(50);

#[derive(Debug, Default)]
struct Signal {
    raised: AtomicBool,
    notify: Notify,
}

#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<Signal>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.raised.store(true, Ordering::SeqCst);
        self.0.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.raised.load(Ordering::SeqCst)
    }

    pub async fn cancelled(&self) {
        loop {
            let notified = self.0.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }

    pub fn run<T>(&self, work: impl Future<Output = Result<T, String>>) -> Result<T, String> {
        runtime().block_on(async {
            tokio::select! {
                biased;
                _ = self.cancelled() => Err(CANCELLED.to_string()),
                result = work => result,
            }
        })
    }

    pub fn sleep(&self, duration: Duration) {
        let deadline = Instant::now() + duration;
        while !self.is_cancelled() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            std::thread::sleep(left.min(POLL));
        }
    }
}

pub fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("lazypost-net")
            .enable_all()
            .build()
            .expect("network runtime")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_pending_work_and_sleep() {
        let cancel = Cancel::default();
        let other = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(40));
            other.cancel();
        });
        let started = Instant::now();
        let result: Result<(), String> = cancel.run(std::future::pending());
        assert_eq!(result, Err(CANCELLED.to_string()));
        cancel.sleep(Duration::from_secs(20));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
