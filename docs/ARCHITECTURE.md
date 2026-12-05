# Architecture

skytable is a Cargo workspace of two crates:

- [`skytable-core`](../crates/core) reads tables, computes column statistics,
  bins points into density grids and selects rows with a lasso. It has no UI
  dependency.
- [`skytable`](../crates/app) is the desktop app. It draws the core's output
  with [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui),
  pinned to one zed revision in [its manifest](../crates/app/Cargo.toml).

## From a file to a frame

```mermaid
flowchart LR
    file[FITS file] --> read[fits::read_path]
    read --> table[Table]
    table --> dataset[Dataset]
    dataset --> density[plot::Density]
    density --> shade[plot::shade]
    selection[Selection] --> shade
    shade --> image[RenderImage]
    image --> frame[Frame]
```

1. [`fits::read_path`](../crates/core/src/fits/read.rs) reads the first binary
   table HDU with `fitsrs`. It reads `TTYPE`, `TUNIT`, `TFORM`, `TSCAL`, `TZERO`
   and `TNULL` from the header and keeps the scalar numeric columns. Before it
   allocates, it checks that the rows the header describes fit in the file.
   `fitsrs` then decodes only the kept columns.
2. A [`Table`](../crates/core/src/table/mod.rs) holds one `Column` per kept
   column. A real column is a `Vec<f64>` with NaN for a missing value. An
   unscaled integer column keeps its `i64` values and its `TNULL`, so a Gaia
   `source_id` stays exact. A 64-bit column with `TZERO` = 2^63 holds unsigned
   values and keeps them as `u64`.
3. The app wraps the table in a [`Dataset`](../crates/app/src/dataset.rs). For
   each plot axis, it finds the column by name, ignoring case, and fits a
   [`Scale`](../crates/core/src/plot/scale.rs) to its
   [statistics](../crates/core/src/table/stats.rs). A scale maps its `start` to
   the left or top edge, so a plot runs in either direction: magnitude grows
   downward and right ascension grows leftward. Right ascension is periodic.
   When its values leave a wider gap inside the circle than across 0°,
   [`unwrap`](../crates/core/src/plot/wrap.rs) adds 360° to the angles below
   that gap, so a region that crosses 0° is plotted in one piece. The axis
   labels show the angles modulo 360°.
4. The [`Explorer`](../crates/app/src/explorer/mod.rs) view loads the file on a
   background thread and owns the dataset, the selection and a generation
   counter. It lays out the toolbar and the two plot panels.
5. Each [`Plot`](../crates/app/src/plot/mod.rs) is a canvas with a
   [raster](../crates/app/src/plot/raster.rs). The raster builds a
   [`Density`](../crates/core/src/plot/density.rs), which stores the device
   pixel of every row and the count of points per pixel. It keeps the density
   until the plot size or the dataset changes. On a new generation it counts the
   selected rows per pixel from the stored pixels, without placing the rows
   again. [`shade`](../crates/core/src/plot/shade.rs) then maps each count to a
   colour on a logarithmic ramp. The colour mixes towards the highlight ramp by
   the selected share of the cell. The result is one image per plot. Placing the
   rows and shading run in parallel with `rayon`.
6. The plot paints that image, then its [axes](../crates/app/src/plot/axes.rs)
   with [ticks](../crates/core/src/plot/ticks.rs), then the lasso being drawn.

## Selecting rows

Each painted frame registers the plot's mouse listeners. A press inside a plot
starts a lasso, and each drag reports a point as a fraction of the plot area.
Events that arrive between two frames reach the same listeners, so a fast drag
loses no points. A drag or a release with no lasso in that plot changes nothing.

When the button is released, the `Explorer` turns the fractions into data
coordinates through the plot's scales and builds a
[`Lasso`](../crates/core/src/select/lasso.rs). The lasso tests the rows in
parallel with an even-odd crossing count. It skips rows outside its bounding box
and checks only the edges in the row's horizontal band. The resulting
[`Selection`](../crates/core/src/select/selection.rs) is a mask with one entry
per row. A new selection bumps the generation, so both plots count and shade
again with the new mask.

## Opening a file

**Abrir archivo…** and Ctrl+O open the system file dialog through
[`rfd`](https://docs.rs/rfd), with a Spanish title and filter. On Linux the
dialog comes from the XDG desktop portal. Cancelling it changes nothing. The
chosen file loads through the same path as a file named on the command line.

## Look

[`theme.rs`](../crates/app/src/theme.rs) holds the colours, the text sizes and
the font. The colours are OKLCH steps: a cool neutral for surfaces, text and
density, and one blue for the selection. The font is IBM Plex Sans, bundled in
[`assets/fonts`](../crates/app/assets/fonts) under its own licence.
[`explorer/text.rs`](../crates/app/src/explorer/text.rs) formats counts and
error messages in Spanish.
