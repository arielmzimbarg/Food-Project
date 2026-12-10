# Project rules

A meal planning and shopping tool. These rules apply to every change.

## Build

- Rust, cargo workspace, **standard library only**. No third-party crates:
  the target machine may not have them. `Cargo.lock` must list only
  workspace crates.
- `./run.sh` builds everything, runs all tests and prints a summary. It
  must work offline with only Rust installed.
- git: one commit per piece of work.

## Recipes and licensing

- Recipes come **only** from sources that are clearly free to use: public
  domain, or an open license such as CC BY-SA (for example the Wikibooks
  Cookbook). Never copy from recipe websites or modern cookbooks.
- Every recipe records its source, link, license and author, and what we
  changed.
- Recipe data lives under `data/recipes` with its own `LICENSE` file
  matching its sources. The code stays MIT.
- The README credits every source.
- List sources and licenses for the user to check **before** committing
  new recipes.

## Made-up world

- Prices, markets, stores, the city and everything else are made up.
  Never use real store names, real prices or real places.

## No machine learning

- No machine learning anywhere. Matching and recommendations are
  rule-based.

## Numbers

- Money is integer centavos.
- Quantities use exact integer math in a fixed base unit (grams,
  milliliters, units). No floating point (`f32`/`f64`) anywhere in
  quantity or money code.
- Conversions that cannot be exact must fail or round explicitly, never
  silently.

## Determinism

- Everything generated from a seed must be identical for the same seed.
  No wall-clock time, no hash-map iteration order, no OS randomness in
  generated output.

## Process

- Define the data model first and show it to the user before writing
  logic.
- Not built yet, do not start without being asked: market services, maps
  service, product matching, shopping optimizer, cooking timeline.
