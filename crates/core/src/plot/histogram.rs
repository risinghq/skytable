use rayon::prelude::*;

use super::{Gaussian, Scale};
use crate::select::Selection;

const CHUNK: usize = 1 << 15;

#[derive(Debug, Clone, PartialEq)]
pub struct Histogram {
    low: f64,
    high: f64,
    all: Vec<u32>,
    selected: Vec<u32>,
    missing: usize,
    missing_selected: usize,
}

struct Tally {
    all: Vec<u32>,
    selected: Vec<u32>,
    missing: usize,
    missing_selected: usize,
}

impl Tally {
    fn new(bins: usize) -> Self {
        Self {
            all: vec![0; bins],
            selected: vec![0; bins],
            missing: 0,
            missing_selected: 0,
        }
    }

    fn merge(mut self, other: Tally) -> Self {
        for (sum, count) in self.all.iter_mut().zip(other.all) {
            *sum += count;
        }
        for (sum, count) in self.selected.iter_mut().zip(other.selected) {
            *sum += count;
        }

        self.missing += other.missing;
        self.missing_selected += other.missing_selected;
        self
    }
}

impl Histogram {
    pub fn new(values: &[f64], from: f64, to: f64, bins: usize, selection: &Selection) -> Self {
        let bins = bins.max(1);
        let (low, high) = (from.min(to), from.max(to));
        let span = Scale::new(low, high);
        let counted = low < high && low.is_finite() && high.is_finite();
        let mask = selection.mask();

        let tally = values
            .par_chunks(CHUNK)
            .enumerate()
            .map(|(chunk, values)| {
                let first = chunk * CHUNK;
                let mut tally = Tally::new(bins);

                for (offset, &value) in values.iter().enumerate() {
                    let chosen = mask.get(first + offset).copied().unwrap_or(false);

                    if !value.is_finite() {
                        tally.missing += 1;
                        tally.missing_selected += usize::from(chosen);
                        continue;
                    }

                    if !counted || value < low || value > high {
                        continue;
                    }

                    let bin = ((span.fraction(value) * bins as f64) as usize).min(bins - 1);
                    tally.all[bin] += 1;
                    tally.selected[bin] += u32::from(chosen);
                }

                tally
            })
            .reduce(|| Tally::new(bins), Tally::merge);

        Self {
            low,
            high,
            all: tally.all,
            selected: tally.selected,
            missing: tally.missing,
            missing_selected: tally.missing_selected,
        }
    }

    pub fn bins(&self) -> usize {
        self.all.len()
    }

    pub fn edge(&self, index: usize) -> f64 {
        Scale::new(self.low, self.high).value(index as f64 / self.bins() as f64)
    }

    pub fn all(&self) -> &[u32] {
        &self.all
    }

    pub fn selected(&self) -> &[u32] {
        &self.selected
    }

    pub fn missing(&self) -> usize {
        self.missing
    }

    pub fn missing_selected(&self) -> usize {
        self.missing_selected
    }

    pub fn tallest(&self) -> u32 {
        self.all.iter().copied().max().unwrap_or(0)
    }

    pub fn centre(&self, index: usize) -> f64 {
        Scale::new(self.low, self.high).value((index as f64 + 0.5) / self.bins() as f64)
    }

    pub fn gaussian(&self, counts: &[u32]) -> Option<Gaussian> {
        let centres: Vec<f64> = (0..self.bins()).map(|bin| self.centre(bin)).collect();
        let counts: Vec<f64> = counts.iter().copied().map(f64::from).collect();

        Gaussian::fit(&centres, &counts)
    }
}
