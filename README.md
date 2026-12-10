# Food Project

A meal planning and shopping tool. You pick a main ingredient, the number
of people, a cuisine, the time you have and a budget. The tool offers
recipes, scales the one you choose, finds the ingredients across several
markets, and (later) plans the cheapest shopping route including fuel.

Everything about the world is made up: the city, the markets, the stores
and the prices. The recipes are real and come only from openly licensed
or public-domain sources, credited below.

## Status

The foundation is built. The services and the shopping logic are not.

| Piece | State |
| --- | --- |
| Data model (`crates/core/src/model`) | Done |
| Units and conversions (`units.rs`) | Done |
| Recipe scaling (`scaling.rs`) | Done |
| Data format and validation (`format.rs`) | Done |
| Sample ingredients (`data/ingredients`) | 81 ingredients |
| Sample recipes (`data/recipes`) | See "Recipe sources and credits" |
| HTTP server and JSON (`crates/netkit`) | Skeleton with tests |
| App, maps service, store service | Empty placeholders |
| Product matching, shopping optimizer, cooking timeline | Not started |

## Running

Only Rust is needed. There are no third-party crates, so it works offline.

```sh
./run.sh           # build, all tests, planted-bug check, summary
./run.sh --quick   # the same without the planted-bug check
```

On Windows, run it from Git Bash. The planted-bug check rebuilds the core
crate 20 times, so the full run takes a few minutes.

## Layout

```
Cargo.toml               workspace
run.sh                   build + test + planted-bug check + summary
planted-bugs.sh          plants bugs in a throwaway copy; tests must catch them
CLAUDE.md                project rules
LICENSE                  MIT, for the code
crates/
  core/                  food-core
    src/model/           the data model, types only
      quantity.rs        exact amounts, dimensions, units
      money.rs           centavos
      ingredient.rs      ingredients: density, yield, allowed units
      recipe.rs          recipes, lines, scaling rules, steps, source
      market.rs          markets, stores, products, packages, promotions
      city.rs            city map, roads, fuel
    src/units.rs         unit sizes and conversions
    src/scaling.rs       scaling rules and kitchen rounding
    src/format.rs        the text format, with file:line errors
    tests/
      scaling_cases.txt  hand-calculated scaling cases, with the working
      scaling_cases.rs   checks the code against them
      sample_*.rs        checks on the sample data
  netkit/                food-netkit: hand-written JSON and minimal HTTP server
  app/                   food-app: placeholder
  maps-service/          food-maps-service: placeholder
  store-service/         food-store-service: placeholder
data/
  ingredients/           ingredients.txt
  recipes/               one file per recipe, with its own LICENSE
```

## How the numbers work

- **Money** is integer centavos.
- **Quantities** are integers: millionths of a gram, milliliter or piece.
  There is no floating point anywhere.
- **An amount stays in the unit the recipe uses** ("1.5 tsp") and is
  converted only when needed.
- **Unit sizes** are metric: cup 240 ml, tablespoon 15 ml, teaspoon 5 ml.
- **Within one kind of unit** (grams and kilograms; milliliters, liters,
  cups and spoons) conversion to the base unit and back is exact.
- **Across kinds** (a teaspoon of salt to grams, through the ingredient's
  density; an onion to grams, through the mass of one piece) there is one
  rounding rule: nearest millionth of the target unit, halves away from
  zero. A single conversion is never more than half a millionth off.

### Scaling

Each ingredient line has its own rule:

| Rule | Meaning | 4 people to 8 | 4 people to 2 |
| --- | --- | --- | --- |
| `linear` | follows the servings | 2x | 0.5x |
| `reduced` | follows half of the change | 1.5x | 0.75x |
| `reduced N/D` | follows N/D of the change | `reduced 3/4`: 1.75x | 0.625x |
| `fixed` | never changes | 1x | 1x |

The result is then rounded to an amount a cook can measure (to 5 g, to a
quarter teaspoon, and so on). The full table of steps is at the top of
`crates/core/src/scaling.rs`, and 51 worked examples are in
`crates/core/tests/scaling_cases.txt`.

## Data files

Plain text, one fact per line, so a mistake is reported as
`file:line: what is wrong`. An ingredient:

```
ingredient onion
name: Onion
category: vegetable
base: mass
units: g kg each ml
density: 0.6
unit-mass: 150
yield: 90%
```

A recipe has a header, its source, then `ingredients` and `steps`:

```
450 g chicken-breast | linear | cut into 2.5 cm cubes
0.25 tsp chili-flakes | reduced
2 each bay-leaf | fixed

30 min | passive | bowl | Leave to marinate for half an hour.
```

The format is described in full at the top of `crates/core/src/format.rs`.
Densities, piece weights and yields in `data/ingredients` are rough
kitchen approximations written for this project.

## Rules of the project

The full list is in [CLAUDE.md](CLAUDE.md). In short:

- Standard library only.
- Integer money and quantities; no floating point.
- Anything generated from a seed is identical for the same seed.
- No machine learning. Matching and recommendations are rule-based.
- Recipes only from public-domain or openly licensed sources, each with
  its source, permanent link, license, author and a note of what we
  changed. No images are imported.

## Licenses

- Code, and the ingredient data in `data/ingredients`: MIT, see
  [LICENSE](LICENSE).
- Recipe data in `data/recipes`: licensed separately to match its
  sources, see `data/recipes/LICENSE`.

## Recipe sources and credits

No recipes have been committed yet. Every source will be listed here with
its link, license and authors when the recipes are committed.
