const BINS: usize = 3600;
const MIN_SAVING: usize = BINS / 10;

pub fn unwrap(values: &[f64], period: f64) -> Option<Vec<f64>> {
    let width = period / BINS as f64;
    let bin = |value: f64| ((value.rem_euclid(period) / width) as usize).min(BINS - 1);

    let mut filled = vec![false; BINS];
    for &value in values.iter().filter(|v| v.is_finite()) {
        filled[bin(value)] = true;
    }

    let first = filled.iter().position(|&f| f)?;
    let last = filled.iter().rposition(|&f| f)?;
    let edge_gap = first + (BINS - 1 - last);

    let mut widest = (0, 0);
    let mut start = None;

    for (index, &full) in filled.iter().enumerate().take(last + 1).skip(first) {
        if !full {
            start.get_or_insert(index);
            continue;
        }

        if let Some(begin) = start.take()
            && index - begin > widest.1
        {
            widest = (begin, index - begin);
        }
    }

    let (start, length) = widest;
    if length < edge_gap + MIN_SAVING {
        return None;
    }

    let cut = (start + length) as f64 * width;

    Some(
        values
            .iter()
            .map(|&value| {
                let angle = value.rem_euclid(period);

                if angle < cut { angle + period } else { angle }
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::unwrap;

    fn range(values: &[f64]) -> (f64, f64) {
        values
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), &v| {
                (low.min(v), high.max(v))
            })
    }

    #[test]
    fn keeps_a_region_together_across_zero() {
        let straddling = [355.0, 359.5, 0.5, 4.0, f64::NAN];
        let unwrapped = unwrap(&straddling, 360.0).expect("a region across zero");

        assert_eq!(range(&unwrapped), (355.0, 364.0));
        assert!(unwrapped[4].is_nan());

        let cases: [(&str, Vec<f64>); 4] = [
            ("a region away from zero", vec![100.0, 110.0, 120.0]),
            ("a region that starts at zero", vec![0.0, 5.0, 10.0]),
            ("a region that ends at 360", vec![350.0, 355.0, 359.99]),
            (
                "a sparse whole sky",
                (0..360).map(|i| f64::from(i) + 0.5).collect(),
            ),
        ];

        for (name, values) in cases {
            assert_eq!(unwrap(&values, 360.0), None, "{name}");
        }
    }
}
