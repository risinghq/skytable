use std::path::Path;

use crate::fits::{self, Document, ReadError};
use crate::votable;

/// Reads a table file by its content, not its name: a VOTable starts with an
/// XML tag, and anything else is read as FITS.
pub fn read_path(path: &Path) -> Result<Document, ReadError> {
    read_bytes(&std::fs::read(path)?)
}

pub fn read_bytes(bytes: &[u8]) -> Result<Document, ReadError> {
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);

    if text.trim_ascii_start().starts_with(b"<") {
        votable::read_bytes(bytes)
    } else {
        fits::read_bytes(bytes)
    }
}
