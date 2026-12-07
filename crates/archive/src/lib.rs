mod cancel;
mod client;
mod error;
#[cfg(feature = "fake")]
pub mod fake;
mod result;
mod tap;
mod uws;

pub use cancel::Cancel;
pub use client::{Backoff, Client, GAIA, GAIA_ROW_CAP, USER_AGENT};
pub use error::Error;
pub use result::{Fetched, Progress, Received};
pub use tap::Query;
pub use uws::{Job, Phase};
