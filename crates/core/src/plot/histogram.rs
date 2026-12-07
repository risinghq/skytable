use rayon::prelude::*;

use super::{Gaussian, Scale};
use crate::select::Selection;

const CHUNK: usize = 1 << 15;

#[derive(Debug, Clone, PartialEq)]
pub struct Histogram {
    low: f64,
    high: f64,
    all: Vec<u32>,
    selected: Vec<Vec<u32>>,
    missing: usize,
    missing_selected: Vec<usize>,
}

struct Tally {
    all: Vec<u32>,
    selected: Vec<Vec<u32>>,
    missing: usize,
    missing_selected: Vec<usize>,
}

impl Tally {
    fn new(bins: usize, layers: usize) -> Self {
        Self {
            all: vec![0; bins],
            selected: vec![vec![0; bins]; layers],
            missing: 0,
            missing_selected: vec![0; layers],
        }
    }

    fn merge(mut self, other: Tally) -> Self {
        add(&mut self.all, &other.all);
        for (sums, counts) in self.selected.iter_mut().zip(&other.selected) {
            add(sums, counts);
        }

        self.missing += other.missing;
        add(&mut self.missing_selected, &other.missing_selected);
        self
    }
}

fn add<T: Copy + std::ops::AddAssign>(sums: &mut [T], counts: &[T]) {
    for (sum, &count) in sums.iter_mut().zip(counts) {
        *sum += count;
    }
}

impl Histogram {
    pub fn new(values: &[f64], from: f64, to: f64, bins: usize, selections: &[&Selection]) -> Self {
        let bins = bins.max(1);
        let layers = selections.len();
        let (low, high) = (from.min(to), from.max(to));
        let span = Scale::new(low, high);
        let counted = low < high && low.is_finite() && high.is_finite();

        let tally = values
            .par_chunks(CHUNK)
            .enumerate()
            .map(|(chunk, values)| {
                let first = chunk * CHUNK;
                let mut tally = Tally::new(bins, layers);

                for (offset, &value) in values.iter().enumerate() {
                    let row = first + offset;

                    if !value.is_finite() {
                        tally.missing += 1;
                        for (layer, selection) in selections.iter().enumerate() {
                            tally.missing_selected[layer] += usize::from(selection.contains(row));
                        }
                        continue;
                    }

                    if !counted || value < low || value > high {
                        continue;
                    }

                    let bin = ((span.fraction(value) * bins as f64) as usize).min(bins - 1);
                    tally.all[bin] += 1;
                    for (layer, selection) in selections.iter().enumerate() {
                        tally.selected[layer][bin] += u32::from(selection.contains(row));
                    }
                }

                tally
            })
            .reduce(|| Tally::new(bins, layers), Tally::merge);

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

    pub fn layers(&self) -> usize {
        self.selected.len()
    }

    pub fn selected(&self, layer: usize) -> &[u32] {
        &self.selected[layer]
    }

    pub fn missing(&self) -> usize {
        self.missing
    }

    pub fn missing_selected(&self, layer: usize) -> usize {
        self.missing_selected[layer]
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
