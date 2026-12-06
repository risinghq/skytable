use std::fmt;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Number,
    Condition,
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Number => f.write_str("number"),
            Type::Condition => f.write_str("condition"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{kind} at bytes {}..{}", span.start, span.end)]
pub struct Error {
    pub kind: ErrorKind,
    pub span: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErrorKind {
    #[error("the expression is empty")]
    Empty,

    #[error("the expression nests deeper than {limit} levels")]
    TooDeep { limit: usize },

    #[error("unexpected character {0:?}")]
    UnexpectedCharacter(char),

    #[error("invalid number")]
    InvalidNumber,

    #[error("the quoted column name has no closing quote")]
    UnclosedQuote,

    #[error("the quoted column name is empty")]
    EmptyName,

    #[error("expected a number, a column, a function or an opening parenthesis")]
    ExpectedOperand,

    #[error("expected an operator")]
    ExpectedOperator,

    #[error("the parenthesis is not closed")]
    UnclosedParenthesis,

    #[error("the closing parenthesis has no opening one")]
    UnmatchedParenthesis,

    #[error("unknown column {0}")]
    UnknownColumn(String),

    #[error("column name {name} matches several columns: {}", matches.join(", "))]
    AmbiguousColumn { name: String, matches: Vec<String> },

    #[error("unknown function {0}")]
    UnknownFunction(String),

    #[error("{function} takes {expected} arguments, found {found}")]
    ArgumentCount {
        function: String,
        expected: usize,
        found: usize,
    },

    #[error("expected a {expected}, found a {found}")]
    TypeMismatch { expected: Type, found: Type },
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, span: Range<usize>) -> Self {
        Self { kind, span }
    }
}
