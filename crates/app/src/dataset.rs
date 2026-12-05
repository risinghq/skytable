use std::path::Path;

use skytable_core::plot::{Scale, View, unwrap};
use skytable_core::table::{Stats, Table};

pub struct AxisSpec {
    pub column: &'static str,
    pub ascending: bool,
    pub period: Option<f64>,
}

pub struct Spec {
    pub title: &'static str,
    pub x: AxisSpec,
    pub y: AxisSpec,
}

pub const PLOTS: [Spec; 2] = [
    Spec {
        title: "Diagrama color-magnitud",
        x: AxisSpec {
            column: "bp_rp",
            ascending: true,
            period: None,
        },
        y: AxisSpec {
            column: "phot_g_mean_mag",
            ascending: true,
            period: None,
        },
    },
    Spec {
        title: "Posición en el cielo",
        x: AxisSpec {
            column: "ra",
            ascending: false,
            period: Some(360.0),
        },
        y: AxisSpec {
            column: "dec",
            ascending: false,
            period: None,
        },
    },
];

pub struct Axis {
    pub column: usize,
    pub unwrapped: Option<Vec<f64>>,
    pub scale: Scale,
    pub label: String,
    pub period: Option<f64>,
}

pub struct Axes {
    pub x: Axis,
    pub y: Axis,
}

impl Axes {
    pub fn view(&self) -> View {
        View {
            x: self.x.scale,
            y: self.y.scale,
        }
    }
}

pub struct Dataset {
    pub name: String,
    pub table: Table,
    pub plots: Vec<Result<Axes, String>>,
}

impl Dataset {
    pub fn new(path: &Path, table: Table) -> Self {
        let plots = PLOTS.iter().map(|spec| axes(&table, spec)).collect();
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into(),
        );

        Self { name, table, plots }
    }

    pub fn columns(&self, plot: usize) -> Option<(&[f64], &[f64])> {
        let axes = self.plots[plot].as_ref().ok()?;

        Some((self.values(&axes.x)?, self.values(&axes.y)?))
    }

    fn values<'a>(&'a self, axis: &'a Axis) -> Option<&'a [f64]> {
        match &axis.unwrapped {
            Some(values) => Some(values),
            None => self.table.columns()[axis.column].reals(),
        }
    }
}

fn axes(table: &Table, spec: &Spec) -> Result<Axes, String> {
    Ok(Axes {
        x: axis(table, &spec.x)?,
        y: axis(table, &spec.y)?,
    })
}

fn axis(table: &Table, spec: &AxisSpec) -> Result<Axis, String> {
    let (index, column, values) = table
        .columns()
        .iter()
        .enumerate()
        .find_map(|(index, column)| {
            let values = column
                .reals()
                .filter(|_| column.name.eq_ignore_ascii_case(spec.column))?;

            Some((index, column, values))
        })
        .ok_or_else(|| format!("La tabla no tiene la columna numérica {}.", spec.column))?;

    let unwrapped = spec.period.and_then(|period| unwrap(values, period));
    let fitted = Scale::fit(&Stats::of_reals(unwrapped.as_deref().unwrap_or(values)));
    let scale = if spec.ascending {
        fitted
    } else {
        fitted.reversed()
    };

    Ok(Axis {
        column: index,
        unwrapped,
        scale,
        label: column.label(),
        period: spec.period,
    })
}
