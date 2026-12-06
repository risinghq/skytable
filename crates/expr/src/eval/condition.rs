use super::exact::Exact;
use super::number::Num;
use super::op::Comparison;
use super::scratch::Scratch;
use super::truth::Truth;

#[derive(Debug, Clone)]
pub(crate) enum Cond<'a> {
    Logical(&'a [bool]),
    Compare(Comparison, Num<'a>, Num<'a>),
    CompareExact(Comparison, Exact<'a>, Exact<'a>),
    NumberMissing(Num<'a>),
    ConditionMissing(Box<Cond<'a>>),
    Not(Box<Cond<'a>>),
    And(Vec<Cond<'a>>),
    Or(Vec<Cond<'a>>),
}

impl Cond<'_> {
    pub(crate) fn evaluate(&self, start: usize, out: &mut [Truth], scratch: &mut Scratch) {
        match self {
            Cond::Logical(values) => {
                for (t, &v) in out.iter_mut().zip(&values[start..]) {
                    *t = Truth::from(v);
                }
            }
            Cond::Compare(op, lhs, rhs) => {
                let mut values = scratch.numbers(out.len());
                lhs.evaluate(start, &mut values, scratch);
                rhs.with_operand(start, out.len(), scratch, |rhs| op.apply(out, &values, rhs));
                scratch.return_numbers(values);
            }
            Cond::CompareExact(op, lhs, rhs) => {
                for (i, t) in out.iter_mut().enumerate() {
                    let row = start + i;
                    *t = match (lhs.at(row), rhs.at(row)) {
                        (Some(a), Some(b)) => Truth::from(op.holds(a, b)),
                        _ => Truth::UNKNOWN,
                    };
                }
            }
            Cond::NumberMissing(arg) => {
                let mut values = scratch.numbers(out.len());
                arg.evaluate(start, &mut values, scratch);
                for (t, v) in out.iter_mut().zip(&values) {
                    *t = Truth::from(v.is_nan());
                }
                scratch.return_numbers(values);
            }
            Cond::ConditionMissing(arg) => {
                arg.evaluate(start, out, scratch);
                for t in out.iter_mut() {
                    *t = Truth::from(*t == Truth::UNKNOWN);
                }
            }
            Cond::Not(arg) => {
                arg.evaluate(start, out, scratch);
                for t in out.iter_mut() {
                    *t = t.not();
                }
            }
            Cond::And(operands) => combine(start, out, scratch, operands, Truth::min),
            Cond::Or(operands) => combine(start, out, scratch, operands, Truth::max),
        }
    }
}

fn combine(
    start: usize,
    out: &mut [Truth],
    scratch: &mut Scratch,
    operands: &[Cond],
    join: impl Fn(Truth, Truth) -> Truth,
) {
    let (first, rest) = operands
        .split_first()
        .expect("a list of two or more operands");
    first.evaluate(start, out, scratch);

    let mut other = scratch.truths(out.len());
    for operand in rest {
        operand.evaluate(start, &mut other, scratch);
        for (t, &o) in out.iter_mut().zip(&other) {
            *t = join(*t, o);
        }
    }
    scratch.return_truths(other);
}
