mod columns;
mod grid;

use skytable_core::table::Table;

pub use columns::columns;
pub use grid::{Grid, bindings};

const CHARACTER: f32 = 7.5;
const PADDING: f32 = 24.0;
const SAMPLE_ROWS: usize = 200;
const NARROWEST: f32 = 72.0;
const WIDEST: f32 = 240.0;

pub fn widths(table: &Table) -> Vec<f32> {
    let sample = table.rows().min(SAMPLE_ROWS);

    table
        .columns()
        .iter()
        .map(|column| {
            let header = column.name.chars().count().max(
                column
                    .unit
                    .as_deref()
                    .map_or(0, |unit| unit.chars().count())
                    + 2,
            );
            let cells = (0..sample)
                .filter_map(|row| column.cell(row))
                .map(|cell| cell.len())
                .max()
                .unwrap_or(0);

            (header.max(cells) as f32 * CHARACTER + PADDING).clamp(NARROWEST, WIDEST)
        })
        .collect()
}

fn number_width(rows: usize) -> f32 {
    let digits = crate::text::count(rows).chars().count().max(4);

    digits as f32 * CHARACTER + PADDING + 4.0
}
