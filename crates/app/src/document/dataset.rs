use std::path::Path;
use std::sync::Arc;

use skytable_core::fits::{self, ReadError};
use skytable_core::plot::{Axes, Axis, defaults};
use skytable_core::table::{Stats, Table};

use super::series::{Series, Source, Values};
use crate::table::widths;

pub struct Dataset {
    pub name: String,
    pub table: Table,
    pub stats: Vec<Stats>,
    pub truncated: bool,
    pub widths: Vec<f32>,
    pub base: usize,
}

impl Dataset {
    pub fn with_table(&self, table: Table, kept: usize) -> Self {
        let mut stats = self.stats[..kept].to_vec();
        stats.extend(table.columns()[kept..].iter().map(|column| column.stats()));

        Self {
            name: self.name.clone(),
            widths: widths(&table),
            stats,
            table,
            truncated: self.truncated,
            base: self.base,
        }
    }
}

pub struct Loaded {
    pub dataset: Arc<Dataset>,
    pub plots: [Option<(Axes, Series)>; 2],
    pub histogram: Option<Values>,
}

pub fn load(path: &Path, truncated: bool) -> Result<Loaded, ReadError> {
    let document = fits::read_path(path)?;

    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into(),
    );

    Ok(Loaded::new(
        name,
        document.table,
        truncated || document.truncated,
    ))
}

impl Loaded {
    pub fn new(name: String, table: Table, truncated: bool) -> Loaded {
        let dataset = Arc::new(Dataset {
            name,
            stats: table.stats(None),
            widths: widths(&table),
            base: table.columns().len(),
            truncated,
            table,
        });

        let source = Source {
            data: dataset.clone(),
            filter: None,
            revision: 0,
        };
        let table = &dataset.table;
        let axes = defaults(table).or_else(|| fallback(table));
        let plots = match axes {
            Some(pair) => pair.map(|axes| Some((axes, Series::new(&source, axes)))),
            None => [None, None],
        };
        let histogram = axes.map(|[first, _]| Values::new(&source, first.y.column));

        Loaded {
            dataset,
            plots,
            histogram,
        }
    }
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
