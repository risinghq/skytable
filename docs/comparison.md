# Comparison with TOPCAT

TOPCAT is the standard tool for this work. This page says where skytable stands
against it, measured on the five [workflows](workflows/README.md) from Mark
Taylor's TOPCAT tutorial and from Caballero (2018). The timings come from the
workflow tests and from the release build with `SKYTABLE_TIMING=1`.

## Results

| Workflow                                    | Finished                 | Actions | Time   | Expected                               | Measured                                                  |
| ------------------------------------------- | ------------------------ | ------- | ------ | -------------------------------------- | --------------------------------------------------------- |
| [M4](workflows/m4.md)                       | Yes                      | 32      | 18.3 s | 0.5 mas, 1.85 kpc                      | 0.535 mas, 1.87 kpc                                       |
| [Hyades](workflows/hyades.md)               | Up to the 3-D step       | 68      | 53.7 s | 21 mas, 47 pc, UVW (−42, −19, −1) km/s | 20.87 mas, 47.9 pc, UVW medians (−42.1, −19.2, −1.3) km/s |
| [Shifted copy](workflows/crossmatch.md)     | Yes                      | 48      | 17.5 s | 0.4″ for every row                     | 0.400″, 5822 of 5822 rows                                 |
| [sigma Orionis](workflows/sigma-orionis.md) | Yes, with a lower number | 11      | 11.6 s | 2.56 mas, 390 pc                       | 2.28 mas, 439 pc                                          |
| [Local HR diagram](workflows/hr-diagram.md) | Yes                      | 14      | 56.5 s | about 300 000 rows                     | 306 517 rows, 3 sequences                                 |

An action is a click, a typed field, a wheel notch or a key. The time includes
the archive query, which is most of it.

## Where skytable is ahead

- **One window.** The rows, the statistics, two plots and the histogram sit side
  by side and follow one selection. TOPCAT opens a window per plot and per tool.
- **Speed after the query.** In the release build 306 517 rows load in 175 ms.
  Every later step took under 25 ms: a calculated column over those rows takes 7
  ms, a filter 1 ms, a lasso 0.5 ms and a 5822 × 5822 crossmatch 8 ms.
- **Density first.** Every scatter plot shades by density on a log scale, so the
  HR diagram's 253 000 stars show their sequences without settings. TOPCAT has
  density shading too, as an option.
- **Selection statistics in place.** Each column shows the statistics of all
  rows and, below them, of the selection. TOPCAT shows them in a separate
  window, one subset at a time.
- **Spanish interface,** with errors explained in Spanish and column names
  completed as you type.

## Where skytable is behind

The gaps are ranked by how much a workflow suffers: first what stops a workflow,
then what changes its result, then what slows it.

| Rank | Gap                                                                                         | Workflows hurt        | Effect                                                                                                     |
| ---- | ------------------------------------------------------------------------------------------- | --------------------- | ---------------------------------------------------------------------------------------------------------- |
| 1    | No 3-D plot and no vector plot                                                              | Hyades                | The U, V, W velocities are columns, but the tutorial's 3-D cube of them cannot be drawn.                   |
| 2    | No VizieR, no CDS X-Match, no other TAP service, no name resolver                           | sigma Ori, crossmatch | A member list or a second catalogue must come as a file. The sigma Ori result stays at 2.28 mas, not 2.56. |
| 3    | No table from a selection or a derived table without a file                                 | crossmatch            | Crossmatching a changed copy needs **Exportar**, a file dialog and **Abrir archivo…**.                     |
| 4    | Zoom only by wheel or − and +; no box zoom, no typed axis range                             | M4, Hyades            | Reaching a clump took 16 and 36 wheel notches, half of each workflow's actions.                            |
| 5    | Autoscale follows outliers                                                                  | Hyades, crossmatch    | The parallax histogram spans to 105 mas. 5766 matches at one offset draw as one point on the plot's edge.  |
| 6    | One selection at a time; **Solo la selección** narrows only the table                       | M4, Hyades            | Cluster and field cannot be drawn in two colours, nor combined with and, or, not.                          |
| 7    | A query shows **Enviando la consulta…** with no elapsed time or row count                   | HR diagram            | The 45–52 s wait gives no sign of progress.                                                                |
| 8    | **Límite de filas** starts at 2000                                                          | all                   | Every cone above must raise it, or the result is truncated with a warning.                                 |
| 9    | No cone-search form; every query is ADQL                                                    | M4, sigma Ori         | A cone needs the ADQL `CONTAINS` idiom typed by hand.                                                      |
| 10   | The crossmatch panel does not pick `ra_shift` and its **Cruzar** button sits below the fold | crossmatch            | A changed position column must be chosen by hand, and the panel scrolled.                                  |
| 11   | No Gaussian fit and no normalised histogram                                                 | M4                    | The width of the cluster's peak is read from the statistics, not fitted.                                   |
| 12   | No sky projection                                                                           | Hyades, sigma Ori     | The sky is a flat `ra`, `dec` plot.                                                                        |
| 13   | Selection counts use different totals                                                       | Hyades                | The sidebar says "316 de 60 274" while the toolbar says "316 de 1892" under a filter.                      |
| 14   | Units show as written in the file, such as `mas.yr**-1`                                     | all                   | Units are harder to read.                                                                                  |
| 15   | The column list has no type-ahead                                                           | all                   | Choosing one of many columns needs scrolling.                                                              |
| 16   | A column computed in the query has no unit                                                  | Hyades                | Its magnitude axis is not turned downward, so **Invertir el eje y** must be ticked.                        |
| 17   | No release download                                                                         | all                   | CI keeps a Windows build for 14 days. Elsewhere skytable is built from source. TOPCAT is one Java file.    |
