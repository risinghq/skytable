use std::sync::Arc;
use std::time::Instant;

use skytable_xmatch::{Cancel, Error, Join, Matches, Mode, Side, crossmatch, join};

use crate::document::{Dataset, Loaded};
use crate::timing;

pub struct Input {
    pub data: Arc<Dataset>,
    pub lon: String,
    pub lat: String,
}

pub struct Request {
    pub a: Input,
    pub b: Input,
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

pub fn run(request: Request, cancel: &Cancel) -> Result<Joined, Error> {
    let start = Instant::now();
    let matches = crossmatch(
        &side(&request.a),
        &side(&request.b),
        request.radius,
        request.mode,
        cancel,
    )?;
    let count = match &matches {
        Matches::Pairs(pairs) => pairs.len(),
        Matches::Unmatched(rows) => rows.len(),
    };
    stop_if(cancel)?;

    let separation = format!("separation_{}", request.prefix);
    let options = Join {
        prefix: &request.prefix,
        separation: &separation,
        outer: request.outer,
    };
    let table = join(
        &request.a.data.table,
        &request.b.data.table,
        &matches,
        &options,
    )?;
    stop_if(cancel)?;

    timing::report(format_args!(
        "crossmatch {} × {} rows into {} rows: {:.1} ms",
        request.a.data.table.rows(),
        request.b.data.table.rows(),
        table.rows(),
        timing::ms(start.elapsed()),
    ));

    Ok(Joined {
        loaded: Loaded::new(request.name, table, false),
        matches: count,
    })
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
