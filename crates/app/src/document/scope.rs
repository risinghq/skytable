use skytable_core::select::Selection;
use skytable_core::table::{Column, Data, Precision, Table};
use skytable_expr::{self as expr, Condition, Error, Number};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calculated {
    pub name: String,
    pub unit: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dependent {
    Column(String),
    Filter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Busy,
    EmptyName,
    TakenName(String),
    Expression(Error),
    Breaks(Dependent, Error),
}

pub fn check(
    table: &Table,
    base: usize,
    next: &[Calculated],
    edited: Option<usize>,
    filter: &str,
) -> Result<(), Problem> {
    if let Some(index) = edited {
        check_name(table, base, next, index)?;
    }

    let placeholder = vec![0.0; table.rows()];
    let mut scope = file_scope(table, base);

    for (index, definition) in next.iter().enumerate() {
        if let Err(error) = Number::parse(&definition.text, &scope) {
            return Err(if edited == Some(index) {
                Problem::Expression(error)
            } else {
                Problem::Breaks(Dependent::Column(definition.name.clone()), error)
            });
        }

        scope
            .insert(definition.name.clone(), expr::Column::Real(&placeholder))
            .ok();
    }

    if filter.is_empty() {
        return Ok(());
    }

    Condition::parse(filter, &scope)
        .map(drop)
        .map_err(|error| Problem::Breaks(Dependent::Filter, error))
}

fn check_name(
    table: &Table,
    base: usize,
    next: &[Calculated],
    index: usize,
) -> Result<(), Problem> {
    let name = &next[index].name;
    if name.is_empty() {
        return Err(Problem::EmptyName);
    }

    let lower = name.to_lowercase();
    let files = table.columns()[..base].iter().map(|column| &column.name);
    let calculated = next
        .iter()
        .enumerate()
        .filter(|&(other, _)| other != index)
        .map(|(_, other)| &other.name);

    match files
        .chain(calculated)
        .find(|name| name.to_lowercase() == lower)
    {
        Some(name) => Err(Problem::TakenName(name.clone())),
        None => Ok(()),
    }
}

pub fn check_filter(table: &Table, text: &str) -> Result<(), Error> {
    Condition::parse(text, &scope(table)).map(drop)
}

pub fn derive(
    table: &Table,
    base: usize,
    next: &[Calculated],
    from: usize,
) -> Result<Table, Problem> {
    let mut table = table.clone();
    table.truncate(base + from);

    for definition in &next[from..] {
        let values = Number::parse(&definition.text, &scope(&table))
            .map_err(Problem::Expression)?
            .evaluate();

        table
            .push(Column {
                name: definition.name.clone(),
                unit: definition.unit.clone(),
                data: Data::Real {
                    values,
                    precision: Precision::Double,
                },
            })
            .map_err(|_| Problem::TakenName(definition.name.clone()))?;
    }

    Ok(table)
}

pub fn filter(table: &Table, text: &str) -> Result<Selection, Error> {
    let mask = Condition::parse(text, &scope(table))?.evaluate();

    Ok(Selection::from_mask(mask))
}

fn scope(table: &Table) -> expr::Columns<'_> {
    file_scope(table, table.columns().len())
}

fn file_scope(table: &Table, count: usize) -> expr::Columns<'_> {
    let mut scope = expr::Columns::new(table.rows());

    for column in &table.columns()[..count] {
        scope.insert(column.name.clone(), slice(column)).ok();
    }

    scope
}

fn slice(column: &Column) -> expr::Column<'_> {
    match &column.data {
        Data::Real { values, .. } => expr::Column::Real(values),
        Data::Integer { values, null, .. } => expr::Column::Integer {
            values,
            null: *null,
        },
        Data::Unsigned { values, null } => expr::Column::Unsigned {
            values,
            null: *null,
        },
    }
}
