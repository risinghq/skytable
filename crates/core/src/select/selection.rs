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

    pub fn from_rows(len: usize, rows: impl IntoIterator<Item = usize>) -> Self {
        let mut mask = vec![false; len];

        for row in rows {
            if let Some(chosen) = mask.get_mut(row) {
                *chosen = true;
            }
        }

        Self::from_mask(mask)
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

    pub fn contains(&self, row: usize) -> bool {
        self.mask.get(row).copied().unwrap_or(false)
    }

    pub fn rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.mask
            .iter()
            .enumerate()
            .filter_map(|(row, &chosen)| chosen.then_some(row))
    }

    pub fn toggled(&self, len: usize, row: usize) -> Self {
        let mut mask = self.mask.clone();
        mask.resize(len, false);

        if let Some(chosen) = mask.get_mut(row) {
            *chosen = !*chosen;
        }

        Self::from_mask(mask)
    }

    pub fn intersection(&self, other: &Selection) -> Self {
        let mask = self
            .mask
            .iter()
            .zip(&other.mask)
            .map(|(&mine, &theirs)| mine && theirs)
            .collect();

        Self::from_mask(mask)
    }
}
