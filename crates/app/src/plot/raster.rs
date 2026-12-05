use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Instant;

use gpui::{Bounds, Pixels, RenderImage, Window};
use image::{Frame, RgbaImage};
use skytable_core::plot::{Density, Ramp, View, shade};
use skytable_core::select::Selection;

use crate::dataset::Dataset;
use crate::timing;

pub struct Ramps {
    pub density: Ramp,
    pub highlight: Ramp,
}

pub struct Raster {
    size: (u32, u32),
    dataset: Weak<Dataset>,
    density: Density,
    generation: u64,
    image: Arc<RenderImage>,
}

pub struct Source<'a> {
    pub dataset: &'a Rc<Dataset>,
    pub x: &'a [f64],
    pub y: &'a [f64],
    pub view: View,
    pub selection: &'a Selection,
    pub generation: u64,
    pub ramps: &'a Ramps,
}

pub fn paint(
    cache: &mut Option<Raster>,
    area: Bounds<Pixels>,
    source: Source,
    window: &mut Window,
) {
    let scale = window.scale_factor();
    let size = (
        (f32::from(area.size.width) * scale).round().max(1.0) as u32,
        (f32::from(area.size.height) * scale).round().max(1.0) as u32,
    );

    let binned = cache.as_ref().is_some_and(|raster| {
        raster.size == size && raster.dataset.ptr_eq(&Rc::downgrade(source.dataset))
    });

    if !binned {
        let density = bin(size, &source);
        let image = render(&density, &source);
        let fresh = Raster {
            size,
            dataset: Rc::downgrade(source.dataset),
            density,
            generation: source.generation,
            image,
        };

        if let Some(old) = cache.replace(fresh) {
            window.drop_image(old.image).ok();
        }
    } else if let Some(raster) = cache.as_mut()
        && raster.generation != source.generation
    {
        let image = render(&raster.density, &source);
        let old = std::mem::replace(&mut raster.image, image);

        raster.generation = source.generation;
        window.drop_image(old).ok();
    }

    if let Some(raster) = cache.as_ref() {
        window
            .paint_image(
                area,
                area,
                Default::default(),
                raster.image.clone(),
                0,
                false,
            )
            .ok();
    }
}

fn bin(size: (u32, u32), source: &Source) -> Density {
    let start = Instant::now();
    let density = Density::new(
        source.x,
        source.y,
        source.view,
        size.0 as usize,
        size.1 as usize,
    );

    timing::report(format_args!(
        "bin {}x{}, {} rows: {:.1} ms",
        size.0,
        size.1,
        source.x.len(),
        start.elapsed().as_secs_f64() * 1e3,
    ));

    density
}

fn render(density: &Density, source: &Source) -> Arc<RenderImage> {
    let start = Instant::now();
    let selected = density.selected(source.selection);
    let counted = start.elapsed();

    let pixels = shade(
        density.all(),
        &selected,
        &source.ramps.density,
        &source.ramps.highlight,
    );
    let bytes: Vec<u8> = pixels
        .into_iter()
        .flat_map(|[r, g, b, a]| [b, g, r, a])
        .collect();
    let shaded = start.elapsed() - counted;

    timing::report(format_args!(
        "shade {}x{}: count selected {:.1} ms, shade {:.1} ms",
        density.width,
        density.height,
        counted.as_secs_f64() * 1e3,
        shaded.as_secs_f64() * 1e3,
    ));

    let buffer = RgbaImage::from_raw(density.width as u32, density.height as u32, bytes)
        .expect("a buffer of width times height pixels");

    Arc::new(RenderImage::new(vec![Frame::new(buffer)]))
}
