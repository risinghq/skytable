use crate::Phase;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the archive rejected the query: {message}")]
    Query { message: String },

    #[error("the archive answered with HTTP status {status}")]
    Status { status: u16 },

    #[error("the archive cannot be reached: {0}")]
    Network(String),

    #[error("the archive sent an unexpected answer: {0}")]
    Protocol(String),

    #[error("the archive aborted the job")]
    Aborted,

    #[error("the archive no longer holds the job's result")]
    Archived,

    #[error("the job stopped in phase {phase:?} and will not finish")]
    Stalled { phase: Phase },

    #[error("the query was cancelled")]
    Cancelled,

    #[error("cannot write the result: {0}")]
    Io(#[from] std::io::Error),
}

impl From<ureq::Error> for Error {
    fn from(error: ureq::Error) -> Error {
        Error::Network(error.to_string())
    }
}
