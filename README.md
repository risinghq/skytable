# skytable

skytable is a desktop app for exploring star tables, such as Gaia query results.
It opens a FITS binary table and shows two linked plots side by side: a
colour-magnitude diagram (`bp_rp` against `phot_g_mean_mag`) and a sky plot
(`ra`, `dec`). Its interface is in Spanish.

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

Open a table by naming it on the command line:

```sh
target/release/skytable gaia.fits
```

Without a file name, the window opens empty. **Abrir archivo…** or Ctrl+O opens
a file dialog. On Linux, the dialog needs an XDG desktop portal, such as
`xdg-desktop-portal-gtk`.

## Test

```sh
mise run check
```

## Features

- Reads a FITS binary table. Takes column names and units from the header, and
  reads TSCAL, TZERO and TNULL. Text, logical, complex and array columns are
  skipped.
- Draws a sky region that crosses right ascension 0° in one piece.
- Shades each plot by point density on a logarithmic scale, so dense regions
  keep their structure and a single point stays visible.
- Selects rows with a lasso drawn in either plot. The selection is highlighted
  in both plots, and the window shows how many rows are selected. Escape or
  **Limpiar selección** clears it.

## More

- [Architecture](docs/ARCHITECTURE.md)
- [Development](docs/development.md)

skytable is licensed under the [LGPL-2.1-or-later](LICENSE).
