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

    pub fn union(&self, other: &Selection) -> Self {
        let len = self.mask.len().max(other.mask.len());
        let mask = (0..len)
            .map(|row| self.contains(row) || other.contains(row))
            .collect();

        Self::from_mask(mask)
    }

    pub fn difference(&self, other: &Selection) -> Self {
        let mask = self
            .mask
            .iter()
            .enumerate()
            .map(|(row, &mine)| mine && !other.contains(row))
            .collect();

        Self::from_mask(mask)
    }

    pub fn complement(&self, len: usize) -> Self {
        let mask = (0..len).map(|row| !self.contains(row)).collect();

        Self::from_mask(mask)
    }
}

#[cfg(test)]
mod tests {
    use super::Selection;

    #[test]
    fn combines_selections_as_sets() {
        let a = Selection::from_rows(6, [0, 1, 2]);
        let b = Selection::from_rows(6, [2, 3]);
        let short = Selection::from_rows(3, [1]);
        let none = Selection::default();

        let cases = [
            ("union", a.union(&b), vec![0, 1, 2, 3]),
            ("intersection", a.intersection(&b), vec![2]),
            ("difference", a.difference(&b), vec![0, 1]),
            ("difference the other way", b.difference(&a), vec![3]),
            ("complement", a.complement(6), vec![3, 4, 5]),
            ("complement of nothing", none.complement(3), vec![0, 1, 2]),
            ("union with a shorter mask", short.union(&b), vec![1, 2, 3]),
            ("union with nothing", none.union(&b), vec![2, 3]),
            ("difference from nothing", none.difference(&a), vec![]),
        ];

        for (name, selection, rows) in cases {
            assert_eq!(selection.rows().collect::<Vec<_>>(), rows, "{name}");
            assert_eq!(selection.count(), rows.len(), "{name}: count");
        }
    }
}
