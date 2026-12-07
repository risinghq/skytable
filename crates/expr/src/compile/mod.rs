mod function;

pub use function::{Signature, function, functions};

use std::ops::Range;

use crate::columns::{Column, Columns};
use crate::error::{Error, ErrorKind, Type};
use crate::eval::condition::Cond;
use crate::eval::exact::{Exact, IntegerOp};
use crate::eval::number::{Num, NumberColumn};
use crate::eval::op::{Binary, Comparison, Unary, defined};
use crate::parse::{Node, NodeKind};
use function::Function;

pub(crate) enum Typed<'a> {
    Number(Num<'a>),
    Condition(Cond<'a>),
}

pub(crate) fn compile<'a>(node: &Node, columns: &Columns<'a>) -> Result<Typed<'a>, Error> {
    match &node.kind {
        NodeKind::Number { value, .. } => Ok(Typed::Number(Num::Constant(defined(*value)))),
        NodeKind::Column(name) => column(name, &node.span, columns),
        NodeKind::Call {
            name,
            name_span,
            args,
        } => call(name, name_span, args, &node.span, columns),
        NodeKind::Plus(arg) => Ok(Typed::Number(number(arg, columns)?)),
        NodeKind::Negate(arg) => {
            let negated = Num::unary(Unary::Negate, number(arg, columns)?);
            Ok(Typed::Number(integer(node, negated, columns)))
        }
        NodeKind::Not(arg) => Ok(Typed::Condition(Cond::Not(Box::new(condition(
            arg, columns,
        )?)))),
        NodeKind::Chain(first, rest) => {
            let first = number(first, columns)?;
            let rest = rest
                .iter()
                .map(|(op, operand)| Ok((*op, number(operand, columns)?)))
                .collect::<Result<_, Error>>()?;
            Ok(Typed::Number(integer(
                node,
                Num::chain(first, rest),
                columns,
            )))
        }
        NodeKind::Power(lhs, rhs) => Ok(Typed::Number(Num::binary(
            Binary::Power,
            number(lhs, columns)?,
            number(rhs, columns)?,
        ))),
        NodeKind::Compare(op, lhs, rhs) => compare(*op, lhs, rhs, columns),
        NodeKind::And(operands) => Ok(Typed::Condition(Cond::And(conditions(operands, columns)?))),
        NodeKind::Or(operands) => Ok(Typed::Condition(Cond::Or(conditions(operands, columns)?))),
    }
}

pub(crate) fn number<'a>(node: &Node, columns: &Columns<'a>) -> Result<Num<'a>, Error> {
    match compile(node, columns)? {
        Typed::Number(num) => Ok(num),
        Typed::Condition(_) => Err(mismatch(Type::Number, Type::Condition, &node.span)),
    }
}

pub(crate) fn condition<'a>(node: &Node, columns: &Columns<'a>) -> Result<Cond<'a>, Error> {
    match compile(node, columns)? {
        Typed::Condition(cond) => Ok(cond),
        Typed::Number(_) => Err(mismatch(Type::Condition, Type::Number, &node.span)),
    }
}

fn conditions<'a>(nodes: &[Node], columns: &Columns<'a>) -> Result<Vec<Cond<'a>>, Error> {
    nodes.iter().map(|node| condition(node, columns)).collect()
}

fn mismatch(expected: Type, found: Type, span: &Range<usize>) -> Error {
    Error::new(ErrorKind::TypeMismatch { expected, found }, span.clone())
}

fn column<'a>(name: &str, span: &Range<usize>, columns: &Columns<'a>) -> Result<Typed<'a>, Error> {
    let column = columns
        .find(name)
        .map_err(|kind| Error::new(kind, span.clone()))?;

    Ok(match column {
        Column::Real(values) => Typed::Number(Num::Column(NumberColumn::Real(values))),
        Column::Integer { values, null } => {
            Typed::Number(Num::Column(NumberColumn::Integer(values, null)))
        }
        Column::Unsigned { values, null } => {
            Typed::Number(Num::Column(NumberColumn::Unsigned(values, null)))
        }
        Column::Logical(values) => Typed::Condition(Cond::Logical(values)),
    })
}

fn call<'a>(
    name: &str,
    name_span: &Range<usize>,
    args: &[Node],
    span: &Range<usize>,
    columns: &Columns<'a>,
) -> Result<Typed<'a>, Error> {
    let signature = function::function(name).ok_or_else(|| {
        Error::new(
            ErrorKind::UnknownFunction(name.to_owned()),
            name_span.clone(),
        )
    })?;

    if args.len() != signature.arity() {
        let kind = ErrorKind::ArgumentCount {
            function: name.to_owned(),
            expected: signature.arity(),
            found: args.len(),
        };
        return Err(Error::new(kind, span.clone()));
    }

    Ok(match signature.function {
        Function::Unary(op) => Typed::Number(Num::unary(op, number(&args[0], columns)?)),
        Function::Binary(op) => Typed::Number(Num::binary(
            op,
            number(&args[0], columns)?,
            number(&args[1], columns)?,
        )),
        Function::Astro(astro) => Typed::Number(Num::astro(
            astro,
            args.iter()
                .map(|arg| number(arg, columns))
                .collect::<Result<_, Error>>()?,
        )),
        Function::Missing => match compile(&args[0], columns)? {
            Typed::Number(num) => Typed::Condition(Cond::NumberMissing(num)),
            Typed::Condition(cond) => Typed::Condition(Cond::ConditionMissing(Box::new(cond))),
        },
    })
}

fn compare<'a>(
    op: Comparison,
    lhs: &Node,
    rhs: &Node,
    columns: &Columns<'a>,
) -> Result<Typed<'a>, Error> {
    let lhs_num = number(lhs, columns)?;
    let rhs_num = number(rhs, columns)?;

    if let (Some(a), Some(b)) = (exact(lhs, columns), exact(rhs, columns)) {
        return Ok(Typed::Condition(Cond::CompareExact(op, a, b)));
    }
    Ok(Typed::Condition(Cond::Compare(op, lhs_num, rhs_num)))
}

fn integer<'a>(node: &Node, float: Num<'a>, columns: &Columns<'a>) -> Num<'a> {
    match exact(node, columns) {
        Some(exact) => Num::exact(exact),
        None => float,
    }
}

fn exact<'a>(node: &Node, columns: &Columns<'a>) -> Option<Exact<'a>> {
    match &node.kind {
        NodeKind::Number { integer, .. } => integer.map(Exact::Constant),
        NodeKind::Column(name) => match columns.find(name).ok()? {
            Column::Integer { values, null } => Some(Exact::Integer(values, null)),
            Column::Unsigned { values, null } => Some(Exact::Unsigned(values, null)),
            Column::Real(_) | Column::Logical(_) => None,
        },
        NodeKind::Plus(arg) => exact(arg, columns),
        NodeKind::Negate(arg) => Some(Exact::Negate(Box::new(exact(arg, columns)?))),
        NodeKind::Chain(first, rest) => {
            let first = exact(first, columns)?;
            let rest = rest
                .iter()
                .map(|(op, operand)| Some((integer_op(*op)?, exact(operand, columns)?)))
                .collect::<Option<_>>()?;
            Some(Exact::Chain(Box::new(first), rest))
        }
        _ => None,
    }
}

fn integer_op(op: Binary) -> Option<IntegerOp> {
    match op {
        Binary::Add => Some(i128::checked_add),
        Binary::Subtract => Some(i128::checked_sub),
        Binary::Multiply => Some(i128::checked_mul),
        Binary::Remainder => Some(i128::checked_rem_euclid),
        _ => None,
    }
}
