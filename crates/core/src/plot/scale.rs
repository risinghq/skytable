use rayon::prelude::*;

const PADDING: f64 = 0.03;
const TAIL: f64 = 0.001;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    pub start: f64,
    pub end: f64,
}

impl Scale {
    pub fn new(start: f64, end: f64) -> Self {
        Self { start, end }
    }

    pub fn fit(values: &[f64]) -> Self {
        match range(values) {
            Some((low, high)) => Self::padded(low, high),
            None => Self::new(0.0, 1.0),
        }
    }

    pub fn fit_central(values: &[f64]) -> Self {
        match central(values) {
            Some((low, high)) => Self::padded(low, high),
            None => Self::new(0.0, 1.0),
        }
    }

    pub fn bounded_by(self, low: f64, high: f64) -> Self {
        if self.start <= self.end {
            Self::new(low, high)
        } else {
            Self::new(high, low)
        }
    }

    pub fn between(self, from: f64, to: f64) -> Self {
        Self::new(self.value(from.min(to)), self.value(from.max(to)))
    }

    fn padded(low: f64, high: f64) -> Self {
        if low == high {
            return Self::new(low - 0.5, high + 0.5);
        }

        let direct = Self::new(low - (high - low) * PADDING, high + (high - low) * PADDING);

        if direct.is_finite() {
            return direct;
        }

        let pad = (high / 2.0 - low / 2.0) * PADDING;
        Self::new(bounded(low / 2.0 - pad), bounded(high / 2.0 + pad))
    }

    pub fn reversed(self) -> Self {
        Self::new(self.end, self.start)
    }

    pub fn fraction(self, value: f64) -> f64 {
        let part = value - self.start;
        let whole = self.end - self.start;

        if part.is_finite() && whole.is_finite() {
            return part / whole;
        }

        (value / 2.0 - self.start / 2.0) / self.half()
    }

    pub fn value(self, fraction: f64) -> f64 {
        let direct = self.start + fraction * (self.end - self.start);

        if direct.is_finite() {
            return direct;
        }

        bounded(self.start / 2.0 + fraction * self.half())
    }

    fn half(self) -> f64 {
        self.end / 2.0 - self.start / 2.0
    }

    fn is_finite(self) -> bool {
        self.start.is_finite() && self.end.is_finite()
    }

    pub fn low(self) -> f64 {
        self.start.min(self.end)
    }

    pub fn high(self) -> f64 {
        self.start.max(self.end)
    }

    pub fn zoomed(self, anchor: f64, factor: f64) -> Self {
        let at = self.value(anchor);
        let direct = Self::new(
            at + (self.start - at) / factor,
            at + (self.end - at) / factor,
        );

        if direct.is_finite() {
            return direct;
        }

        let at = at / 2.0;

        Self::new(
            bounded(at + (self.start / 2.0 - at) / factor),
            bounded(at + (self.end / 2.0 - at) / factor),
        )
    }

    pub fn panned(self, fraction: f64) -> Self {
        let shift = fraction * (self.end - self.start);
        let direct = Self::new(self.start - shift, self.end - shift);

        if direct.is_finite() {
            return direct;
        }

        let shift = fraction * self.half();

        Self::new(
            bounded(self.start / 2.0 - shift),
            bounded(self.end / 2.0 - shift),
        )
    }
}

fn bounded(half: f64) -> f64 {
    (half * 2.0).clamp(f64::MIN, f64::MAX)
}

pub(crate) fn range(values: &[f64]) -> Option<(f64, f64)> {
    let (low, high) = values
        .par_iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(
            || (f64::INFINITY, f64::NEG_INFINITY),
            |(low, high), v| (low.min(v), high.max(v)),
        )
        .reduce(
            || (f64::INFINITY, f64::NEG_INFINITY),
            |a, b| (a.0.min(b.0), a.1.max(b.1)),
        );

    (low <= high).then_some((low, high))
}

fn central(values: &[f64]) -> Option<(f64, f64)> {
    let mut finite: Vec<f64> = values
        .par_iter()
        .copied()
        .filter(|v| v.is_finite())
        .collect();
    let last = finite.len().checked_sub(1)?;

    let low_rank = (TAIL * last as f64).floor() as usize;
    let high_rank = ((1.0 - TAIL) * last as f64).ceil() as usize;

    let (_, &mut low, above) = finite.select_nth_unstable_by(low_rank, f64::total_cmp);
    let high = if high_rank == low_rank {
        low
    } else {
        *above
            .select_nth_unstable_by(high_rank - low_rank - 1, f64::total_cmp)
            .1
    };

    Some((low, high))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub x: Scale,
    pub y: Scale,
}

impl View {
    pub fn zoomed(self, anchor: (f64, f64), factor: f64) -> Self {
        Self {
            x: self.x.zoomed(anchor.0, factor),
            y: self.y.zoomed(anchor.1, factor),
        }
    }

    pub fn panned(self, by: (f64, f64)) -> Self {
        Self {
            x: self.x.panned(by.0),
            y: self.y.panned(by.1),
        }
    }
}
