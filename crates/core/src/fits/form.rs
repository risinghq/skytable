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
