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

#[derive(Debug, Clone, Copy)]
pub struct Layer<'a> {
    pub selected: &'a [u32],
    pub ramp: &'a Ramp,
}

pub fn shade(all: &[u32], layers: &[Layer], base: &Ramp) -> Vec<[u8; 4]> {
    let max = all.iter().copied().max().unwrap_or(0);
    let scale = if max > 1 {
        1.0 / (max as f32).ln()
    } else {
        0.0
    };

    all.par_iter()
        .enumerate()
        .map_init(
            || Vec::with_capacity(layers.len()),
            |present: &mut Vec<(u32, usize)>, (cell, &all)| {
                if all == 0 {
                    return [0; 4];
                }

                let t = (all as f32).ln() * scale;

                present.clear();
                present.extend(layers.iter().enumerate().filter_map(|(index, layer)| {
                    let selected = layer.selected.get(cell).copied().unwrap_or(0);
                    (selected > 0).then_some((selected, index))
                }));
                present.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));

                present
                    .iter()
                    .fold(base.at(t), |colour, &(selected, index)| {
                        let share = selected as f32 / all as f32;
                        mix(
                            colour,
                            layers[index].ramp.at(t),
                            HIGHLIGHT_FLOOR + (1.0 - HIGHLIGHT_FLOOR) * share,
                        )
                    })
            },
        )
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

    use super::{Layer, Ramp, shade};

    #[test]
    fn shades_cells_by_density_and_selected_share() {
        let base = Ramp::new(Oklch::new(0.7, 0.0, 0.0), Oklch::new(0.2, 0.0, 0.0));
        let highlight = Ramp::new(Oklch::new(0.6, 0.2, 260.0), Oklch::new(0.4, 0.2, 260.0));
        let field = Ramp::new(Oklch::new(0.7, 0.2, 50.0), Oklch::new(0.5, 0.2, 50.0));
        let all = [0, 1, 100, 100, 100, 100, 100];
        let selected = [0, 0, 0, 100, 1, 0, 10];
        let wide = [0, 0, 0, 0, 0, 100, 100];

        let layers = [
            Layer {
                selected: &wide,
                ramp: &field,
            },
            Layer {
                selected: &selected,
                ramp: &highlight,
            },
        ];
        let pixels = shade(&all, &layers, &base);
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
            (
                "a cell in another layer gets that layer's colour",
                pixels[5] == field.at(1.0),
            ),
            (
                "the smaller set tints a cell over the larger one",
                blue(pixels[6]) > blue(pixels[5]) + 20,
            ),
        ];

        for (name, holds) in cases {
            assert!(holds, "{name}");
        }
    }
}
