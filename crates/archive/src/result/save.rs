use std::io::{Cursor, ErrorKind, Read, Write};
use std::path::Path;

use tempfile::NamedTempFile;

use super::rows::{self, Layout};
use super::{Fetched, Progress, Received};
use crate::{Cancel, Error};

const BLOCK: usize = 64 * 1024;
const LONGEST_HEADER: usize = 4 * 1024 * 1024;

pub(crate) fn save(
    mut body: impl Read,
    path: &Path,
    limit: u64,
    cancel: &Cancel,
    progress: &Progress,
) -> Result<Fetched, Error> {
    let directory = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };

    let mut builder = tempfile::Builder::new();
    builder.prefix(".skytable-").suffix(".part");
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    let mut part = builder.tempfile_in(directory)?;

    copy(&mut body, &mut part, cancel, progress)?;

    let rows = rows::count(part.as_file_mut())?;
    cancel.check()?;
    part.persist(path).map_err(|e| Error::Io(e.error))?;

    Ok(Fetched {
        rows,
        truncated: rows == limit,
    })
}

fn copy(
    body: &mut impl Read,
    part: &mut NamedTempFile,
    cancel: &Cancel,
    progress: &Progress,
) -> Result<(), Error> {
    let mut block = vec![0; BLOCK];
    let mut header = Header::default();

    loop {
        cancel.check()?;

        let read = match body.read(&mut block) {
            Ok(0) => break,
            Ok(read) => read,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(Error::Network(e.to_string())),
        };

        part.write_all(&block[..read])?;

        if let Some(received) = header.received(&block[..read]) {
            progress.set(received);
        }
    }

    part.as_file().sync_all()?;

    Ok(())
}

#[derive(Default)]
struct Header {
    start: Vec<u8>,
    layout: Option<Layout>,
    bytes: u64,
}

impl Header {
    fn received(&mut self, read: &[u8]) -> Option<Received> {
        self.bytes += read.len() as u64;

        if self.layout.is_none() && self.start.len() < LONGEST_HEADER {
            self.start.extend_from_slice(read);
            self.layout = rows::layout(Cursor::new(&self.start)).ok();
            if self.layout.is_some() {
                self.start = Vec::new();
            }
        }

        let layout = self.layout?;

        Some(Received {
            rows: layout.received(self.bytes),
            total: layout.rows,
        })
    }
}
