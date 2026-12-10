# Project rules

A seeded, deterministic grocery-market engine. Made-up households plan
weekly meals under a budget and shop with an exact trip optimizer (packs,
promotions, store splits, route, fuel). Their purchases become made-up
NFC-e-style receipts. A rule-based matcher recovers diets and store
catchments from the receipts. The company question, "where would a new
store or product win?", is answered by re-running every household's
optimizer with the change. The plan and sizes are in the README.

These rules apply to every change.

## Build

- Rust, cargo workspace, **standard library only**. No third-party crates:
  the target machine may not have them. `Cargo.lock` must list only
  workspace crates.
- `./run.sh` builds everything, runs all tests, checks that planted bugs
  are caught, and prints a summary. It must work offline with only Rust
  installed. `./run.sh --quick` skips the planted-bug check.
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
- Every recipe has a `kind` (chicken, beef, pork, fish, egg, rice, pasta,
  beans, vegetable). Each kind except vegetable must have at least 5
  dishes, preferably from different regions; a test enforces 5 dishes
  and 4 cuisines per kind.

## Made-up world

- Prices, markets, stores, households, the city and everything else are
  made up. Never use real store names, real prices or real places.
- Receipts follow the layout of a Brazilian NFC-e but are made up. Store
  names, tax IDs (CNPJ, CPF) and access keys must be invented and plainly
  fake; never use or imitate a real one.
- Real data comes much later, and only when the user asks.

## No machine learning

- No machine learning anywhere. The matcher and recommendations are
  rule-based.

## Optimizer and checks

- The trip optimizer is exact. It must match a brute-force search on
  small cities and never be worse than buying everything at the nearest
  store on large ones.
- Never replace the exact answer with an approximate one silently. If it
  is too slow, report the measured time and shrink the city; any
  heuristic result must be labelled with its gap to a lower bound.
- The matcher must recover the generator's hidden truth (diets and store
  catchments). The pass threshold is agreed with the user once the
  receipt generator exists.
- The new-store or new-product question is answered by re-running the
  households' optimizers with the change, not by a separate estimate.

## Numbers

- Money is integer centavos.
- Quantities use exact integer math in a fixed base unit (grams,
  milliliters, units), stored as integer millionths of that unit. No
  floating point (`f32`/`f64`) anywhere in quantity or money code.
- An amount is stored in the unit the recipe uses and converted only
  when needed.
- Round trips are exact only within the same kind of unit (mass to mass,
  volume to volume). Conversions through density or the mass of one piece
  use the one rounding rule in `crates/core/src/units.rs`: nearest
  millionth, halves away from zero. Do not add a second rounding rule.
- Conversions that cannot be exact must fail or round explicitly, never
  silently.
- Scaling: `linear`, `fixed`, or `reduced` with a factor per ingredient
  line (default 1/2). Kitchen rounding steps are the table in
  `crates/core/src/scaling.rs`; a change there needs matching
  hand-calculated cases in `crates/core/tests/scaling_cases.txt`.

## Data files

- Ingredients and recipes use the line-based text format in
  `crates/core/src/format.rs`. Services use JSON.
- Every sample file must load, validate and write back identically.
- Every recipe records a permanent link to the exact page version that
  was read. No images are imported from sources.
- A change to conversion or scaling logic should come with a planted bug
  in `planted-bugs.sh` that the tests catch.

## Determinism

- Everything generated from a seed must be identical for the same seed.
  No wall-clock time, no hash-map iteration order, no OS randomness in
  generated output.

## Process

- Define the data model first and show it to the user before writing
  logic.
- Build order: world generator and exact optimizer, then the receipt
  generator, then the matcher, then the new-store analysis and a web
  view. None of these is built yet; do not start one without being asked.
- The cooking timeline from the first plan is dropped unless the user
  brings it back.
