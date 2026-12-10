# Food Project

A meal planning and shopping tool. You pick a main ingredient, the number
of people, a cuisine, the time you have and a budget. The tool offers
recipes, scales the one you choose, finds the ingredients across several
markets, and (later) plans the cheapest shopping route including fuel.

Everything about the world is made up: the city, the markets, the stores
and the prices. The recipes are real and come only from openly licensed
or public-domain sources, credited below.

## Status

Foundation only.

| Piece | State |
| --- | --- |
| Data model (`crates/core`) | Types defined, under review |
| Units and conversions | Not started |
| Recipe scaling | Not started |
| Data format and validation | Not started |
| Sample ingredients and recipes | Not started |
| HTTP server and JSON (`crates/netkit`) | Skeleton with tests |
| App, maps service, store service | Empty placeholders |
| Product matching, shopping optimizer, cooking timeline | Not started |

## Running

Only Rust is needed. There are no third-party crates, so it works offline.

```sh
./run.sh
```

This builds the workspace, runs every test and prints a summary. On
Windows, run it from Git Bash.

## Layout

```
Cargo.toml               workspace
run.sh                   build + test + summary
CLAUDE.md                project rules
LICENSE                  MIT, for the code
crates/
  core/                  food-core: data model; later units, scaling, formats
    src/model/
      quantity.rs        exact amounts, dimensions, units
      money.rs           centavos
      ingredient.rs      ingredients: density, yield, allowed units
      recipe.rs          recipes, lines, scaling rules, steps, source
      market.rs          markets, stores, products, packages, promotions
      city.rs            city map, roads, fuel
  netkit/                food-netkit: hand-written JSON and minimal HTTP server
  app/                   food-app: placeholder
  maps-service/          food-maps-service: placeholder
  store-service/         food-store-service: placeholder
data/
  ingredients/           ingredient data (to come)
  recipes/               recipe data with its own LICENSE (to come)
```

## Rules of the project

The full list is in [CLAUDE.md](CLAUDE.md). In short:

- Standard library only.
- Money is integer centavos. Quantities are exact integers in a fixed
  base unit (grams, milliliters, units). No floating point.
- Anything generated from a seed is identical for the same seed.
- No machine learning. Matching and recommendations are rule-based.
- Recipes only from public-domain or openly licensed sources, each with
  its source, link, license, author and a note of what we changed.

## Licenses

- Code: MIT, see [LICENSE](LICENSE).
- Recipe data under `data/recipes`: licensed separately to match its
  sources, see `data/recipes/LICENSE` (added together with the recipes).

## Recipe sources and credits

No recipes have been added yet. Every source will be listed here with its
link, license and authors when the recipes are committed.
