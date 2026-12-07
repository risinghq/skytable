use std::sync::Arc;
use std::time::Instant;

use gpui::RenderImage;
use image::{Frame, RgbaImage};
use skytable_core::plot::{Density, Layer as Shaded, Ramp, View, shade};

use super::Layer;
use super::series::Series;
use crate::{theme, timing};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RasterKey {
    pub series: u64,
    pub view: View,
    pub size: (u32, u32),
    pub dot: usize,
    pub generation: u64,
}

impl RasterKey {
    fn same_bins(&self, other: &RasterKey) -> bool {
        (self.series, self.view, self.size, self.dot)
            == (other.series, other.view, other.size, other.dot)
    }
}

pub struct Raster {
    pub key: RasterKey,
    pub image: Arc<RenderImage>,
    density: Arc<Density>,
}

impl Raster {
    pub fn reusable(&self, key: &RasterKey) -> Option<Arc<Density>> {
        self.key.same_bins(key).then(|| self.density.clone())
    }
}

pub fn build(
    series: &Series,
    binned: Option<Arc<Density>>,
    key: RasterKey,
    layers: &[Layer],
) -> Raster {
    let start = Instant::now();
    let (width, height) = (key.size.0 as usize, key.size.1 as usize);

    let density = binned.unwrap_or_else(|| {
        Arc::new(
            Density::new(&series.x.values, &series.y.values, key.view, width, height)
                .with_dots(key.dot),
        )
    });
    let binning = start.elapsed();

    let pixels = shade_layers(&density, layers);
    let bytes: Vec<u8> = pixels
        .into_iter()
        .flat_map(|[r, g, b, a]| [b, g, r, a])
        .collect();
    let buffer = RgbaImage::from_raw(key.size.0, key.size.1, bytes)
        .expect("a buffer of width times height pixels");
    let image = Arc::new(RenderImage::new(vec![Frame::new(buffer)]));

    timing::report(format_args!(
        "raster {width}x{height}, {} rows: bin {:.1} ms, count and shade {:.1} ms",
        series.x.values.len(),
        timing::ms(binning),
        timing::ms(start.elapsed() - binning),
    ));

    Raster {
        key,
        image,
        density,
    }
}

pub fn shade_layers(density: &Density, layers: &[Layer]) -> Vec<[u8; 4]> {
    let counts: Vec<Vec<u32>> = layers
        .iter()
        .map(|layer| density.selected(&layer.rows))
        .collect();
    let ramps: Vec<Ramp> = layers.iter().map(|layer| layer.ink.ramp()).collect();
    let shaded: Vec<Shaded> = counts
        .iter()
        .zip(&ramps)
        .map(|(selected, ramp)| Shaded { selected, ramp })
        .collect();

    shade(density.all(), &shaded, &theme::density())
}
