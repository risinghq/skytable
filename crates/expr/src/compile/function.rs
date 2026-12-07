use std::fmt;

use crate::eval::astro::Astro;
use crate::eval::op::{Binary, Unary};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Function {
    Unary(Unary),
    Binary(Binary),
    Astro(Astro),
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signature {
    pub name: &'static str,
    pub parameters: &'static [&'static str],
    pub(crate) function: Function,
}

const X: &[&str] = &["x"];
const X_Y: &[&str] = &["x", "y"];
const SKY: &[&str] = &["ra", "dec"];
const TWO_POINTS: &[&str] = &["ra", "dec", "ra0", "dec0"];
const MOTION: &[&str] = &["ra", "dec", "pmra", "pmdec"];
const SPACE: &[&str] = &["ra", "dec", "parallax", "pmra", "pmdec", "rv"];
const EPOCH: &[&str] = &["ra", "dec", "parallax", "pmra", "pmdec", "rv", "dt"];

static FUNCTIONS: [Signature; 30] = [
    signature("abs", X, Function::Unary(Unary::Abs)),
    signature("sqrt", X, Function::Unary(Unary::Sqrt)),
    signature("exp", X, Function::Unary(Unary::Exp)),
    signature("ln", X, Function::Unary(Unary::Ln)),
    signature("log10", X, Function::Unary(Unary::Log10)),
    signature("sin", X, Function::Unary(Unary::Sin)),
    signature("cos", X, Function::Unary(Unary::Cos)),
    signature("tan", X, Function::Unary(Unary::Tan)),
    signature("asin", X, Function::Unary(Unary::Asin)),
    signature("acos", X, Function::Unary(Unary::Acos)),
    signature("atan", X, Function::Unary(Unary::Atan)),
    signature("floor", X, Function::Unary(Unary::Floor)),
    signature("ceil", X, Function::Unary(Unary::Ceil)),
    signature("round", X, Function::Unary(Unary::Round)),
    signature("pow", X_Y, Function::Binary(Binary::Power)),
    signature("atan2", &["y", "x"], Function::Binary(Binary::Atan2)),
    signature("hypot", X_Y, Function::Binary(Binary::Hypot)),
    signature("min", X_Y, Function::Binary(Binary::Min)),
    signature("max", X_Y, Function::Binary(Binary::Max)),
    signature("missing", X, Function::Missing),
    signature("sep", TWO_POINTS, Function::Astro(Astro::Separation)),
    signature("gal_l", SKY, Function::Astro(Astro::GalacticL)),
    signature("gal_b", SKY, Function::Astro(Astro::GalacticB)),
    signature("pm_l", MOTION, Function::Astro(Astro::MotionL)),
    signature("pm_b", MOTION, Function::Astro(Astro::MotionB)),
    signature("uvw_u", SPACE, Function::Astro(Astro::VelocityU)),
    signature("uvw_v", SPACE, Function::Astro(Astro::VelocityV)),
    signature("uvw_w", SPACE, Function::Astro(Astro::VelocityW)),
    signature("epoch_ra", EPOCH, Function::Astro(Astro::EpochRa)),
    signature("epoch_dec", EPOCH, Function::Astro(Astro::EpochDec)),
];

const fn signature(
    name: &'static str,
    parameters: &'static [&'static str],
    function: Function,
) -> Signature {
    Signature {
        name,
        parameters,
        function,
    }
}

pub fn functions() -> &'static [Signature] {
    &FUNCTIONS
}

pub fn function(name: &str) -> Option<Signature> {
    FUNCTIONS
        .iter()
        .find(|known| known.name.eq_ignore_ascii_case(name))
        .copied()
}

impl Signature {
    pub fn arity(&self) -> usize {
        self.parameters.len()
    }
}

impl fmt::Display for Signature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({})", self.name, self.parameters.join(", "))
    }
}
