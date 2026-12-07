use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Received {
    pub rows: u64,
    pub total: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Progress {
    received: Arc<Mutex<Option<Received>>>,
}

impl Progress {
    pub fn new() -> Progress {
        Progress::default()
    }

    pub fn received(&self) -> Option<Received> {
        *self.received.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn set(&self, received: Received) {
        *self.received.lock().unwrap_or_else(PoisonError::into_inner) = Some(received);
    }
}
