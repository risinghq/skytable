pub const BLOCK: usize = 2880;

const CARD: usize = 80;
const VALUE_START: usize = 10;
const LONGEST_TEXT: usize = CARD - VALUE_START - 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TextProblem {
    #[error("FITS headers hold printable ASCII only")]
    NotAscii,

    #[error("FITS headers hold at most 68 characters per value")]
    TooLong,
}

pub fn check_text(value: &str) -> Result<(), TextProblem> {
    if !value.bytes().all(|byte| (b' '..=b'~').contains(&byte)) {
        return Err(TextProblem::NotAscii);
    }

    if value.len() + value.matches('\'').count() > LONGEST_TEXT {
        return Err(TextProblem::TooLong);
    }

    Ok(())
}

#[derive(Default)]
pub struct Header {
    cards: Vec<u8>,
}

impl Header {
    pub fn card(&mut self, keyword: &str, value: &str) {
        let card = format!("{keyword:<8}= {value}");
        assert!(card.len() <= CARD, "card too long: {card}");

        self.cards
            .extend_from_slice(format!("{card:<CARD$}").as_bytes());
    }

    pub fn logical(&mut self, keyword: &str, value: bool) {
        self.card(keyword, &format!("{:>20}", if value { "T" } else { "F" }));
    }

    pub fn integer(&mut self, keyword: &str, value: impl std::fmt::Display) {
        self.card(keyword, &format!("{value:>20}"));
    }

    pub fn text(&mut self, keyword: &str, value: &str) {
        let quoted = format!("'{:<8}'", value.replace('\'', "''"));
        self.card(keyword, &quoted);
    }

    pub fn finish(mut self, out: &mut Vec<u8>) {
        self.cards
            .extend_from_slice(format!("{:<CARD$}", "END").as_bytes());
        out.extend_from_slice(&self.cards);
        pad(out, b' ');
    }
}

pub fn padding(length: usize) -> usize {
    (BLOCK - length % BLOCK) % BLOCK
}

pub fn pad(out: &mut Vec<u8>, byte: u8) {
    out.resize(out.len() + padding(out.len()), byte);
}
