use super::ticks;

const HEADROOM: f64 = 1.05;
const LOG_HEADROOM: f64 = 1.5;
const LOG_FLOOR: f64 = 0.5;
const LOG_STEPS: [f64; 3] = [1.0, 2.0, 5.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Counts {
    log: bool,
    top: f64,
    unit: f64,
    whole: bool,
}

impl Counts {
    pub fn new(tallest: u32, log: bool) -> Self {
        Self::scaled(f64::from(tallest.max(1)), 1.0, log, true)
    }

    pub fn normalised(smallest: f64, log: bool) -> Self {
        let unit = if smallest > 0.0 && smallest < 1.0 {
            smallest
        } else {
            1.0
        };

        Self::scaled(1.0, unit, log, false)
    }

    fn scaled(tallest: f64, unit: f64, log: bool, whole: bool) -> Self {
        let top = tallest * if log { LOG_HEADROOM } else { HEADROOM };

        Self {
            log,
            top,
            unit,
            whole,
        }
    }

    pub fn with_room(self, room: f64) -> Self {
        let kept = 1.0 - room.clamp(0.0, 0.9);
        let top = if self.log {
            let floor = self.unit * LOG_FLOOR;
            floor * ((self.top / floor).ln() / kept).exp()
        } else {
            self.top / kept
        };

        Self { top, ..self }
    }

    pub fn height(self, count: f64) -> f64 {
        if !self.log {
            return count / self.top;
        }

        if count < self.unit {
            return 0.0;
        }

        let floor = self.unit * LOG_FLOOR;
        (count / floor).ln() / (self.top / floor).ln()
    }

    pub fn ticks(self, target: usize) -> Vec<f64> {
        if !self.log {
            let values = ticks(0.0, self.top, target).values.into_iter();

            if !self.whole {
                return values.collect();
            }

            return values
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
        let first = self.unit.log10().floor() as i32;

        for power in first.. {
            let decade = if power < 0 {
                1.0 / 10f64.powi(-power)
            } else {
                10f64.powi(power)
            };
            if decade > self.top {
                break;
            }

            values.extend(
                steps
                    .iter()
                    .map(|step| step * decade)
                    .filter(|&value| value >= self.unit * (1.0 - 1e-9) && value <= self.top),
            );
        }

        values
    }
}
