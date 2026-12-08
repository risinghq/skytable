use std::sync::Arc;
use std::time::Instant;

use skytable_archive::{Mirrors, Selection, Upload, XMatch};
use skytable_core::table::Table;
use skytable_core::votable;
use skytable_xmatch::{Cancel, Error, Join, Matches, Mode, Side, crossmatch, join};

use super::{mirror, remote};
use crate::document::{Dataset, Loaded};
use crate::timing;

pub struct Input {
    pub data: Arc<Dataset>,
    pub lon: String,
    pub lat: String,
}

/// What table A is matched against.
pub enum Against {
    Table(Input),
    /// A VizieR table the CDS X-Match service matches on its side. The mirrors
    /// stand in when the service is down.
    Vizier {
        service: XMatch,
        mirrors: Mirrors,
        catalogue: String,
    },
}

pub struct Request {
    pub a: Input,
    pub b: Against,
    pub radius: f64,
    pub mode: Mode,
    pub prefix: String,
    pub outer: bool,
    pub name: String,
}

pub struct Joined {
    pub loaded: Loaded,
    pub matches: usize,
    /// The VizieR mirror that stood in for X-Match.
    pub mirror: Option<String>,
}

#[derive(Debug)]
pub enum Failure {
    Match(Error),
    Service(skytable_archive::Error),
    /// The service answered with a table skytable cannot read as matches.
    Answer,
    /// X-Match is down and no mirror could answer either.
    Mirror(skytable_archive::Error),
    /// X-Match is down and table A is too wide to download its region, by this
    /// radius in degrees.
    Wide(f64),
    /// X-Match is down and the region holds too many catalogue rows.
    Crowded,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Failure::Match(error)
    }
}

/// Stops either kind of run: the local match and the X-Match request.
#[derive(Clone, Default)]
pub struct Cancels {
    pub local: Cancel,
    pub service: skytable_archive::Cancel,
}

impl Cancels {
    pub fn cancel(&self) {
        self.local.cancel();
        self.service.cancel();
    }
}

pub fn run(request: Request, cancels: &Cancels) -> Result<Joined, Failure> {
    let start = Instant::now();
    let a = &request.a.data.table;

    let (b, matches, mirror) = match &request.b {
        Against::Table(b) => {
            let matches = crossmatch(
                &side(&request.a),
                &side(b),
                request.radius,
                request.mode,
                &cancels.local,
            )?;
            (b.data.table.clone(), matches, None)
        }
        Against::Vizier {
            service,
            mirrors,
            catalogue,
        } => vizier(&request, service, mirrors, catalogue, cancels)?,
    };
    let count = match &matches {
        Matches::Pairs(pairs) => pairs.len(),
        Matches::Unmatched(rows) => rows.len(),
    };
    stop_if(&cancels.local)?;

    let separation = format!("separation_{}", request.prefix);
    let options = Join {
        prefix: &request.prefix,
        separation: &separation,
        outer: request.outer,
    };
    let table = join(a, &b, &matches, &options)?;
    stop_if(&cancels.local)?;

    timing::report(format_args!(
        "crossmatch {} × {} rows into {} rows: {:.1} ms",
        a.rows(),
        b.rows(),
        table.rows(),
        timing::ms(start.elapsed()),
    ));

    Ok(Joined {
        loaded: Loaded::new(request.name, table, false),
        matches: count,
        mirror,
    })
}

fn vizier(
    request: &Request,
    service: &XMatch,
    mirrors: &Mirrors,
    catalogue: &str,
    cancels: &Cancels,
) -> Result<(Table, Matches, Option<String>), Failure> {
    let a = &request.a;
    let values = |name: &str| {
        a.data
            .table
            .column(name)
            .map(|column| column.values().into_owned())
            .ok_or_else(|| Error::Column(name.to_string()))
    };
    let ra = values(&a.lon)?;
    let dec = values(&a.lat)?;

    let upload = Upload {
        catalogue,
        radius: request.radius,
        // Unmatched rows are the rows with no best match.
        selection: match request.mode {
            Mode::All => Selection::All,
            Mode::Best | Mode::Unmatched => Selection::Best,
        },
        ra: &ra,
        dec: &dec,
    };
    let bytes = match service.run(&upload, &cancels.service) {
        Ok(bytes) => bytes,
        Err(error) if is_down(&error) => {
            let Some(region) = mirror::region(&ra, &dec, request.radius) else {
                return Err(Failure::Service(error));
            };
            let search = mirror::Search {
                mirrors,
                catalogue,
                a: side(a),
                region,
                radius: request.radius,
                mode: request.mode,
            };
            let found = mirror::search(search, &cancels.service, &cancels.local)?;

            return Ok((found.catalogue, found.matches, Some(found.host)));
        }
        Err(error) => return Err(Failure::Service(error)),
    };
    let answer: Table = votable::read_bytes(&bytes)
        .map_err(|_| Failure::Answer)?
        .table;
    let answer =
        remote::read(&answer, a.data.table.rows(), request.mode).map_err(|_| Failure::Answer)?;

    Ok((answer.catalogue, answer.matches, None))
}

/// Whether the service failed, as opposed to refusing this match.
fn is_down(error: &skytable_archive::Error) -> bool {
    use skytable_archive::Error;

    matches!(
        error,
        Error::Network(_) | Error::Status { .. } | Error::Protocol(_)
    )
}

fn side(input: &Input) -> Side<'_> {
    Side {
        table: &input.data.table,
        lon: &input.lon,
        lat: &input.lat,
    }
}

fn stop_if(cancel: &Cancel) -> Result<(), Error> {
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }

    Ok(())
}
