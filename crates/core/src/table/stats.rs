#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    pub count: usize,
    pub missing: usize,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub median: f64,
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
    kept: Vec<f64>,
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

        self.kept.push(value);
    }

    fn finish(mut self) -> Stats {
        let empty = self.count == 0;
        let std_dev = if self.count > 1 {
            (self.squares / (self.count - 1) as f64).sqrt()
        } else {
            f64::NAN
        };
        let median = median(&mut self.kept);

        Stats {
            count: self.count,
            missing: self.missing,
            min: if empty { f64::NAN } else { self.min },
            max: if empty { f64::NAN } else { self.max },
            mean: if empty { f64::NAN } else { self.mean },
            median,
            std_dev,
        }
    }
}

fn median(values: &mut [f64]) -> f64 {
    let n = values.len();
    if n == 0 {
        return f64::NAN;
    }

    let (below, middle, _) = values.select_nth_unstable_by(n / 2, f64::total_cmp);
    let middle = *middle;

    if n % 2 == 1 {
        return middle;
    }

    let lower = below.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    lower + (middle - lower) / 2.0
}

fn chosen(mask: Option<&[bool]>, row: usize) -> bool {
    mask.is_none_or(|mask| mask.get(row).copied().unwrap_or(false))
}

impl Stats {
    pub fn of_reals(values: &[f64], mask: Option<&[bool]>) -> Self {
        let mut running = Running::new();

        for (row, &value) in values.iter().enumerate() {
            if !chosen(mask, row) {
                continue;
            }

            if value.is_finite() {
                running.push(value);
            } else {
                running.missing += 1;
            }
        }

        running.finish()
    }

    pub fn of_integers<T: Integer>(values: &[T], null: Option<T>, mask: Option<&[bool]>) -> Self {
        let mut running = Running::new();

        for (row, &value) in values.iter().enumerate() {
            if !chosen(mask, row) {
                continue;
            }

            if Some(value) == null {
                running.missing += 1;
            } else {
                running.push(value.to_f64());
            }
        }

        running.finish()
    }
}

pub trait Integer: Copy + PartialEq + Send + Sync {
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
