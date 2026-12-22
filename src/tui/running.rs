use tokio::sync::mpsc::UnboundedSender;

use crate::http::{Cancel, Input};

const GENTLE_STOPS: usize = 2;

pub struct Running {
    cancel: Cancel,
    input: UnboundedSender<Input>,
    is_live: bool,
    stops: usize,
}

impl Running {
    pub fn new(cancel: Cancel, input: UnboundedSender<Input>) -> Running {
        Running {
            cancel,
            input,
            is_live: false,
            stops: 0,
        }
    }

    pub fn is_live(&self) -> bool {
        self.is_live
    }

    pub fn mark_live(&mut self) -> bool {
        !std::mem::replace(&mut self.is_live, true)
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    pub fn send(&self, text: String) {
        let _ = self.input.send(Input::Message(text));
    }

    pub fn finish_sending(&self) {
        let _ = self.input.send(Input::Finish);
    }

    pub fn stop(&mut self) {
        self.stops += 1;
        if self.is_live && self.stops <= GENTLE_STOPS {
            self.finish_sending();
        } else {
            self.cancel.cancel();
        }
    }
}
