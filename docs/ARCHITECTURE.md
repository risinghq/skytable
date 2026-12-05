# Architecture

skytable is a Cargo workspace of two crates:

- [`skytable-core`](../crates/core) reads tables, computes column statistics,
  sorts and filters rows, bins points into density grids and selects rows with a
  lasso. It has no UI dependency.
- [`skytable`](../crates/app) is the desktop app. It draws the core's output
  with [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui),
  pinned to one zed revision in [its manifest](../crates/app/Cargo.toml).

## From a file to a frame

```mermaid
flowchart LR
    file[FITS file] --> read[fits::read_path]
    read --> table[Table]
    table --> dataset[Dataset]
    dataset --> series[Series]
    series --> density[plot::Density]
    density --> shade[plot::shade]
    selection[Selection] --> shade
    shade --> image[RenderImage]
    image --> frame[Frame]
    dataset --> grid[Grid]
    selection --> grid
```

1. [`fits::read_path`](../crates/core/src/fits/read.rs) reads the first binary
   table HDU with `fitsrs`. It reads `TTYPE`, `TUNIT`, `TFORM`, `TSCAL`, `TZERO`
   and `TNULL` from the header and keeps the scalar numeric columns. Before it
   allocates, it checks that the rows the header describes fit in the file.
   `fitsrs` then decodes only the kept columns. When the primary HDU holds
   VOTable metadata, [`votable::truncated`](../crates/core/src/fits/votable.rs)
   parses it with `roxmltree` and reports whether an `INFO` or `PARAM` named
   `QUERY_STATUS` has the value `OVERFLOW`.
2. A [`Table`](../crates/core/src/table/mod.rs) holds one `Column` per kept
   column. A real column is a `Vec<f64>` with NaN for a missing value. An
   unscaled integer column keeps its `i64` values and its `TNULL`, so a Gaia
   `source_id` stays exact. A 64-bit column with `TZERO` = 2^63 holds unsigned
   values and keeps them as `u64`. [`cell.rs`](../crates/core/src/table/cell.rs)
   prints a single-precision value as an `f32`, so it shows no digits the file
   does not hold.
3. [`document::load`](../crates/app/src/document/dataset.rs) runs on a
   background thread. It computes the
   [statistics](../crates/core/src/table/stats.rs) of every column, measures the
   table's column widths and picks the plot axes with
   [`plot::defaults`](../crates/core/src/plot/axes.rs). The defaults are the
   colour-magnitude diagram and the sky plot. A table without those columns gets
   pairs of varying numeric columns that are not errors or identifiers.
4. A [`Series`](../crates/app/src/document/series.rs) holds the values of one
   plot's two columns and fits a [`Scale`](../crates/core/src/plot/scale.rs) to
   each. A scale maps its `start` to the left or top edge, so an axis runs in
   either direction: magnitude grows downward and right ascension grows
   leftward. Right ascension is periodic. When its values leave a wider gap
   inside the circle than across 0°, [`unwrap`](../crates/core/src/plot/wrap.rs)
   adds 360° to the angles below that gap, so a region that crosses 0° is
   plotted in one piece. The axis labels show the angles modulo 360°.
5. A [`Document`](../crates/app/src/document/mod.rs) is one open table. It owns
   the dataset, the selection, the saved selections, the row order, the scroll
   position and each plot's axes, view and raster. The
   [`Workspace`](../crates/app/src/workspace/mod.rs) holds the open documents
   and lays out the toolbar, the sidebar, the plots, the table, the column list
   and the settings panel.
6. Each plot asks its document for a
   [raster](../crates/app/src/document/raster.rs) at its size in device pixels.
   The raster key is the series, the view, the size and the selection
   generation. The raster builds a
   [`Density`](../crates/core/src/plot/density.rs), which stores the device
   pixel of every row and the count of points per pixel. When only the
   generation changed, it keeps the density and counts the selected rows per
   pixel from the stored pixels. [`shade`](../crates/core/src/plot/shade.rs)
   maps each count to a colour on a logarithmic ramp and mixes it towards the
   highlight ramp by the selected share of the cell. Placing the rows and
   shading run in parallel with `rayon`.
7. The [plot](../crates/app/src/plot/mod.rs) paints the newest image, then its
   [axes](../crates/app/src/plot/axes.rs) with
   [ticks](../crates/core/src/plot/ticks.rs), then the lasso being drawn. While
   a zoom or pan waits for its raster, the plot stretches the previous image to
   where its view now falls.

## Work off the UI thread

Every pass over all rows runs on GPUI's background executor: loading, building a
series, rasters, the lasso test, selection statistics, sorting and filtering.
The UI thread starts the job and stores its result. Each kind of job carries a
request counter, and a result that a newer request has replaced is dropped. The
row order and the list of shown rows have separate counters, so a new list does
not cancel a sort that is still running. A series records its two columns. When
a plot is set back to the columns whose series is still building, it waits for
that build. Replaced images go to a retired list that the workspace frees on its
next frame.

## The table

The [grid](../crates/app/src/table/grid.rs) draws only the rows and columns in
view. Its scroll position is a fractional row index and a pixel offset, kept in
the document. The rows it shows are `Rows::All`, or a list of row indices from
[`sort` and `visible`](../crates/core/src/table/order.rs). `sort` orders a
column's values by a 64-bit key in parallel and puts missing values last.
`visible` applies that order and keeps only the selected rows when the user asks
for them. The grid draws its own scrollbars and moves the cursor row with the
arrow, page, Home and End keys. Rows are clipped to the area between the header
and the scrollbars, so a click on the header or a scrollbar never reaches a row
hidden behind it.

The [column list](../crates/app/src/table/columns.rs) is a `uniform_list` of the
statistics. With a selection, each column gets a second line with the statistics
of the selected rows.

## Selecting rows

Each painted frame registers the plot's mouse listeners. A press inside a plot
starts a lasso, and each drag reports a point as a fraction of the plot area.
Events that arrive between two frames reach the same listeners, so a fast drag
loses no points.

On release, the document turns the fractions into data coordinates through the
plot's view and builds a [`Lasso`](../crates/core/src/select/lasso.rs) on a
background thread. The lasso tests the rows in parallel with an even-odd
crossing count. It skips rows outside its bounding box and checks only the edges
in the row's horizontal band. The resulting
[`Selection`](../crates/core/src/select/selection.rs) is a mask with one entry
per row. The table scrolls to the first selected row.

A click on a table row selects that row, and the selection extends or toggles
from there. A click replaces a lasso that is still being tested. It does not
change the list of shown rows: with only the selected rows shown, the list
changes on a lasso, a restored or cleared selection, a sort or the checkbox, so
the rows stay in place while the user picks among them. Every new selection
bumps the generation, so both plots count and shade again, and starts the
statistics of the selected rows. Saved selections are shared masks held in the
document.

## Interface

[`widgets`](../crates/app/src/widgets/mod.rs) holds the buttons, checkboxes,
tooltips and the [text input](../crates/app/src/widgets/input.rs) that the
workspace builds on. [`workspace`](../crates/app/src/workspace) splits the
window into its [toolbar](../crates/app/src/workspace/toolbar.rs),
[sidebar](../crates/app/src/workspace/sidebar.rs) and
[settings panel](../crates/app/src/workspace/settings.rs). Every control sets an
accessible role and a label. Each pane has a minimum size, and the panes shrink
to it when the window narrows. GPUI takes a window's minimum size only when it
opens the window, so the minimum is the largest layout: every pane at its
minimum, the settings panel open and both notices shown. Notices and the
toolbar's text keep to one line, cut with an ellipsis, with the full text in a
tooltip. The column list of an axis is a list box: the arrow, Home and End keys
move through it, Enter chooses, and Escape closes it and returns focus to the
field.

**Abrir archivo…** and Ctrl+O open the system file dialog through
[`rfd`](https://docs.rs/rfd). On Linux the dialog comes from the XDG desktop
portal. The chosen file loads through the same path as a file named on the
command line.

## Look

[`theme.rs`](../crates/app/src/theme.rs) holds the colours, the text sizes and
the font. The colours are OKLCH steps: a cool neutral for surfaces, text and
density, one blue for the selection, and an amber for warnings. The font is IBM
Plex Sans, bundled in [`assets/fonts`](../crates/app/assets/fonts) under its own
licence. [`text.rs`](../crates/app/src/text.rs) holds the Spanish interface text
and formats counts and error messages.
