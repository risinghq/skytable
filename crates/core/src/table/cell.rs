use super::Precision;

const PLAIN: std::ops::Range<f64> = 1e-4..1e7;

pub fn real(value: f64, precision: Precision) -> String {
    let magnitude = value.abs();
    let exponent = magnitude != 0.0 && !PLAIN.contains(&magnitude);

    match (precision, exponent) {
        (Precision::Single, false) => format!("{}", value as f32),
        (Precision::Single, true) => format!("{:e}", value as f32),
        (Precision::Double, false) => format!("{value}"),
        (Precision::Double, true) => format!("{value:e}"),
    }
}

const DIGITS: i32 = 6;

pub fn rounded(value: f64) -> Option<String> {
    if !value.is_finite() {
        return None;
    }

    let magnitude = value.abs();
    if magnitude == 0.0 {
        return Some("0".into());
    }

    if !PLAIN.contains(&magnitude) {
        let text = format!("{:.*e}", (DIGITS - 1) as usize, value);
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));

        return Some(format!("{}e{exponent}", trimmed(mantissa)));
    }

    let decimals = (DIGITS - 1 - magnitude.log10().floor() as i32).max(0) as usize;
    Some(trimmed(&format!("{value:.decimals$}")).to_string())
}

fn trimmed(number: &str) -> &str {
    if number.contains('.') {
        number.trim_end_matches('0').trim_end_matches('.')
    } else {
        number
    }
}
