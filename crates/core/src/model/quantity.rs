//! Exact quantities.
//!
//! The base units are the gram, the milliliter and the unit (one piece).
//! Amounts are stored as an integer number of **millionths** of the base
//! unit, so the math is integer-only and still exact for kitchen amounts
//! that are not whole grams or milliliters:
//!
//! - 1/8 teaspoon is 0.625 ml, which is `Micro(625_000)`.
//! - 1/8 teaspoon of flour at 0.53 g/ml is 0.33125 g, `Micro(331_250)`.
//!
//! No floating point is used anywhere.

/// An exact fixed-point number: a count of millionths.
///
/// `Micro(1_000_000)` is one whole. Depending on where it is used it is
/// millionths of a gram, of a milliliter, of a piece, or of the unit named
/// next to it (see [`Measure`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Micro(pub i64);

impl Micro {
    /// One whole, as millionths.
    pub const ONE: Micro = Micro(1_000_000);
}

/// What kind of thing a quantity measures. Each dimension has exactly one
/// base unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Dimension {
    /// Base unit: gram.
    Mass,
    /// Base unit: milliliter.
    Volume,
    /// Base unit: one piece (an egg, an onion, a bay leaf).
    Count,
}

/// A unit a recipe or a package can be written in.
///
/// Sizes are fixed and metric: cup = 240 ml, tablespoon = 15 ml,
/// teaspoon = 5 ml. (The factors themselves belong to the conversion
/// logic, which is the next step.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unit {
    Gram,
    Kilogram,
    Milliliter,
    Liter,
    Cup,
    Tablespoon,
    Teaspoon,
    /// One piece.
    Each,
}

/// An amount as a person writes it: a number and a unit, for example
/// "1.5 tsp". Recipe lines keep this form so that a file can be written
/// back exactly as it was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Measure {
    /// Millionths of `unit`. 1.5 tsp is `Micro(1_500_000)`.
    pub amount: Micro,
    pub unit: Unit,
}

/// An amount in a dimension's base unit. This is the form all math,
/// shopping and comparison is done in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseQty {
    pub dimension: Dimension,
    /// Millionths of the base unit: micrograms, nanoliters or millionths
    /// of a piece.
    pub amount: Micro,
}
