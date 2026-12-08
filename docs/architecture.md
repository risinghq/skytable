# Architecture

skytable is a Cargo workspace of five crates:

- [`skytable-core`](../crates/core) reads tables, computes column statistics,
  sorts and filters rows, bins points into density grids and histograms, and
  selects rows with a lasso or a range of values. It writes tables as FITS or
  ECSV and draws plots into PNG images. It has no UI dependency.
- [`skytable-expr`](../crates/expr) parses and evaluates the
  [expression language](expressions.md) over columns its caller lends it. It
  depends on none of the other crates. The app uses it for calculated columns
  and the filter.
- [`skytable`](../crates/app) is the desktop app. It draws the core's output
  with [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui),
  pinned to one zed revision in [its manifest](../crates/app/Cargo.toml).
- [`skytable-archive`](../crates/archive) runs ADQL queries on the ESA Gaia
  archive or CDS VizieR and saves each result as a FITS file. It also resolves
  object names with CDS Sesame. It has no UI dependency. The app's archive panel
  calls it.
- [`skytable-xmatch`](../crates/xmatch) matches the rows of two core tables by
  sky position and joins them into a new table. It has no UI dependency. The
  app's crossmatch panel calls it.

## From a file to a frame

```mermaid
flowchart LR
    file[FITS file] --> read[fits::read_path]
    read --> table[Table]
    table --> dataset[Dataset]
    dataset --> series[Series]
    series --> density[plot::Density]
    density --> shade[plot::shade]
    layers[Layers] --> shade
    shade --> image[RenderImage]
    image --> frame[Frame]
    dataset --> values[Values]
    values --> histogram[plot::Histogram]
    layers --> histogram
    histogram --> frame
    dataset --> grid[Grid]
    selection[Selection] --> grid
    selection --> layers
    layers --> columns[Column list]
```

1. [`fits::read_path`](../crates/core/src/fits/read.rs) reads the first binary
   table HDU with `fitsrs`. It reads `TTYPE`, `TUNIT`, `TFORM`, `TSCAL`, `TZERO`
   and `TNULL` from the header and keeps the scalar numeric columns. Before it
   allocates, it checks that the rows the header describes fit in the file.
   `fitsrs` then decodes only the kept columns. When the primary HDU holds
   VOTable metadata, [`votable::truncated`](../crates/core/src/votable.rs)
   parses it with `roxmltree` and reports whether an `INFO` or `PARAM` named
   `QUERY_STATUS` has the value `OVERFLOW`. A file opened by the user goes
   through [`open::read_path`](../crates/core/src/open.rs), which also reads
   VOTable and, with [`delimited`](../crates/core/src/delimited.rs), ECSV and
   CSV, chosen by the file's content.
2. A [`Table`](../crates/core/src/table/mod.rs) holds one `Column` per kept
   column. A real column is a `Vec<f64>` with NaN for a missing value. An
   unscaled integer column keeps its `i64` values and its `TNULL`, so a Gaia
   `source_id` stays exact. A 64-bit column with `TZERO` = 2^63 holds unsigned
   values and keeps them as `u64`. [`cell.rs`](../crates/core/src/table/cell.rs)
   prints a single-precision value as an `f32`, so it shows no digits the file
   does not hold.
3. [`document::load`](../crates/app/src/document/dataset.rs) runs on a
   background thread. It reads the file and hands the table to
   `Loaded::from_file`. It takes the table's name from the path. Export files
   and copies are named after the stem, the name without its extension. It
   computes the [statistics](../crates/core/src/table/stats.rs) of every column,
   measures the table's column widths and picks the plot axes with
   [`plot::defaults`](../crates/core/src/plot/axes.rs). The defaults are the
   colour-magnitude diagram and the sky plot. A table without those columns gets
   pairs of varying numeric columns that are not errors or identifiers. The
   histogram starts on the first plot's vertical column.
4. [`Values`](../crates/app/src/document/series.rs) hold one column as `f64` and
   fit two [`Scale`](../crates/core/src/plot/scale.rs)s to it: `full` covers
   every value and `central` covers the 0.1 to 99.9 percentile range. A new view
   starts at `central`, and **Vista completa** goes to `full`. A `Series` holds
   the values of one plot's two columns, and the histogram holds the values of
   its one column. A scale maps its `start` to the left or top edge, so an axis
   runs in either direction: magnitude grows downward and right ascension grows
   leftward. Right ascension is periodic. When its values leave a wider gap
   inside the circle than across 0°, [`unwrap`](../crates/core/src/plot/wrap.rs)
   adds 360° to the angles below that gap, so a region that crosses 0° is
   plotted in one piece. The axis labels show the angles modulo 360°.

   A series also has a [`Shape`](../crates/app/src/document/series.rs): a
   projection, a depth column and a pair of arrow columns. `applied` keeps only
   what the axes allow. A projection needs a sky pair, a depth column drops both
   the projection and the arrows, and arrows need a flat plot. A
   [`Projection`](../crates/core/src/plot/projection.rs) maps longitude and
   latitude into an ellipse 4 wide and 2 tall. A
   [`Turn`](../crates/core/src/plot/turn.rs) scales three columns into a cube
   from −1 to 1, then yaws and pitches it and drops the depth. Either way the
   series' `x` and `y` hold positions on the plane, not the columns, so the
   view, the lasso, the density raster and the export need no change. In place
   of rulers, such a plot draws its `guides`: the projection's 30° graticule or
   the cube's twelve edges, clipped to the view by
   [`graticule::lines`](../crates/app/src/plot/graticule.rs). Arrows keep their
   columns' own units. The series holds the 90th percentile length as `typical`,
   and [`arrows::segments`](../crates/app/src/plot/arrows.rs) draws that length
   as 24 pixels, caps an arrow at three times it, and thins the rows by stride
   above 2000.

5. A [`Document`](../crates/app/src/document/mod.rs) is one open table. It owns
   the dataset, the selection, the saved selections, the row order and the
   scroll position. Each [plot](../crates/app/src/document/plots.rs) keeps its
   axes, view and raster, and the
   [histogram](../crates/app/src/document/histogram.rs) keeps its column, bin
   count, count scale, view and bins. The
   [`Workspace`](../crates/app/src/workspace/mod.rs) holds the open documents
   and lays out the toolbar, the sidebar, the plots, the table, the column list
   and one side panel.
6. Each plot asks its document for a
   [raster](../crates/app/src/document/raster.rs) at its size in device pixels.
   The raster key is the series, the view, the size, the dot radius and the
   selection generation. The raster builds a
   [`Density`](../crates/core/src/plot/density.rs), which stores the device
   pixel of every row and the count of points per pixel. `with_dots` then gives
   each pixel the counts of the densest pixel within the radius, one logical
   pixel, so a lone row or a point mass shows as a dot. When only the generation
   changed, it keeps the density and counts the rows of every layer per pixel
   from the stored pixels. [`shade`](../crates/core/src/plot/shade.rs) maps each
   count to a colour on a logarithmic ramp and mixes it towards each layer's
   ramp by that layer's share of the cell, the smallest set last. Placing the
   rows and shading run in parallel with `rayon`.
7. The [scatter plot](../crates/app/src/plot/scatter.rs) paints the newest
   image, then its [axes](../crates/app/src/plot/axes.rs) with
   [ticks](../crates/core/src/plot/ticks.rs), then the lasso being drawn. While
   a zoom or pan waits for its raster, the plot stretches the previous image to
   where its view now falls.
8. The histogram asks its document for bins. The key is the values, the span of
   the view, the bin count and the selection generation.
   [`plot::Histogram`](../crates/core/src/plot/histogram.rs) splits the span
   into equal bins and counts, in parallel chunks, every row and the rows of
   each layer in each bin, and the rows without a finite value. Rows outside the
   span are not counted, so a zoom bins only the rows in view.
   [`Counts`](../crates/core/src/plot/counts.rs) maps a count to a bar height,
   linear from zero or logarithmic from one row, and picks whole-row ticks.
   `with_room` raises the top of the axis so a band stays free for the fit's
   note. The same background job fits a
   [`Gaussian`](../crates/core/src/plot/fit.rs) to the counts of the current
   selection's layer, or of all rows without one, by Levenberg-Marquardt least
   squares started from the moments. The
   [histogram pane](../crates/app/src/plot/histogram.rs) builds one `Shape` of
   bars, outline, fitted curve and note, one set of bars per layer with the
   smallest in front, paints the bars with quads and the lines with paths, and
   the PNG export draws the same `Shape`. While new bins are counted, it draws
   the previous bins at their own edges. Above the bars, the count of rows
   without a value takes the longest wording that fits beside the axis title or
   the legend.
9. [`plot/mod.rs`](../crates/app/src/plot/mod.rs) builds the frame that the
   plots and the histogram share: the header with its title, zoom, full-view and
   **Zoom** tool buttons, the drawing area and its mouse listeners.
   [`Ranges`](../crates/app/src/plot/range.rs) holds the typed minimum and
   maximum of each axis. It rewrites the fields when the view changes and sets
   the view when Enter applies them.

## Work off the UI thread

Every pass over all rows runs on GPUI's background executor: loading, building a
series or the histogram's values, rasters, histogram bins, the lasso and range
tests, selection statistics, sorting, listing the shown rows, evaluating
calculated columns and the filter. Each request of a Gaia query runs there too.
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
for them, or else only the rows that pass an active filter. The grid draws its
own scrollbars and moves the cursor row with the arrow, page, Home and End keys.
Rows are clipped to the area between the header and the scrollbars, so a click
on the header or a scrollbar never reaches a row hidden behind it.

The [column list](../crates/app/src/table/columns.rs) is a `uniform_list` of the
statistics. Each column gets one more line per layer, with the statistics of
that layer's rows and a swatch of its colour.

## Selecting rows

Each painted frame registers the mouse listeners of the plots and the histogram.
A press inside a plot starts a lasso, and a press inside the histogram starts a
range, once the pointer has moved four pixels, so a click or a double click
leaves the selection as it is. Each drag reports a point as a fraction of the
drawing area. Events that arrive between two frames reach the same listeners, so
a fast drag loses no points. A new lasso or range clears the one before it. A
press with Shift held, or with the pane's **Zoom** tool on, draws a box instead,
kept in the pane's `Pointer`. Its release calls the document's `zoom_to` with
the box's corners and selects no rows. A double press calls `reset_view`.
[`gesture.rs`](../crates/app/src/document/gesture.rs) holds the strokes, zoom
and pan of both kinds of pane.

On release, the document turns the fractions into data coordinates through the
pane's view and tests the rows on a background thread. A
[`Lasso`](../crates/core/src/select/lasso.rs) tests them in parallel with an
even-odd crossing count. It skips rows outside its bounding box and checks only
the edges in the row's horizontal band. An
[`Interval`](../crates/core/src/select/interval.rs) keeps the rows whose value
lies between its two ends, both included. A release without movement makes an
empty selection. The resulting
[`Selection`](../crates/core/src/select/selection.rs) is a mask with one entry
per row. The table scrolls to the first selected row.

A click on a table row selects that row, and the selection extends or toggles
from there. A click replaces a lasso or a range that is still being tested. It
does not change the list of shown rows: with only the selected rows shown, the
list changes on a lasso, a range, a restored or cleared selection, a sort or the
checkbox, so the rows stay in place while the user picks among them.

## Layers

[`selections.rs`](../crates/app/src/document/selections.rs) holds the saved
selections. Each `Saved` keeps its name, the mask it was saved with, that mask
under the active filter, a colour index and a visibility flag. A new saved
selection takes the first colour no other one uses.

`relayer` turns them into the document's `layers`: one `Layer` per visible saved
selection, in the order saved, then the current selection. The current selection
is left out when it is empty or when **Solo la selección** shows exactly it.
Each layer holds a name, an `Ink` and its rows as a shared mask. `relayer` runs
on every change to the selection, the saved selections or the filter. It bumps
the generation, so both plots shade every layer again and the histogram counts
each again, and it asks for the statistics of each layer. Every layer reaches
the plots, the histogram and the column list in its `Ink`'s colour.

[`summary.rs`](../crates/app/src/document/summary.rs) keeps those statistics,
keyed by the mask's `Arc` pointer. A mask already summarised is not counted
again, and an entry whose mask no layer uses is dropped. With **Solo la
selección**, the shown rows are one more entry, and `shown_stats` reads it in
place of the statistics of all rows. A pick inside the shown rows changes only
the selection. The shown rows get a new mask only when the mode, the scoped
selection or the filter changes, so a pick keeps their statistics.

**Combinar** applies [`Selection`](../crates/core/src/select/selection.rs)'s
`union`, `intersection`, `difference` or `complement` to the saved masks, not to
their filtered views, and saves the result like any selection.
[`workspace/selections.rs`](../crates/app/src/workspace/selections.rs) draws the
saved list and the combine controls in the sidebar.

## Interface

[`widgets`](../crates/app/src/widgets/mod.rs) holds the buttons, checkboxes,
tooltips, the [text input](../crates/app/src/widgets/input/mod.rs) and the
[expression field](../crates/app/src/widgets/completion.rs) that the workspace
builds on. The text input scrolls its text to keep the caret in view, and an
error turns its border red and underlines the part of the text at fault. A
single-line input submits on Enter. A multi-line input shows a fixed number of
rows, wraps its text at the input's width and scrolls with the wheel. Enter adds
a line, the arrow keys move between lines, and Ctrl+Enter (Cmd+Enter on macOS)
submits. [`layout.rs`](../crates/app/src/widgets/input/layout.rs) maps text
positions to points on the wrapped lines and back. The expression field wraps a
text input. From the word at the caret, or an open quoted name, it lists up to
eight matching columns, prefix matches first. Its key bindings apply only in the
`Completion > TextInput` context, and give the key back to the input when the
list is closed. [`workspace`](../crates/app/src/workspace) splits the window
into its [toolbar](../crates/app/src/workspace/toolbar.rs),
[sidebar](../crates/app/src/workspace/sidebar.rs), and one side panel at a time:
the [expressions panel](../crates/app/src/workspace/expressions.rs), the
[settings panel](../crates/app/src/workspace/settings.rs), the
[export panel](../crates/app/src/workspace/export.rs), the
[archive panel](../crates/app/src/workspace/archive/mod.rs) or the
[crossmatch panel](../crates/app/src/workspace/crossmatch/mod.rs). The archive
and crossmatch panels open without a table; the others need one. The panels
share the frame in [`panel.rs`](../crates/app/src/workspace/panel.rs). Every
control sets an accessible role and a label. Each pane has a minimum size, and
the panes shrink to it when the window narrows. GPUI takes a window's minimum
size only when it opens the window, so the minimum is the largest layout: every
pane at its minimum, the settings panel open and both notices shown, and never
narrower than the toolbar's buttons in one row. Notices and the toolbar's text
keep to one line, cut with an ellipsis, with the full text in a tooltip. The
column list of an axis or of the histogram, and the table and column lists of
the crossmatch panel, are list boxes from
[`menu.rs`](../crates/app/src/workspace/menu.rs): the arrow, Home and End keys
move through one, Enter chooses, and Escape closes it and returns focus to the
field. The bin count is a spin button that the − and + buttons step through a
fixed list from 10 to 500.

**Abrir archivo…** and Ctrl+O open the system file dialog through
[`rfd`](https://docs.rs/rfd), and so do the export buttons. On Linux the dialog
comes from the XDG desktop portal. The chosen file loads through the same path
as a file named on the command line.

## From text to values

```mermaid
flowchart LR
    columns[Columns] --> compile
    text[Text] --> lexer[parse::lexer] --> parser[parse::parse]
    parser --> node[Node] --> compile[compile::compile]
    compile --> tree[Num or Cond]
    tree --> eval[eval::numbers or eval::mask]
    eval --> output[Values or mask]
```

```rust
let mut columns = Columns::new(rows);
columns.insert("parallax", Column::Real(&parallax))?;
columns.insert("parallax_over_error", Column::Real(&over_error))?;

let keep: Vec<bool> =
    Condition::parse("parallax > 0 && parallax_over_error > 10", &columns)?.evaluate();
```

1. The caller builds [`Columns`](../crates/expr/src/columns.rs): a row count,
   then named slices it lends. A column is real (`f64`), integer (`i64`) or
   unsigned (`u64`), each with an optional null value, or logical (`bool`).
   `insert` refuses a column of another length or a name already present.
2. `Expr::parse` returns a number or a condition. `Number::parse` and
   `Condition::parse` ask for one of them
   ([`expr.rs`](../crates/expr/src/expr.rs)). The
   [lexer](../crates/expr/src/parse/lexer.rs) splits the text into tokens with
   byte ranges. The [parser](../crates/expr/src/parse/mod.rs) climbs the
   precedence levels by recursive descent and builds a
   [`Node`](../crates/expr/src/parse/ast.rs) tree. Each node keeps its byte
   range and its depth. A run of `+` and `-`, of `*`, `/` and `%`, of `and` or
   of `or` is one node with a list of operands. Parsing, compiling and
   evaluating loop over a list and recurse into nested nodes, so the parser
   refuses more than 50 levels of nesting. At that limit a debug build needs
   about 1 MiB of stack, below the 2 MiB of a Rust thread.
3. [`compile`](../crates/expr/src/compile/mod.rs) resolves each name through
   `Columns` and each call through the
   [function table](../crates/expr/src/compile/function.rs). It checks the types
   and builds a `Num` ([`number.rs`](../crates/expr/src/eval/number.rs)) or
   `Cond` ([`condition.rs`](../crates/expr/src/eval/condition.rs)) tree that
   borrows the column slices. A subtree of constants folds into one constant.
   Integer operands are integer columns and literals, and `+`, `-`, `*`, `%` and
   signs on them. They compile to an [`Exact`](../crates/expr/src/eval/exact.rs)
   tree that computes each row on `i128`. A comparison of two integer operands
   compares the exact values. In a number, an `Exact` tree converts only its
   result to `f64`. An overflow or a remainder by 0 gives a missing value. The
   first problem stops parsing with an [`Error`](../crates/expr/src/error.rs):
   an `ErrorKind` with its data and the byte range of the text at fault, which
   the app can word in any language.
4. `evaluate` splits the rows into chunks of 2,048 and evaluates the chunks in
   parallel with `rayon` ([`eval/mod.rs`](../crates/expr/src/eval/mod.rs)).
   Inside a chunk, each node fills a buffer for all the chunk's rows before its
   parent reads it, so each operator is one loop. A worker reuses its buffers
   through [`Scratch`](../crates/expr/src/eval/scratch.rs). A constant right
   operand is read as a scalar, with no buffer.

A number buffer holds finite values and NaN only, and its zeros are positive.
Loading turns NaN, infinities and null values into NaN, and every operator turns
a result that is not finite into NaN and −0 into 0
([`op.rs`](../crates/expr/src/eval/op.rs)). So `atan2` never sees a sign on a
zero. `pow`, `min` and `max` check for NaN themselves, because IEEE gives them a
number for some NaN operands. A condition buffer holds a
[`Truth`](../crates/expr/src/eval/truth.rs) per row, ordered false < unknown <
true. `and` takes the minimum, `or` the maximum and `not` reverses the order.
The mask is true where the truth is true.

## Calculated columns and the filter

```mermaid
flowchart LR
    panel[Expressions panel] --> check[scope::check]
    check --> derive[scope::derive]
    derive --> dataset[Dataset]
    dataset --> filter[scope::filter]
    filter --> passed[Passed rows]
    dataset --> source[Source]
    passed --> source
    source --> values[Values]
    passed --> stats[Statistics]
    picked[Picked rows] --> selection[Selection]
    passed --> selection
```

1. The [expressions panel](../crates/app/src/workspace/expressions.rs) sends the
   document a column's definition, a `Calculated` with a name, an optional unit
   and a text, or the filter's text.
2. [`scope::check`](../crates/app/src/document/scope.rs) runs on the UI thread
   and evaluates nothing. A new or edited name must differ from every other
   column name, ignoring case. Each definition must parse as a number over the
   file's columns and the definitions before it, and the filter as a condition
   over all of them. The first failure is a `Problem` that names the definition
   or the filter it breaks.
   [`text/expression.rs`](../crates/app/src/text/expression.rs) words it in
   Spanish with its place in the text.
3. [`calculated.rs`](../crates/app/src/document/calculated.rs) starts a
   background job. `scope::derive` clones the table, which shares its columns
   through `Arc`, drops the calculated columns from the first changed one on,
   and evaluates the definitions from there in order. Each result is a real
   column pushed after the file's `base` columns, so everything that reads a
   column reads it. `Dataset::with_table` keeps the statistics of the columns it
   kept and computes those of the new ones. Until the job ends, the document
   answers another change with `Problem::Busy`. A plot axis, the histogram or
   the sort on a deleted column goes back to its default, and those on later
   columns move down by one.
4. [`filter.rs`](../crates/app/src/document/filter.rs) evaluates the condition
   on a background thread into a `Selection` of the rows that pass, then
   computes their statistics. New calculated columns run the filter again.
5. While the filter is active, the document's
   [`Source`](../crates/app/src/document/series.rs) carries the passed rows and
   a revision. `Values::new` sets the value of every other row to NaN, so the
   plots and the histogram draw it as a missing value, and the histogram leaves
   those rows out of its count of rows without a value. Each new revision
   rebuilds every series and the histogram's values, and keeps a pane's view
   when the full view of the new values is the same. The column list shows the
   statistics of the passed rows, and the table lists only them.
6. The document keeps the rows the user picked apart from the selection. The
   selection is the picked rows that pass the active filter, so turning the
   filter off brings the hidden picked rows back.

## Exporting

```mermaid
flowchart LR
    panel[Export panel] --> dialog[Save dialog]
    dialog --> document[Document]
    document --> rows[table::visible]
    rows --> writer[fits::write or ecsv::write]
    document --> sketch[plot::Sketch]
    sketch --> figure[Figure]
    figure --> png[figure::write_png]
    writer --> replace[save::replace]
    png --> replace
    replace --> outcome[Outcome]
```

1. The [export panel](../crates/app/src/workspace/export.rs) keeps the chosen
   format and set of rows. The filtered rows are disabled while no filter is
   active, and the selected rows while nothing is selected. A disabled choice
   falls back to all rows. The save dialog suggests the table's name with a
   suffix for the set or the plot, and adds the format's extension when the
   chosen name has none.
2. [`Document::export_table`](../crates/app/src/document/export.rs) lists the
   rows with [`visible`](../crates/core/src/table/order.rs), the same function
   that lists the table's rows, so the file holds the rows in the table's order.
   All rows ignore the filter, the filtered rows are the rows that pass it, and
   the selected rows are the selection, which already lies inside the filter.
   The writer reads the document's table, whose calculated columns are real
   columns after the file's columns. **Crear tabla** lists the same rows, copies
   them with [`Table::take`](../crates/core/src/table/mod.rs) on a background
   thread, and opens the copy as a new `Document` through `Loaded::new`, whose
   stem is the whole name of a table without a file.
3. For a plot, [`Sketch::new`](../crates/app/src/plot/figure.rs) takes, on the
   UI thread, the pane's title, its series or values, its view, its bin settings
   and the layers, all shared through `Arc`. `Sketch::draw` runs on the
   background thread. It shades a density image at the figure's pixel size or
   counts the histogram's bins, then fills a
   [`Figure`](../crates/core/src/figure/mod.rs) with the same ticks, axis
   titles, legend and caption as the pane on screen, and the theme's colours and
   text sizes.
4. Each job runs on the background executor. The document counts the jobs in
   flight and stores the outcome of the last one to finish: the path written, or
   a `WriteError` that [`text/export.rs`](../crates/app/src/text/export.rs)
   words in Spanish.

[`save::replace`](../crates/core/src/save/mod.rs) writes every export. It
creates a temporary file named `.skytable-*.part` in the target's directory,
writes through a 1 MiB buffer, syncs the file and renames it over the target.
When any step fails, the temporary file is removed and the target is untouched.
Both table writers encode the rows in blocks of 16,384 in parallel, 64 blocks at
a time, and write the blocks in order.

[`fits::write`](../crates/core/src/fits/write.rs) writes an empty primary HDU
and one binary table. A real column is stored as `E` or `D`, as the file had it,
and a calculated column as `D`, with NaN for a missing value. An integer column
keeps the [`Width`](../crates/core/src/table/mod.rs) it was read with: 8, 16, 32
or 64 bits, signed or unsigned, written with the `TFORM` and `TZERO` that FITS
uses for it, and with its `TNULL`. An unsigned 64-bit column is stored as `K`
with `TZERO` = 2^63. Before it writes, it checks that every name and unit is
printable ASCII that fits on one header card, and that every integer value fits
its width. Each problem is a `WriteError` that names the column.

[`ecsv::write`](../crates/core/src/ecsv/mod.rs) writes ECSV 1.0: a commented
YAML header with each column's name, unit and datatype, a header row, then one
line per row. Reals are written with `ryu`, the shortest text that reads back to
the same value, and integers with `itoa`. A missing value, or an infinity, is an
empty field.

[`figure::write_png`](../crates/core/src/figure/mod.rs) draws a `Figure` on a
software RGBA canvas and encodes it with `png`. The layout is 800 × 600 points
at scale 2, so the image is 1600 × 1200 pixels. The plot frame takes its margins
from `figure::INSET`, the same margins the panes use on screen. Text is drawn
with `ab_glyph` in the bundled IBM Plex Sans. A title that does not fit ends in
an ellipsis, and the caption takes the longest of its wordings that fits beside
the axis title.

## Look

[`theme.rs`](../crates/app/src/theme.rs) holds the colours, the text sizes and
the font. The colours are OKLCH steps: a cool neutral for surfaces, text and
density, one blue for the selection and focus, an amber for warnings, and a red
for errors. Saved selections take six hues at one lightness and chroma, chosen
away from the blue of the current selection, so each reads on the grey density
and none is taken for it. A saved selection is never told by its colour alone:
its name sits beside its swatch in the sidebar and the statistics. The font is
IBM Plex Sans, bundled in the core crate's
[`assets/fonts`](../crates/core/assets/fonts) under its own licence, so the
window and the exported images use the same files.
[`text`](../crates/app/src/text/mod.rs) holds the Spanish interface text and
formats counts and error messages.

## Querying the Gaia archive

`skytable-archive` talks to a TAP service: `Client::gaia` to the Gaia archive at
`https://gea.esac.esa.int/tap-server/tap`, and `Client::vizier` to CDS VizieR at
`https://tapvizier.cds.unistra.fr/TAPVizieR/tap`. It runs each query as an
asynchronous UWS job, anonymously. Every request carries the user agent
`skytable/<version>` and no account or personal data. The calls block, so the
caller runs them on a background thread.

```mermaid
flowchart LR
    query[Query] --> submit[POST async]
    submit --> job[Job]
    job --> phase[GET phase]
    phase -->|QUEUED, EXECUTING, SUSPENDED| phase
    phase -->|COMPLETED| result[GET results/result]
    phase -->|ERROR| summary[GET job]
    result --> part[temporary file]
    part --> rows[row count]
    rows --> file[FITS file]
```

[`Client::run`](../crates/archive/src/client/mod.rs) chains the steps, and each
step is also public:

1. `submit` posts the [`Query`](../crates/archive/src/tap/query.rs) with
   `LANG=ADQL`, `RESPONSEFORMAT=fits`, `MAXREC` set to the query's row limit,
   and `PHASE=RUN`. The archive answers 303 with the job's URL in `Location`,
   which becomes a [`Job`](../crates/archive/src/uws/job.rs).
2. `poll` reads the job's `phase` once. It returns `QUEUED`, `EXECUTING`,
   `SUSPENDED`, the phases from which the archive moves the job on by itself,
   and `COMPLETED`. Any other phase becomes an `Error`. `wait` polls until
   `COMPLETED`, with the pauses of a
   [`Backoff`](../crates/archive/src/client/backoff.rs): 250 ms after the first
   read, doubling up to 4 s.
3. `download` streams `results/result` in 64 KiB blocks into a temporary file in
   the target's directory. It reads the row count from the first binary table
   header with `fitsrs`, then renames the file onto the target path
   ([`result/save.rs`](../crates/archive/src/result/save.rs)). The job's UWS
   document gives the result's size in bytes but no row count. So while the
   blocks arrive, `download` parses the header from the first bytes, up to 4
   MiB, and writes the rows received and the total to the caller's
   [`Progress`](../crates/archive/src/result/progress.rs). A row counts as
   received once all its bytes have arrived
   ([`result/rows.rs`](../crates/archive/src/result/rows.rs)).
4. `run` deletes the job on the archive before it returns, whatever the outcome.
   `abort` sets the phase to `ABORT` and keeps the job.

[`Fetched`](../crates/archive/src/result/mod.rs) holds the row count and
`truncated`. The archive's FITS result has an empty primary HDU and no
`QUERY_STATUS`, so `truncated` is true when the table holds exactly the row
limit. A query whose answer has exactly that many rows also counts as truncated.

A [`Cancel`](../crates/archive/src/cancel.rs) is a flag the caller sets from any
thread. `wait` checks it before each phase read and wakes from its pause when it
is set. `download` checks it before each block and before the rename. A request
already sent finishes first. Connecting times out after 20 s, and each read
after 60 s. When a download fails or is cancelled, the temporary file is removed
and the target path is untouched.

Each failure is a variant of [`Error`](../crates/archive/src/error.rs), so the
app can word it in Spanish:

- `Query`: the job ended in `ERROR`, or a request was answered with a VOTable
  error document. `message` is the archive's own text, from the job's
  `errorSummary` or from the job's `error` document.
- `Status`: an HTTP error status without an error document, such as 503 when the
  archive is overloaded.
- `Network`: no connection, a DNS or TLS failure, a timeout, or a body cut off.
- `Protocol`: an answer outside TAP and UWS, such as no job URL, an unknown
  phase, or a result that is not a FITS binary table.
- `Aborted`: the job ended in `ABORTED`.
- `Archived`: the job ended in `ARCHIVED`, so its result is gone.
- `Stalled`: the job is in `PENDING`, `HELD` or `UNKNOWN`. The archive will not
  run it on its own, or no longer knows it. `phase` names which.
- `Cancelled`: the caller set the `Cancel` flag.
- `Io`: the result could not be written.

The tests in [`tests/client.rs`](../crates/archive/tests/client.rs) drive the
client against a local [fake archive](../crates/archive/src/fake/mod.rs). It
replays responses recorded from the Gaia archive, kept in
[`src/fake/fixtures`](../crates/archive/src/fake/fixtures), so the tests need no
network. The crate's `fake` feature exports it, and the app's tests use it to
drive the archive panel.

[`Resolver`](../crates/archive/src/sesame.rs) asks CDS Sesame for a name's
position with one GET. Sesame tries Simbad, NED and VizieR in turn and answers
in plain text. The resolver reads the `%J` line's two decimal angles, so an
answer without one means the name is unknown, `Ok(None)`. A failed request is
the same `Error` as a query's.

[`XMatch`](../crates/archive/src/xmatch.rs) posts a table's positions to CDS
X-Match and returns the VOTable it answers with. It uploads each row's number,
so the caller can pair an answer row with the row that asked for it.

## Crossmatching tables

```mermaid
flowchart LR
    a[Table A] --> pa[Side::points]
    b[Table B] --> pb[Side::points]
    pb --> grid[Grid]
    pa --> search[crossmatch]
    grid --> search
    search --> matches[Matches]
    matches --> join[join]
    join --> table[Table]
```

```rust
let gaia = Side { table: &gaia, lon: "ra", lat: "dec" };
let twomass = Side { table: &twomass, lon: "raj2000", lat: "dej2000" };

let matches = crossmatch(&gaia, &twomass, 1.0, Mode::Best, &Cancel::new())?;
let options = Join { prefix: "tmass", separation: "separation", outer: true };
let joined = join(gaia.table, twomass.table, &matches, &options)?;
```

1. [`Side::points`](../crates/xmatch/src/matching/side.rs) reads a table's
   longitude and latitude columns, in degrees, as `f64` with NaN for a missing
   value. It turns each row into a unit vector, a
   [`Point`](../crates/xmatch/src/sky/point.rs). A row whose longitude is not
   finite, or whose latitude is not between −90° and 90°, has no point and never
   matches. Unit vectors have no seam at right ascension 0° and no singularity
   at the poles, so no later step treats either as a special case.
2. [`Grid`](../crates/xmatch/src/sky/grid.rs) indexes table B. It cuts the cube
   around the unit sphere into cubic cells at least as wide as the chord of the
   radius, so every point within the radius lies in the 27 cells around the
   query's cell. Each point's three cell indices pack into one 63-bit key, and
   the points are sorted by key in parallel. The three cells along the last axis
   are adjacent in key order, so 9 binary searches find the 27 cells. Cells are
   never narrower than about 0.2″, so each index fits in 21 bits.
3. [`crossmatch`](../crates/xmatch/src/matching/mod.rs) splits table A into
   chunks of 4,096 rows and searches the chunks in parallel with `rayon`. The
   separation of a candidate is `atan2(|a × b|, a · b)`, Vincenty's form, which
   keeps its precision at small separations, where `acos(a · b)` loses it. A
   pair matches when its separation in arcseconds is at most the radius. The
   [`Mode`](../crates/xmatch/src/matching/mod.rs) picks the answer:
   - `Best`: for each row of A, the nearest row of B. A tie goes to the first
     row of B.
   - `All`: every pair, nearest first within each row of A, then by row of B.
   - `Unmatched`: the rows of A with no row of B within the radius, including
     the rows without a position.

   Pairs and rows come in the order of table A.

4. A [`Cancel`](../crates/xmatch/src/cancel.rs) is a flag the caller sets from
   any thread. `crossmatch` checks it after reading the positions, between the
   steps of building the grid and before each chunk, and returns
   `Error::Cancelled` once it is set. A chunk already started finishes first.
5. [`join`](../crates/xmatch/src/join/mod.rs) builds a core `Table` from pairs:
   the columns of A, the columns of B named `<prefix>_<name>`, and a real column
   of separations with the unit `arcsec`, under the name the caller gives. Rows
   follow table A. An outer join adds each row of A without a pair once, with
   missing B cells and a missing separation. A missing real cell is NaN. A
   missing integer cell takes the column's null. A column without one gets the
   smallest value of its width that no row uses, and a column that uses every
   value moves to the next wider width
   ([`null.rs`](../crates/xmatch/src/join/null.rs)). An unsigned column without
   a null takes the largest `u64`, or the smallest value no row uses when a row
   holds it. From `Matches::Unmatched`, the joined table is the columns of A at
   those rows. `join` refuses two column names that are equal ignoring case, and
   a pair or row outside its table.

[`tests/reference.rs`](../crates/xmatch/tests/reference.rs) checks each mode
against a brute-force search over every pair of 2,000 random rows, some without
a position, clustered across right ascension 0°, at both poles and at one other
place. It runs at radii of 0.15″, 3″ and 40″, the first below the grid's
smallest cell, and expects the same pairs and separations, bit for bit.

## The archive panel

```mermaid
flowchart LR
    panel[Archive panel] --> query[Query]
    query --> submit[Client::submit]
    submit --> poll[Client::poll]
    poll -->|QUEUED, EXECUTING, SUSPENDED| timer[Backoff timer]
    timer --> poll
    poll -->|COMPLETED| download[Client::download]
    download --> folder[temporary folder]
    folder --> read[fits::read_path]
    read --> units[name_magnitudes]
    units --> loaded[Loaded::from_file]
    loaded --> document[Document]
    document --> sidebar[Sidebar]
```

1. The [panel](../crates/app/src/workspace/archive/mod.rs) checks its two fields
   when the query is run: the ADQL text must not be empty, and the row limit
   must be a whole number from 1 to `GAIA_ROW_CAP`, the 3 000 000 rows at which
   the archive stops an anonymous query. Above that cap a result would be cut
   off with no sign, because the truncation check compares the rows with the
   limit. A field that fails shows its error above its input, and nothing is
   sent.
2. [`query::fetch`](../crates/app/src/workspace/archive/query.rs) runs on the UI
   thread as an async task. Each request runs on the background executor, and
   the pause between two reads of the phase is an executor timer, so a test can
   advance it. After each read the panel shows the phase. A second task wakes
   the panel every second while the query runs. The panel then shows the seconds
   since the start, read from the executor's clock, and during the download the
   rows in the query's `Progress`.
3. The result downloads into a temporary folder and is read by the same FITS
   reader as a file. `name_magnitudes` then gives the unit `mag` to each
   unitless column whose name ends in `_abs` or `_mag`, because a column the
   query computes carries no unit. It takes each column out of its `Arc`, so no
   data is copied. `Loaded::from_file` is passed `truncated` from the client's
   `Fetched`, because the archive's FITS result has no `QUERY_STATUS`. The
   folder is removed once the table is in memory.
4. Once the archive has accepted a job, the panel deletes it whether the query
   succeeded, failed or was cancelled. The delete runs on the background
   executor, and its outcome is ignored.

Each query gets the next number of the session, which also names its table.
**Cancelar** sets the query's `Cancel` flag and clears the running query at
once, so a result that arrives later is dropped by its number. The task stops at
its next check: before a phase read, or inside the download.
[`text/archive.rs`](../crates/app/src/text/archive.rs) words each `Error` in
Spanish. A `Query` error shows the archive's own message. The query and the row
limit are the text of the panel's two inputs, which live in the workspace and
are not saved, so they last until the app closes.

The cone form ([`form.rs`](../crates/app/src/workspace/archive/form.rs)) only
writes text into the ADQL input.
[`cone.rs`](../crates/app/src/workspace/archive/cone.rs) holds the pure part:
the `Cone` that becomes ADQL, the built-in clusters, and the parsing of a typed
number. Each cluster's radius keeps its cone under the default limit of 100 000
rows of Gaia DR3.

The panel's **Servicio** picks which `Client` runs the query and which ADQL the
cone writes: `adql` for Gaia DR3, `adql_vizier` for a VizieR table's `RAJ2000`
and `DEJ2000`. A name outside the built-in clusters goes to the `Resolver` on
the background executor. Each lookup gets a number, and an answer whose number
is no longer the current one is dropped.

## The crossmatch panel

```mermaid
flowchart LR
    panel[Crossmatch panel] --> request[Request]
    request --> job[job::run]
    job --> crossmatch[crossmatch]
    crossmatch --> join[join]
    join --> loaded[Loaded::new]
    loaded --> document[Document]
    document --> sidebar[Sidebar]
```

1. The [panel](../crates/app/src/workspace/crossmatch/mod.rs) resolves its two
   operands on every frame. Table A is the table picked for it, or the first
   open table. Table B is the table picked for it, or the first open table that
   is not A. A pick is kept by the document's entity id, so it follows its table
   when another table closes. A picked table that has closed asks to be picked
   again.
2. Each operand's longitude and latitude are the columns picked by name, or else
   the first sky pair that [`plot::sky`](../crates/core/src/plot/axes.rs) finds:
   `ra` and `dec`, then the other names catalogues use. Picking another table
   clears its operand's column picks.
3. **Cruzar** builds a
   [`Request`](../crates/app/src/workspace/crossmatch/job.rs) from the resolved
   operands. The radius accepts a decimal comma or point. A missing column, an
   unreadable radius or an empty prefix shows its error above its field, and
   nothing runs. The request holds each document's `Dataset`, so it crosses
   every row, whatever the filter and the selection, with the calculated
   columns.
4. [`job::run`](../crates/app/src/workspace/crossmatch/job.rs) runs on the
   background executor. It calls `crossmatch`, then `join`, and hands the joined
   table to `Loaded::new`, which computes the statistics and default plots as
   for a file. The separation column is named `separation_<prefix>`, so every
   name clash, such as joining a table that already holds the columns of an
   earlier crossmatch, is fixed by changing the one prefix field.
5. The result opens as a new `Document` named `cruce-<n>`, the same way a loaded
   file does, and the panel shows the number of matches and the rows opened.

Each run gets the next number of the session, which also names its table.
**Cancelar** sets the run's `Cancel` flag and clears the running run at once, so
a result that arrives later is dropped by its number. `job::run` checks the flag
after `crossmatch` and after `join` too, so a cancelled run never builds a
document. [`text/crossmatch.rs`](../crates/app/src/text/crossmatch.rs) words
each `Error` in Spanish. `Error::Radius` shows above the radius and
`Error::Duplicate` above the prefix; any other error shows below **Cruzar**.
With no open table the panel says why it cannot run, and **Cruzar** is disabled.

Instead of table B, the request can name a VizieR catalogue. `job::run` then
sends A's positions to CDS X-Match and
[`remote::read`](../crates/app/src/workspace/crossmatch/remote.rs) turns the
answer into the same pairs and a catalogue table, which `join` reads as table B.
