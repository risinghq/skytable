use std::sync::Arc;
use std::time::Instant;

use skytable_archive::{Selection, Upload, XMatch};
use skytable_core::table::Table;
use skytable_core::votable;
use skytable_xmatch::{Cancel, Error, Join, Matches, Mode, Side, crossmatch, join};

use super::remote;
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
    /// A VizieR table the CDS X-Match service matches on its side.
    Vizier {
        service: XMatch,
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
}

#[derive(Debug)]
pub enum Failure {
    Match(Error),
    Service(skytable_archive::Error),
    /// The service answered with a table skytable cannot read as matches.
    Answer,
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

    let (b, matches) = match &request.b {
        Against::Table(b) => {
            let matches = crossmatch(
                &side(&request.a),
                &side(b),
                request.radius,
                request.mode,
                &cancels.local,
            )?;
            (b.data.table.clone(), matches)
        }
        Against::Vizier { service, catalogue } => {
            let answer = vizier(&request, service, catalogue, &cancels.service)?;
            (answer.catalogue, answer.matches)
        }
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
    })
}

fn vizier(
    request: &Request,
    service: &XMatch,
    catalogue: &str,
    cancel: &skytable_archive::Cancel,
) -> Result<remote::Answer, Failure> {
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
    let bytes = service.run(&upload, cancel).map_err(Failure::Service)?;
    let answer: Table = votable::read_bytes(&bytes)
        .map_err(|_| Failure::Answer)?
        .table;

    remote::read(&answer, a.data.table.rows(), request.mode).map_err(|_| Failure::Answer)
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
