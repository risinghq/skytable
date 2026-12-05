use palette::{Clamp, IntoColor, Mix, Oklab, Oklch, Srgb};
use rayon::prelude::*;

const STEPS: usize = 256;
const HIGHLIGHT_FLOOR: f32 = 0.4;

#[derive(Debug, Clone, PartialEq)]
pub struct Ramp {
    colours: Vec<[u8; 4]>,
}

impl Ramp {
    pub fn new(sparse: Oklch, dense: Oklch) -> Self {
        let (from, to): (Oklab, Oklab) = (sparse.into_color(), dense.into_color());

        let colours = (0..STEPS)
            .map(|step| {
                let t = step as f32 / (STEPS - 1) as f32;
                let rgb: Srgb = from.mix(to, t).into_color();
                let [r, g, b]: [u8; 3] = rgb.clamp().into_format().into();

                [r, g, b, 255]
            })
            .collect();

        Self { colours }
    }

    pub fn at(&self, t: f32) -> [u8; 4] {
        let step = (t.clamp(0.0, 1.0) * (STEPS - 1) as f32).round() as usize;

        self.colours[step]
    }
}

pub fn shade(all: &[u32], selected: &[u32], base: &Ramp, highlight: &Ramp) -> Vec<[u8; 4]> {
    let max = all.iter().copied().max().unwrap_or(0);
    let scale = if max > 1 {
        1.0 / (max as f32).ln()
    } else {
        0.0
    };

    all.par_iter()
        .zip(selected)
        .map(|(&all, &selected)| {
            if all == 0 {
                return [0; 4];
            }

            let t = (all as f32).ln() * scale;
            let plain = base.at(t);

            if selected == 0 {
                return plain;
            }

            let share = selected as f32 / all as f32;
            mix(
                plain,
                highlight.at(t),
                HIGHLIGHT_FLOOR + (1.0 - HIGHLIGHT_FLOOR) * share,
            )
        })
        .collect()
}

fn mix(from: [u8; 4], to: [u8; 4], weight: f32) -> [u8; 4] {
    std::array::from_fn(|i| {
        let (a, b) = (f32::from(from[i]), f32::from(to[i]));

        (a + (b - a) * weight).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use palette::Oklch;

    use super::{Ramp, shade};

    #[test]
    fn shades_cells_by_density_and_selected_share() {
        let base = Ramp::new(Oklch::new(0.7, 0.0, 0.0), Oklch::new(0.2, 0.0, 0.0));
        let highlight = Ramp::new(Oklch::new(0.6, 0.2, 260.0), Oklch::new(0.4, 0.2, 260.0));
        let all = [0, 1, 100, 100, 100];
        let selected = [0, 0, 0, 100, 1];

        let pixels = shade(&all, &selected, &base, &highlight);
        let blue = |p: [u8; 4]| i32::from(p[2]) - i32::from(p[0]);

        let cases = [
            ("an empty cell is transparent", pixels[0] == [0; 4]),
            (
                "a single point gets the sparse colour",
                pixels[1] == base.at(0.0),
            ),
            (
                "the densest cell gets the dense colour",
                pixels[2] == base.at(1.0),
            ),
            (
                "a fully selected cell gets the highlight",
                pixels[3] == highlight.at(1.0),
            ),
            (
                "one selected point in a dense cell still tints it",
                blue(pixels[4]) > blue(pixels[2]) + 20,
            ),
            (
                "a partly selected cell stays closer to the base than a full one",
                blue(pixels[4]) < blue(pixels[3]),
            ),
        ];

        for (name, holds) in cases {
            assert!(holds, "{name}");
        }
    }
}
