#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    pub count: usize,
    pub missing: usize,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub std_dev: f64,
}

#[derive(Default)]
struct Running {
    count: usize,
    missing: usize,
    min: f64,
    max: f64,
    mean: f64,
    squares: f64,
}

impl Running {
    fn new() -> Self {
        Self {
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
            ..Self::default()
        }
    }

    fn push(&mut self, value: f64) {
        self.count += 1;
        self.min = self.min.min(value);
        self.max = self.max.max(value);

        let delta = value - self.mean;
        self.mean += delta / self.count as f64;
        self.squares += delta * (value - self.mean);
    }

    fn finish(self) -> Stats {
        let empty = self.count == 0;
        let std_dev = if self.count > 1 {
            (self.squares / (self.count - 1) as f64).sqrt()
        } else {
            f64::NAN
        };

        Stats {
            count: self.count,
            missing: self.missing,
            min: if empty { f64::NAN } else { self.min },
            max: if empty { f64::NAN } else { self.max },
            mean: if empty { f64::NAN } else { self.mean },
            std_dev,
        }
    }
}

impl Stats {
    pub fn of_reals(values: &[f64]) -> Self {
        let mut running = Running::new();

        for &value in values {
            if value.is_finite() {
                running.push(value);
            } else {
                running.missing += 1;
            }
        }

        running.finish()
    }

    pub fn of_integers<T: Integer>(values: &[T], null: Option<T>) -> Self {
        let mut running = Running::new();

        for &value in values {
            if Some(value) == null {
                running.missing += 1;
            } else {
                running.push(value.to_f64());
            }
        }

        running.finish()
    }
}

pub trait Integer: Copy + PartialEq {
    fn to_f64(self) -> f64;
}

impl Integer for i64 {
    fn to_f64(self) -> f64 {
        self as f64
    }
}

impl Integer for u64 {
    fn to_f64(self) -> f64 {
        self as f64
    }
}
