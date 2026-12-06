#[derive(Debug, Clone)]
pub(crate) enum Exact<'a> {
    Constant(i128),
    Integer(&'a [i64], Option<i64>),
    Unsigned(&'a [u64], Option<u64>),
    Negate(Box<Exact<'a>>),
    Chain(Box<Exact<'a>>, Vec<(IntegerOp, Exact<'a>)>),
}

pub(crate) type IntegerOp = fn(i128, i128) -> Option<i128>;

impl Exact<'_> {
    pub(crate) fn at(&self, row: usize) -> Option<i128> {
        match self {
            Exact::Constant(value) => Some(*value),
            Exact::Integer(values, null) => {
                let v = values[row];
                (Some(v) != *null).then_some(i128::from(v))
            }
            Exact::Unsigned(values, null) => {
                let v = values[row];
                (Some(v) != *null).then_some(i128::from(v))
            }
            Exact::Negate(arg) => arg.at(row)?.checked_neg(),
            Exact::Chain(first, rest) => {
                rest.iter().try_fold(first.at(row)?, |acc, (op, operand)| {
                    op(acc, operand.at(row)?)
                })
            }
        }
    }

    pub(crate) fn value(&self, row: usize) -> f64 {
        self.at(row).map_or(f64::NAN, |v| v as f64)
    }

    pub(crate) fn reads_columns(&self) -> bool {
        match self {
            Exact::Constant(_) => false,
            Exact::Integer(..) | Exact::Unsigned(..) => true,
            Exact::Negate(arg) => arg.reads_columns(),
            Exact::Chain(first, rest) => {
                first.reads_columns() || rest.iter().any(|(_, operand)| operand.reads_columns())
            }
        }
    }
}
