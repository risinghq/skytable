use std::io::{ErrorKind, Read, Write};
use std::path::Path;

use tempfile::NamedTempFile;

use super::{Fetched, rows};
use crate::{Cancel, Error};

const BLOCK: usize = 64 * 1024;

pub(crate) fn save(
    mut body: impl Read,
    path: &Path,
    limit: u64,
    cancel: &Cancel,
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

    copy(&mut body, &mut part, cancel)?;

    let rows = rows::count(part.as_file_mut())?;
    cancel.check()?;
    part.persist(path).map_err(|e| Error::Io(e.error))?;

    Ok(Fetched {
        rows,
        truncated: rows == limit,
    })
}

fn copy(body: &mut impl Read, part: &mut NamedTempFile, cancel: &Cancel) -> Result<(), Error> {
    let mut block = vec![0; BLOCK];

    loop {
        cancel.check()?;

        let read = match body.read(&mut block) {
            Ok(0) => break,
            Ok(read) => read,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(Error::Network(e.to_string())),
        };

        part.write_all(&block[..read])?;
    }

    part.as_file().sync_all()?;

    Ok(())
}
