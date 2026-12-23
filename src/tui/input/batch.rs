use std::io;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, Event, KeyEvent};

const MOST_EVENTS: usize = 4096;
const MOST_SILENT_RECORDS: usize = 64;

pub trait EventSource {
    fn poll(&mut self, wait: Duration) -> io::Result<bool>;
    fn read(&mut self) -> io::Result<Event>;
    fn queued(&mut self) -> io::Result<usize>;
    fn now(&self) -> Instant;

    fn has_more(&mut self) -> io::Result<bool> {
        for _ in 0..MOST_SILENT_RECORDS {
            if self.poll(Duration::ZERO)? {
                return Ok(true);
            }
            if self.queued()? == 0 {
                break;
            }
        }
        Ok(false)
    }
}

pub struct TerminalEvents;

impl EventSource for TerminalEvents {
    fn poll(&mut self, wait: Duration) -> io::Result<bool> {
        event::poll(wait)
    }

    fn read(&mut self) -> io::Result<Event> {
        event::read()
    }

    #[cfg(windows)]
    fn queued(&mut self) -> io::Result<usize> {
        let console =
            crossterm_winapi::Console::from(crossterm_winapi::Handle::current_in_handle()?);
        console
            .number_of_console_input_events()
            .map(|records| records as usize)
    }

    #[cfg(not(windows))]
    fn queued(&mut self) -> io::Result<usize> {
        Ok(0)
    }

    fn now(&self) -> Instant {
        Instant::now()
    }
}

#[derive(Debug)]
pub struct Batch {
    pub events: Vec<Event>,
    pub span: Duration,
}

impl Batch {
    pub fn read(
        source: &mut impl EventSource,
        quiet_since: Instant,
        mut patience: impl FnMut(&[KeyEvent], Duration) -> Duration,
    ) -> io::Result<Batch> {
        let mut events = Vec::new();
        let mut keys = Vec::new();
        let mut span = Duration::ZERO;
        let mut last_key = quiet_since;
        let mut arrived = quiet_since;
        let mut queued = 0;
        loop {
            let event = source.read()?;
            if queued == 0 {
                queued = source.queued()?;
                arrived = source.now();
            } else {
                queued -= 1;
            }
            if let Event::Key(key) = &event {
                keys.push(*key);
                span = arrived - quiet_since;
                last_key = source.now();
            }
            events.push(event);
            let is_full = events.len() % MOST_EVENTS == 0;
            if !is_full && source.has_more()? {
                continue;
            }
            let until = last_key + patience(&keys, span);
            let wait = until.saturating_duration_since(source.now());
            if is_full && wait.is_zero() || !source.poll(wait)? {
                return Ok(Batch { events, span });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use ratatui::crossterm::event::{KeyCode, KeyModifiers};

    use super::*;

    enum Step {
        Key(char),
        Silent,
        Gap(Duration),
    }

    struct Script {
        steps: VecDeque<Step>,
        clock: Instant,
        read_cost: Duration,
    }

    impl Script {
        fn new(steps: impl IntoIterator<Item = Step>) -> Script {
            Script {
                steps: steps.into_iter().collect(),
                clock: Instant::now(),
                read_cost: Duration::ZERO,
            }
        }

        fn batch(&mut self, patience: Duration) -> (String, Duration) {
            let quiet_since = self.clock;
            let batch = Batch::read(self, quiet_since, |_, _| patience).unwrap();
            let text = batch.events.iter().map(|event| match event {
                Event::Key(KeyEvent {
                    code: KeyCode::Char(c),
                    ..
                }) => *c,
                other => panic!("{other:?}"),
            });
            (text.collect(), batch.span)
        }
    }

    impl EventSource for Script {
        fn poll(&mut self, wait: Duration) -> io::Result<bool> {
            loop {
                match self.steps.front() {
                    Some(Step::Key(_)) => return Ok(true),
                    Some(Step::Silent) => {
                        self.steps.pop_front();
                        if wait.is_zero() {
                            return Ok(false);
                        }
                    }
                    Some(Step::Gap(gap)) if *gap <= wait => {
                        self.clock += *gap;
                        self.steps.pop_front();
                    }
                    _ => return Ok(false),
                }
            }
        }

        fn read(&mut self) -> io::Result<Event> {
            self.clock += self.read_cost;
            match self.steps.pop_front() {
                Some(Step::Key(c)) => Ok(Event::Key(KeyEvent::new(
                    KeyCode::Char(c),
                    KeyModifiers::NONE,
                ))),
                _ => panic!("read before a key arrived"),
            }
        }

        fn queued(&mut self) -> io::Result<usize> {
            let arrived = |step: &&Step| !matches!(step, Step::Gap(_));
            Ok(self.steps.iter().take_while(arrived).count())
        }

        fn now(&self) -> Instant {
            self.clock
        }
    }

    fn typed(text: &str) -> impl Iterator<Item = Step> + '_ {
        text.chars().flat_map(|c| {
            let is_shifted = !c.is_ascii_lowercase() && c != ' ';
            let around = move || is_shifted.then_some(Step::Silent);
            around().into_iter().chain([Step::Key(c)]).chain(around())
        })
    }

    #[test]
    fn records_that_are_not_events_do_not_split_what_arrived_together() {
        let text = "curl https://a.test -H 'X: {Y}'";
        let (batch, _) = Script::new(typed(text)).batch(Duration::ZERO);
        assert_eq!(batch, text);
    }

    #[test]
    fn a_paste_that_arrives_in_pieces_is_read_whole_with_patience() {
        let gap = Duration::from_millis(90);
        let pieces = || {
            let first = typed("curl https://");
            first.chain([Step::Gap(gap)]).chain(typed("a.test"))
        };
        let (hasty, _) = Script::new(pieces()).batch(Duration::from_millis(20));
        assert_eq!(hasty, "curl https://");
        let (patient, _) = Script::new(pieces()).batch(Duration::from_millis(100));
        assert_eq!(patient, "curl https://a.test");
    }

    #[test]
    fn a_slow_computer_does_not_make_a_paste_look_typed() {
        let mut script = Script::new(typed("everything was already here"));
        script.read_cost = Duration::from_millis(60);
        let (_, span) = script.batch(Duration::ZERO);
        assert_eq!(span, Duration::from_millis(60));
    }
}
