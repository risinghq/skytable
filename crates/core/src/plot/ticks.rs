#[derive(Debug, Clone, PartialEq)]
pub struct Ticks {
    pub values: Vec<f64>,
    pub step: f64,
}

impl Ticks {
    pub fn label(&self, value: f64) -> String {
        let decimals = (-self.step.log10().floor()).max(0.0) as usize;
        let text = format!("{value:.decimals$}");

        if text
            .trim_start_matches('-')
            .chars()
            .all(|c| c == '0' || c == '.')
        {
            text.trim_start_matches('-').to_string()
        } else {
            text
        }
    }
}

pub fn ticks(low: f64, high: f64, target: usize) -> Ticks {
    let span = high - low;

    if !(span.is_finite() && span > 0.0) || target == 0 {
        return Ticks {
            values: Vec::new(),
            step: 1.0,
        };
    }

    let raw = span / target as f64;
    let magnitude = 10f64.powf(raw.log10().floor());
    let step = [(1.5, 1.0), (3.0, 2.0), (7.0, 5.0)]
        .into_iter()
        .find(|&(limit, _)| raw / magnitude < limit)
        .map_or(10.0, |(_, multiple)| multiple)
        * magnitude;

    let first = (low / step).ceil() as i64;
    let last = (high / step).floor() as i64;
    let values = (first..=last).map(|i| i as f64 * step).collect();

    Ticks { values, step }
}

#[cfg(test)]
mod tests {
    use super::ticks;

    #[test]
    fn picks_round_steps() {
        let cases = [
            (
                "unit range",
                0.0,
                1.0,
                5,
                vec!["0.0", "0.2", "0.4", "0.6", "0.8", "1.0"],
            ),
            ("magnitudes", 3.2, 21.4, 5, vec!["5", "10", "15", "20"]),
            ("negative", -0.7, 0.7, 4, vec!["-0.5", "0.0", "0.5"]),
            (
                "degrees",
                51.1,
                62.4,
                5,
                vec!["52", "54", "56", "58", "60", "62"],
            ),
            ("empty span", 1.0, 1.0, 5, vec![]),
        ];

        for (name, low, high, target, want) in cases {
            let ticks = ticks(low, high, target);
            let labels: Vec<String> = ticks.values.iter().map(|&v| ticks.label(v)).collect();

            assert_eq!(labels, want, "{name}");
        }
    }
}
