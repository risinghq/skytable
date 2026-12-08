use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use skytable_core::plot::turn::unit;
use skytable_core::plot::{Axes, Diagram, Projection, Scale, Turn, View, diagram, period, unwrap};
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
        let (plain, hidden) = visible(source, column);

        let period = period(&source.data.table, column);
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

/// How a plot turns its columns into positions, beyond the plain x and y.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shape {
    pub projection: Projection,
    pub depth: Option<Depth>,
    pub arrows: Option<[usize; 2]>,
}

/// The third column of a 3-D plot and the way the cube is turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Depth {
    pub column: usize,
    pub turn: Turn,
}

/// The vector each row points along, in the units of its two columns. `typical` is the length
/// most arrows stay under, so one stray row does not shrink the rest.
pub struct Arrows {
    pub across: Vec<f64>,
    pub up: Vec<f64>,
    pub typical: f64,
}

const TYPICAL_SHARE: f64 = 0.9;

pub struct Series {
    pub id: u64,
    pub shape: Shape,
    pub x: Values,
    pub y: Values,
    pub arrows: Option<Arrows>,
}

impl Series {
    /// The values of a projected or 3-D series are positions on the plane, not the columns, so
    /// zoom, selection and the density raster work on what the plot shows.
    pub fn new(source: &Source, axes: Axes, wanted: Shape) -> Self {
        let shape = applied(&source.data.table, axes, wanted);

        let (x, y) = match shape.depth {
            Some(depth) => turn(source, axes, depth),
            None if shape.projection.is_plane() => (
                Values::new(source, axes.x.column),
                Values::new(source, axes.y.column),
            ),
            None => project(source, axes, shape.projection),
        };
        let arrows = shape.arrows.map(|columns| arrows(source, columns));

        Self {
            id: next_id(),
            shape,
            x,
            y,
            arrows,
        }
    }

    /// The rows after moving for `degrees` of arc per unit of their proper motion, where the
    /// first axis is right ascension, the second declination and the arrows `pmra` and `pmdec`.
    /// `pmra` already includes the cosine of the declination, so it is divided out. A row
    /// without a proper motion is left out.
    pub fn drifted(&self, degrees: f64) -> Self {
        let arrows = self.arrows.as_ref().expect("drifting rows have arrows");
        let moved = |values: &Values, to: Vec<f64>| Values {
            id: next_id(),
            label: values.label.clone(),
            values: to,
            ..*values
        };
        let x = (0..self.x.values.len())
            .map(|row| {
                let shrink = self.y.values[row].to_radians().cos();

                self.x.values[row] + arrows.across[row] * degrees / shrink
            })
            .collect();
        let y = (0..self.y.values.len())
            .map(|row| self.y.values[row] + arrows.up[row] * degrees)
            .collect();

        Self {
            id: next_id(),
            shape: Shape {
                arrows: None,
                ..self.shape
            },
            x: moved(&self.x, x),
            y: moved(&self.y, y),
            arrows: None,
        }
    }

    /// Whether this series already holds what the plot would build. `shape` is the one `applied`
    /// returns for the plot.
    pub fn draws(&self, axes: Axes, shape: Shape, revision: u64) -> bool {
        self.shape == shape
            && self.x.shows(axes.x.column, revision)
            && self.y.shows(axes.y.column, revision)
    }

    /// Whether the positions are the columns themselves, so the axes can carry rulers.
    pub fn flat(&self) -> bool {
        self.shape.depth.is_none() && self.shape.projection.is_plane()
    }

    /// The lines that stand in for rulers on a plot that is not flat: the graticule of a
    /// projection or the edges of the 3-D cube.
    pub fn guides(&self) -> Vec<Vec<(f64, f64)>> {
        match self.shape.depth {
            Some(depth) => depth.turn.cube(),
            None => self.shape.projection.graticule(),
        }
    }

    pub fn full(&self, axes: Axes) -> View {
        self.frame(axes)
            .unwrap_or_else(|| oriented(axes, self.x.full, self.y.full))
    }

    /// The first view of a plot.
    pub fn central(&self, axes: Axes) -> View {
        self.frame(axes)
            .unwrap_or_else(|| oriented(axes, self.x.central, self.y.central))
    }

    /// The view that holds every guide of a plot that is not flat. Its rows lie inside them, and
    /// a range fitted to the rows would cut the cube or the ellipse.
    fn frame(&self, axes: Axes) -> Option<View> {
        if self.flat() {
            return None;
        }

        let (x, y): (Vec<f64>, Vec<f64>) = self.guides().into_iter().flatten().unzip();

        Some(oriented(axes, Scale::fit(&x), Scale::fit(&y)))
    }
}

/// The one view that holds the cube at every yaw, so a turning cube does not change size.
pub fn orbit(axes: Axes, turn: Turn) -> View {
    let (x, y): (Vec<f64>, Vec<f64>) = (0..360)
        .flat_map(|yaw| turn.by(yaw, 0).cube())
        .flatten()
        .unzip();

    oriented(axes, Scale::fit(&x), Scale::fit(&y))
}

/// The shape a plot can use. A 3-D plot is neither projected nor drawn with arrows. A projection
/// applies only to a longitude and latitude pair, and arrows only to a flat plot, since neither
/// a projection nor a turn keeps the direction of a vector.
pub fn applied(table: &Table, axes: Axes, wanted: Shape) -> Shape {
    if wanted.depth.is_some() {
        return Shape {
            projection: Projection::Plane,
            arrows: None,
            ..wanted
        };
    }

    let (x, y) = (
        &table.columns()[axes.x.column],
        &table.columns()[axes.y.column],
    );
    let projection = match diagram(x, y) {
        Diagram::Sky => wanted.projection,
        Diagram::ColourMagnitude | Diagram::Scatter => Projection::Plane,
    };

    Shape {
        projection,
        depth: None,
        arrows: wanted.arrows.filter(|_| projection.is_plane()),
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

fn turn(source: &Source, axes: Axes, depth: Depth) -> (Values, Values) {
    let (across, hidden) = visible(source, axes.x.column);
    let (up, _) = visible(source, axes.y.column);
    let (deep, _) = visible(source, depth.column);
    let (across, up, deep) = (unit(&across), unit(&up), unit(&deep));

    let (x, y): (Vec<f64>, Vec<f64>) = (0..across.len())
        .map(|row| depth.turn.place([across[row], up[row], deep[row]]))
        .unzip();

    (
        Values::from_values(source, axes.x.column, x, hidden, None),
        Values::from_values(source, axes.y.column, y, hidden, None),
    )
}

fn arrows(source: &Source, [across, up]: [usize; 2]) -> Arrows {
    let (across, _) = visible(source, across);
    let (up, _) = visible(source, up);

    let mut lengths: Vec<f64> = across
        .iter()
        .zip(&up)
        .map(|(a, u)| a.hypot(*u))
        .filter(|length| length.is_finite() && *length > 0.0)
        .collect();
    let typical = if lengths.is_empty() {
        1.0
    } else {
        let at = ((lengths.len() - 1) as f64 * TYPICAL_SHARE) as usize;
        *lengths.select_nth_unstable_by(at, f64::total_cmp).1
    };

    Arrows {
        across,
        up,
        typical,
    }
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
