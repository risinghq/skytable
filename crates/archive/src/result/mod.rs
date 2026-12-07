mod progress;
mod rows;
mod save;

pub use progress::{Progress, Received};
pub(crate) use save::save;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fetched {
    pub rows: u64,
    pub truncated: bool,
}
