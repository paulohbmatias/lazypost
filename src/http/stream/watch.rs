use std::future::pending;
use std::time::Duration;

use tokio::time::{interval, sleep_until, Instant, Interval, MissedTickBehavior};

use super::{Input, Live};
use crate::http::session::HttpSession;

const PUBLISH_EVERY: Duration = Duration::from_millis(100);

#[derive(Debug, PartialEq, Eq)]
pub enum Signal {
    Stop,
    TimeOver,
    Input(Input),
    Tick,
}

pub struct Watch {
    session: HttpSession,
    deadline: Option<Instant>,
    ticks: Interval,
}

impl Watch {
    pub fn new(session: &HttpSession, deadline: Option<Instant>) -> Watch {
        let mut ticks = interval(PUBLISH_EVERY);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Watch {
            session: session.clone(),
            deadline,
            ticks,
        }
    }

    pub fn is_interactive(&self) -> bool {
        self.session.live.is_some()
    }

    pub async fn next(&mut self) -> Signal {
        let deadline = self.deadline;
        let live = self.session.live.clone();
        tokio::select! {
            _ = self.session.cancel.cancelled() => Signal::Stop,
            _ = over(deadline) => Signal::TimeOver,
            input = typed(live.as_ref()) => Signal::Input(input),
            _ = self.ticks.tick() => Signal::Tick,
        }
    }
}

async fn over(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => sleep_until(deadline).await,
        None => pending().await,
    }
}

async fn typed(live: Option<&Live>) -> Input {
    let Some(live) = live else {
        return pending().await;
    };
    let received = live.input.lock().await.recv().await;
    match received {
        Some(input) => input,
        None => pending().await,
    }
}
