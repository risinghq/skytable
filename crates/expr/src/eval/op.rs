use super::truth::Truth;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unary {
    Negate,
    Abs,
    Sqrt,
    Exp,
    Ln,
    Log10,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Floor,
    Ceil,
    Round,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Power,
    Atan2,
    Hypot,
    Min,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Comparison {
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Operand<'s> {
    Scalar(f64),
    Slice(&'s [f64]),
}

pub(crate) fn defined(x: f64) -> f64 {
    if x.is_finite() { x + 0.0 } else { f64::NAN }
}

fn map(values: &mut [f64], f: impl Fn(f64) -> f64) {
    for v in values {
        *v = defined(f(*v));
    }
}

fn zip(values: &mut [f64], rhs: Operand, f: impl Fn(f64, f64) -> f64) {
    match rhs {
        Operand::Scalar(b) => {
            for a in values {
                *a = defined(f(*a, b));
            }
        }
        Operand::Slice(bs) => {
            for (a, &b) in values.iter_mut().zip(bs) {
                *a = defined(f(*a, b));
            }
        }
    }
}

fn strict(f: impl Fn(f64, f64) -> f64) -> impl Fn(f64, f64) -> f64 {
    move |a, b| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else {
            f(a, b)
        }
    }
}

fn sin_cos(degrees: f64) -> (f64, f64) {
    let turn = degrees % 360.0;
    let quadrant = (turn / 90.0).round();
    let (sin, cos) = (turn - 90.0 * quadrant).to_radians().sin_cos();

    match quadrant as i64 & 3 {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    }
}

fn remainder(a: f64, b: f64) -> f64 {
    let r = a.rem_euclid(b);

    if r == b.abs() { 0.0 } else { r }
}

impl Unary {
    pub(crate) fn apply(self, values: &mut [f64]) {
        match self {
            Unary::Negate => map(values, |x| -x),
            Unary::Abs => map(values, f64::abs),
            Unary::Sqrt => map(values, f64::sqrt),
            Unary::Exp => map(values, f64::exp),
            Unary::Ln => map(values, f64::ln),
            Unary::Log10 => map(values, f64::log10),
            Unary::Sin => map(values, |x| sin_cos(x).0),
            Unary::Cos => map(values, |x| sin_cos(x).1),
            Unary::Tan => map(values, |x| {
                let (sin, cos) = sin_cos(x);
                sin / cos
            }),
            Unary::Asin => map(values, |x| x.asin().to_degrees()),
            Unary::Acos => map(values, |x| x.acos().to_degrees()),
            Unary::Atan => map(values, |x| x.atan().to_degrees()),
            Unary::Floor => map(values, f64::floor),
            Unary::Ceil => map(values, f64::ceil),
            Unary::Round => map(values, f64::round),
        }
    }
}

impl Binary {
    pub(crate) fn apply(self, values: &mut [f64], rhs: Operand) {
        match self {
            Binary::Add => zip(values, rhs, |a, b| a + b),
            Binary::Subtract => zip(values, rhs, |a, b| a - b),
            Binary::Multiply => zip(values, rhs, |a, b| a * b),
            Binary::Divide => zip(values, rhs, |a, b| a / b),
            Binary::Remainder => zip(values, rhs, remainder),
            Binary::Power => zip(values, rhs, strict(f64::powf)),
            Binary::Atan2 => zip(values, rhs, |y, x| y.atan2(x).to_degrees()),
            Binary::Hypot => zip(values, rhs, f64::hypot),
            Binary::Min => zip(values, rhs, strict(f64::min)),
            Binary::Max => zip(values, rhs, strict(f64::max)),
        }
    }
}

impl Comparison {
    pub(crate) fn holds<T: PartialOrd>(self, a: T, b: T) -> bool {
        match self {
            Comparison::Less => a < b,
            Comparison::LessEqual => a <= b,
            Comparison::Greater => a > b,
            Comparison::GreaterEqual => a >= b,
            Comparison::Equal => a == b,
            Comparison::NotEqual => a != b,
        }
    }

    pub(crate) fn apply(self, truths: &mut [Truth], lhs: &[f64], rhs: Operand) {
        match self {
            Comparison::Less => compare(truths, lhs, rhs, |a, b| Comparison::Less.holds(a, b)),
            Comparison::LessEqual => {
                compare(truths, lhs, rhs, |a, b| Comparison::LessEqual.holds(a, b))
            }
            Comparison::Greater => {
                compare(truths, lhs, rhs, |a, b| Comparison::Greater.holds(a, b))
            }
            Comparison::GreaterEqual => compare(truths, lhs, rhs, |a, b| {
                Comparison::GreaterEqual.holds(a, b)
            }),
            Comparison::Equal => compare(truths, lhs, rhs, |a, b| Comparison::Equal.holds(a, b)),
            Comparison::NotEqual => {
                compare(truths, lhs, rhs, |a, b| Comparison::NotEqual.holds(a, b))
            }
        }
    }
}

fn compare(truths: &mut [Truth], lhs: &[f64], rhs: Operand, holds: impl Fn(f64, f64) -> bool) {
    let truth = |a: f64, b: f64| {
        if a.is_nan() || b.is_nan() {
            Truth::UNKNOWN
        } else {
            Truth::from(holds(a, b))
        }
    };

    match rhs {
        Operand::Scalar(b) => {
            for (t, &a) in truths.iter_mut().zip(lhs) {
                *t = truth(a, b);
            }
        }
        Operand::Slice(bs) => {
            for ((t, &a), &b) in truths.iter_mut().zip(lhs).zip(bs) {
                *t = truth(a, b);
            }
        }
    }
}
