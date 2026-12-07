use std::sync::Arc;

use gpui::{FontFeatures, Pixels, Rgba, px};
use palette::{Clamp, IntoColor, Oklch, Srgb};
use skytable_core::plot::Ramp;

pub const FONT: &str = "IBM Plex Sans";

pub const TEXT_SMALL: Pixels = px(12.0);
pub const TEXT_BODY: Pixels = px(14.0);
pub const TEXT_TITLE: Pixels = px(16.0);

const NEUTRAL_HUE: f32 = 255.0;
const ACCENT_HUE: f32 = 262.0;
const WARNING_HUE: f32 = 80.0;
const DANGER_HUE: f32 = 27.0;
const FIT_HUE: f32 = 55.0;

pub const ROW: Pixels = px(24.0);
pub const CONTROL: Pixels = px(28.0);
pub const RADIUS: Pixels = px(6.0);

pub fn neutral(step: u8) -> Rgba {
    let (lightness, chroma) = match step {
        1 => (0.99, 0.002),
        2 => (0.965, 0.004),
        3 => (0.94, 0.006),
        4 => (0.92, 0.007),
        6 => (0.86, 0.008),
        8 => (0.72, 0.012),
        11 => (0.48, 0.016),
        12 => (0.24, 0.02),
        _ => unreachable!("neutral step {step} is not in the theme"),
    };

    oklch(lightness, chroma, NEUTRAL_HUE)
}

pub fn accent() -> Rgba {
    oklch(0.52, 0.19, ACCENT_HUE)
}

pub fn accent_soft() -> Rgba {
    oklch(0.93, 0.04, ACCENT_HUE)
}

pub fn on_accent() -> Rgba {
    oklch(0.99, 0.0, ACCENT_HUE)
}

pub fn warning_soft() -> Rgba {
    oklch(0.95, 0.05, WARNING_HUE)
}

pub fn warning_line() -> Rgba {
    oklch(0.78, 0.11, WARNING_HUE)
}

pub fn warning_ink() -> Rgba {
    oklch(0.36, 0.07, WARNING_HUE)
}

pub fn fit() -> Rgba {
    oklch(0.62, 0.17, FIT_HUE)
}

pub fn fit_ink() -> Rgba {
    oklch(0.48, 0.14, FIT_HUE)
}

pub fn danger() -> Rgba {
    oklch(0.55, 0.19, DANGER_HUE)
}

pub fn danger_ink() -> Rgba {
    oklch(0.46, 0.16, DANGER_HUE)
}

pub fn density() -> Ramp {
    Ramp::new(
        Oklch::new(0.66, 0.02, NEUTRAL_HUE),
        Oklch::new(0.22, 0.03, NEUTRAL_HUE),
    )
}

fn highlight() -> Ramp {
    Ramp::new(
        Oklch::new(0.62, 0.17, ACCENT_HUE),
        Oklch::new(0.40, 0.21, ACCENT_HUE),
    )
}

const SAVED_HUES: [f32; 6] = [40.0, 160.0, 340.0, 80.0, 200.0, 120.0];

pub const SAVED_COLOURS: usize = SAVED_HUES.len();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Selection,
    Saved(usize),
}

impl Ink {
    pub fn solid(self) -> Rgba {
        match self {
            Ink::Selection => accent(),
            Ink::Saved(colour) => oklch(0.6, 0.15, saved_hue(colour)),
        }
    }

    pub fn ramp(self) -> Ramp {
        match self {
            Ink::Selection => highlight(),
            Ink::Saved(colour) => Ramp::new(
                Oklch::new(0.7, 0.15, saved_hue(colour)),
                Oklch::new(0.42, 0.15, saved_hue(colour)),
            ),
        }
    }
}

fn saved_hue(colour: usize) -> f32 {
    SAVED_HUES[colour % SAVED_COLOURS]
}

pub fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

fn oklch(lightness: f32, chroma: f32, hue: f32) -> Rgba {
    let rgb: Srgb = Oklch::new(lightness, chroma, hue).into_color();
    let rgb = rgb.clamp();

    Rgba {
        r: rgb.red,
        g: rgb.green,
        b: rgb.blue,
        a: 1.0,
    }
}
