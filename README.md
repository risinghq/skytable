# skytable

skytable is a desktop app for exploring star tables, such as Gaia query results.
It opens FITS binary tables, or queries the ESA Gaia archive, and shows each
table in a single window: the rows, the statistics of every column, two linked
density plots and a histogram. It crossmatches two open tables by sky position
into a new table. It saves a table, or the rows you picked, as FITS or CSV, and
a plot as a PNG image. Its interface is in Spanish.

## Install

Install [mise](https://mise.jdx.dev), then build the app:

```sh
mise install
cargo build --release -p skytable
```

On Linux, the build needs these system libraries (Debian and Ubuntu names):

```sh
sudo apt-get install libfontconfig-dev libfreetype-dev libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev
```

## Run

Open one or more tables by naming them on the command line:

```sh
target/release/skytable gaia.fits
```

Without a file name, the window opens empty. **Abrir archivo…** or Ctrl+O opens
a file dialog. On Linux, the dialogs to open and to export a file need an XDG
desktop portal, such as `xdg-desktop-portal-gtk`. **Archivo**, or **Consultar el
archivo de Gaia** in the empty window, opens the Gaia query panel, which needs
network access.

## Test

```sh
mise run check
```

## Features

- Reads a FITS binary table. Takes column names and units from the header, and
  reads TSCAL, TZERO and TNULL. Text, logical, complex and array columns are
  skipped.
- Warns when a Gaia result was cut off at the archive's row limit, because the
  sky shape of a truncated result is not representative. A file says so with
  `QUERY_STATUS` set to `OVERFLOW`. A query from the window counts as truncated
  when it returns exactly its row limit.
- Lists the open tables and the saved selections in a sidebar. The sidebar, the
  plots, the table and the column list sit in panes you resize by dragging the
  lines between them.
- Shows every row in a table that scrolls through millions of rows. Each header
  gives the column's name and unit. A click on a header sorts by that column,
  ascending and then descending, and a third click restores the file order.
  Missing values sort last. A missing value shows as a dash.
- Lists each column's unit, minimum, maximum, mean, median and number of missing
  values. With a selection, a second line gives the same figures for the
  selected rows.
- Draws a colour-magnitude diagram (`bp_rp` against `phot_g_mean_mag`) and a sky
  plot (`ra`, `dec`) when the table has those columns. Otherwise it picks two
  pairs of numeric columns that vary. **Gráficos** chooses the column of each
  axis, with the mouse or with Enter and the arrow keys, and inverts an axis.
- Shades each plot by point density on a logarithmic scale, so dense regions
  keep their structure and a single point stays visible.
- Draws a histogram of one numeric column, by default the magnitude of the first
  plot. **Gráficos** chooses its column and its number of bins, and shows the
  counts on a logarithmic axis. Rows without a value are left out and counted
  above the bars. With a selection, the selected rows of each bin are drawn over
  all its rows.
- Zooms each plot and the histogram with the mouse wheel or the − and + buttons,
  and pans them by dragging with the right or middle button. The histogram zooms
  and pans along its values, bins the rows in view, and fits its count axis to
  the tallest bin. **Vista completa** shows every row again.
- Selects rows with a lasso drawn in either plot, a range dragged on the
  histogram, or a click on a table row. Ctrl+click (Cmd+click on macOS) adds or
  removes a row, and Shift+click or Shift+↑↓ extends the selection. The
  selection is highlighted in both plots, the histogram and the table, and
  **Solo la selección** hides the other rows. Escape or **Limpiar selección**
  clears it.
- Saves a selection under a name while the table is open. A click on a saved
  selection brings it back.
- Adds calculated columns under **Expresiones**, such as the absolute magnitude
  `phot_g_mean_mag + 5 * log10(parallax) - 10`, with a name and an optional
  unit. A calculated column works like a column of the file: in the table, the
  statistics, sorting, the plot axes, the histogram and later expressions. It
  can use the file's columns and the calculated columns listed above it.
  **Editar** changes it and × deletes it, unless another column or the filter
  uses it. Calculated columns last while the table is open.
- Filters rows with a condition under **Expresiones**, such as
  `parallax > 0 && parallax_over_error > 10`. The table, the plots, the
  histogram and the statistics then show only the rows that pass, and the panel
  says how many pass. A row whose value is missing never passes. **Filtro
  activo** turns the filter off and on again.
- Combines the filter with the selection: the selected rows are the rows you
  picked that also pass the filter. Picked rows that the filter hides stay
  picked and come back when the filter is off. **Guardar selección** saves the
  rows that are selected.
- Explains an invalid expression in Spanish above its input, with the place
  where it fails, and marks that place under the text. While you type a name, a
  list offers the columns that match. Tab, a click, or the arrow keys and Enter
  take one. [Expressions](docs/expressions.md) describes the language.
- Exports the open table under **Exportar**, as FITS or as CSV: all rows, the
  rows that pass the filter, or the selected rows. The rows keep the table's
  order, and the calculated columns are included. A FITS file keeps each
  column's name, type, unit and missing values, and opens again in skytable.
  FITS allows only names and units in plain ASCII of up to 68 characters, so a
  table with a column outside that limit exports as CSV only.
- Writes CSV in the
  [ECSV](https://github.com/astropy/astropy-APEs/blob/main/APE6.rst) format: a
  commented header gives each column's type and unit, and a missing value is an
  empty field. Python reads it with astropy:

  ```python
  from astropy.table import Table

  stars = Table.read("gaia-filtradas.ecsv")
  ```

  astropy picks the format from the `.ecsv` extension. For a file with another
  name, pass `format="ascii.ecsv"`.

- Exports each plot and the histogram as a 1600 × 1200 PNG image with its title,
  axes, ticks and labels.
- Writes every export in the background. The file appears only once it is
  complete, so a failed export leaves an existing file as it was, and the panel
  says in Spanish why it failed.
- Runs an ADQL query on the ESA Gaia archive under **Archivo**, and opens the
  result as a new table, like a file. **Usar el ejemplo de las Pléyades** fills
  in a cone search of Gaia DR3: the stars brighter than G = 15 within 0.5° of
  the Pleiades. **Límite de filas** caps the rows the archive returns, 2000 by
  default. **Ejecutar consulta** or Ctrl+Enter (Cmd+Enter on macOS) sends the
  query, the panel shows the job's phase, and **Cancelar** stops it. Each result
  is named after its query's number, such as `gaia-1.fits`, and stays in memory
  until **Exportar** writes it to a file.
- Shows the archive's own message when it rejects a query, says in Spanish when
  the archive cannot be reached, and warns when a result holds exactly its row
  limit. A failed or cancelled query opens no table. The panel keeps the last
  query and limit until the app closes. Queries are anonymous: each request
  names the client as `skytable` and its version, and carries no personal data.
- Crossmatches two open tables by sky position under **Cruce**. You pick table A
  and table B, the longitude and latitude column of each in degrees (`ra` and
  `dec`, or another known pair, are chosen for you), and a radius in arcseconds,
  1.0 by default. **Mejor coincidencia por fila de A** joins each row of A to
  the nearest row of B within the radius, **Todos los pares** joins it to every
  row of B within the radius, and **Filas de A sin coincidencia** keeps the rows
  of A that have none. The joined table holds A's columns, then B's columns
  named with a prefix (`b_ra` with the default prefix `b`), then the separation
  of each pair in arcseconds (`separation_b`). **Incluir las filas de A sin
  coincidencia** keeps the rows of A without a match, with empty B columns. All
  rows take part, whatever the filter, and calculated columns come along.
- Runs a crossmatch in the background: **Cruzar** starts it, **Cancelar** stops
  it, and the panel says how many rows or pairs matched. The result opens as a
  new table named `cruce-1`, `cruce-2` and so on, and stays in memory until
  **Exportar** writes it to a file. A failed or cancelled crossmatch opens no
  table, and the panel says in Spanish what to fix. With fewer than two open
  tables, the panel says why it cannot run.

## More

- [Expressions](docs/expressions.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Development](docs/development.md)

skytable is licensed under the [LGPL-2.1-or-later](LICENSE).
