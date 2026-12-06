use std::ops::Range;

use crate::error::{Error, ErrorKind};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Token {
    Number { value: f64, integer: Option<i128> },
    Name(String),
    Quoted(String),
    Open,
    Close,
    Comma,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
    And,
    Or,
    Not,
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Lexeme {
    pub token: Token,
    pub span: Range<usize>,
}

pub fn reference(name: &str) -> String {
    let mut chars = name.chars();
    let starts = chars.next().is_some_and(|c| c == '_' || c.is_alphabetic());
    let plain = starts && chars.all(|c| c == '_' || c.is_alphanumeric());
    let keyword = matches!(name.to_ascii_lowercase().as_str(), "and" | "or" | "not");

    if plain && !keyword {
        return name.to_owned();
    }

    format!("\"{}\"", name.replace('"', "\"\""))
}

pub(crate) fn tokenize(text: &str) -> Result<Vec<Lexeme>, Error> {
    let mut lexer = Lexer { text, pos: 0 };
    let mut lexemes = Vec::new();

    loop {
        let lexeme = lexer.lexeme()?;
        let end = lexeme.token == Token::End;

        lexemes.push(lexeme);
        if end {
            return Ok(lexemes);
        }
    }
}

struct Lexer<'t> {
    text: &'t str,
    pos: usize,
}

impl Lexer<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.pos..].chars().next()
    }

    fn peek_second(&self) -> Option<char> {
        self.text[self.pos..].chars().nth(1)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn eat_while(&mut self, accept: impl Fn(char) -> bool) -> usize {
        let start = self.pos;
        while self.peek().is_some_and(&accept) {
            self.bump();
        }
        self.pos - start
    }

    fn lexeme(&mut self) -> Result<Lexeme, Error> {
        self.eat_while(char::is_whitespace);
        let start = self.pos;

        let token = match self.peek() {
            None => Token::End,
            Some(c) if c.is_ascii_digit() => self.number()?,
            Some('.') if self.peek_second().is_some_and(|c| c.is_ascii_digit()) => self.number()?,
            Some(c) if c == '_' || c.is_alphabetic() => self.word(),
            Some('"') => self.quoted()?,
            Some(c) => self.symbol(c)?,
        };

        Ok(Lexeme {
            token,
            span: start..self.pos,
        })
    }

    fn number(&mut self) -> Result<Token, Error> {
        let start = self.pos;
        let mut integral = true;

        self.eat_while(|c| c.is_ascii_digit());
        if self.peek() == Some('.') {
            integral = false;
            self.bump();
            self.eat_while(|c| c.is_ascii_digit());
        }

        if matches!(self.peek(), Some('e' | 'E')) {
            integral = false;
            self.bump();
            if matches!(self.peek(), Some('+' | '-')) {
                self.bump();
            }
            if self.eat_while(|c| c.is_ascii_digit()) == 0 {
                return Err(Error::new(ErrorKind::InvalidNumber, start..self.pos));
            }
        }

        let text = &self.text[start..self.pos];
        if integral {
            let integer = text.parse::<i128>().ok();
            let value = integer.map_or(f64::NAN, |i| i as f64);
            return Ok(Token::Number { value, integer });
        }

        let value = text
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| Error::new(ErrorKind::InvalidNumber, start..self.pos))?;

        Ok(Token::Number {
            value,
            integer: None,
        })
    }

    fn word(&mut self) -> Token {
        let start = self.pos;
        self.eat_while(|c| c == '_' || c.is_alphanumeric());
        let word = &self.text[start..self.pos];

        match word.to_ascii_lowercase().as_str() {
            "and" => Token::And,
            "or" => Token::Or,
            "not" => Token::Not,
            _ => Token::Name(word.to_owned()),
        }
    }

    fn quoted(&mut self) -> Result<Token, Error> {
        let start = self.pos;
        let mut name = String::new();
        self.bump();

        loop {
            match self.bump() {
                None => return Err(Error::new(ErrorKind::UnclosedQuote, start..self.pos)),
                Some('"') if self.peek() == Some('"') => {
                    self.bump();
                    name.push('"');
                }
                Some('"') => break,
                Some(c) => name.push(c),
            }
        }

        if name.is_empty() {
            return Err(Error::new(ErrorKind::EmptyName, start..self.pos));
        }
        Ok(Token::Quoted(name))
    }

    fn symbol(&mut self, c: char) -> Result<Token, Error> {
        let start = self.pos;
        self.bump();
        let next = self.peek();

        let (token, pair) = match (c, next) {
            ('<', Some('=')) => (Token::LessEqual, true),
            ('<', Some('>')) => (Token::NotEqual, true),
            ('>', Some('=')) => (Token::GreaterEqual, true),
            ('=', Some('=')) => (Token::Equal, true),
            ('!', Some('=')) => (Token::NotEqual, true),
            ('&', Some('&')) => (Token::And, true),
            ('|', Some('|')) => (Token::Or, true),
            ('<', _) => (Token::Less, false),
            ('>', _) => (Token::Greater, false),
            ('=', _) => (Token::Equal, false),
            ('!', _) => (Token::Not, false),
            ('(', _) => (Token::Open, false),
            (')', _) => (Token::Close, false),
            (',', _) => (Token::Comma, false),
            ('+', _) => (Token::Plus, false),
            ('-', _) => (Token::Minus, false),
            ('*', _) => (Token::Star, false),
            ('/', _) => (Token::Slash, false),
            ('%', _) => (Token::Percent, false),
            ('^', _) => (Token::Caret, false),
            _ => {
                return Err(Error::new(
                    ErrorKind::UnexpectedCharacter(c),
                    start..self.pos,
                ));
            }
        };

        if pair {
            self.bump();
        }
        Ok(token)
    }
}
