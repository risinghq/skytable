use std::path::Path;
use std::sync::Arc;

use skytable_core::fits::ReadError;
use skytable_core::open;
use skytable_core::plot::{Axes, Axis, defaults};
use skytable_core::table::{Stats, Table};

use super::series::{Series, Shape, Source, Values};
use crate::table::widths;

pub struct Dataset {
    pub name: String,
    pub stem: String,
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
            stem: self.stem.clone(),
            widths: widths(&table),
            stats,
            table,
            truncated: self.truncated,
            base: self.base,
        }
    }

    pub fn file_name(&self, suffix: &str, extension: &str) -> String {
        let options = sanitize_filename::Options {
            windows: true,
            replacement: "_",
            ..Default::default()
        };

        sanitize_filename::sanitize_with_options(
            format!("{}-{suffix}.{extension}", self.stem),
            options,
        )
    }
}

pub struct Loaded {
    pub dataset: Arc<Dataset>,
    pub plots: [Option<(Axes, Series)>; 2],
    pub histogram: Option<Values>,
}

pub fn load(path: &Path, truncated: bool) -> Result<Loaded, ReadError> {
    let document = open::read_path(path)?;

    Ok(Loaded::from_file(
        path,
        document.table,
        truncated || document.truncated,
    ))
}

impl Loaded {
    pub fn new(name: String, table: Table, truncated: bool) -> Loaded {
        Self::named(name.clone(), name, table, truncated)
    }

    pub fn from_file(path: &Path, table: Table, truncated: bool) -> Loaded {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into(),
        );
        let stem = path
            .file_stem()
            .map_or_else(|| name.clone(), |stem| stem.to_string_lossy().into());

        Self::named(name, stem, table, truncated)
    }

    fn named(name: String, stem: String, table: Table, truncated: bool) -> Loaded {
        let dataset = Arc::new(Dataset {
            name,
            stem,
            stats: table.stats(None),
            widths: widths(&table),
            base: table.columns().len(),
            truncated,
            table,
        });

        let source = Source {
            data: dataset.clone(),
            rows: None,
            revision: 0,
        };
        let table = &dataset.table;
        let axes = defaults(table).or_else(|| fallback(table));
        let plots = match axes {
            Some(pair) => {
                pair.map(|axes| Some((axes, Series::new(&source, axes, Shape::default()))))
            }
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
