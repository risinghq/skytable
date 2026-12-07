# Expressions

The `skytable-expr` crate computes a column or filters rows from one line of
text. A number expression gives one value per row:

```text
phot_g_mean_mag + 5 * log10(parallax) - 10
```

A condition keeps the rows where it is true:

```text
parallax > 0 && parallax_over_error > 10
```

## Values

| Write                       | Means                                          |
| --------------------------- | ---------------------------------------------- |
| `12`, `0.5`, `.5`, `1.5e-3` | A number.                                      |
| `parallax`, `_x2`           | The column with that name.                     |
| `"flux (e-/s)"`             | A column whose name is not a plain word.       |
| `"say ""hi"""`              | A quote inside a quoted name is written twice. |
| `(` … `)`                   | Groups an expression.                          |

A plain name starts with a letter or `_` and goes on with letters, digits and
`_`. A name first matches a column of the same case. If none matches, it matches
a column that differs only in case. A name that matches several such columns is
an error. `and`, `or` and `not` are operators in any case, so a column with one
of those names must be quoted.

A name directly followed by `(` calls a function, so `max + max(1, 2)` reads the
column `max` and calls the function `max`.

An expression is either a number or a condition. Real, integer and unsigned
columns are numbers. A logical column is a condition.

## Operators

From the loosest to the tightest:

| Operators                            | Operands  | Result    | Grouping      |
| ------------------------------------ | --------- | --------- | ------------- |
| `\|\|`, `or`                         | condition | condition | left to right |
| `&&`, `and`                          | condition | condition | left to right |
| `!`, `not`                           | condition | condition | prefix        |
| `<` `<=` `>` `>=` `==` `=` `!=` `<>` | number    | condition | none          |
| `+` `-`                              | number    | number    | left to right |
| `*` `/` `%`                          | number    | number    | left to right |
| `-` `+` (sign)                       | number    | number    | prefix        |
| `^` (power)                          | number    | number    | right to left |

So `-2 ^ 2` is −4, `2 ^ 3 ^ 2` is 512, and `not parallax > 0` negates the
comparison. Comparisons do not chain: write `0 < x && x < 2`, not `0 < x < 2`.

`a % b` is the remainder of `a / b`. It is at least 0 and below `abs(b)`:
`-7 % 3` is 2, and `-1e-20 % 360` is 0.

An integer operand is an integer or unsigned column, a whole number written
without a point or an exponent, or `+`, `-`, `*`, `%` or a sign applied to
integer operands. Integer operands are computed as exact 128-bit integers, in a
number and in a condition alike. A comparison of two integer operands compares
the exact integers, so `source_id == 5853498713190525696 + 1` finds one Gaia
source although a 64-bit float cannot hold that id. A number rounds only its
final result to a 64-bit float, so `source_id % 1000` gives the last three
digits of the id. If an integer operand leaves the 128-bit range or takes a
remainder by 0, it is missing. Every other number is a 64-bit float.

A zero result has no sign: `-0`, `0 * -1` and `sin(180)` all give 0, so
`atan2(sin(180), cos(180))` is 180.

## Functions

Function names ignore case. Angles are in degrees.

| Function                          | Gives                                       |
| --------------------------------- | ------------------------------------------- |
| `log10(x)`, `ln(x)`, `exp(x)`     | Base-10 logarithm, natural logarithm, e^x.  |
| `sqrt(x)`, `abs(x)`, `pow(x, y)`  | Square root, absolute value, x^y.           |
| `sin(x)`, `cos(x)`, `tan(x)`      | Trigonometry of an angle in degrees.        |
| `asin(x)`, `acos(x)`, `atan(x)`   | The angle in degrees.                       |
| `atan2(y, x)`                     | The angle of the point (x, y), in degrees.  |
| `hypot(x, y)`                     | √(x² + y²).                                 |
| `min(x, y)`, `max(x, y)`          | The smaller or larger value.                |
| `floor(x)`, `ceil(x)`, `round(x)` | Rounding. `round` takes halves away from 0. |
| `missing(x)`                      | A condition: true where `x` is missing.     |

`missing` takes a number or a condition. It is never missing itself.

At a multiple of 90°, `sin`, `cos` and `tan` give exactly 0, 1 or −1, and `tan`
of 90° or 270° is missing.

## Astrometry functions

The astrometry functions take Gaia's units: ICRS `ra` and `dec` in degrees,
`parallax` in mas, `pmra` (which includes cos dec) and `pmdec` in mas/yr, and
the radial velocity `rv` in km/s.

| Function                                            | Gives                                                                |
| --------------------------------------------------- | -------------------------------------------------------------------- |
| `sep(ra, dec, ra0, dec0)`                           | The angle between two positions, in degrees.                         |
| `gal_l(ra, dec)`                                    | Galactic longitude in degrees, from 0 to 360.                        |
| `gal_b(ra, dec)`                                    | Galactic latitude in degrees.                                        |
| `pm_l(ra, dec, pmra, pmdec)`                        | Proper motion along Galactic longitude in mas/yr. It includes cos b. |
| `pm_b(ra, dec, pmra, pmdec)`                        | Proper motion along Galactic latitude in mas/yr.                     |
| `uvw_u(ra, dec, parallax, pmra, pmdec, rv)`         | U, the velocity towards the Galactic centre, in km/s.                |
| `uvw_v(ra, dec, parallax, pmra, pmdec, rv)`         | V, the velocity along the Galactic rotation, in km/s.                |
| `uvw_w(ra, dec, parallax, pmra, pmdec, rv)`         | W, the velocity towards the north Galactic pole, in km/s.            |
| `epoch_ra(ra, dec, parallax, pmra, pmdec, rv, dt)`  | Right ascension `dt` years later, in degrees, from 0 to 360.         |
| `epoch_dec(ra, dec, parallax, pmra, pmdec, rv, dt)` | Declination `dt` years later, in degrees.                            |

`sep` keeps full precision from 0 to 180°, at the poles and across `ra` 0. This
condition keeps the stars within 2° of the Pleiades:

```text
sep(ra, dec, 56.75, 24.12) < 2
```

`gal_l` and `gal_b` rotate ICRS to Galactic coordinates with the matrix of the
Hipparcos catalogue that the Gaia documentation uses. Sgr A\* at `ra` 266.41684,
`dec` −29.00781 gives l = 359.944 and b = −0.046.

U, V and W are relative to the Sun. The tangential velocity is 4.74047 · proper
motion / parallax. The Hyades mean, `uvw_u(66.7, 15.9, 21.0, 101, -28, 39)` and
its V and W, gives (−41.3, −19.3, −2.1) km/s. A parallax of 0 or below gives a
missing velocity.

`epoch_ra` and `epoch_dec` move the star on a straight line through space at
constant velocity, the rigorous model of the Hipparcos catalogue (ESA 1997,
volume 1, section 1.5.5). It includes the perspective acceleration of a nearby
star. A missing `rv`, or a missing parallax or one of 0 or below, drops the
radial motion: the star then moves at constant speed along a straight line
tangent to the sky, which for a small `dt` is
`ra + pmra * dt / (3600000 * cos(dec))` and `dec + pmdec * dt / 3600000`. A `dt`
of 0 gives the position back.

A `dec` outside −90 to 90 gives a missing result.

## Missing values

A value is missing when:

- a real column holds NaN or an infinity;
- an integer or unsigned column holds its null value;
- a whole number in the text lies outside the 128-bit range, such as
  `170141183460469231731687303715884105728`;
- a result is undefined or infinite, such as `log10(-1)`, `sqrt(-1)`, `1 / 0` or
  `exp(1000)`.

A number computed from a missing value is missing, including `pow(x, 0)`,
`min(x, y)` and `max(x, y)`. The one exception is the parallax and `rv` of
`epoch_ra` and `epoch_dec`. A number expression gives NaN for a missing value.

A comparison with a missing operand is unknown. Conditions follow three-valued
logic:

| `a`     | `b`     | `a and b` | `a or b` | `not a` |
| ------- | ------- | --------- | -------- | ------- |
| true    | unknown | unknown   | true     | false   |
| false   | unknown | false     | unknown  | true    |
| unknown | unknown | unknown   | unknown  | unknown |

A filter keeps only the rows where the condition is true. A comparison with a
missing value is never true, and neither is its negation: for a row with no
parallax, both `parallax > 0` and `not parallax > 0` drop the row.
`parallax > 0 or flag` keeps it when `flag` is true. `missing(parallax)` selects
the rows with no parallax.

## Errors

An error names its kind and the byte range of the text it concerns.

| Kind                   | Example                    | Range                      |
| ---------------------- | -------------------------- | -------------------------- |
| `Empty`                | only spaces                | The whole text.            |
| `TooDeep`              | 51 nested parentheses      | The 51st `(`.              |
| `UnexpectedCharacter`  | `parallax # 2`             | `#`                        |
| `InvalidNumber`        | `1e+`, `1e999`             | The number.                |
| `UnclosedQuote`        | `"flux`                    | From the quote to the end. |
| `EmptyName`            | `""`                       | The quotes.                |
| `ExpectedOperand`      | `parallax +`               | The token found.           |
| `ExpectedOperator`     | `parallax 2`               | `2`                        |
| `UnclosedParenthesis`  | `2 * (1 + x`               | `(`                        |
| `UnmatchedParenthesis` | `parallax)`                | `)`                        |
| `UnknownColumn`        | `paralax`                  | The name.                  |
| `AmbiguousColumn`      | `gmag` with `Gmag`, `GMAG` | The name.                  |
| `UnknownFunction`      | `log(x)`                   | `log`                      |
| `ArgumentCount`        | `sqrt(1, 2)`               | The call.                  |
| `TypeMismatch`         | `1 + (x > 0)`              | `(x > 0)`                  |

At the end of the text, the range is empty and starts at the text's length.

An expression nests at most 50 levels, counted two ways. Each operation is one
level above its operands. A run of `+` and `-`, of `*`, `/` and `%`, of `and` or
of `or` is one operation, so `a + b - c` is one level above its columns, and any
number of conditions joined by `or` is one level above them. Each parenthesis,
sign, `not`, function argument and exponent also opens one level as it is read,
so `((1))` is two levels deep. A 51st level on either count gives `TooDeep`. Its
range is the token that opens the extra level, or the operation that reaches it.
