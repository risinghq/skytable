use crate::table::Width;

pub const SIGN_BIT: u64 = 1 << 63;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Form {
    pub repeat: usize,
    pub code: char,
}

impl Form {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let digits = text.find(|c: char| !c.is_ascii_digit())?;

        let repeat = match &text[..digits] {
            "" => 1,
            count => count.parse().ok()?,
        };

        let code = text[digits..].chars().next()?.to_ascii_uppercase();

        Some(Self { repeat, code })
    }

    pub fn is_integer(self) -> bool {
        matches!(self.code, 'B' | 'I' | 'J' | 'K')
    }

    pub fn is_real(self) -> bool {
        matches!(self.code, 'E' | 'D')
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stored {
    pub code: char,
    pub zero: i64,
    pub bytes: usize,
}

const WIDTHS: [(Width, Stored); 7] = [
    (Width::U8, stored('B', 0, 1)),
    (Width::I8, stored('B', -128, 1)),
    (Width::I16, stored('I', 0, 2)),
    (Width::U16, stored('I', 1 << 15, 2)),
    (Width::I32, stored('J', 0, 4)),
    (Width::U32, stored('J', 1 << 31, 4)),
    (Width::I64, stored('K', 0, 8)),
];

const fn stored(code: char, zero: i64, bytes: usize) -> Stored {
    Stored { code, zero, bytes }
}

pub fn width(code: char, zero: i64) -> Width {
    WIDTHS
        .iter()
        .find(|(_, stored)| (stored.code, stored.zero) == (code, zero))
        .map_or(Width::I64, |&(width, _)| width)
}

pub fn storage(width: Width) -> Stored {
    WIDTHS
        .iter()
        .find(|(candidate, _)| *candidate == width)
        .map(|&(_, stored)| stored)
        .expect("every width has a FITS form")
}
