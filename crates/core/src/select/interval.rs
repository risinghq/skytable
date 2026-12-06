use rayon::prelude::*;

use super::Selection;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    low: f64,
    high: f64,
}

impl Interval {
    pub fn new(from: f64, to: f64) -> Option<Self> {
        if !(from.is_finite() && to.is_finite()) || from == to {
            return None;
        }

        Some(Self {
            low: from.min(to),
            high: from.max(to),
        })
    }

    pub fn contains(&self, value: f64) -> bool {
        value >= self.low && value <= self.high
    }

    pub fn select(&self, values: &[f64]) -> Selection {
        Selection::from_mask(values.par_iter().map(|&v| self.contains(v)).collect())
    }
}
