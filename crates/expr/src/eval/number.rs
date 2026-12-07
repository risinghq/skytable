use super::astro::Astro;
use super::exact::Exact;
use super::op::{Binary, Operand, Unary, defined};
use super::scratch::Scratch;

const MAX_ARGUMENTS: usize = 7;

#[derive(Debug, Clone, Copy)]
pub(crate) enum NumberColumn<'a> {
    Real(&'a [f64]),
    Integer(&'a [i64], Option<i64>),
    Unsigned(&'a [u64], Option<u64>),
}

#[derive(Debug, Clone)]
pub(crate) enum Num<'a> {
    Constant(f64),
    Column(NumberColumn<'a>),
    Unary(Unary, Box<Num<'a>>),
    Binary(Binary, Box<Num<'a>>, Box<Num<'a>>),
    Chain(Box<Num<'a>>, Vec<(Binary, Num<'a>)>),
    Astro(Astro, Vec<Num<'a>>),
    Exact(Exact<'a>),
}

impl<'a> Num<'a> {
    pub(crate) fn unary(op: Unary, arg: Num<'a>) -> Num<'a> {
        let Num::Constant(x) = arg else {
            return Num::Unary(op, Box::new(arg));
        };

        let mut value = [x];
        op.apply(&mut value);
        Num::Constant(value[0])
    }

    pub(crate) fn binary(op: Binary, lhs: Num<'a>, rhs: Num<'a>) -> Num<'a> {
        let (Num::Constant(a), Num::Constant(b)) = (&lhs, &rhs) else {
            return Num::Binary(op, Box::new(lhs), Box::new(rhs));
        };

        let mut value = [*a];
        op.apply(&mut value, Operand::Scalar(*b));
        Num::Constant(value[0])
    }

    pub(crate) fn chain(first: Num<'a>, rest: Vec<(Binary, Num<'a>)>) -> Num<'a> {
        let mut first = first;
        let mut tail = Vec::new();

        for (op, operand) in rest {
            match (&first, &operand) {
                (Num::Constant(_), Num::Constant(_)) if tail.is_empty() => {
                    first = Num::binary(op, first, operand);
                }
                _ => tail.push((op, operand)),
            }
        }

        if tail.is_empty() {
            return first;
        }
        Num::Chain(Box::new(first), tail)
    }

    pub(crate) fn astro(function: Astro, args: Vec<Num<'a>>) -> Num<'a> {
        let constants: Option<Vec<f64>> = args
            .iter()
            .map(|arg| match arg {
                Num::Constant(value) => Some(*value),
                _ => None,
            })
            .collect();

        match constants {
            Some(values) => Num::Constant(defined(function.at(&values))),
            None => Num::Astro(function, args),
        }
    }

    pub(crate) fn exact(exact: Exact<'a>) -> Num<'a> {
        if exact.reads_columns() {
            return Num::Exact(exact);
        }
        Num::Constant(exact.value(0))
    }

    pub(crate) fn evaluate(&self, start: usize, out: &mut [f64], scratch: &mut Scratch) {
        match self {
            Num::Constant(value) => out.fill(*value),
            Num::Column(column) => column.load(start, out),
            Num::Unary(op, arg) => {
                arg.evaluate(start, out, scratch);
                op.apply(out);
            }
            Num::Binary(op, lhs, rhs) => {
                lhs.evaluate(start, out, scratch);
                rhs.with_operand(start, out.len(), scratch, |rhs| op.apply(out, rhs));
            }
            Num::Chain(first, rest) => {
                first.evaluate(start, out, scratch);
                for (op, operand) in rest {
                    operand.with_operand(start, out.len(), scratch, |rhs| op.apply(out, rhs));
                }
            }
            Num::Astro(function, args) => {
                let values: Vec<Vec<f64>> = args
                    .iter()
                    .map(|arg| {
                        let mut buffer = scratch.numbers(out.len());
                        arg.evaluate(start, &mut buffer, scratch);
                        buffer
                    })
                    .collect();

                let mut row = [0.0; MAX_ARGUMENTS];
                for (i, o) in out.iter_mut().enumerate() {
                    for (slot, column) in row.iter_mut().zip(&values) {
                        *slot = column[i];
                    }
                    *o = defined(function.at(&row[..values.len()]));
                }

                for buffer in values {
                    scratch.return_numbers(buffer);
                }
            }
            Num::Exact(exact) => {
                for (i, o) in out.iter_mut().enumerate() {
                    *o = exact.value(start + i);
                }
            }
        }
    }

    pub(crate) fn with_operand(
        &self,
        start: usize,
        len: usize,
        scratch: &mut Scratch,
        use_operand: impl FnOnce(Operand),
    ) {
        if let Num::Constant(value) = self {
            use_operand(Operand::Scalar(*value));
            return;
        }

        let mut buffer = scratch.numbers(len);
        self.evaluate(start, &mut buffer, scratch);
        use_operand(Operand::Slice(&buffer));
        scratch.return_numbers(buffer);
    }
}

impl NumberColumn<'_> {
    fn load(&self, start: usize, out: &mut [f64]) {
        let rows = start..start + out.len();

        match *self {
            NumberColumn::Real(values) => {
                for (o, &v) in out.iter_mut().zip(&values[rows]) {
                    *o = defined(v);
                }
            }
            NumberColumn::Integer(values, null) => {
                for (o, &v) in out.iter_mut().zip(&values[rows]) {
                    *o = if Some(v) == null { f64::NAN } else { v as f64 };
                }
            }
            NumberColumn::Unsigned(values, null) => {
                for (o, &v) in out.iter_mut().zip(&values[rows]) {
                    *o = if Some(v) == null { f64::NAN } else { v as f64 };
                }
            }
        }
    }
}
