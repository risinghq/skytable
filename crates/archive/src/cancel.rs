use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::Error;

#[derive(Clone, Debug, Default)]
pub struct Cancel {
    state: Arc<(Mutex<bool>, Condvar)>,
}

impl Cancel {
    pub fn new() -> Cancel {
        Cancel::default()
    }

    pub fn cancel(&self) {
        *self.flag() = true;
        self.state.1.notify_all();
    }

    pub fn is_cancelled(&self) -> bool {
        *self.flag()
    }

    pub(crate) fn check(&self) -> Result<(), Error> {
        if self.is_cancelled() {
            return Err(Error::Cancelled);
        }

        Ok(())
    }

    pub(crate) fn sleep(&self, duration: Duration) -> Result<(), Error> {
        let (flag, _) = self
            .state
            .1
            .wait_timeout_while(self.flag(), duration, |cancelled| !*cancelled)
            .unwrap_or_else(PoisonError::into_inner);

        if *flag {
            return Err(Error::Cancelled);
        }

        Ok(())
    }

    fn flag(&self) -> MutexGuard<'_, bool> {
        self.state.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
