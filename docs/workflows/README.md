# Workflows

Each page repeats a real research task with Gaia DR3 data, step by step, and
gives the numbers you should get. The tasks come from Mark Taylor's tutorial
_Exploring Gaia data with TOPCAT and STILTS_ and from Caballero (2018),
[arXiv:1805.05092](https://arxiv.org/abs/1805.05092).

| Workflow                                          | Uses                                           |
| ------------------------------------------------- | ---------------------------------------------- |
| [The distance of M4](m4.md)                       | Cone search, lasso, saved selection, histogram |
| [The Hyades in proper motion](hyades.md)          | Filter, lasso, colour-magnitude diagram, UVW   |
| [Crossmatch a shifted copy](crossmatch.md)        | Calculated column, export, all three modes     |
| [The parallax of sigma Orionis](sigma-orionis.md) | Calculated column, filter, statistics          |
| [The local HR diagram](hr-diagram.md)             | A 300 000-row query, calculated column, filter |

Each workflow is also a test that runs the same steps against the archive. The
tests are ignored by default, because they need the network:

```sh
cargo test -p skytable --bin skytable workflows -- --ignored --nocapture --test-threads 1
```

The five tests take about two and a half minutes, most of it waiting for the
archive.

Each test prints its steps, the actions each took, their time, and the numbers
it found next to the ones expected.
