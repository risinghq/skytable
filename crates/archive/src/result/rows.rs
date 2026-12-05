use std::fs::File;
use std::io::{BufReader, Seek};

use fitsrs::Fits;
use fitsrs::hdu::HDU;

use crate::Error;

pub(super) fn count(file: &mut File) -> Result<u64, Error> {
    file.rewind()?;
    let fits = Fits::from_reader(BufReader::new(file));

    for hdu in fits {
        let hdu = hdu.map_err(|e| Error::Protocol(format!("the result is not FITS: {e}")))?;

        if let HDU::XBinaryTable(hdu) = hdu {
            let rows = hdu.get_header().get_xtension().get_num_rows();
            return Ok(rows as u64);
        }
    }

    Err(Error::Protocol(
        "the result holds no binary table".to_owned(),
    ))
}
