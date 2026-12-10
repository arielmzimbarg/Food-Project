//! Recipe scaling.
//!
//! Each ingredient line is scaled from the recipe's servings to the
//! requested servings by its own rule, then rounded to an amount a cook
//! can measure. Everything is integer math.
//!
//! # The rules
//!
//! With `from` the original servings and `to` the requested servings:
//!
//! - **linear**: `amount x to / from`
//! - **reduced N/D**: follows only N/D of the change:
//!   `amount x (1 + (to/from - 1) x N/D)`. With the default 1/2, doubling
//!   gives 1.5x and halving gives 0.75x.
//! - **fixed**: unchanged.
//!
//! The exact result is rounded once to a millionth of the line's unit
//! with the rounding rule of [`crate::units`] (nearest, halves up).
//!
//! # Kitchen rounding
//!
//! The exact result is then rounded to the nearest step, halves up, and
//! never below one step (an ingredient never rounds away to nothing):
//!
//! | Unit | Amount | Step |
//! | --- | --- | --- |
//! | g, ml | under 20 | 1 |
//! | g, ml | 20 to under 100 | 5 |
//! | g, ml | 100 to under 500 | 10 |
//! | g, ml | 500 to under 1000 | 25 |
//! | g, ml | 1000 and up | 50 |
//! | kg, l | any | as grams or milliliters |
//! | tsp | under 1 | 1/8 |
//! | tsp | 1 to under 3 | 1/4 |
//! | tsp | 3 and up | 1/2 |
//! | tbsp | under 4 | 1/2 |
//! | tbsp | 4 and up | 1 |
//! | cup | any | 1/4 |
//! | each | under 2 | 1/2 |
//! | each | 2 and up | 1 |
//!
//! The unit is never changed. Two cases are left exactly as written, with
//! no rounding: `fixed` lines, and every line when the servings do not
//! change.

use crate::model::{IngredientId, Measure, Micro, Recipe, RecipeId, ScalingRule, Unit};
use crate::units::div_round;

/// Why scaling was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleError {
    /// Servings must be at least 1 on both sides.
    ZeroServings,
    /// A reduced factor must satisfy `0 < num <= den`.
    BadFactor,
    /// The result does not fit in 64 bits.
    Overflow,
}

impl std::fmt::Display for ScaleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ScaleError::ZeroServings => "servings must be at least 1",
            ScaleError::BadFactor => "reduced factor must be greater than 0 and at most 1",
            ScaleError::Overflow => "amount is too large",
        })
    }
}

impl std::error::Error for ScaleError {}

/// Scales one amount by its rule, exactly, then rounds once to a
/// millionth. No kitchen rounding.
pub fn scale_amount(
    amount: Micro,
    rule: ScalingRule,
    from: u32,
    to: u32,
) -> Result<Micro, ScaleError> {
    if from == 0 || to == 0 {
        return Err(ScaleError::ZeroServings);
    }
    let (from, to) = (from as i128, to as i128);
    // The result is `amount * num / den`.
    let (num, den): (i128, i128) = match rule {
        ScalingRule::Fixed => (1, 1),
        ScalingRule::Linear => (to, from),
        ScalingRule::Reduced(factor) => {
            if factor.num == 0 || factor.den == 0 || factor.num > factor.den {
                return Err(ScaleError::BadFactor);
            }
            let (n, d) = (factor.num as i128, factor.den as i128);
            // 1 + (to/from - 1) * n/d  =  (from*d + (to - from)*n) / (from*d)
            (from * d + (to - from) * n, from * d)
        }
    };
    let scaled = div_round(amount.0 as i128 * num, den);
    i64::try_from(scaled)
        .map(Micro)
        .map_err(|_| ScaleError::Overflow)
}

const ONE: i64 = Micro::ONE.0;

/// Steps for grams and milliliters: under `limit`, round to `step`.
const SMALL_UNIT_STEPS: [(i64, i64); 4] = [(20, 1), (100, 5), (500, 10), (1000, 25)];
/// Step for grams and milliliters from the last limit up.
const SMALL_UNIT_TOP_STEP: i64 = 50;

/// The rounding step for an amount in grams or milliliters, as millionths.
fn small_unit_step(amount: i64) -> i64 {
    for (limit, step) in SMALL_UNIT_STEPS {
        if amount < limit * ONE {
            return step * ONE;
        }
    }
    SMALL_UNIT_TOP_STEP * ONE
}

/// The kitchen rounding step for an amount in a unit, in millionths of
/// that unit. See the table in the module documentation.
pub fn kitchen_step(unit: Unit, amount: Micro) -> Micro {
    let a = amount.0;
    Micro(match unit {
        Unit::Gram | Unit::Milliliter => small_unit_step(a),
        // A kilogram or liter is rounded as grams or milliliters.
        Unit::Kilogram | Unit::Liter => small_unit_step(a.saturating_mul(1000)) / 1000,
        Unit::Teaspoon => {
            if a < ONE {
                125_000
            } else if a < 3 * ONE {
                250_000
            } else {
                500_000
            }
        }
        Unit::Tablespoon => {
            if a < 4 * ONE {
                500_000
            } else {
                ONE
            }
        }
        Unit::Cup => 250_000,
        Unit::Each => {
            if a < 2 * ONE {
                500_000
            } else {
                ONE
            }
        }
    })
}

/// Rounds an amount to the nearest kitchen step, halves up, never below
/// one step. Zero and negative amounts are returned unchanged.
pub fn round_kitchen(measure: Measure) -> Measure {
    if measure.amount.0 <= 0 {
        return measure;
    }
    let step = kitchen_step(measure.unit, measure.amount).0;
    let steps = div_round(measure.amount.0 as i128, step as i128).max(1);
    Measure {
        amount: Micro((steps * step as i128) as i64),
        unit: measure.unit,
    }
}

/// One ingredient line after scaling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaledLine {
    pub ingredient: IngredientId,
    /// The amount as written in the recipe.
    pub original: Measure,
    /// The scaled amount before kitchen rounding, to a millionth.
    pub exact: Measure,
    /// The amount to use: `exact` rounded to a kitchen step.
    pub measure: Measure,
    pub scaling: ScalingRule,
    pub optional: bool,
    pub note: String,
}

/// A recipe scaled to a number of servings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaledRecipe {
    pub recipe: RecipeId,
    pub original_servings: u32,
    pub servings: u32,
    pub lines: Vec<ScaledLine>,
}

/// Scales every ingredient line of a recipe to `servings` people.
pub fn scale_recipe(recipe: &Recipe, servings: u32) -> Result<ScaledRecipe, ScaleError> {
    let mut lines = Vec::with_capacity(recipe.lines.len());
    for line in &recipe.lines {
        let exact = Measure {
            amount: scale_amount(line.measure.amount, line.scaling, recipe.servings, servings)?,
            unit: line.measure.unit,
        };
        let unchanged = servings == recipe.servings || line.scaling == ScalingRule::Fixed;
        let measure = if unchanged {
            line.measure
        } else {
            round_kitchen(exact)
        };
        lines.push(ScaledLine {
            ingredient: line.ingredient.clone(),
            original: line.measure,
            exact,
            measure,
            scaling: line.scaling,
            optional: line.optional,
            note: line.note.clone(),
        });
    }
    Ok(ScaledRecipe {
        recipe: recipe.id.clone(),
        original_servings: recipe.servings,
        servings,
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{License, Ratio, RecipeLine, Source};

    const HALF: ScalingRule = ScalingRule::Reduced(Ratio::HALF);

    fn m(amount: i64, unit: Unit) -> Measure {
        Measure {
            amount: Micro(amount),
            unit,
        }
    }

    #[test]
    fn the_default_reduced_factor_gives_the_agreed_numbers() {
        // Doubling gives 1.5x, halving gives 0.75x.
        assert_eq!(scale_amount(Micro(ONE), HALF, 4, 8), Ok(Micro(1_500_000)));
        assert_eq!(scale_amount(Micro(ONE), HALF, 4, 2), Ok(Micro(750_000)));
        assert_eq!(scale_amount(Micro(ONE), HALF, 4, 4), Ok(Micro(ONE)));
        // Linear and fixed for comparison.
        assert_eq!(scale_amount(Micro(ONE), ScalingRule::Linear, 4, 8), Ok(Micro(2 * ONE)));
        assert_eq!(scale_amount(Micro(ONE), ScalingRule::Linear, 4, 2), Ok(Micro(500_000)));
        assert_eq!(scale_amount(Micro(ONE), ScalingRule::Fixed, 4, 8), Ok(Micro(ONE)));
        assert_eq!(scale_amount(Micro(ONE), ScalingRule::Fixed, 4, 1), Ok(Micro(ONE)));
    }

    #[test]
    fn a_reduced_factor_of_one_is_linear_and_smaller_factors_follow_less() {
        let full = ScalingRule::Reduced(Ratio { num: 1, den: 1 });
        let quarter = ScalingRule::Reduced(Ratio { num: 1, den: 4 });
        for (from, to) in [(4, 8), (4, 1), (3, 7), (6, 4)] {
            assert_eq!(
                scale_amount(Micro(ONE), full, from, to),
                scale_amount(Micro(ONE), ScalingRule::Linear, from, to)
            );
        }
        // 4 -> 12 is 3x; a quarter of the +2 change is +0.5.
        assert_eq!(scale_amount(Micro(ONE), quarter, 4, 12), Ok(Micro(1_500_000)));
    }

    #[test]
    fn exact_scaling_rounds_once_to_a_millionth() {
        // 1 x 1/3 = 0.333333...; 2 x 1/3 = 0.666666... -> 0.666667
        assert_eq!(scale_amount(Micro(ONE), ScalingRule::Linear, 3, 1), Ok(Micro(333_333)));
        assert_eq!(scale_amount(Micro(2 * ONE), ScalingRule::Linear, 3, 1), Ok(Micro(666_667)));
        // 0.000001 x 1/2 is exactly half a millionth: goes up.
        assert_eq!(scale_amount(Micro(1), ScalingRule::Linear, 2, 1), Ok(Micro(1)));
    }

    #[test]
    fn bad_input_is_refused() {
        assert_eq!(scale_amount(Micro(ONE), ScalingRule::Linear, 0, 4), Err(ScaleError::ZeroServings));
        assert_eq!(scale_amount(Micro(ONE), ScalingRule::Linear, 4, 0), Err(ScaleError::ZeroServings));
        for (num, den) in [(0, 2), (1, 0), (3, 2)] {
            let rule = ScalingRule::Reduced(Ratio { num, den });
            assert_eq!(scale_amount(Micro(ONE), rule, 4, 8), Err(ScaleError::BadFactor));
        }
        assert_eq!(
            scale_amount(Micro(i64::MAX), ScalingRule::Linear, 1, 2),
            Err(ScaleError::Overflow)
        );
    }

    #[test]
    fn kitchen_steps_match_the_table() {
        let cases = [
            (Unit::Gram, 19_999_999, ONE),
            (Unit::Gram, 20 * ONE, 5 * ONE),
            (Unit::Gram, 99_999_999, 5 * ONE),
            (Unit::Gram, 100 * ONE, 10 * ONE),
            (Unit::Gram, 499_999_999, 10 * ONE),
            (Unit::Gram, 500 * ONE, 25 * ONE),
            (Unit::Gram, 999_999_999, 25 * ONE),
            (Unit::Gram, 1000 * ONE, 50 * ONE),
            (Unit::Milliliter, 60 * ONE, 5 * ONE),
            (Unit::Milliliter, 5000 * ONE, 50 * ONE),
            // 0.019 kg is 19 g: step 1 g = 0.001 kg
            (Unit::Kilogram, 19_000, 1_000),
            // 0.3 kg is 300 g: step 10 g = 0.01 kg
            (Unit::Kilogram, 300_000, 10_000),
            // 1.5 kg: step 50 g = 0.05 kg
            (Unit::Kilogram, 1_500_000, 50_000),
            (Unit::Liter, 750_000, 25_000),
            (Unit::Teaspoon, 999_999, 125_000),
            (Unit::Teaspoon, ONE, 250_000),
            (Unit::Teaspoon, 2_999_999, 250_000),
            (Unit::Teaspoon, 3 * ONE, 500_000),
            (Unit::Tablespoon, 3_999_999, 500_000),
            (Unit::Tablespoon, 4 * ONE, ONE),
            (Unit::Cup, 100_000, 250_000),
            (Unit::Cup, 9 * ONE, 250_000),
            (Unit::Each, 1_999_999, 500_000),
            (Unit::Each, 2 * ONE, ONE),
        ];
        for (unit, amount, step) in cases {
            assert_eq!(kitchen_step(unit, Micro(amount)), Micro(step), "{amount} {}", unit.symbol());
        }
    }

    #[test]
    fn kitchen_rounding_goes_to_the_nearest_step_with_halves_up() {
        let cases = [
            // 337.5 g, step 10 -> 340
            (m(337_500_000, Unit::Gram), 340 * ONE),
            // 12.5 g, step 1: the half goes up -> 13
            (m(12_500_000, Unit::Gram), 13 * ONE),
            (m(12_499_999, Unit::Gram), 12 * ONE),
            // 0.3125 tsp is 2.5 eighths -> 3 eighths
            (m(312_500, Unit::Teaspoon), 375_000),
            // 0.31 tsp is 2.48 eighths -> 2 eighths
            (m(310_000, Unit::Teaspoon), 250_000),
            // 0.375 kg = 375 g, step 10 -> 380 g
            (m(375_000, Unit::Kilogram), 380_000),
            // 3.333333 pieces, step 1 -> 3
            (m(3_333_333, Unit::Each), 3 * ONE),
            // 1.666667 pieces, step 1/2 -> 1.5
            (m(1_666_667, Unit::Each), 1_500_000),
            // Already on a step: unchanged.
            (m(1_500_000, Unit::Tablespoon), 1_500_000),
        ];
        for (input, expected) in cases {
            assert_eq!(round_kitchen(input), m(expected, input.unit), "{input:?}");
        }
    }

    #[test]
    fn kitchen_rounding_never_goes_below_one_step() {
        assert_eq!(round_kitchen(m(1, Unit::Gram)), m(ONE, Unit::Gram));
        assert_eq!(round_kitchen(m(15_625, Unit::Teaspoon)), m(125_000, Unit::Teaspoon));
        assert_eq!(round_kitchen(m(100_000, Unit::Tablespoon)), m(500_000, Unit::Tablespoon));
        assert_eq!(round_kitchen(m(100_000, Unit::Cup)), m(250_000, Unit::Cup));
        assert_eq!(round_kitchen(m(200_000, Unit::Each)), m(500_000, Unit::Each));
        assert_eq!(round_kitchen(m(100, Unit::Kilogram)), m(1_000, Unit::Kilogram));
        // Nothing stays nothing.
        assert_eq!(round_kitchen(m(0, Unit::Gram)), m(0, Unit::Gram));
    }

    fn recipe() -> Recipe {
        let line = |id: &str, amount: i64, unit: Unit, scaling: ScalingRule| RecipeLine {
            ingredient: IngredientId(id.to_string()),
            measure: m(amount, unit),
            scaling,
            optional: id == "pepper",
            note: if id == "chicken" { "cubed".to_string() } else { String::new() },
        };
        Recipe {
            id: RecipeId("test".to_string()),
            name: "Test".to_string(),
            cuisine: "test".to_string(),
            kind: "chicken".to_string(),
            main_ingredient: IngredientId("chicken".to_string()),
            servings: 4,
            lines: vec![
                line("chicken", 450 * ONE, Unit::Gram, ScalingRule::Linear),
                line("salt", ONE, Unit::Teaspoon, HALF),
                line("pepper", 7_500_000, Unit::Gram, ScalingRule::Reduced(Ratio { num: 3, den: 4 })),
                line("bay-leaf", ONE, Unit::Each, ScalingRule::Fixed),
                line("oil", 2_300_000, Unit::Tablespoon, ScalingRule::Fixed),
            ],
            steps: vec![],
            source: Source {
                title: "t".to_string(),
                url: "u".to_string(),
                permalink: "p".to_string(),
                license: License::Cc0,
                author: "a".to_string(),
                retrieved: "2026-12-10".to_string(),
                changes: "c".to_string(),
            },
        }
    }

    #[test]
    fn scales_a_whole_recipe_line_by_line() {
        let scaled = scale_recipe(&recipe(), 6).unwrap();
        assert_eq!(scaled.recipe.0, "test");
        assert_eq!((scaled.original_servings, scaled.servings), (4, 6));
        let got: Vec<(i64, i64)> = scaled.lines.iter().map(|l| (l.exact.amount.0, l.measure.amount.0)).collect();
        assert_eq!(
            got,
            vec![
                // 450 x 6/4 = 675 g; step 25 -> 675
                (675 * ONE, 675 * ONE),
                // 1 x 1.25 = 1.25 tsp; step 1/4 -> 1.25
                (1_250_000, 1_250_000),
                // 7.5 x (1 + 0.5 x 3/4) = 10.3125 g; step 1 -> 10
                (10_312_500, 10 * ONE),
                // fixed: as written
                (ONE, ONE),
                // fixed: as written, even though 2.3 tbsp is not on a step
                (2_300_000, 2_300_000),
            ]
        );
        assert_eq!(scaled.lines[0].original, m(450 * ONE, Unit::Gram));
        assert_eq!(scaled.lines[0].note, "cubed");
        assert!(scaled.lines[2].optional);
        assert_eq!(scaled.lines[2].measure.unit, Unit::Gram);
    }

    #[test]
    fn scaling_to_the_same_servings_changes_nothing() {
        let recipe = recipe();
        let scaled = scale_recipe(&recipe, 4).unwrap();
        for (line, original) in scaled.lines.iter().zip(&recipe.lines) {
            assert_eq!(line.measure, original.measure);
            assert_eq!(line.exact, original.measure);
        }
        assert_eq!(scale_recipe(&recipe, 0), Err(ScaleError::ZeroServings));
    }

    #[test]
    fn scaling_is_deterministic() {
        let recipe = recipe();
        assert_eq!(scale_recipe(&recipe, 7), scale_recipe(&recipe, 7));
    }
}
