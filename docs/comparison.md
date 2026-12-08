# Comparison with TOPCAT

TOPCAT is the standard tool for this work. This page says where skytable stands
against it, measured on the five [workflows](workflows/README.md) from Mark
Taylor's TOPCAT tutorial and from Caballero (2018). The timings come from the
workflow tests and from the release build with `SKYTABLE_TIMING=1`.

## Results

| Workflow                                    | Finished                 | Actions | Time   | Expected                               | Measured                                                  |
| ------------------------------------------- | ------------------------ | ------- | ------ | -------------------------------------- | --------------------------------------------------------- |
| [M4](workflows/m4.md)                       | Yes                      | 23      | 16.2 s | 0.5 mas, 1.85 kpc                      | 0.535 mas, 1.87 kpc                                       |
| [Hyades](workflows/hyades.md)               | Yes                      | 41      | 37.9 s | 21 mas, 47 pc, UVW (−42, −19, −1) km/s | 20.87 mas, 47.9 pc, UVW medians (−42.1, −19.2, −1.3) km/s |
| [Shifted copy](workflows/crossmatch.md)     | Yes                      | 45      | 27.4 s | 0.4″ for every row                     | 0.400″, 5822 of 5822 rows                                 |
| [sigma Orionis](workflows/sigma-orionis.md) | Yes, with a lower number | 11      | 11.6 s | 2.56 mas, 390 pc                       | 2.28 mas, 439 pc                                          |
| [Local HR diagram](workflows/hr-diagram.md) | Yes                      | 14      | 56.5 s | about 300 000 rows                     | 306 517 rows, 3 sequences                                 |

An action is a click, a drag, a typed field, a wheel notch or a key. The time
includes the archive query, which is most of it. The Hyades count stops before
its 3-D cube, which came later.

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
  rows and, below them, of each shown selection in its colour. TOPCAT shows them
  in a separate window, one subset at a time.
- **Spanish interface,** with errors explained in Spanish, column names
  completed as you type in expressions, and type-ahead in every column list.
- **Animations for slides.** A turning 3-D view or a proper-motion map saves as
  one GIF. TOPCAT's command-line companion STILTS
  [animates by writing a file per frame](https://www.star.bris.ac.uk/mbt/stilts/sun256/animate.html),
  which another tool must join.

## Where skytable is behind

The gaps are ranked by how much a workflow suffers: first what stops a workflow,
then what changes its result, then what slows it.

| Rank | Gap                                                        | Workflows hurt | Effect                                                                                                                                       |
| ---- | ---------------------------------------------------------- | -------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| 2    | No TAP service beyond Gaia and VizieR, and no text columns | sigma Ori      | A crossmatch with a VizieR catalogue drops its source names. The sigma Ori member list is not yet measured, so the result stays at 2.28 mas. |
| 3    | No CSV or ECSV input                                       | none           | Only FITS and VOTable files open. skytable exports ECSV but cannot read it back. TOPCAT reads both.                                          |
| 17   | No release download                                        | all            | CI keeps a Windows build for 14 days. Elsewhere skytable is built from source. TOPCAT is one Java file.                                      |

The 3-D plot, arrows, VizieR, the Sesame name resolver, sky projections, a
pinned **Cruzar** button and type-ahead in column lists closed the other ranked
gaps.

Rank 10 was the crossmatch panel picking `ra` over a calculated `ra_shift`.
TOPCAT does the same: its column selector guesses by UCD and then by the first
name that starts with `ra`. skytable now also pairs columns by a shared suffix,
such as `RAdeg` and `DEdeg`, so a renamed pair is found. A single renamed column
is still picked by hand.
