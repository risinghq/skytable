const ITERATIONS: usize = 200;
const TOLERANCE: f64 = 1e-12;
const START_DAMPING: f64 = 1e-3;
const MAX_DAMPING: f64 = 1e12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gaussian {
    pub peak: f64,
    pub mean: f64,
    pub sigma: f64,
}

impl Gaussian {
    pub fn at(self, x: f64) -> f64 {
        let z = (x - self.mean) / self.sigma;

        self.peak * (-0.5 * z * z).exp()
    }

    pub fn fit(centres: &[f64], counts: &[f64]) -> Option<Self> {
        let filled = counts.iter().filter(|&&count| count > 0.0).count();
        if filled < 3 || centres.len() != counts.len() {
            return None;
        }

        let start = moments(centres, counts)?;
        let shift = start.mean;
        let stretch = start.sigma;
        let points: Vec<(f64, f64)> = centres
            .iter()
            .zip(counts)
            .map(|(&x, &count)| ((x - shift) / stretch, count))
            .collect();

        let unit = least_squares(
            &points,
            Self {
                peak: start.peak,
                mean: 0.0,
                sigma: 1.0,
            },
        );
        let fitted = Self {
            peak: unit.peak,
            mean: shift + unit.mean * stretch,
            sigma: unit.sigma.abs() * stretch,
        };

        let (low, high) = (
            centres[0].min(centres[centres.len() - 1]),
            centres[0].max(centres[centres.len() - 1]),
        );
        let sound = [fitted.peak, fitted.mean, fitted.sigma]
            .iter()
            .all(|value| value.is_finite())
            && fitted.peak > 0.0
            && fitted.sigma > 0.0
            && (low..=high).contains(&fitted.mean);

        sound.then_some(fitted)
    }
}

fn moments(centres: &[f64], counts: &[f64]) -> Option<Gaussian> {
    let total: f64 = counts.iter().sum();
    let mean = centres.iter().zip(counts).map(|(x, c)| x * c).sum::<f64>() / total;
    let variance = centres
        .iter()
        .zip(counts)
        .map(|(x, c)| c * (x - mean).powi(2))
        .sum::<f64>()
        / total;
    let peak = counts.iter().copied().fold(0.0, f64::max);
    let sigma = variance.sqrt();

    (sigma.is_finite() && sigma > 0.0 && mean.is_finite()).then_some(Gaussian { peak, mean, sigma })
}

fn least_squares(points: &[(f64, f64)], start: Gaussian) -> Gaussian {
    let mut best = start;
    let mut error = squared_error(points, best);
    let mut damping = START_DAMPING;

    for _ in 0..ITERATIONS {
        let (normal, gradient) = normal_equations(points, best);
        let mut improved = false;

        while damping < MAX_DAMPING {
            let mut damped = normal;
            for i in 0..3 {
                damped[i][i] += damping * normal[i][i].max(f64::MIN_POSITIVE);
            }

            let Some(step) = solve(damped, gradient) else {
                damping *= 10.0;
                continue;
            };
            let trial = Gaussian {
                peak: best.peak + step[0],
                mean: best.mean + step[1],
                sigma: best.sigma + step[2],
            };
            let trial_error = squared_error(points, trial);

            if trial_error.is_finite() && trial_error < error {
                let gain = (error - trial_error) / error.max(f64::MIN_POSITIVE);
                best = trial;
                error = trial_error;
                damping = (damping / 10.0).max(f64::MIN_POSITIVE);
                improved = gain > TOLERANCE;
                break;
            }

            damping *= 10.0;
        }

        if !improved {
            break;
        }
    }

    best
}

fn squared_error(points: &[(f64, f64)], curve: Gaussian) -> f64 {
    points
        .iter()
        .map(|&(x, count)| (count - curve.at(x)).powi(2))
        .sum()
}

fn normal_equations(points: &[(f64, f64)], curve: Gaussian) -> ([[f64; 3]; 3], [f64; 3]) {
    let mut normal = [[0.0; 3]; 3];
    let mut gradient = [0.0; 3];

    for &(x, count) in points {
        let z = (x - curve.mean) / curve.sigma;
        let shape = (-0.5 * z * z).exp();
        let height = curve.peak * shape;
        let slopes = [
            shape,
            height * z / curve.sigma,
            height * z * z / curve.sigma,
        ];
        let residual = count - height;

        for i in 0..3 {
            gradient[i] += slopes[i] * residual;
            for j in 0..3 {
                normal[i][j] += slopes[i] * slopes[j];
            }
        }
    }

    (normal, gradient)
}

fn solve(mut matrix: [[f64; 3]; 3], mut vector: [f64; 3]) -> Option<[f64; 3]> {
    for column in 0..3 {
        let pivot = (column..3)
            .max_by(|&a, &b| matrix[a][column].abs().total_cmp(&matrix[b][column].abs()))?;
        if matrix[pivot][column].abs() < f64::MIN_POSITIVE {
            return None;
        }
        matrix.swap(column, pivot);
        vector.swap(column, pivot);

        for row in column + 1..3 {
            let factor = matrix[row][column] / matrix[column][column];
            for k in column..3 {
                matrix[row][k] -= factor * matrix[column][k];
            }
            vector[row] -= factor * vector[column];
        }
    }

    let mut solution = [0.0; 3];
    for row in (0..3).rev() {
        let known: f64 = (row + 1..3).map(|k| matrix[row][k] * solution[k]).sum();
        solution[row] = (vector[row] - known) / matrix[row][row];
    }

    solution
        .iter()
        .all(|value| value.is_finite())
        .then_some(solution)
}
