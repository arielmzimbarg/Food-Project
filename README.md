# Food Project

A seeded, deterministic grocery-market engine in Rust.

Made-up households plan their weekly meals under a budget. Each one shops
with an exact optimizer that chooses packages, promotions, which stores to
visit and the route between them, counting fuel, in integer money. Their
purchases become made-up receipts in the style of a Brazilian NFC-e. A
rule-based matcher then reads the receipts and recovers each household's
diet and each store's catchment. On top sits a company question: where
would a new store or a new product win? It is answered by running every
household's optimizer again with the change in place.

The idea behind it: the cheapest basket is rarely in one store, and a
cheaper store across town can cost more once you count the drive.

Everything about the world is made up: the city, the households, the
markets, the stores, the prices and the receipts. The recipes are real and
come only from openly licensed or public-domain sources, credited below.
Real data comes much later, if at all.

## Plan

| Session | Piece |
| --- | --- |
| 0 (done) | Foundation: data model, units, scaling, data formats, sample ingredients and recipes |
| 1 | World generator (city, stores, products, prices, promotions, households) and the exact trip optimizer |
| 2 | Receipt generator: households shop week by week and produce receipts |
| 3 | Matcher: recover diets and store catchments from the receipts |
| 4 | New-store and new-product analysis, and a web view |

The project holds itself to these checks:

- The optimizer matches brute force on small cities, and is never worse
  than buying everything at the nearest store on large ones.
- The matcher recovers the hidden truth the generator started from.
- The same seed replays identically.
- All amounts are exact.
- One offline script builds and tests everything.

Planned sizes (targets, nothing here is measured yet):

| | Small city, checked by brute force | Full city |
| --- | --- | --- |
| Households | 20 | 5,000 |
| Stores | 4 to 6 | 40, in 5 to 6 chains |
| Products | about 200 | about 1,500 |
| Road nodes | about 30 | about 400 |
| Weeks simulated | 2 | 12 |

Speed target for the full city: one week replanned for every household in
under 10 seconds on a laptop.

## Status

The foundation is built. The world generator, the optimizer, the receipts,
the matcher and the analysis are not.

| Piece | State |
| --- | --- |
| Data model (`crates/core/src/model`) | Done |
| Units and conversions (`units.rs`) | Done |
| Recipe scaling (`scaling.rs`) | Done |
| Data format and validation (`format.rs`) | Done |
| Sample ingredients (`data/ingredients`) | 173 ingredients |
| Sample recipes (`data/recipes`) | 44 recipes: at least 5 each for chicken, beef, pork, fish, egg, rice, pasta and beans |
| HTTP server and JSON (`crates/netkit`) | Skeleton with tests |
| App, maps service, store service | Empty placeholders |
| World generator, trip optimizer | Not started |
| Receipt generator, matcher | Not started |
| New-store analysis, web view | Not started |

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
  Converting there and back again is not promised to be exact.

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
- No machine learning. The matcher and every recommendation are
  rule-based.
- The optimizer is exact. If it is too slow, the city shrinks; an
  approximate answer is never passed off as the cheapest.
- Recipes only from public-domain or openly licensed sources, each with
  its source, permanent link, license, author and a note of what we
  changed. No images are imported.

## Licenses

- Code, and the ingredient data in `data/ingredients`: MIT, see
  [LICENSE](LICENSE).
- Recipe data in `data/recipes`: licensed separately to match its
  sources, see `data/recipes/LICENSE`.

## Recipe sources and credits

All 44 sample recipes are adapted from the
[Wikibooks Cookbook](https://en.wikibooks.org/wiki/Cookbook:Table_of_Contents),
whose text is available under the
[Creative Commons Attribution-ShareAlike 4.0 License](https://creativecommons.org/licenses/by-sa/4.0/).
The authors are the Wikibooks contributors; the history of each page lists
them. Each link below goes to the exact version that was read on
2026-12-10. No images were taken from the sources.

| Recipe file | Kind | Cuisine | Source page (permanent link) | Authors | License |
| --- | --- | --- | --- | --- | --- |
| `adobo-chicken.txt` | chicken | filipino | [Cookbook:Adobo Chicken (Philippine)](https://en.wikibooks.org/w/index.php?title=Cookbook:Adobo_Chicken_%28Philippine%29&oldid=4630209) | Wikibooks contributors | CC BY-SA 4.0 |
| `arroz-con-frijoles-negros.txt` | beans | cuban | [Cookbook:Rice with Black Beans (Arroz con Frijoles Negros)](https://en.wikibooks.org/w/index.php?title=Cookbook:Rice_with_Black_Beans_%28Arroz_con_Frijoles_Negros%29&oldid=4525536) | Wikibooks contributors | CC BY-SA 4.0 |
| `arroz-con-pollo.txt` | chicken | caribbean | [Cookbook:Arroz con Pollo (Rice and Chicken)](https://en.wikibooks.org/w/index.php?title=Cookbook:Arroz_con_Pollo_%28Rice_and_Chicken%29&oldid=4513920) | Wikibooks contributors | CC BY-SA 4.0 |
| `asparagus-frittata.txt` | egg | italian | [Cookbook:Asparagus Frittata](https://en.wikibooks.org/w/index.php?title=Cookbook:Asparagus_Frittata&oldid=4522469) | Wikibooks contributors | CC BY-SA 4.0 |
| `bacalhau-a-gomes-de-sa.txt` | fish | portuguese | [Cookbook:Salt Cod and Potato Casserole (Bacalhau à Gomes de Sá)](https://en.wikibooks.org/w/index.php?title=Cookbook:Salt_Cod_and_Potato_Casserole_%28Bacalhau_à_Gomes_de_Sá%29&oldid=4517424) | Wikibooks contributors | CC BY-SA 4.0 |
| `bicol-express.txt` | pork | filipino | [Cookbook:Bicol Express](https://en.wikibooks.org/w/index.php?title=Cookbook:Bicol_Express&oldid=4511534) | Wikibooks contributors | CC BY-SA 4.0 |
| `bobotie.txt` | beef | south-african | [Cookbook:Bobotie](https://en.wikibooks.org/w/index.php?title=Cookbook:Bobotie&oldid=4639600) | Wikibooks contributors | CC BY-SA 4.0 |
| `bulgogi.txt` | beef | korean | [Cookbook:Bulgogi](https://en.wikibooks.org/w/index.php?title=Cookbook:Bulgogi&oldid=4610539) | Wikibooks contributors | CC BY-SA 4.0 |
| `burmese-pork-curry.txt` | pork | burmese | [Cookbook:Burmese Pork Curry](https://en.wikibooks.org/w/index.php?title=Cookbook:Burmese_Pork_Curry&oldid=4535155) | Wikibooks contributors | CC BY-SA 4.0 |
| `cajun-red-beans-and-rice.txt` | beans | american | [Cookbook:Cajun Red Beans and Rice](https://en.wikibooks.org/w/index.php?title=Cookbook:Cajun_Red_Beans_and_Rice&oldid=4534245) | Wikibooks contributors | CC BY-SA 4.0 |
| `chicken-cacciatore.txt` | chicken | italian | [Cookbook:Chicken Cacciatore](https://en.wikibooks.org/w/index.php?title=Cookbook:Chicken_Cacciatore&oldid=4540895) | Wikibooks contributors | CC BY-SA 4.0 |
| `chicken-curry.txt` | chicken | indian | [Cookbook:Chicken Curry](https://en.wikibooks.org/w/index.php?title=Cookbook:Chicken_Curry&oldid=4615182) | Wikibooks contributors | CC BY-SA 4.0 |
| `coq-au-vin.txt` | chicken | french | [Cookbook:Coq au Vin I](https://en.wikibooks.org/w/index.php?title=Cookbook:Coq_au_Vin_I&oldid=4610547) | Wikibooks contributors | CC BY-SA 4.0 |
| `cuban-picadillo.txt` | beef | cuban | [Cookbook:Cuban Picadillo](https://en.wikibooks.org/w/index.php?title=Cookbook:Cuban_Picadillo&oldid=4493948) | Wikibooks contributors | CC BY-SA 4.0 |
| `ewa-agoyin.txt` | beans | nigerian | [Cookbook:Nigerian Ewa Agoyin](https://en.wikibooks.org/w/index.php?title=Cookbook:Nigerian_Ewa_Agoyin&oldid=4682734) | Wikibooks contributors | CC BY-SA 4.0 |
| `falafel.txt` | beans | middle-eastern | [Cookbook:Falafel](https://en.wikibooks.org/w/index.php?title=Cookbook:Falafel&oldid=4515539) | Wikibooks contributors | CC BY-SA 4.0 |
| `guacamole.txt` | vegetable | mexican | [Cookbook:Guacamole I](https://en.wikibooks.org/w/index.php?title=Cookbook:Guacamole_I&oldid=4636788) | Wikibooks contributors | CC BY-SA 4.0 |
| `hongshao-rou.txt` | pork | chinese | [Cookbook:Hongshao Rou (Red Braised Pork Belly)](https://en.wikibooks.org/w/index.php?title=Cookbook:Hongshao_Rou_%28Red_Braised_Pork_Belly%29&oldid=4512050) | Wikibooks contributors | CC BY-SA 4.0 |
| `huevos-rancheros.txt` | egg | mexican | [Cookbook:Huevos Rancheros](https://en.wikibooks.org/w/index.php?title=Cookbook:Huevos_Rancheros&oldid=4511733) | Wikibooks contributors | CC BY-SA 4.0 |
| `indian-butter-chicken.txt` | chicken | indian | [Cookbook:Indian Butter Chicken I](https://en.wikibooks.org/w/index.php?title=Cookbook:Indian_Butter_Chicken_I&oldid=4510142) | Wikibooks contributors | CC BY-SA 4.0 |
| `kashmiri-pulao.txt` | rice | indian | [Cookbook:Kashmiri Pulao](https://en.wikibooks.org/w/index.php?title=Cookbook:Kashmiri_Pulao&oldid=4522413) | Wikibooks contributors | CC BY-SA 4.0 |
| `khao-pad.txt` | rice | thai | [Cookbook:Khao Pad (Thai Fried Rice)](https://en.wikibooks.org/w/index.php?title=Cookbook:Khao_Pad_%28Thai_Fried_Rice%29&oldid=4512943) | Wikibooks contributors | CC BY-SA 4.0 |
| `kung-pao-chicken.txt` | chicken | chinese | [Cookbook:Kung Pao Chicken](https://en.wikibooks.org/w/index.php?title=Cookbook:Kung_Pao_Chicken&oldid=4518961) | Wikibooks contributors | CC BY-SA 4.0 |
| `macaroni-and-cheese.txt` | pasta | american | [Cookbook:Macaroni and Cheese I](https://en.wikibooks.org/w/index.php?title=Cookbook:Macaroni_and_Cheese_I&oldid=4600879) | Wikibooks contributors | CC BY-SA 4.0 |
| `menemen.txt` | egg | turkish | [Cookbook:Menemen (Eggs with Onion, Green Pepper, and Tomato)](https://en.wikibooks.org/w/index.php?title=Cookbook:Menemen_%28Eggs_with_Onion,_Green_Pepper,_and_Tomato%29&oldid=4524815) | Wikibooks contributors | CC BY-SA 4.0 |
| `mexican-rice.txt` | rice | mexican | [Cookbook:Mexican Rice I](https://en.wikibooks.org/w/index.php?title=Cookbook:Mexican_Rice_I&oldid=4493781) | Wikibooks contributors | CC BY-SA 4.0 |
| `moqueca-de-peixe.txt` | fish | brazilian | [Cookbook:Moqueca de Peixe (Brazilian Seafood Stew)](https://en.wikibooks.org/w/index.php?title=Cookbook:Moqueca_de_Peixe_%28Brazilian_Seafood_Stew%29&oldid=4518657) | Wikibooks contributors | CC BY-SA 4.0 |
| `naporitan.txt` | pasta | japanese | [Cookbook:Spaghetti with Meat Sauce (Naporitan)](https://en.wikibooks.org/w/index.php?title=Cookbook:Spaghetti_with_Meat_Sauce_%28Naporitan%29&oldid=4516488) | Wikibooks contributors | CC BY-SA 4.0 |
| `pad-thai.txt` | pasta | thai | [Cookbook:Pad Thai](https://en.wikibooks.org/w/index.php?title=Cookbook:Pad_Thai&oldid=4581549) | Wikibooks contributors | CC BY-SA 4.0 |
| `paksiw-na-bangus.txt` | fish | filipino | [Cookbook:Paksiw na Bangus (Milkfish Stewed in Vinegar)](https://en.wikibooks.org/w/index.php?title=Cookbook:Paksiw_na_Bangus_%28Milkfish_Stewed_in_Vinegar%29&oldid=4494452) | Wikibooks contributors | CC BY-SA 4.0 |
| `pasta-e-fagioli.txt` | beans | italian | [Cookbook:Pasta and Bean Soup (Pasta e Fagioli)](https://en.wikibooks.org/w/index.php?title=Cookbook:Pasta_and_Bean_Soup_%28Pasta_e_Fagioli%29&oldid=4525005) | Wikibooks contributors | CC BY-SA 4.0 |
| `pastitsio.txt` | pasta | greek | [Cookbook:Pasta Casserole (Pastitsio)](https://en.wikibooks.org/w/index.php?title=Cookbook:Pasta_Casserole_%28Pastitsio%29&oldid=4534929) | Wikibooks contributors | CC BY-SA 4.0 |
| `pernil-asado.txt` | pork | puerto-rican | [Cookbook:Roasted Pork Shoulder (Pernil Asado)](https://en.wikibooks.org/w/index.php?title=Cookbook:Roasted_Pork_Shoulder_%28Pernil_Asado%29&oldid=4505979) | Wikibooks contributors | CC BY-SA 4.0 |
| `ratatouille.txt` | vegetable | french | [Cookbook:Ratatouille I](https://en.wikibooks.org/w/index.php?title=Cookbook:Ratatouille_I&oldid=4514115) | Wikibooks contributors | CC BY-SA 4.0 |
| `rendang.txt` | beef | indonesian | [Cookbook:Rendang (Indonesian Beef and Coconut Stew)](https://en.wikibooks.org/w/index.php?title=Cookbook:Rendang_%28Indonesian_Beef_and_Coconut_Stew%29&oldid=4541096) | Wikibooks contributors | CC BY-SA 4.0 |
| `risotto-alla-milanese.txt` | rice | italian | [Cookbook:Risotto alla Milanese](https://en.wikibooks.org/w/index.php?title=Cookbook:Risotto_alla_Milanese&oldid=4517968) | Wikibooks contributors | CC BY-SA 4.0 |
| `schweinsbraten.txt` | pork | austrian | [Cookbook:Roasted Pork with Potatoes and Onions (Schweinsbraten)](https://en.wikibooks.org/w/index.php?title=Cookbook:Roasted_Pork_with_Potatoes_and_Onions_%28Schweinsbraten%29&oldid=4508129) | Wikibooks contributors | CC BY-SA 4.0 |
| `shakshuka.txt` | egg | north-african | [Cookbook:Shakshuka](https://en.wikibooks.org/w/index.php?title=Cookbook:Shakshuka&oldid=4634493) | Wikibooks contributors | CC BY-SA 4.0 |
| `spaghetti-alla-carbonara.txt` | pasta | italian | [Cookbook:Spaghetti alla Carbonara](https://en.wikibooks.org/w/index.php?title=Cookbook:Spaghetti_alla_Carbonara&oldid=4684601) | Wikibooks contributors | CC BY-SA 4.0 |
| `texas-chili.txt` | beef | american | [Cookbook:Original Texas-Style Chili](https://en.wikibooks.org/w/index.php?title=Cookbook:Original_Texas-Style_Chili&oldid=4518786) | Wikibooks contributors | CC BY-SA 4.0 |
| `tod-mun.txt` | fish | thai | [Cookbook:Tod Mun (Thai Fish Cakes)](https://en.wikibooks.org/w/index.php?title=Cookbook:Tod_Mun_%28Thai_Fish_Cakes%29&oldid=4535142) | Wikibooks contributors | CC BY-SA 4.0 |
| `tortilla-de-patatas.txt` | egg | spanish | [Cookbook:Tortilla de Patatas](https://en.wikibooks.org/w/index.php?title=Cookbook:Tortilla_de_Patatas&oldid=4517810) | Wikibooks contributors | CC BY-SA 4.0 |
| `white-fish-ceviche.txt` | fish | peruvian | [Cookbook:White Fish Ceviche (Cebiche de Pescado)](https://en.wikibooks.org/w/index.php?title=Cookbook:White_Fish_Ceviche_%28Cebiche_de_Pescado%29&oldid=4509863) | Wikibooks contributors | CC BY-SA 4.0 |
| `yeung-chow-fried-rice.txt` | rice | chinese | [Cookbook:Yeung Chow Fried Rice](https://en.wikibooks.org/w/index.php?title=Cookbook:Yeung_Chow_Fried_Rice&oldid=4525780) | Wikibooks contributors | CC BY-SA 4.0 |

What we changed is recorded in each file on its `source-changes:` line:
in general, amounts were converted to metric, single values were chosen
where the source gives a range or no amount, the steps were reworded with
time estimates, and a scaling rule was added to every ingredient line.
The recipe files are licensed CC BY-SA 4.0; see `data/recipes/LICENSE`.
