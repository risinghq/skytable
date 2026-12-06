use rayon::prelude::*;
use skytable_core::table::Data;

use super::null;

pub(super) fn gather<R>(data: &Data, rows: &[R]) -> Data
where
    R: Copy + Into<Option<usize>> + Sync,
{
    let missing = rows.par_iter().any(|&row| row.into().is_none());

    match data {
        Data::Real { values, precision } => Data::Real {
            values: pick(values, rows, f64::NAN),
            precision: *precision,
        },

        Data::Integer {
            values,
            null,
            width,
        } => {
            let (null, width) = match null {
                Some(null) => (Some(*null), *width),
                None if missing => {
                    let (null, width) = null::integer(values, *width);
                    (Some(null), width)
                }
                None => (None, *width),
            };

            Data::Integer {
                values: pick(values, rows, null.unwrap_or_default()),
                null,
                width,
            }
        }

        Data::Unsigned { values, null } => {
            let null = match null {
                Some(null) => Some(*null),
                None if missing => Some(null::unsigned(values)),
                None => None,
            };

            Data::Unsigned {
                values: pick(values, rows, null.unwrap_or_default()),
                null,
            }
        }
    }
}

fn pick<T, R>(values: &[T], rows: &[R], missing: T) -> Vec<T>
where
    T: Copy + Send + Sync,
    R: Copy + Into<Option<usize>> + Sync,
{
    rows.par_iter()
        .map(|&row| row.into().map_or(missing, |row| values[row]))
        .collect()
}
