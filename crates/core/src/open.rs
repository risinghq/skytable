use std::path::Path;

use crate::fits::{self, Document, ReadError};
use crate::{delimited, votable};

/// Reads a table file by its content, not its name: a VOTable starts with an
/// XML tag, FITS with `SIMPLE` or binary bytes, and other text is CSV or ECSV.
pub fn read_path(path: &Path) -> Result<Document, ReadError> {
    read_bytes(&std::fs::read(path)?)
}

pub fn read_bytes(bytes: &[u8]) -> Result<Document, ReadError> {
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);

    if text.trim_ascii_start().starts_with(b"<") {
        votable::read_bytes(bytes)
    } else if is_text(text) {
        delimited::read_bytes(bytes)
    } else {
        fits::read_bytes(bytes)
    }
}

fn is_text(bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(4096)];

    !start.is_empty() && !start.starts_with(b"SIMPLE  =") && !start.contains(&0)
}
