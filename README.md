# skytable

![skytable with the comoving stars of M4 selected in proper motion](docs/images/hero.png)

skytable is a desktop app for exploring star tables, such as Gaia query results.
It opens FITS, VOTable and CSV tables or queries the ESA Gaia archive and
VizieR, and shows each table in one window: the rows, the statistics of every
column, two linked density plots and a histogram. Draw a lasso round a cluster
and every view follows. Its interface is in Spanish.

## Get started

Install [mise](https://mise.jdx.dev), then build and run the app:

```sh
mise install
cargo build --release -p skytable
target/release/skytable
```

Press **Archivo**, type `M4` under **Cúmulo**, then press **Buscar** and
**Ejecutar consulta**. [Installation](docs/installation.md) lists the system
libraries Linux needs.

## Features

- [Gaia and VizieR](docs/archive.md): search a cone round any named object or
  run ADQL on Gaia DR3 or a VizieR catalogue from the window, and the result
  opens as a table.
- [Linked plots](docs/plots.md): two density plots and a histogram that stay
  readable with hundreds of thousands of rows, with Mollweide and Aitoff sky
  projections, a turning 3-D view and proper-motion arrows.
- [Selections](docs/selections.md): a lasso in any plot selects the same stars
  in every view and in the statistics. Saved selections show together in their
  own colours and combine into new ones.
- [Calculated columns and filters](docs/columns-and-filters.md): derive absolute
  magnitudes, Galactic coordinates or space velocities, or cut on quality and
  angular distance, without leaving the window.
- [Crossmatch](docs/crossmatch.md): join two tables by sky position, by best
  match, all pairs, or the rows without a match.
- [Export](docs/export.md): save the table, the filtered rows or a selection as
  FITS or ECSV, or open them as a new table, and each plot as PNG.

| Proper motions and a selection                 | The local HR diagram                         | A crossmatch                                      |
| ---------------------------------------------- | -------------------------------------------- | ------------------------------------------------- |
| ![The Hyades selected](docs/images/hyades.png) | ![300 000 stars](docs/images/hr-diagram.png) | ![Crossmatch offsets](docs/images/crossmatch.png) |

## Test

```sh
mise run check
```

## Manual

- [Installation](docs/installation.md)
- [Tables](docs/tables.md)
- [The archives](docs/archive.md)
- [Plots and the histogram](docs/plots.md)
- [Selections](docs/selections.md)
- [Calculated columns and filters](docs/columns-and-filters.md)
- [Expressions](docs/expressions.md)
- [Crossmatch](docs/crossmatch.md)
- [Export](docs/export.md)
- [Workflows](docs/workflows/README.md): M4, the Hyades, a crossmatch, sigma
  Orionis and the local HR diagram, step by step
- [Comparison with TOPCAT](docs/comparison.md)
- [Development](docs/development.md)

skytable is licensed under the [LGPL-2.1-or-later](LICENSE).
