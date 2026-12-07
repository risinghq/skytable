use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use skytable_core::plot::{Axes, Diagram, Projection, Scale, View, diagram, period, unwrap};
use skytable_core::select::Selection;
use skytable_core::table::Table;

use super::Dataset;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct Source {
    pub data: Arc<Dataset>,
    pub rows: Option<Arc<Selection>>,
    pub revision: u64,
}

pub struct Values {
    pub id: u64,
    pub revision: u64,
    pub column: usize,
    pub values: Vec<f64>,
    pub hidden: usize,
    pub label: String,
    pub period: Option<f64>,
    pub full: Scale,
    pub central: Scale,
}

impl Values {
    pub fn new(source: &Source, column: usize) -> Self {
        let from = &source.data.table.columns()[column];
        let (plain, hidden) = visible(source, column);

        let period = period(from);
        let values = period
            .and_then(|period| unwrap(&plain, period))
            .unwrap_or(plain);

        Self::from_values(source, column, values, hidden, period)
    }

    fn from_values(
        source: &Source,
        column: usize,
        values: Vec<f64>,
        hidden: usize,
        period: Option<f64>,
    ) -> Self {
        let full = Scale::fit(&values);
        let central = Scale::fit_central(&values);

        Self {
            id: next_id(),
            revision: source.revision,
            column,
            values,
            hidden,
            label: source.data.table.columns()[column].label(),
            period,
            full,
            central,
        }
    }

    pub fn shows(&self, column: usize, revision: u64) -> bool {
        (self.column, self.revision) == (column, revision)
    }
}

pub struct Series {
    pub id: u64,
    pub projection: Projection,
    pub x: Values,
    pub y: Values,
}

impl Series {
    /// A projection other than the plane only applies to a longitude and latitude pair. The
    /// values of a projected series are positions on the projected plane, not the columns.
    pub fn new(source: &Source, axes: Axes, wanted: Projection) -> Self {
        let projection = applied(&source.data.table, axes, wanted);

        let (x, y) = if projection.is_plane() {
            (
                Values::new(source, axes.x.column),
                Values::new(source, axes.y.column),
            )
        } else {
            project(source, axes, projection)
        };

        Self {
            id: next_id(),
            projection,
            x,
            y,
        }
    }

    /// Whether this series already holds what the plot would build. `projection` is the one
    /// `applied` returns for the plot.
    pub fn draws(&self, axes: Axes, projection: Projection, revision: u64) -> bool {
        self.projection == projection
            && self.x.shows(axes.x.column, revision)
            && self.y.shows(axes.y.column, revision)
    }

    pub fn full(&self, axes: Axes) -> View {
        oriented(axes, self.x.full, self.y.full)
    }

    pub fn central(&self, axes: Axes) -> View {
        oriented(axes, self.x.central, self.y.central)
    }
}

/// The projection a plot can use: the wanted one when the axes are a longitude and latitude
/// pair, and the plane otherwise.
pub fn applied(table: &Table, axes: Axes, wanted: Projection) -> Projection {
    let (x, y) = (
        &table.columns()[axes.x.column],
        &table.columns()[axes.y.column],
    );

    match diagram(x, y) {
        Diagram::Sky => wanted,
        Diagram::ColourMagnitude | Diagram::Scatter => Projection::Plane,
    }
}

fn visible(source: &Source, column: usize) -> (Vec<f64>, usize) {
    let mut plain = source.data.table.columns()[column].values().into_owned();

    let hidden = match &source.rows {
        Some(rows) => {
            for (value, &shown) in plain.iter_mut().zip(rows.mask()) {
                if !shown {
                    *value = f64::NAN;
                }
            }
            plain.len() - rows.count()
        }
        None => 0,
    };

    (plain, hidden)
}

fn project(source: &Source, axes: Axes, projection: Projection) -> (Values, Values) {
    let (longitudes, hidden) = visible(source, axes.x.column);
    let (latitudes, _) = visible(source, axes.y.column);

    let (x, y): (Vec<f64>, Vec<f64>) = longitudes
        .iter()
        .zip(&latitudes)
        .map(|(&longitude, &latitude)| projection.project(longitude, latitude))
        .unzip();

    (
        Values::from_values(source, axes.x.column, x, hidden, None),
        Values::from_values(source, axes.y.column, y, hidden, None),
    )
}

fn oriented(axes: Axes, x: Scale, y: Scale) -> View {
    View {
        x: if axes.x.inverted { x.reversed() } else { x },
        y: if axes.y.inverted { y } else { y.reversed() },
    }
}

fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}
