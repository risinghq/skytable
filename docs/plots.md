# Plots and the histogram

Every table opens with two density plots and a histogram. **Gráficos** opens
their settings.

![A colour-magnitude diagram, the proper motions of M4 and a parallax histogram](images/overview.png)

## Scatter plots

The first plot is a colour-magnitude diagram (`bp_rp` against `phot_g_mean_mag`)
and the second a sky plot (`ra`, `dec`) when the table has those columns.
Otherwise skytable picks two pairs of numeric columns that vary.

Each plot shades its points by density on a logarithmic scale, so dense regions
keep their structure and a single point stays visible. Magnitude grows downward
and right ascension grows leftward.

Under **Gráficos**, **Eje X** and **Eje Y** choose the column of each axis, with
the mouse or with Enter and the arrow keys. **Invertir el eje x** and **Invertir
el eje y** flip an axis, and **Restablecer ejes** returns to the first pair.

## Histogram

The histogram counts one numeric column, by default the vertical column of the
first plot. Under **Gráficos**, **Columna** chooses the column, **Intervalos**
the number of bins, and **Recuento en escala logarítmica** shows the counts on a
logarithmic axis. Rows without a value are left out and counted above the bars.
With a selection, the selected rows of each bin are drawn over all its rows.

![The parallax histogram of a selection drawn over all rows](images/hero.png)

## Zoom and pan

| Do                                     | To                    |
| -------------------------------------- | --------------------- |
| Turn the mouse wheel, or press − and + | Zoom around the mouse |
| Drag with the right or middle button   | Pan                   |
| Press **Vista completa**               | Show every row again  |

The histogram zooms and pans along its values, bins the rows in view, and fits
its count axis to the tallest bin.

[Export](export.md) saves each plot as a PNG image.
