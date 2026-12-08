# Explore star tables in one window.

skytable opens FITS, VOTable and CSV files or queries the ESA Gaia archive and
VizieR. The rows, the statistics of every column, two density plots and a
histogram stay linked: draw a lasso round a cluster and every view follows. Its
interface is in Spanish.

```sh
git clone https://github.com/risinghq/skytable && cd skytable
mise install
cargo build --release -p skytable
```

[Read the manual](installation.md) [Follow a workflow](workflows/README.md)

![skytable with the comoving stars of M4 selected in proper motion](images/hero.png)
