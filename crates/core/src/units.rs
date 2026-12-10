//! Units and conversions.
//!
//! Two kinds of conversion, with different promises:
//!
//! 1. **Within one kind of unit** (mass to mass, volume to volume, pieces
//!    to pieces). Going to the base unit is a multiplication and is always
//!    exact. Coming back is exact too, so `unit -> base -> unit` never
//!    loses anything. [`from_base`] refuses with [`ConvertError::Inexact`]
//!    rather than round.
//!
//! 2. **Across kinds** (volume to mass through the ingredient's density,
//!    pieces to mass through the mass of one piece). These cannot always
//!    be exact, so there is one rounding rule, used everywhere:
//!
//!    > Round to the nearest millionth of the target base unit. An exact
//!    > half rounds away from zero.
//!
//!    The result is therefore never more than half a millionth of a gram,
//!    milliliter or piece away from the true value.
//!
//! Amounts stay in the unit the recipe was written in. Conversion happens
//! only when a caller asks for it.

use crate::model::{BaseQty, Dimension, Ingredient, Measure, Micro, Unit};

/// Every unit, in the order used for display.
pub const ALL_UNITS: [Unit; 8] = [
    Unit::Gram,
    Unit::Kilogram,
    Unit::Milliliter,
    Unit::Liter,
    Unit::Cup,
    Unit::Tablespoon,
    Unit::Teaspoon,
    Unit::Each,
];

impl Unit {
    /// What this unit measures.
    pub const fn dimension(self) -> Dimension {
        match self {
            Unit::Gram | Unit::Kilogram => Dimension::Mass,
            Unit::Milliliter | Unit::Liter | Unit::Cup | Unit::Tablespoon | Unit::Teaspoon => {
                Dimension::Volume
            }
            Unit::Each => Dimension::Count,
        }
    }

    /// How many base units (grams, milliliters or pieces) one of this
    /// unit is.
    pub const fn base_per_unit(self) -> i64 {
        match self {
            Unit::Gram => 1,
            Unit::Kilogram => 1000,
            Unit::Milliliter => 1,
            Unit::Liter => 1000,
            Unit::Cup => 240,
            Unit::Tablespoon => 15,
            Unit::Teaspoon => 5,
            Unit::Each => 1,
        }
    }

    /// The short name used in data files.
    pub const fn symbol(self) -> &'static str {
        match self {
            Unit::Gram => "g",
            Unit::Kilogram => "kg",
            Unit::Milliliter => "ml",
            Unit::Liter => "l",
            Unit::Cup => "cup",
            Unit::Tablespoon => "tbsp",
            Unit::Teaspoon => "tsp",
            Unit::Each => "each",
        }
    }

    /// The unit with this short name, if there is one.
    pub fn from_symbol(symbol: &str) -> Option<Unit> {
        ALL_UNITS.into_iter().find(|u| u.symbol() == symbol)
    }
}

/// Why a conversion was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvertError {
    /// The result does not fit in 64 bits.
    Overflow,
    /// The amount cannot be written exactly in the requested unit.
    Inexact,
    /// The unit measures something else than the quantity (grams asked
    /// for a volume) and no ingredient was given to bridge them.
    DimensionMismatch,
    /// Volume and mass cannot be bridged: the ingredient has no density.
    MissingDensity,
    /// Pieces and mass cannot be bridged: the ingredient has no mass per
    /// piece.
    MissingUnitMass,
    /// The ingredient does not allow this unit.
    UnitNotAllowed,
}

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ConvertError::Overflow => "amount is too large",
            ConvertError::Inexact => "amount cannot be written exactly in that unit",
            ConvertError::DimensionMismatch => "unit measures a different kind of quantity",
            ConvertError::MissingDensity => "ingredient has no density",
            ConvertError::MissingUnitMass => "ingredient has no mass per piece",
            ConvertError::UnitNotAllowed => "unit is not allowed for this ingredient",
        })
    }
}

impl std::error::Error for ConvertError {}

/// The one rounding rule: `num / den` rounded to the nearest integer, an
/// exact half going away from zero. `den` must be positive.
pub fn div_round(num: i128, den: i128) -> i128 {
    debug_assert!(den > 0);
    let quotient = num / den;
    let remainder = num % den;
    if 2 * remainder.abs() >= den {
        quotient + num.signum()
    } else {
        quotient
    }
}

/// Converts an amount to its base unit. Always exact.
pub fn to_base(measure: Measure) -> Result<BaseQty, ConvertError> {
    let amount = measure
        .amount
        .0
        .checked_mul(measure.unit.base_per_unit())
        .ok_or(ConvertError::Overflow)?;
    Ok(BaseQty {
        dimension: measure.unit.dimension(),
        amount: Micro(amount),
    })
}

/// Writes a base quantity in `unit`, exactly. Fails with
/// [`ConvertError::Inexact`] if that would need rounding, and with
/// [`ConvertError::DimensionMismatch`] if the unit is of another kind.
pub fn from_base(qty: BaseQty, unit: Unit) -> Result<Measure, ConvertError> {
    if unit.dimension() != qty.dimension {
        return Err(ConvertError::DimensionMismatch);
    }
    let factor = unit.base_per_unit();
    if qty.amount.0 % factor != 0 {
        return Err(ConvertError::Inexact);
    }
    Ok(Measure {
        amount: Micro(qty.amount.0 / factor),
        unit,
    })
}

/// Writes a base quantity in `unit`, rounding with the one rounding rule
/// when it does not divide evenly.
pub fn from_base_rounded(qty: BaseQty, unit: Unit) -> Result<Measure, ConvertError> {
    if unit.dimension() != qty.dimension {
        return Err(ConvertError::DimensionMismatch);
    }
    let rounded = div_round(qty.amount.0 as i128, unit.base_per_unit() as i128);
    Ok(Measure {
        amount: Micro(rounded as i64),
        unit,
    })
}

/// Converts a base quantity to another kind of quantity for one
/// ingredient: volume to mass through its density, pieces to mass through
/// the mass of one piece, and the reverse of each. One rounding, with the
/// one rounding rule.
pub fn convert_dimension(
    qty: BaseQty,
    target: Dimension,
    ingredient: &Ingredient,
) -> Result<BaseQty, ConvertError> {
    if qty.dimension == target {
        return Ok(qty);
    }
    let density = || match ingredient.density_mg_per_ml {
        Some(d) if d > 0 => Ok(d as i128),
        _ => Err(ConvertError::MissingDensity),
    };
    let unit_mass = || match ingredient.unit_mass_mg {
        Some(m) if m > 0 => Ok(m as i128),
        _ => Err(ConvertError::MissingUnitMass),
    };
    // The result is `amount * num / den`. Density is in mg per ml and the
    // mass of one piece is in mg, hence the 1000s.
    let (num, den): (i128, i128) = match (qty.dimension, target) {
        (Dimension::Volume, Dimension::Mass) => (density()?, 1000),
        (Dimension::Mass, Dimension::Volume) => (1000, density()?),
        (Dimension::Count, Dimension::Mass) => (unit_mass()?, 1000),
        (Dimension::Mass, Dimension::Count) => (1000, unit_mass()?),
        (Dimension::Count, Dimension::Volume) => (unit_mass()?, density()?),
        (Dimension::Volume, Dimension::Count) => (density()?, unit_mass()?),
        _ => unreachable!("equal dimensions returned above"),
    };
    let amount = div_round(qty.amount.0 as i128 * num, den);
    let amount = i64::try_from(amount).map_err(|_| ConvertError::Overflow)?;
    Ok(BaseQty {
        dimension: target,
        amount: Micro(amount),
    })
}

/// Converts an amount written in a recipe to the base unit the ingredient
/// is accounted in (grams for flour, milliliters for milk, pieces for
/// eggs). Exact when the unit is of the ingredient's own kind; otherwise
/// rounded once with the one rounding rule.
pub fn to_ingredient_base(
    measure: Measure,
    ingredient: &Ingredient,
) -> Result<BaseQty, ConvertError> {
    if !ingredient.allowed_units.contains(&measure.unit) {
        return Err(ConvertError::UnitNotAllowed);
    }
    convert_dimension(to_base(measure)?, ingredient.base, ingredient)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, IngredientId};

    const ONE: i64 = 1_000_000;

    fn m(amount: i64, unit: Unit) -> Measure {
        Measure {
            amount: Micro(amount),
            unit,
        }
    }

    fn q(dimension: Dimension, amount: i64) -> BaseQty {
        BaseQty {
            dimension,
            amount: Micro(amount),
        }
    }

    fn ingredient(
        base: Dimension,
        density_mg_per_ml: Option<u32>,
        unit_mass_mg: Option<u32>,
    ) -> Ingredient {
        Ingredient {
            id: IngredientId("test".to_string()),
            name: "Test".to_string(),
            category: Category::Other,
            base,
            allowed_units: ALL_UNITS.to_vec(),
            density_mg_per_ml,
            unit_mass_mg,
            yield_permille: 1000,
        }
    }

    #[test]
    fn unit_sizes_are_the_documented_ones() {
        let expected = [
            (Unit::Gram, "g", Dimension::Mass, 1),
            (Unit::Kilogram, "kg", Dimension::Mass, 1000),
            (Unit::Milliliter, "ml", Dimension::Volume, 1),
            (Unit::Liter, "l", Dimension::Volume, 1000),
            (Unit::Cup, "cup", Dimension::Volume, 240),
            (Unit::Tablespoon, "tbsp", Dimension::Volume, 15),
            (Unit::Teaspoon, "tsp", Dimension::Volume, 5),
            (Unit::Each, "each", Dimension::Count, 1),
        ];
        assert_eq!(expected.len(), ALL_UNITS.len());
        for (unit, symbol, dimension, factor) in expected {
            assert_eq!(unit.symbol(), symbol);
            assert_eq!(unit.dimension(), dimension);
            assert_eq!(unit.base_per_unit(), factor);
            assert_eq!(Unit::from_symbol(symbol), Some(unit));
        }
        assert_eq!(Unit::from_symbol("oz"), None);
        assert_eq!(Unit::from_symbol("G"), None);
    }

    #[test]
    fn to_base_examples() {
        // 1.5 kg = 1500 g
        assert_eq!(to_base(m(1_500_000, Unit::Kilogram)), Ok(q(Dimension::Mass, 1500 * ONE)));
        // 2 cups = 480 ml
        assert_eq!(to_base(m(2 * ONE, Unit::Cup)), Ok(q(Dimension::Volume, 480 * ONE)));
        // 3 tbsp = 45 ml
        assert_eq!(to_base(m(3 * ONE, Unit::Tablespoon)), Ok(q(Dimension::Volume, 45 * ONE)));
        // 1/8 tsp = 0.625 ml
        assert_eq!(to_base(m(125_000, Unit::Teaspoon)), Ok(q(Dimension::Volume, 625_000)));
        // 0.75 l = 750 ml
        assert_eq!(to_base(m(750_000, Unit::Liter)), Ok(q(Dimension::Volume, 750 * ONE)));
        // 2.5 pieces
        assert_eq!(to_base(m(2_500_000, Unit::Each)), Ok(q(Dimension::Count, 2_500_000)));
        assert_eq!(to_base(m(i64::MAX, Unit::Cup)), Err(ConvertError::Overflow));
    }

    #[test]
    fn from_base_is_exact_or_refuses() {
        // 480 ml = 2 cups
        assert_eq!(from_base(q(Dimension::Volume, 480 * ONE), Unit::Cup), Ok(m(2 * ONE, Unit::Cup)));
        // 250 g = 0.25 kg
        assert_eq!(from_base(q(Dimension::Mass, 250 * ONE), Unit::Kilogram), Ok(m(250_000, Unit::Kilogram)));
        // 1 ml = 0.2 tsp
        assert_eq!(from_base(q(Dimension::Volume, ONE), Unit::Teaspoon), Ok(m(200_000, Unit::Teaspoon)));
        // 1 ml is 1/15 tbsp, which has no exact decimal form.
        assert_eq!(from_base(q(Dimension::Volume, ONE), Unit::Tablespoon), Err(ConvertError::Inexact));
        // One millionth of a gram is not a whole number of millionths of a kg.
        assert_eq!(from_base(q(Dimension::Mass, 1), Unit::Kilogram), Err(ConvertError::Inexact));
        assert_eq!(from_base(q(Dimension::Mass, ONE), Unit::Cup), Err(ConvertError::DimensionMismatch));
    }

    #[test]
    fn from_base_rounded_uses_the_rounding_rule() {
        // 1 ml = 0.0666666... tbsp -> 0.066667
        assert_eq!(from_base_rounded(q(Dimension::Volume, ONE), Unit::Tablespoon), Ok(m(66_667, Unit::Tablespoon)));
        // 100 ml = 0.41666666... cup -> 0.416667
        assert_eq!(from_base_rounded(q(Dimension::Volume, 100 * ONE), Unit::Cup), Ok(m(416_667, Unit::Cup)));
        // 1 ml = 0.004166666... cup -> 0.004167
        assert_eq!(from_base_rounded(q(Dimension::Volume, ONE), Unit::Cup), Ok(m(4_167, Unit::Cup)));
        // 0.0025 g is exactly 2.5 millionths of a kg: the half goes up.
        assert_eq!(from_base_rounded(q(Dimension::Mass, 2_500), Unit::Kilogram), Ok(m(3, Unit::Kilogram)));
        assert_eq!(from_base_rounded(q(Dimension::Mass, 2_499), Unit::Kilogram), Ok(m(2, Unit::Kilogram)));
        assert_eq!(from_base_rounded(q(Dimension::Mass, ONE), Unit::Cup), Err(ConvertError::DimensionMismatch));
    }

    #[test]
    fn div_round_rounds_halves_away_from_zero() {
        assert_eq!(div_round(5, 2), 3);
        assert_eq!(div_round(3, 2), 2);
        assert_eq!(div_round(1, 2), 1);
        assert_eq!(div_round(4, 3), 1);
        assert_eq!(div_round(5, 3), 2);
        assert_eq!(div_round(0, 7), 0);
        assert_eq!(div_round(-5, 2), -3);
        assert_eq!(div_round(-4, 3), -1);
        assert_eq!(div_round(49, 100), 0);
        assert_eq!(div_round(50, 100), 1);
    }

    #[test]
    fn same_kind_round_trips_are_exact_for_every_unit() {
        let amounts = [
            1,
            125_000,
            250_000,
            333_333,
            500_000,
            ONE,
            1_500_000,
            2_250_000,
            7 * ONE,
            1_234_567_891,
            999_999_999_999,
        ];
        for unit in ALL_UNITS {
            for amount in amounts {
                let original = m(amount, unit);
                let base = to_base(original).unwrap();
                assert_eq!(base.dimension, unit.dimension());
                assert_eq!(from_base(base, unit), Ok(original), "{amount} {}", unit.symbol());
            }
        }
    }

    #[test]
    fn volume_to_mass_through_density() {
        let salt = ingredient(Dimension::Mass, Some(1200), None);
        // 1 tsp = 5 ml; 5 ml x 1.2 g/ml = 6 g
        assert_eq!(to_ingredient_base(m(ONE, Unit::Teaspoon), &salt), Ok(q(Dimension::Mass, 6 * ONE)));

        let flour = ingredient(Dimension::Mass, Some(530), None);
        // 1/8 tsp = 0.625 ml; 0.625 x 0.53 = 0.33125 g
        assert_eq!(to_ingredient_base(m(125_000, Unit::Teaspoon), &flour), Ok(q(Dimension::Mass, 331_250)));
        // 1 cup = 240 ml; 240 x 0.53 = 127.2 g
        assert_eq!(to_ingredient_base(m(ONE, Unit::Cup), &flour), Ok(q(Dimension::Mass, 127_200_000)));
        // Mass units pass straight through.
        assert_eq!(to_ingredient_base(m(2 * ONE, Unit::Kilogram), &flour), Ok(q(Dimension::Mass, 2000 * ONE)));
    }

    #[test]
    fn mass_to_volume_through_density_rounds_once() {
        let flour = ingredient(Dimension::Volume, Some(530), None);
        // 100 g / 0.53 g/ml = 188.679245283... ml -> 188.679245
        assert_eq!(
            convert_dimension(q(Dimension::Mass, 100 * ONE), Dimension::Volume, &flour),
            Ok(q(Dimension::Volume, 188_679_245))
        );
        let cream = ingredient(Dimension::Volume, Some(1010), None);
        // 100 g / 1.01 g/ml = 99.00990099... ml -> 99.009901
        assert_eq!(
            to_ingredient_base(m(100 * ONE, Unit::Gram), &cream),
            Ok(q(Dimension::Volume, 99_009_901))
        );
        // Density 2 g/ml: 0.000001 g is exactly half a millionth of a ml,
        // and the half goes up; 0.000003 g is 1.5 millionths -> 2.
        let dense = ingredient(Dimension::Volume, Some(2000), None);
        assert_eq!(convert_dimension(q(Dimension::Mass, 1), Dimension::Volume, &dense), Ok(q(Dimension::Volume, 1)));
        assert_eq!(convert_dimension(q(Dimension::Mass, 3), Dimension::Volume, &dense), Ok(q(Dimension::Volume, 2)));
    }

    #[test]
    fn pieces_through_the_mass_of_one_piece() {
        let onion = ingredient(Dimension::Mass, Some(600), Some(150_000));
        // 1.5 onions x 150 g = 225 g
        assert_eq!(to_ingredient_base(m(1_500_000, Unit::Each), &onion), Ok(q(Dimension::Mass, 225 * ONE)));
        // 100 g / 150 g = 0.666666... onion -> 0.666667
        assert_eq!(
            convert_dimension(q(Dimension::Mass, 100 * ONE), Dimension::Count, &onion),
            Ok(q(Dimension::Count, 666_667))
        );
        // 1 onion = 150 g; 150 g / 0.6 g/ml = 250 ml
        assert_eq!(
            convert_dimension(q(Dimension::Count, ONE), Dimension::Volume, &onion),
            Ok(q(Dimension::Volume, 250 * ONE))
        );
        // 250 ml x 0.6 = 150 g = 1 onion
        assert_eq!(
            convert_dimension(q(Dimension::Volume, 250 * ONE), Dimension::Count, &onion),
            Ok(q(Dimension::Count, ONE))
        );
    }

    #[test]
    fn missing_factors_and_disallowed_units_are_errors() {
        let chicken = ingredient(Dimension::Mass, None, None);
        assert_eq!(to_ingredient_base(m(ONE, Unit::Cup), &chicken), Err(ConvertError::MissingDensity));
        assert_eq!(to_ingredient_base(m(ONE, Unit::Each), &chicken), Err(ConvertError::MissingUnitMass));
        let zero = ingredient(Dimension::Mass, Some(0), Some(0));
        assert_eq!(to_ingredient_base(m(ONE, Unit::Cup), &zero), Err(ConvertError::MissingDensity));
        assert_eq!(to_ingredient_base(m(ONE, Unit::Each), &zero), Err(ConvertError::MissingUnitMass));

        let mut grams_only = ingredient(Dimension::Mass, Some(1000), None);
        grams_only.allowed_units = vec![Unit::Gram];
        assert_eq!(to_ingredient_base(m(ONE, Unit::Cup), &grams_only), Err(ConvertError::UnitNotAllowed));
        assert_eq!(to_ingredient_base(m(ONE, Unit::Gram), &grams_only), Ok(q(Dimension::Mass, ONE)));
    }

    /// The error of a density conversion, measured against exact
    /// arithmetic done here independently, is never more than half a
    /// millionth of the target unit (so always below one millionth).
    #[test]
    fn density_conversion_error_stays_below_one_millionth() {
        let densities = [70u32, 100, 333, 400, 530, 600, 999, 1000, 1001, 1200, 1420, 2000, 7919];
        let amounts = [1i64, 2, 3, 7, 999, 125_000, 333_333, 625_000, ONE, 1_234_567, 240 * ONE, 987_654_321_987];
        let mut checked = 0;
        for d in densities {
            let ing = ingredient(Dimension::Mass, Some(d), None);
            for a in amounts {
                // volume -> mass: true value is a * d / 1000
                let got = convert_dimension(q(Dimension::Volume, a), Dimension::Mass, &ing).unwrap();
                let error_times_den = (got.amount.0 as i128 * 1000 - a as i128 * d as i128).abs();
                assert!(2 * error_times_den <= 1000, "volume->mass d={d} a={a}");
                // mass -> volume: true value is a * 1000 / d
                let got = convert_dimension(q(Dimension::Mass, a), Dimension::Volume, &ing).unwrap();
                let error_times_den = (got.amount.0 as i128 * d as i128 - a as i128 * 1000).abs();
                assert!(2 * error_times_den <= d as i128, "mass->volume d={d} a={a}");
                checked += 2;
            }
        }
        assert_eq!(checked, 2 * densities.len() * amounts.len());
    }

    /// Whole millionths of a liter (which covers every spoon and cup
    /// fraction down to 1/8 tsp) convert to mass exactly, so going to
    /// mass and back returns the same volume.
    #[test]
    fn kitchen_volumes_survive_a_trip_through_mass() {
        let fractions = [125_000i64, 250_000, 500_000, 750_000, ONE, 1_500_000, 3 * ONE];
        for d in [70u32, 530, 600, 910, 1000, 1200, 1420] {
            let ing = ingredient(Dimension::Mass, Some(d), None);
            for unit in [Unit::Teaspoon, Unit::Tablespoon, Unit::Cup, Unit::Milliliter, Unit::Liter] {
                for f in fractions {
                    let original = m(f, unit);
                    let mass = to_ingredient_base(original, &ing).unwrap();
                    let volume = convert_dimension(mass, Dimension::Volume, &ing).unwrap();
                    assert_eq!(from_base(volume, unit), Ok(original), "d={d} {f} {}", unit.symbol());
                }
            }
        }
    }
}
