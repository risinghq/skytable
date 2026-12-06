use std::ops::Range;

use crate::eval::op::{Binary, Comparison};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    pub kind: NodeKind,
    pub span: Range<usize>,
    pub depth: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NodeKind {
    Number {
        value: f64,
        integer: Option<i128>,
    },
    Column(String),
    Call {
        name: String,
        name_span: Range<usize>,
        args: Vec<Node>,
    },
    Plus(Box<Node>),
    Negate(Box<Node>),
    Not(Box<Node>),
    Chain(Box<Node>, Vec<(Binary, Node)>),
    Power(Box<Node>, Box<Node>),
    Compare(Comparison, Box<Node>, Box<Node>),
    And(Vec<Node>),
    Or(Vec<Node>),
}

impl Node {
    pub(crate) fn new(kind: NodeKind, span: Range<usize>) -> Self {
        let below = match &kind {
            NodeKind::Number { .. } | NodeKind::Column(_) => 0,
            NodeKind::Call { args, .. } | NodeKind::And(args) | NodeKind::Or(args) => deepest(args),
            NodeKind::Chain(first, rest) => {
                deepest(rest.iter().map(|(_, operand)| operand)).max(first.depth)
            }
            NodeKind::Plus(arg) | NodeKind::Negate(arg) | NodeKind::Not(arg) => arg.depth,
            NodeKind::Power(lhs, rhs) | NodeKind::Compare(_, lhs, rhs) => lhs.depth.max(rhs.depth),
        };

        Self {
            kind,
            span,
            depth: below + 1,
        }
    }
}

fn deepest<'n>(nodes: impl IntoIterator<Item = &'n Node>) -> usize {
    nodes.into_iter().map(|node| node.depth).max().unwrap_or(0)
}
