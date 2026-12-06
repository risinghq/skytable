mod ast;
mod lexer;

pub(crate) use ast::{Node, NodeKind};
pub use lexer::reference;

use std::ops::Range;

use crate::error::{Error, ErrorKind};
use crate::eval::op::{Binary, Comparison};
use lexer::{Lexeme, Token};

const MAX_DEPTH: usize = 50;

pub(crate) fn parse(text: &str) -> Result<Node, Error> {
    let mut parser = Parser {
        lexemes: lexer::tokenize(text)?,
        next: 0,
        nesting: 0,
    };

    if parser.peek() == &Token::End {
        return Err(Error::new(ErrorKind::Empty, 0..text.len()));
    }

    let node = parser.or()?;
    let rest = parser.lexeme();

    match rest.token {
        Token::End => Ok(node),
        Token::Close => Err(Error::new(
            ErrorKind::UnmatchedParenthesis,
            rest.span.clone(),
        )),
        _ => Err(Error::new(ErrorKind::ExpectedOperator, rest.span.clone())),
    }
}

struct Parser {
    lexemes: Vec<Lexeme>,
    next: usize,
    nesting: usize,
}

impl Parser {
    fn lexeme(&self) -> &Lexeme {
        &self.lexemes[self.next]
    }

    fn peek(&self) -> &Token {
        &self.lexeme().token
    }

    fn advance(&mut self) -> Lexeme {
        let lexeme = self.lexeme().clone();
        if lexeme.token != Token::End {
            self.next += 1;
        }
        lexeme
    }

    fn nested(&mut self, parse: fn(&mut Self) -> Result<Node, Error>) -> Result<Node, Error> {
        if self.nesting == MAX_DEPTH {
            let opening = self.lexemes[self.next - 1].span.clone();
            return Err(too_deep(opening));
        }

        self.nesting += 1;
        let node = parse(self);
        self.nesting -= 1;
        node
    }

    fn node(&self, kind: NodeKind, span: Range<usize>) -> Result<Node, Error> {
        let node = Node::new(kind, span);

        if node.depth > MAX_DEPTH {
            return Err(too_deep(node.span));
        }
        Ok(node)
    }

    fn joined(
        &self,
        lhs: Node,
        rhs: Node,
        kind: impl FnOnce(Box<Node>, Box<Node>) -> NodeKind,
    ) -> Result<Node, Error> {
        let span = lhs.span.start..rhs.span.end;
        self.node(kind(Box::new(lhs), Box::new(rhs)), span)
    }

    fn list(
        &mut self,
        separator: Token,
        operand: fn(&mut Self) -> Result<Node, Error>,
        kind: fn(Vec<Node>) -> NodeKind,
    ) -> Result<Node, Error> {
        let mut operands = vec![operand(self)?];

        while self.peek() == &separator {
            self.advance();
            operands.push(operand(self)?);
        }

        if operands.len() == 1 {
            return Ok(operands.remove(0));
        }
        let span = operands[0].span.start..operands[operands.len() - 1].span.end;
        self.node(kind(operands), span)
    }

    fn chain(
        &mut self,
        operator: fn(&Token) -> Option<Binary>,
        operand: fn(&mut Self) -> Result<Node, Error>,
    ) -> Result<Node, Error> {
        let first = operand(self)?;
        let mut rest = Vec::new();

        while let Some(op) = operator(self.peek()) {
            self.advance();
            rest.push((op, operand(self)?));
        }

        let Some((_, last)) = rest.last() else {
            return Ok(first);
        };
        let span = first.span.start..last.span.end;
        self.node(NodeKind::Chain(Box::new(first), rest), span)
    }

    fn or(&mut self) -> Result<Node, Error> {
        self.list(Token::Or, Self::and, NodeKind::Or)
    }

    fn and(&mut self) -> Result<Node, Error> {
        self.list(Token::And, Self::not, NodeKind::And)
    }

    fn not(&mut self) -> Result<Node, Error> {
        if self.peek() != &Token::Not {
            return self.compare();
        }

        let start = self.advance().span.start;
        let operand = self.nested(Self::not)?;
        let span = start..operand.span.end;
        self.node(NodeKind::Not(Box::new(operand)), span)
    }

    fn compare(&mut self) -> Result<Node, Error> {
        let mut lhs = self.sum()?;

        while let Some(op) = comparison(self.peek()) {
            self.advance();
            let rhs = self.sum()?;
            lhs = self.joined(lhs, rhs, |l, r| NodeKind::Compare(op, l, r))?;
        }
        Ok(lhs)
    }

    fn sum(&mut self) -> Result<Node, Error> {
        self.chain(
            |token| match token {
                Token::Plus => Some(Binary::Add),
                Token::Minus => Some(Binary::Subtract),
                _ => None,
            },
            Self::product,
        )
    }

    fn product(&mut self) -> Result<Node, Error> {
        self.chain(
            |token| match token {
                Token::Star => Some(Binary::Multiply),
                Token::Slash => Some(Binary::Divide),
                Token::Percent => Some(Binary::Remainder),
                _ => None,
            },
            Self::unary,
        )
    }

    fn unary(&mut self) -> Result<Node, Error> {
        let negate = match self.peek() {
            Token::Minus => true,
            Token::Plus => false,
            _ => return self.power(),
        };

        let start = self.advance().span.start;
        let operand = self.nested(Self::unary)?;
        let span = start..operand.span.end;

        match operand.kind {
            NodeKind::Number { .. } if !negate => Ok(Node { span, ..operand }),
            _ if !negate => self.node(NodeKind::Plus(Box::new(operand)), span),
            NodeKind::Number { value, integer } => Ok(Node {
                kind: NodeKind::Number {
                    value: -value,
                    integer: integer.map(|i| -i),
                },
                span,
                depth: operand.depth,
            }),
            _ => self.node(NodeKind::Negate(Box::new(operand)), span),
        }
    }

    fn power(&mut self) -> Result<Node, Error> {
        let base = self.atom()?;
        if self.peek() != &Token::Caret {
            return Ok(base);
        }

        self.advance();
        let exponent = self.nested(Self::unary)?;
        self.joined(base, exponent, NodeKind::Power)
    }

    fn atom(&mut self) -> Result<Node, Error> {
        let lexeme = self.advance();
        let span = lexeme.span.clone();

        match lexeme.token {
            Token::Number { value, integer } => {
                self.node(NodeKind::Number { value, integer }, span)
            }
            Token::Quoted(name) => self.node(NodeKind::Column(name), span),
            Token::Name(name) if self.peek() == &Token::Open => self.call(name, span),
            Token::Name(name) => self.node(NodeKind::Column(name), span),
            Token::Open => self.parenthesized(span),
            _ => Err(Error::new(ErrorKind::ExpectedOperand, span)),
        }
    }

    fn parenthesized(&mut self, open: Range<usize>) -> Result<Node, Error> {
        let inner = self.nested(Self::or)?;
        let close = self.closing(&open)?;

        Ok(Node {
            span: open.start..close.end,
            ..inner
        })
    }

    fn call(&mut self, name: String, name_span: Range<usize>) -> Result<Node, Error> {
        let open = self.advance().span;
        let mut args = Vec::new();

        if self.peek() != &Token::Close {
            args.push(self.nested(Self::or)?);
            while self.peek() == &Token::Comma {
                self.advance();
                args.push(self.nested(Self::or)?);
            }
        }

        let close = self.closing(&open)?;
        let span = name_span.start..close.end;
        self.node(
            NodeKind::Call {
                name,
                name_span,
                args,
            },
            span,
        )
    }

    fn closing(&mut self, open: &Range<usize>) -> Result<Range<usize>, Error> {
        let lexeme = self.advance();

        match lexeme.token {
            Token::Close => Ok(lexeme.span),
            Token::End => Err(Error::new(ErrorKind::UnclosedParenthesis, open.clone())),
            _ => Err(Error::new(ErrorKind::ExpectedOperator, lexeme.span)),
        }
    }
}

fn too_deep(span: Range<usize>) -> Error {
    Error::new(ErrorKind::TooDeep { limit: MAX_DEPTH }, span)
}

fn comparison(token: &Token) -> Option<Comparison> {
    match token {
        Token::Less => Some(Comparison::Less),
        Token::LessEqual => Some(Comparison::LessEqual),
        Token::Greater => Some(Comparison::Greater),
        Token::GreaterEqual => Some(Comparison::GreaterEqual),
        Token::Equal => Some(Comparison::Equal),
        Token::NotEqual => Some(Comparison::NotEqual),
        _ => None,
    }
}
