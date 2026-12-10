//! Checks on the sample ingredient data in `data/ingredients`.

use std::path::PathBuf;

use food_core::format::{load_ingredients, write_ingredients};
use food_core::model::{BaseQty, Dimension, Ingredient, Measure, Micro};
use food_core::units::{convert_dimension, from_base, from_base_rounded, to_base, to_ingredient_base};

fn ingredients_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/ingredients/ingredients.txt")
}

fn load() -> Vec<Ingredient> {
    load_ingredients(&ingredients_path()).unwrap_or_else(|errors| {
        let lines: Vec<String> = errors.iter().map(|e| e.to_string()).collect();
        panic!("sample ingredients do not load:\n{}", lines.join("\n"));
    })
}

/// Amounts tried on every ingredient and unit, in millionths: awkward
/// small values, kitchen fractions, whole numbers and a large value.
const AMOUNTS: [i64; 12] = [
    1,
    125_000,
    250_000,
    333_333,
    500_000,
    750_000,
    1_000_000,
    1_500_000,
    2_250_000,
    7_000_000,
    1_234_567_891,
    250_000_000_000,
];

#[test]
fn sample_ingredients_load_validate_and_write_back_identically() {
    let ingredients = load();
    assert!(ingredients.len() >= 50, "only {} ingredients", ingredients.len());
    let text = std::fs::read_to_string(ingredients_path()).unwrap();
    assert_eq!(write_ingredients(&ingredients), text);
    println!("sample ingredients: {}", ingredients.len());
}

#[test]
fn conversions_round_trip_without_loss_on_every_ingredient_and_unit() {
    let ingredients = load();
    let mut checked = 0;
    for ing in &ingredients {
        for &unit in &ing.allowed_units {
            for amount in AMOUNTS {
                let original = Measure { amount: Micro(amount), unit };
                let base = to_base(original).unwrap();
                assert_eq!(base.dimension, unit.dimension());
                assert_eq!(
                    from_base(base, unit),
                    Ok(original),
                    "{} {} of {}",
                    amount,
                    unit.symbol(),
                    ing.id.0
                );
                checked += 1;
            }
        }
    }
    let pairs: usize = ingredients.iter().map(|i| i.allowed_units.len()).sum();
    assert_eq!(checked, pairs * AMOUNTS.len());
    println!("same-kind round trips checked: {checked} ({pairs} ingredient-unit pairs), all exact");
}

/// The exact value of a conversion as a fraction `num / den` of the
/// source amount, worked out here without using the code under test.
fn exact_ratio(from: Dimension, to: Dimension, ing: &Ingredient) -> (i128, i128) {
    let d = ing.density_mg_per_ml.map(|v| v as i128);
    let m = ing.unit_mass_mg.map(|v| v as i128);
    match (from, to) {
        (Dimension::Volume, Dimension::Mass) => (d.unwrap(), 1000),
        (Dimension::Mass, Dimension::Volume) => (1000, d.unwrap()),
        (Dimension::Count, Dimension::Mass) => (m.unwrap(), 1000),
        (Dimension::Mass, Dimension::Count) => (1000, m.unwrap()),
        (Dimension::Count, Dimension::Volume) => (m.unwrap(), d.unwrap()),
        (Dimension::Volume, Dimension::Count) => (d.unwrap(), m.unwrap()),
        _ => (1, 1),
    }
}

#[test]
fn density_and_piece_conversions_stay_below_one_millionth_per_conversion() {
    let ingredients = load();
    let mut conversions = 0;
    let mut exact = 0;
    let mut worst_round_trip = 0i64;
    let mut worst_density_round_trip = 0i64;
    for ing in &ingredients {
        for &unit in &ing.allowed_units {
            if unit.dimension() == ing.base {
                continue;
            }
            let (num, den) = exact_ratio(unit.dimension(), ing.base, ing);
            for amount in AMOUNTS {
                let original = Measure { amount: Micro(amount), unit };
                let source = to_base(original).unwrap();
                let got = to_ingredient_base(original, ing).unwrap();
                assert_eq!(got.dimension, ing.base);

                // One conversion: the error is at most half a millionth
                // of the target base unit, so always below one millionth.
                let error_times_den = (got.amount.0 as i128 * den - source.amount.0 as i128 * num).abs();
                assert!(
                    2 * error_times_den <= den,
                    "{} {} of {}: error above half a millionth",
                    amount,
                    unit.symbol(),
                    ing.id.0
                );
                if error_times_den == 0 {
                    exact += 1;
                }

                // There and back. The first rounding (at most half a
                // millionth of the target unit) is multiplied by the
                // conversion factor on the way back, so the drift, in
                // millionths of the starting unit, can be up to half the
                // factor (`den / num`, per unit size) plus one. For
                // density conversions that is about one millionth; for a
                // 15 g piece counted in grams it is about eight.
                let back: BaseQty = convert_dimension(got, unit.dimension(), ing).unwrap();
                let back = from_base_rounded(back, unit).unwrap();
                let drift = (back.amount.0 - amount).abs();
                let per_unit = unit.base_per_unit() as i128;
                assert!(
                    2 * num * per_unit * drift as i128 <= den + 2 * num * per_unit,
                    "{} {} of {}: drift {drift}",
                    amount,
                    unit.symbol(),
                    ing.id.0
                );
                if unit.dimension() == Dimension::Volume && ing.base == Dimension::Mass {
                    worst_density_round_trip = worst_density_round_trip.max(drift);
                }
                worst_round_trip = worst_round_trip.max(drift);
                conversions += 1;
            }
        }
    }
    assert!(conversions > 0);
    println!(
        "cross-kind conversions checked: {conversions}; exact: {exact}; max single-conversion error: half a millionth; max there-and-back drift: {worst_density_round_trip} millionth(s) for volume to mass, {worst_round_trip} overall"
    );
}

#[test]
fn every_ingredient_can_reach_its_base_unit_from_every_allowed_unit() {
    for ing in &load() {
        assert!((1..=1000).contains(&ing.yield_permille), "{}", ing.id.0);
        for &unit in &ing.allowed_units {
            let one = Measure { amount: Micro::ONE, unit };
            let base = to_ingredient_base(one, ing).unwrap_or_else(|e| {
                panic!("{}: 1 {} cannot be converted: {e}", ing.id.0, unit.symbol())
            });
            assert!(base.amount.0 > 0, "{} {}", ing.id.0, unit.symbol());
        }
        // A unit the ingredient does not list is refused.
        for unit in food_core::units::ALL_UNITS {
            if !ing.allowed_units.contains(&unit) {
                let one = Measure { amount: Micro::ONE, unit };
                assert!(to_ingredient_base(one, ing).is_err(), "{} {}", ing.id.0, unit.symbol());
            }
        }
    }
}
