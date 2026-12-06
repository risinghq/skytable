use super::ticks;

const HEADROOM: f64 = 1.05;
const LOG_HEADROOM: f64 = 1.5;
const LOG_FLOOR: f64 = 0.5;
const LOG_STEPS: [f64; 3] = [1.0, 2.0, 5.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Counts {
    log: bool,
    top: f64,
}

impl Counts {
    pub fn new(tallest: u32, log: bool) -> Self {
        let tallest = f64::from(tallest.max(1));
        let top = tallest * if log { LOG_HEADROOM } else { HEADROOM };

        Self { log, top }
    }

    pub fn height(self, count: f64) -> f64 {
        if !self.log {
            return count / self.top;
        }

        if count < 1.0 {
            return 0.0;
        }

        (count / LOG_FLOOR).ln() / (self.top / LOG_FLOOR).ln()
    }

    pub fn ticks(self, target: usize) -> Vec<f64> {
        if !self.log {
            return ticks(0.0, self.top, target)
                .values
                .into_iter()
                .filter(|value| (value - value.round()).abs() < 1e-9)
                .map(f64::round)
                .collect();
        }

        let decades = self.powers(&[1.0]);
        if decades.len() >= 2 {
            return decades;
        }

        self.powers(&LOG_STEPS)
    }

    fn powers(self, steps: &[f64]) -> Vec<f64> {
        let mut values = Vec::new();
        let mut decade = 1.0;

        while decade <= self.top {
            values.extend(
                steps
                    .iter()
                    .map(|step| step * decade)
                    .filter(|&value| value <= self.top),
            );
            decade *= 10.0;
        }

        values
    }
}
