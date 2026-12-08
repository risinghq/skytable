use std::io::{self, Write};
use std::sync::Arc;

use skytable_core::figure::{Layout, write_gif};
use skytable_core::plot::{Axes, View};
use skytable_core::table::Table;

use super::figure::{Kind, Sketch};
use crate::document::{self, Depth, Document, Pane, Series, Source, orbit};
use crate::text;

/// Half the pixels of a still image each way, since a GIF holds every frame whole.
const FRAME: Layout = Layout {
    scale: 1.0,
    ..Layout::EXPORT
};

const TURN_FRAMES: i32 = 72;
const MOTION_FRAMES: u32 = 60;
/// Hundredths of a second.
const DELAY: u16 = 8;
const LAST_DELAY: u16 = 150;
/// The share of the plot's height a typical star crosses over the whole motion.
const MOTION_REACH: f64 = 0.25;
const MAS_PER_DEGREE: f64 = 3_600_000.0;

/// A moving version of a plot: a 3-D cube that turns once, or stars that move along their proper
/// motion.
pub struct Animation {
    still: Sketch,
    motion: Motion,
}

enum Motion {
    Turn {
        source: Source,
        axes: Axes,
        shape: document::Shape,
        depth: Depth,
    },
    Drift {
        years: f64,
    },
}

impl Animation {
    /// None for a plot with nothing to move.
    pub fn new(document: &Document, pane: Pane) -> Option<Self> {
        let Pane::Plot(index) = pane else {
            return None;
        };
        let still = Sketch::new(document, pane)?;
        let Kind::Scatter { series, view } = &still.kind else {
            return None;
        };
        let axes = document.plots.get(index)?.axes;

        let motion = match series.shape.depth {
            Some(depth) => Motion::Turn {
                source: document.source(),
                axes,
                shape: series.shape,
                depth,
            },
            None => Motion::Drift {
                years: drift_years(&document.data.table, axes, series, *view)?,
            },
        };

        Some(Self { still, motion })
    }

    /// The years the stars move through, for an animation of proper motion.
    pub fn years(&self) -> Option<u64> {
        match self.motion {
            Motion::Turn { .. } => None,
            Motion::Drift { years } => Some(years as u64),
        }
    }

    pub fn write(self, out: &mut impl Write) -> io::Result<()> {
        let Self { still, motion } = self;
        let Kind::Scatter { series, view } = still.kind else {
            unreachable!("only a scatter plot is animated");
        };
        let frame = |title: String, series: Series, view: View| {
            let kind = Kind::Scatter {
                series: Arc::new(series),
                view,
            };

            Sketch {
                title,
                layers: still.layers.clone(),
                cube: still.cube.clone(),
                kind,
            }
            .draw_at(FRAME)
        };

        match motion {
            Motion::Turn {
                source,
                axes,
                shape,
                depth,
            } => {
                let view = orbit(axes, depth.turn);
                let frames = (0..TURN_FRAMES).map(|number| {
                    let turn = depth.turn.by(number * (360 / TURN_FRAMES), 0);
                    let turned = document::Shape {
                        depth: Some(Depth { turn, ..depth }),
                        ..shape
                    };

                    frame(
                        still.title.clone(),
                        Series::new(&source, axes, turned),
                        view,
                    )
                });

                write_gif(frames, DELAY, DELAY, out)
            }
            Motion::Drift { years } => {
                let frames = (0..=MOTION_FRAMES).map(|number| {
                    let elapsed = years * f64::from(number) / f64::from(MOTION_FRAMES);
                    let title = text::moved_title(&still.title, elapsed.round() as usize);

                    frame(title, series.drifted(elapsed / MAS_PER_DEGREE), view)
                });

                write_gif(frames, DELAY, LAST_DELAY, out)
            }
        }
    }
}

/// A round number of years over which a typical star visibly moves, if the plot is a flat map of
/// right ascension and declination with the proper motions as its arrows.
fn drift_years(table: &Table, axes: Axes, series: &Series, view: View) -> Option<f64> {
    let [across, up] = series.shape.arrows?;
    let named = |column: usize, names: &[&str]| {
        let name = &table.columns()[column].name;

        names.iter().any(|wanted| name.eq_ignore_ascii_case(wanted))
    };
    let proper_motion = series.flat()
        && named(axes.x.column, &["ra", "ra_icrs", "raj2000"])
        && named(axes.y.column, &["dec", "de_icrs", "dej2000"])
        && named(across, &["pmra"])
        && named(up, &["pmdec", "pmde"]);
    if !proper_motion {
        return None;
    }

    let height = (view.y.fraction(1.0) - view.y.fraction(0.0)).abs().recip();
    let years = MOTION_REACH * height * MAS_PER_DEGREE / series.arrows.as_ref()?.typical;
    let magnitude = 10f64.powf(years.log10().floor());
    let leading = [5.0, 2.0, 1.0]
        .into_iter()
        .find(|leading| leading * magnitude <= years)?;

    Some(leading * magnitude)
}
