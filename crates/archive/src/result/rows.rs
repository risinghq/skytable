use std::fmt::Debug;
use std::fs::File;
use std::io::{BufReader, Read, Seek};

use fitsrs::Fits;
use fitsrs::card::Value;
use fitsrs::hdu::HDU;

use crate::Error;

const FITS_BLOCK: u64 = 2880;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Layout {
    data: u64,
    row_bytes: u64,
    pub rows: u64,
    end: u64,
}

impl Layout {
    pub(super) fn received(&self, bytes: u64) -> u64 {
        if bytes >= self.end {
            return self.rows;
        }

        bytes
            .saturating_sub(self.data)
            .checked_div(self.row_bytes)
            .map_or(0, |rows| rows.min(self.rows))
    }
}

pub(super) fn layout(reader: impl Read + Seek + Debug) -> Result<Layout, Error> {
    let fits = Fits::from_reader(BufReader::new(reader));

    for hdu in fits {
        let hdu = hdu.map_err(|e| Error::Protocol(format!("the result is not FITS: {e}")))?;

        if let HDU::XBinaryTable(hdu) = hdu {
            let data = hdu.get_data_unit_byte_offset();
            let data_end = data + hdu.get_data_unit_byte_size();
            let row_bytes = match hdu.get_header().get("NAXIS1") {
                Some(Value::Integer { value, .. }) => u64::try_from(*value).unwrap_or(0),
                _ => 0,
            };

            return Ok(Layout {
                data,
                row_bytes,
                rows: hdu.get_header().get_xtension().get_num_rows() as u64,
                end: data_end.div_ceil(FITS_BLOCK) * FITS_BLOCK,
            });
        }
    }

    Err(Error::Protocol(
        "the result holds no binary table".to_owned(),
    ))
}

pub(super) fn count(file: &mut File) -> Result<u64, Error> {
    let length = file.metadata()?.len();

    file.rewind()?;
    let layout = layout(file)?;
    if length < layout.end {
        return Err(Error::Protocol(format!(
            "the result is cut off: it holds {length} bytes and its table ends at {}",
            layout.end
        )));
    }

    Ok(layout.rows)
}
