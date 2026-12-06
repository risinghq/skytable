use rayon::prelude::*;
use skytable_core::table::Width;

// The null is the smallest value the width holds that no row uses. A column
// that uses every value of its width moves to the next wider width, whose
// smallest value lies outside the narrower one.
pub(super) fn integer(values: &[i64], width: Width) -> (i64, Width) {
    let (low, high) = bounds(width);

    match absent(values, low, high) {
        Some(null) => (null, width),
        None => {
            let wider = wider(width);
            (bounds(wider).0, wider)
        }
    }
}

pub(super) fn unsigned(values: &[u64]) -> u64 {
    if !values.par_iter().any(|&value| value == u64::MAX) {
        return u64::MAX;
    }

    absent(values, 0, u64::MAX).unwrap_or_default()
}

fn absent<T>(values: &[T], low: T, high: T) -> Option<T>
where
    T: Copy + Ord + Send + Sync + Step,
{
    if !values.par_iter().any(|&value| value == low) {
        return Some(low);
    }

    let mut used: Vec<T> = values
        .par_iter()
        .copied()
        .filter(|&v| v >= low && v <= high)
        .collect();
    used.par_sort_unstable();
    used.dedup();

    let mut candidate = low;
    for value in used {
        if value > candidate {
            return Some(candidate);
        }

        candidate = value.next()?;
    }

    (candidate <= high).then_some(candidate)
}

trait Step: Sized {
    fn next(self) -> Option<Self>;
}

impl Step for i64 {
    fn next(self) -> Option<i64> {
        self.checked_add(1)
    }
}

impl Step for u64 {
    fn next(self) -> Option<u64> {
        self.checked_add(1)
    }
}

fn bounds(width: Width) -> (i64, i64) {
    match width {
        Width::I8 => (i8::MIN.into(), i8::MAX.into()),
        Width::U8 => (u8::MIN.into(), u8::MAX.into()),
        Width::I16 => (i16::MIN.into(), i16::MAX.into()),
        Width::U16 => (u16::MIN.into(), u16::MAX.into()),
        Width::I32 => (i32::MIN.into(), i32::MAX.into()),
        Width::U32 => (u32::MIN.into(), u32::MAX.into()),
        Width::I64 => (i64::MIN, i64::MAX),
    }
}

fn wider(width: Width) -> Width {
    match width {
        Width::I8 | Width::U8 => Width::I16,
        Width::I16 | Width::U16 => Width::I32,
        Width::I32 | Width::U32 | Width::I64 => Width::I64,
    }
}
