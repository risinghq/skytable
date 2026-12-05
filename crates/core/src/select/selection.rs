#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Selection {
    mask: Vec<bool>,
    count: usize,
}

impl Selection {
    pub fn from_mask(mask: Vec<bool>) -> Self {
        let count = mask.iter().filter(|&&m| m).count();

        Self { mask, count }
    }

    pub fn mask(&self) -> &[bool] {
        &self.mask
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}
