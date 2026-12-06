use rayon::prelude::*;
use skytable_core::table::Table;

use crate::Error;
use crate::sky::Point;

#[derive(Clone, Copy, Debug)]
pub struct Side<'a> {
    pub table: &'a Table,
    pub lon: &'a str,
    pub lat: &'a str,
}

impl Side<'_> {
    pub(super) fn points(&self) -> Result<Vec<Option<Point>>, Error> {
        let lon = self.values(self.lon)?;
        let lat = self.values(self.lat)?;

        Ok(lon
            .par_iter()
            .zip(lat.par_iter())
            .map(|(&lon, &lat)| Point::from_degrees(lon, lat))
            .collect())
    }

    fn values(&self, name: &str) -> Result<std::borrow::Cow<'_, [f64]>, Error> {
        self.table
            .column(name)
            .map(|column| column.values())
            .ok_or_else(|| Error::Column(name.to_string()))
    }
}
