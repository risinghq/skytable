use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

use rayon::prelude::*;

const BUFFER: usize = 1 << 20;
const CHUNK: usize = 1 << 14;
const WINDOW: usize = 64;

pub fn replace<E>(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<&mut File>) -> Result<(), E>,
) -> Result<(), E>
where
    E: From<io::Error>,
{
    let directory = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };

    let mut builder = tempfile::Builder::new();
    builder.prefix(".skytable-").suffix(".part");
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    let mut part = builder.tempfile_in(directory)?;

    let mut out = BufWriter::with_capacity(BUFFER, part.as_file_mut());
    write(&mut out)?;
    out.flush()?;
    drop(out);

    part.as_file().sync_all()?;
    part.persist(path).map_err(|e| e.error)?;

    Ok(())
}

pub(crate) fn chunked(
    rows: &[usize],
    out: &mut impl Write,
    encode: impl Fn(&[usize], &mut Vec<u8>) + Sync,
) -> io::Result<()> {
    for window in rows.chunks(CHUNK * WINDOW) {
        let blocks: Vec<Vec<u8>> = window
            .par_chunks(CHUNK)
            .map(|rows| {
                let mut block = Vec::new();
                encode(rows, &mut block);
                block
            })
            .collect();

        for block in blocks {
            out.write_all(&block)?;
        }
    }

    Ok(())
}
