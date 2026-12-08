use std::fmt::Write as _;
use std::time::Duration;

use ureq::Agent;
use ureq::unversioned::multipart::{Form, Part};
use url::Url;

use crate::client::http;
use crate::{Cancel, Error, tap};

pub const XMATCH: &str = "https://cdsxmatch.cds.unistra.fr/xmatch/api/v1/sync";

/// The service refuses a larger radius.
pub const XMATCH_RADIUS_MAX: f64 = 180.0;

/// The names of the uploaded columns. They come back in the answer next to the
/// catalogue's columns, so they carry a prefix no VizieR column uses.
pub const UPLOAD_ROW: &str = "skytable_row";
pub const UPLOAD_RA: &str = "skytable_ra";
pub const UPLOAD_DEC: &str = "skytable_dec";

/// The service answers only after the whole match runs, so the first byte of a
/// large upload's answer can take minutes.
const READ: Duration = Duration::from_secs(300);

/// Which matches the service sends back for each uploaded row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Best,
    All,
}

pub struct Upload<'a> {
    /// A VizieR table, such as `II/246/out` for 2MASS.
    pub catalogue: &'a str,
    /// Arcseconds, at most [`XMATCH_RADIUS_MAX`].
    pub radius: f64,
    pub selection: Selection,
    /// Degrees, ICRS. A row without a finite position is not sent.
    pub ra: &'a [f64],
    pub dec: &'a [f64],
}

/// The CDS X-Match service, which matches an uploaded table against a whole
/// VizieR catalogue on the server.
#[derive(Clone, Debug)]
pub struct XMatch {
    agent: Agent,
    service: Url,
}

impl XMatch {
    pub fn new(service: &str) -> Result<XMatch, url::ParseError> {
        Ok(XMatch {
            agent: http::agent_reading_for(READ),
            service: Url::parse(service)?,
        })
    }

    pub fn cds() -> XMatch {
        XMatch::new(XMATCH).expect("the X-Match URL parses")
    }

    /// Returns the answer as a VOTable with TABLEDATA rows: `angDist` in
    /// arcseconds, the uploaded columns, then the catalogue's columns.
    pub fn run(&self, upload: &Upload, cancel: &Cancel) -> Result<Vec<u8>, Error> {
        if !(upload.radius > 0.0 && upload.radius <= XMATCH_RADIUS_MAX) {
            return Err(Error::Query {
                message: format!(
                    "the radius must be above 0 and at most {XMATCH_RADIUS_MAX} arcsec, not {}",
                    upload.radius
                ),
            });
        }
        cancel.check()?;

        let csv = csv(upload.ra, upload.dec);
        let radius = upload.radius.to_string();
        let catalogue = format!("vizier:{}", upload.catalogue.trim());
        let selection = match upload.selection {
            Selection::Best => "best",
            Selection::All => "all",
        };
        let table = Part::bytes(csv.as_bytes())
            .file_name("cat1.csv")
            .mime_str("text/csv")?;
        let form = Form::new()
            .text("request", "xmatch")
            .text("RESPONSEFORMAT", "votable")
            .text("distMaxArcsec", &radius)
            .text("selection", selection)
            .text("cat2", &catalogue)
            .text("colRA1", UPLOAD_RA)
            .text("colDec1", UPLOAD_DEC)
            .text("area", "allsky")
            .part("cat1", table);

        let response = self.agent.post(self.service.as_str()).send(form)?;
        let mut response = http::check(response)?;
        let body = response
            .body_mut()
            .with_config()
            .limit(u64::MAX)
            .read_to_vec()?;
        cancel.check()?;

        // The service can report a failed match inside a successful answer.
        if let Some(message) = std::str::from_utf8(&body).ok().and_then(tap::error_message) {
            return Err(Error::Query { message });
        }

        Ok(body)
    }
}

fn csv(ra: &[f64], dec: &[f64]) -> String {
    let mut csv = format!("{UPLOAD_ROW},{UPLOAD_RA},{UPLOAD_DEC}\n");

    for (row, (ra, dec)) in ra.iter().zip(dec).enumerate() {
        if ra.is_finite() && dec.is_finite() {
            let _ = writeln!(csv, "{row},{ra},{dec}");
        }
    }

    csv
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_without_a_position_are_left_out_of_the_upload() {
        let ra = [10.5, f64::NAN, 30.0];
        let dec = [-1.25, 2.0, f64::INFINITY];

        assert_eq!(
            csv(&ra, &dec),
            "skytable_row,skytable_ra,skytable_dec\n0,10.5,-1.25\n"
        );
    }
}
