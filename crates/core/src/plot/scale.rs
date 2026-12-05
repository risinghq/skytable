use crate::table::Stats;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    pub start: f64,
    pub end: f64,
}

impl Scale {
    pub fn new(start: f64, end: f64) -> Self {
        Self { start, end }
    }

    pub fn fit(stats: &Stats) -> Self {
        if stats.count == 0 {
            return Self::new(0.0, 1.0);
        }

        if stats.min == stats.max {
            return Self::new(stats.min - 0.5, stats.max + 0.5);
        }

        let pad = (stats.max - stats.min) * 0.03;
        Self::new(stats.min - pad, stats.max + pad)
    }

    pub fn reversed(self) -> Self {
        Self::new(self.end, self.start)
    }

    pub fn fraction(self, value: f64) -> f64 {
        (value - self.start) / (self.end - self.start)
    }

    pub fn value(self, fraction: f64) -> f64 {
        self.start + fraction * (self.end - self.start)
    }

    pub fn low(self) -> f64 {
        self.start.min(self.end)
    }

    pub fn high(self) -> f64 {
        self.start.max(self.end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub x: Scale,
    pub y: Scale,
}
