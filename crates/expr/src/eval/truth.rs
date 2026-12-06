#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Truth(u8);

impl Truth {
    pub(crate) const FALSE: Truth = Truth(0);
    pub(crate) const UNKNOWN: Truth = Truth(1);
    pub(crate) const TRUE: Truth = Truth(2);

    pub(crate) fn not(self) -> Truth {
        Truth(2 - self.0)
    }
}

impl From<bool> for Truth {
    fn from(value: bool) -> Self {
        if value { Truth::TRUE } else { Truth::FALSE }
    }
}
