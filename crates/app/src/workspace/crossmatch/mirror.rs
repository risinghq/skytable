//! The match for when X-Match is down: download the part of the catalogue that
//! covers table A from a VizieR mirror and match it here.

use skytable_archive::{Cancel as Request, Mirrors, Region};
use skytable_core::sky::{ARCSEC_PER_DEGREE, Point};
use skytable_core::table::Table;
use skytable_core::votable;
use skytable_xmatch::{Cancel, Matches, Mode, Side, crossmatch};

use super::job::Failure;

/// A wider table would take a catalogue download too large to wait for.
pub const REGION_MAX: f64 = 5.0;
pub const ROW_MAX: usize = 200_000;

pub struct Found {
    pub catalogue: Table,
    pub matches: Matches,
    pub host: String,
}

pub struct Search<'a> {
    pub mirrors: &'a Mirrors,
    pub catalogue: &'a str,
    pub a: Side<'a>,
    pub region: Region,
    pub radius: f64,
    pub mode: Mode,
}

pub fn search(search: Search, request: &Request, local: &Cancel) -> Result<Found, Failure> {
    if search.region.radius > REGION_MAX {
        return Err(Failure::Wide(search.region.radius));
    }

    let found = search
        .mirrors
        .cone(search.catalogue, search.region, ROW_MAX, request)
        .map_err(Failure::Mirror)?;
    let document = votable::read_bytes(&found.votable).map_err(|_| Failure::Answer)?;

    // A cut catalogue would report rows as unmatched that do have a counterpart.
    if document.truncated {
        return Err(Failure::Crowded);
    }

    let b = Side {
        table: &document.table,
        lon: "_RAJ2000",
        lat: "_DEJ2000",
    };
    let matches = crossmatch(&search.a, &b, search.radius, search.mode, local)?;

    Ok(Found {
        catalogue: document.table,
        matches,
        host: found.host,
    })
}

/// The smallest circle around the mean position that holds every position and its
/// match radius, or None when no row has a position.
pub fn region(ra: &[f64], dec: &[f64], radius: f64) -> Option<Region> {
    let points = || {
        ra.iter()
            .zip(dec)
            .filter_map(|(&ra, &dec)| Point::from_degrees(ra, dec))
    };
    let (x, y, z) = points().fold((0.0, 0.0, 0.0), |(x, y, z), point| {
        (x + point.x, y + point.y, z + point.z)
    });
    points().next()?;

    let ra = f64::atan2(y, x).to_degrees().rem_euclid(360.0);
    let dec = f64::atan2(z, f64::hypot(x, y)).to_degrees();
    let centre = Point::from_degrees(ra, dec)?;
    let farthest = points()
        .map(|point| centre.arcsec_to(point))
        .fold(0.0, f64::max);

    Some(Region {
        ra,
        dec,
        radius: (farthest + radius) / ARCSEC_PER_DEGREE,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_region_covers_positions_on_both_sides_of_ra_zero() {
        let region = region(&[359.0, 1.0, f64::NAN], &[0.0, 0.0, 5.0], 36.0).expect("positions");

        assert!(region.ra.min(360.0 - region.ra) < 1e-9, "{region:?}");
        assert!(region.dec.abs() < 1e-9, "{region:?}");
        assert!((region.radius - 1.01).abs() < 1e-9, "{region:?}");
    }

    #[test]
    fn a_table_without_positions_has_no_region() {
        assert_eq!(region(&[f64::NAN], &[1.0], 1.0), None);
    }
}
