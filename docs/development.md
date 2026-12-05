# Development

The tasks in [mise.toml](../mise.toml) build, check and time the workspace.

```sh
mise run fmt     # format Rust and markdown
mise run lint    # check formatting and clippy
mise run test    # run the tests
mise run check   # lint, then test
mise run bench   # time load, bin, shade and lasso at 50,000 and 1,000,000 rows
```

## Sample tables

The core crate writes synthetic Gaia DR3 query results. Each file has a primary
HDU with VOTable metadata and one binary table with `ra`, `ra_error`, `dec`,
`dec_error`, `phot_g_mean_mag`, `bp_rp`, `parallax`, `parallax_error` and
`teff_gspphot`. Missing values are NaN.

```sh
cargo run --release -p skytable-core --features sample --example sample -- 1000000 gaia-1m.fits
target/release/skytable gaia-1m.fits
```

## Timing

With `SKYTABLE_TIMING=1`, the app prints to standard error how long each step
takes:

- loading the file;
- placing each plot's rows on its pixels, and counting and shading them;
- applying a lasso;
- the time from a load or a lasso to the start of the frame that shows it;
- the time to paint each plot, and the interval between frames while a lasso is
  drawn.

With `ZED_MEASUREMENTS=1`, GPUI also prints the `frame duration` of each frame
it draws and presents. A lasso is visible after its "until the frame" time plus
the next frame duration.

```sh
SKYTABLE_TIMING=1 ZED_MEASUREMENTS=1 target/release/skytable gaia-1m.fits
```
