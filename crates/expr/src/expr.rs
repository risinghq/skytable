use crate::columns::Columns;
use crate::compile::{self, Typed};
use crate::error::{Error, Type};
use crate::eval::{self, condition::Cond, number::Num};
use crate::parse;

#[derive(Debug, Clone)]
pub enum Expr<'a> {
    Number(Number<'a>),
    Condition(Condition<'a>),
}

#[derive(Debug, Clone)]
pub struct Number<'a> {
    root: Num<'a>,
    rows: usize,
}

#[derive(Debug, Clone)]
pub struct Condition<'a> {
    root: Cond<'a>,
    rows: usize,
}

impl<'a> Expr<'a> {
    pub fn parse(text: &str, columns: &Columns<'a>) -> Result<Self, Error> {
        let node = parse::parse(text)?;
        let rows = columns.rows();

        Ok(match compile::compile(&node, columns)? {
            Typed::Number(root) => Expr::Number(Number { root, rows }),
            Typed::Condition(root) => Expr::Condition(Condition { root, rows }),
        })
    }

    pub fn kind(&self) -> Type {
        match self {
            Expr::Number(_) => Type::Number,
            Expr::Condition(_) => Type::Condition,
        }
    }
}

impl<'a> Number<'a> {
    pub fn parse(text: &str, columns: &Columns<'a>) -> Result<Self, Error> {
        let node = parse::parse(text)?;

        Ok(Number {
            root: compile::number(&node, columns)?,
            rows: columns.rows(),
        })
    }

    pub fn evaluate(&self) -> Vec<f64> {
        eval::numbers(&self.root, self.rows)
    }
}

impl<'a> Condition<'a> {
    pub fn parse(text: &str, columns: &Columns<'a>) -> Result<Self, Error> {
        let node = parse::parse(text)?;

        Ok(Condition {
            root: compile::condition(&node, columns)?,
            rows: columns.rows(),
        })
    }

    pub fn evaluate(&self) -> Vec<bool> {
        eval::mask(&self.root, self.rows)
    }
}
