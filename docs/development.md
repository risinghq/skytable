# Development

The tasks in [mise.toml](../mise.toml) build, check and time the workspace.

```sh
mise run fmt     # format Rust and markdown
mise run lint    # check formatting and clippy
mise run test    # run the tests
mise run check   # lint, then test
mise run bench   # time load, statistics, plots, histograms, lasso, range and sort at 50,000 and 1,000,000 rows
```

After those steps, the bench times the two examples in
[Expressions](expressions.md) at 1,000,000 rows, on all cores and on one thread.
Last, it crossmatches 100,000 and 1,000,000 rows per side within 1″, in each
mode and with an outer join. The rows lie in a 10° field across right ascension
0°, then over the whole sky.

## Sample tables

The core crate writes synthetic tables. A `gaia` table is a Gaia DR3 query
result: a primary HDU with VOTable metadata and one binary table with `ra`,
`ra_error`, `dec`, `dec_error`, `phot_g_mean_mag`, `bp_rp`, `parallax`,
`parallax_error` and `teff_gspphot`. Missing values are NaN. A `galaxies` table
has none of the Gaia columns. `--overflow` marks the result as truncated.

```sh
cargo run --release -p skytable-core --features sample --example sample -- gaia 1000000 gaia-1m.fits --overflow
cargo run --release -p skytable-core --features sample --example sample -- galaxies 200000 galaxies.fits
target/release/skytable gaia-1m.fits galaxies.fits
```

## Gaia archive queries

The archive crate's `query` example runs one ADQL query on the Gaia archive,
saves the result and opens it with skytable's reader. It needs network access.

```sh
cargo run -p skytable-archive --example query -- "SELECT TOP 300 source_id, ra, dec, phot_g_mean_mag, bp_rp FROM gaiadr3.gaia_source WHERE random_index < 1000000 ORDER BY random_index" gaia-300.fits
```

```text
saved 300 rows to gaia-300.fits, truncated: false
skytable reads 300 rows: source_id, ra, dec, phot_g_mean_mag, bp_rp
```

A third argument sets the row limit, which is 2000 by default. A rejected query
prints the archive's message and exits with status 1.

The window runs the same queries under **Archivo**. Its Pleiades example returns
411 rows from Gaia DR3, under the default limit. The tests, the archive crate's
and the panel's, run against a local fake archive and need no network. The
[workflow](workflows/README.md) tests query the real archive, so `cargo test`
skips them unless you pass `--ignored`.

## Timing

With `SKYTABLE_TIMING=1`, the app prints to standard error how long each step
takes:

- loading the file;
- placing each plot's rows on its pixels, and counting and shading them;
- counting the histogram's bins;
- sorting, applying a lasso or a range and computing the statistics of the
  selected rows;
- evaluating calculated columns with their statistics;
- evaluating the filter, and the statistics of the rows that pass;
- crossmatching and joining two tables under **Cruce**;
- the time a lasso or range release takes on the UI thread;
- the time from a load, a sort, a scroll, a lasso, a range or a filter to the
  start of the frame that shows it;
- the time to paint each plot and the histogram, and the interval between frames
  while a lasso or a range is dragged.

With `ZED_MEASUREMENTS=1`, GPUI also prints the `frame duration` of each frame
it draws and presents. A change is visible after its "until the frame" time plus
the next frame duration.

```sh
SKYTABLE_TIMING=1 ZED_MEASUREMENTS=1 target/release/skytable gaia-1m.fits
```
