//! Ingredients: what a recipe line refers to and what a product is
//! matched against.

use super::quantity::{Dimension, Unit};

/// Stable identifier, lower-case with dashes, for example `chicken-thigh`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IngredientId(pub String);

/// Broad grouping, used later by rule-based matching and by store aisles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Poultry,
    Meat,
    Fish,
    Dairy,
    Egg,
    Vegetable,
    Fruit,
    Grain,
    Legume,
    Nut,
    Herb,
    Spice,
    Oil,
    Condiment,
    Baking,
    Liquid,
    Other,
}

/// One ingredient.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ingredient {
    pub id: IngredientId,
    /// Display name.
    pub name: String,
    pub category: Category,

    /// The dimension this ingredient is accounted and bought in. Flour is
    /// `Mass`, milk is `Volume`, eggs are `Count`. Every amount of this
    /// ingredient converts to this dimension's base unit.
    pub base: Dimension,

    /// The units a recipe line may use for this ingredient. A unit outside
    /// `base` is only allowed if the matching conversion factor below is
    /// present (validation enforces this).
    pub allowed_units: Vec<Unit>,

    /// Density in milligrams per milliliter (water is 1000). Needed to
    /// convert between volume and mass. `None` if that conversion makes no
    /// sense for this ingredient (a whole chicken).
    pub density_mg_per_ml: Option<u32>,

    /// Mass of one piece in milligrams (a medium onion is 150_000). Needed
    /// to convert between pieces and mass. `None` if the ingredient is
    /// never counted.
    pub unit_mass_mg: Option<u32>,

    /// Edible share of the purchased amount, in parts per thousand, after
    /// peeling, trimming and boning. Waste is `1000 - yield_permille`.
    /// Recipes state edible amounts; shopping needs the purchased amount.
    /// 1000 means nothing is lost. Must be in 1..=1000.
    pub yield_permille: u16,
}
