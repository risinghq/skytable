mod rows;
mod save;

pub(crate) use save::save;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fetched {
    pub rows: u64,
    pub truncated: bool,
}
