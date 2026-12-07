# Plots and the histogram

Every table opens with two density plots and a histogram. **Gráficos** opens
their settings.

![A colour-magnitude diagram, the proper motions of M4 and a parallax histogram](images/overview.png)

## Scatter plots

The first plot is a colour-magnitude diagram (`bp_rp` against `phot_g_mean_mag`)
and the second a sky plot (`ra`, `dec`) when the table has those columns.
Otherwise skytable picks two pairs of numeric columns that vary.

Each plot shades its points by density on a logarithmic scale, so dense regions
keep their structure. Every point grows by one screen pixel on each side, so a
single row, or thousands of rows at one value, draws as a dot three pixels wide.
A cell holding rows of a shown [selection](selections.md) is tinted with that
selection's colour, more strongly the larger their share of the cell. Magnitude
grows downward and right ascension grows leftward.

Under **Gráficos**, **Eje X** and **Eje Y** choose the column of each axis, with
the mouse or with Enter and the arrow keys. **Invertir el eje x** and **Invertir
el eje y** flip an axis, and **Restablecer ejes** returns to the first pair.

Axis titles and table headers write units for reading: `mas.yr**-1` shows as
`mas/yr`, `km s-1` as `km/s` and `arcsec**2` as `arcsec²`. The column list, the
column statistics and exported tables keep the unit as the file wrote it.

## Histogram

The histogram counts one numeric column, by default the vertical column of the
first plot. Under **Gráficos**, **Columna** chooses the column, **Intervalos**
the number of bins, and **Recuento en escala logarítmica** shows the counts on a
logarithmic axis. Rows without a value are left out and counted above the bars.
Each shown [saved selection](selections.md) and the current selection are drawn
over all rows of each bin in their own colours, the smallest in front, and a
legend names them.

**Normalizar** divides each set of bars by its tallest bin, so the peak reaches
1 and the axis reads **Fracción del máximo**. With a selection, the selected
rows and all rows each reach 1, and a line outlines all rows behind the
selection.

**Ajuste gaussiano** fits a Gaussian to the bins in view and draws it over the
bars. The fit is least squares on the bin counts: of the selected rows when
there is a selection, and of all rows otherwise. The plot and the settings show
the fitted mean μ and width σ, and the count axis leaves room above the bars for
them. A fit needs at least three bins with rows.

![A Gaussian fitted to the parallax of the M4 selection](images/fit.png)

## Zoom and pan

| Do                                                       | To                      |
| -------------------------------------------------------- | ----------------------- |
| Drag a rectangle with Shift held, or with **Zoom** on    | Zoom to the rectangle   |
| Turn the mouse wheel, or press − and +                   | Zoom around the mouse   |
| Drag with the right or middle button                     | Pan                     |
| Type a minimum and a maximum under **Rango de los ejes** | Show exactly that range |
| Double-click, or press **Vista completa**                | Show every row again    |

**Zoom** in each pane's header keeps the rectangle on for plain drags, in place
of the lasso or the histogram range. On the histogram the rectangle covers the
full height and sets only the range of values.

A plot first shows the 0.1 to 99.9 percentile range of each axis, so a few
outliers do not squeeze the data into a corner. The histogram first shows the
same range of its column.

Under **Gráficos**, **Rango de los ejes** gives the minimum and the maximum of
each axis in view. Type a number, with a point or a comma for decimals, and
press Enter to apply it. A minimum that is not below the maximum, or text that
is not a number, is named under the fields and the view stays. **Escala
automática** returns to the first view.

The histogram zooms and pans along its values, bins the rows in view, and fits
its count axis to the tallest bin.

![A rectangle drawn with Shift held over the proper motions of M4](images/box-zoom.png)

[Export](export.md) saves each plot as a PNG image, with the fitted curve when
**Ajuste gaussiano** is on.
