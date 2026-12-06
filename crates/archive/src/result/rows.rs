use std::fs::File;
use std::io::{BufReader, Seek};

use fitsrs::Fits;
use fitsrs::hdu::HDU;

use crate::Error;

const FITS_BLOCK: u64 = 2880;

pub(super) fn count(file: &mut File) -> Result<u64, Error> {
    let length = file.metadata()?.len();

    file.rewind()?;
    let fits = Fits::from_reader(BufReader::new(file));

    for hdu in fits {
        let hdu = hdu.map_err(|e| Error::Protocol(format!("the result is not FITS: {e}")))?;

        if let HDU::XBinaryTable(hdu) = hdu {
            let data_end = hdu.get_data_unit_byte_offset() + hdu.get_data_unit_byte_size();
            let end = data_end.div_ceil(FITS_BLOCK) * FITS_BLOCK;
            if length < end {
                return Err(Error::Protocol(format!(
                    "the result is cut off: it holds {length} bytes and its table ends at {end}"
                )));
            }

            let rows = hdu.get_header().get_xtension().get_num_rows();
            return Ok(rows as u64);
        }
    }

    Err(Error::Protocol(
        "the result holds no binary table".to_owned(),
    ))
}
