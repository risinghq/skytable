use std::path::Path;

use skytable_core::fits::{self, ReadError};
use skytable_core::plot::{Axes, Axis, defaults};
use skytable_core::table::{Stats, Table};

use super::series::{Series, Values};
use crate::table::widths;

pub struct Dataset {
    pub name: String,
    pub table: Table,
    pub stats: Vec<Stats>,
    pub truncated: bool,
    pub widths: Vec<f32>,
}

pub struct Loaded {
    pub dataset: Dataset,
    pub plots: [Option<(Axes, Series)>; 2],
    pub histogram: Option<Values>,
}

pub fn load(path: &Path) -> Result<Loaded, ReadError> {
    let document = fits::read_path(path)?;
    let table = document.table;

    let stats = table.stats(None);
    let widths = widths(&table);
    let axes = defaults(&table).or_else(|| fallback(&table));
    let plots = match axes {
        Some(pair) => pair.map(|axes| Some((axes, Series::new(&table, axes)))),
        None => [None, None],
    };
    let histogram = axes.map(|[first, _]| Values::new(&table, first.y.column));

    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into(),
    );

    Ok(Loaded {
        dataset: Dataset {
            name,
            table,
            stats,
            truncated: document.truncated,
            widths,
        },
        plots,
        histogram,
    })
}

fn fallback(table: &Table) -> Option<[Axes; 2]> {
    let count = table.columns().len();
    if count == 0 {
        return None;
    }

    let axis = |column: usize| Axis {
        column: column.min(count - 1),
        inverted: false,
    };
    let axes = Axes {
        x: axis(0),
        y: axis(1),
    };

    Some([axes, axes])
}
