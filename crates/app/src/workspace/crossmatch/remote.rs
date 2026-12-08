use std::collections::HashSet;

use skytable_archive::{UPLOAD_DEC, UPLOAD_RA, UPLOAD_ROW};
use skytable_core::fits::ReadError;
use skytable_core::table::Table;
use skytable_xmatch::{Matches, Mode, Pair};

/// The column of the X-Match answer that holds each pair's separation in arcseconds.
const DISTANCE: &str = "angDist";

/// The matches and the catalogue rows read from an X-Match answer.
pub struct Answer {
    pub matches: Matches,
    /// One row per answer row, without the uploaded columns or the separation.
    pub catalogue: Table,
}

/// Reads an answer to an upload of table A's `rows` rows. Answer row `i` becomes
/// catalogue row `i`, paired with the A row it names in its upload column.
pub fn read(answer: &Table, rows: usize, mode: Mode) -> Result<Answer, ReadError> {
    let uploaded = column(answer, UPLOAD_ROW)?;
    let distance = column(answer, DISTANCE)?;

    let mut pairs = Vec::with_capacity(answer.rows());
    for (b, (&row, &separation)) in uploaded.iter().zip(distance.iter()).enumerate() {
        let a = row as usize;
        if !(row >= 0.0 && row.fract() == 0.0 && a < rows) {
            return Err(ReadError::VoTable(format!(
                "the answer names row {row} of a table of {rows} rows"
            )));
        }
        pairs.push(Pair { a, b, separation });
    }

    let matches = match mode {
        Mode::Best | Mode::All => Matches::Pairs(pairs),
        Mode::Unmatched => {
            let matched: HashSet<usize> = pairs.iter().map(|pair| pair.a).collect();
            Matches::Unmatched((0..rows).filter(|row| !matched.contains(row)).collect())
        }
    };

    Ok(Answer {
        matches,
        catalogue: catalogue(answer)?,
    })
}

fn column(answer: &Table, name: &str) -> Result<Vec<f64>, ReadError> {
    answer
        .column(name)
        .map(|column| column.values().into_owned())
        .ok_or_else(|| ReadError::VoTable(format!("the answer has no {name} column")))
}

fn catalogue(answer: &Table) -> Result<Table, ReadError> {
    let added = [DISTANCE, UPLOAD_ROW, UPLOAD_RA, UPLOAD_DEC];
    let columns = answer
        .columns()
        .iter()
        .filter(|column| {
            !added
                .iter()
                .any(|name| column.name.eq_ignore_ascii_case(name))
        })
        .map(|column| column.as_ref().clone())
        .collect();

    Table::new(answer.rows(), columns).map_err(|e| ReadError::VoTable(e.to_string()))
}

#[cfg(test)]
mod tests {
    use skytable_core::table::{Column, Data, Precision};

    use super::*;

    fn real(name: &str, values: &[f64]) -> Column {
        Column {
            name: name.into(),
            unit: None,
            data: Data::Real {
                values: values.to_vec(),
                precision: Precision::Double,
            },
        }
    }

    fn answer() -> Table {
        Table::new(
            3,
            vec![
                real("angDist", &[0.2, 0.9, 0.4]),
                real("skytable_row", &[3.0, 3.0, 0.0]),
                real("skytable_ra", &[1.0, 1.0, 2.0]),
                real("skytable_dec", &[5.0, 5.0, 6.0]),
                real("Jmag", &[11.0, 12.0, 13.0]),
            ],
        )
        .expect("a table")
    }

    #[test]
    fn each_answer_row_pairs_the_a_row_it_names_with_its_catalogue_row() {
        let read = read(&answer(), 4, Mode::All).expect("a readable answer");

        assert_eq!(
            read.matches,
            Matches::Pairs(vec![
                Pair {
                    a: 3,
                    b: 0,
                    separation: 0.2
                },
                Pair {
                    a: 3,
                    b: 1,
                    separation: 0.9
                },
                Pair {
                    a: 0,
                    b: 2,
                    separation: 0.4
                },
            ])
        );
        let names: Vec<_> = read
            .catalogue
            .columns()
            .iter()
            .map(|column| column.name.as_str())
            .collect();
        assert_eq!(names, ["Jmag"]);
        assert_eq!(read.catalogue.rows(), 3);
    }

    #[test]
    fn unmatched_rows_are_the_a_rows_the_answer_leaves_out() {
        let read = read(&answer(), 4, Mode::Unmatched).expect("a readable answer");

        assert_eq!(read.matches, Matches::Unmatched(vec![1, 2]));
    }

    #[test]
    fn an_answer_naming_a_row_a_lacks_is_refused() {
        for rows in [0, 3] {
            assert!(read(&answer(), rows, Mode::Best).is_err(), "{rows} rows");
        }
    }

    #[test]
    fn an_answer_without_the_upload_column_is_refused() {
        let answer = Table::new(1, vec![real("angDist", &[0.1])]).expect("a table");

        assert!(read(&answer, 1, Mode::Best).is_err());
    }
}
