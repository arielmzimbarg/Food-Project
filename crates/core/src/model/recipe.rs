//! Recipes, their ingredient lines, steps, and where they came from.

use super::ingredient::IngredientId;
use super::quantity::Measure;

/// Stable identifier, lower-case with dashes, for example `coq-au-vin`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RecipeId(pub String);

/// A piece of kitchen equipment, lower-case with dashes, for example
/// `oven` or `large-pot`. The cooking timeline will use it to avoid
/// planning two steps on the same equipment at once.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EquipmentId(pub String);

/// How one ingredient line changes when the number of servings changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScalingRule {
    /// Proportional to servings. Meat, vegetables, liquids.
    Linear,
    /// Grows and shrinks more slowly than servings. Salt, spices, strong
    /// seasonings. (The exact rule is logic, defined in the scaling step.)
    Reduced,
    /// Does not change. One bay leaf, oil to coat the pan.
    Fixed,
}

/// One ingredient line of a recipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeLine {
    pub ingredient: IngredientId,
    /// The amount for the recipe's original servings, as written. This is
    /// the edible amount, before the ingredient's yield is applied.
    pub measure: Measure,
    pub scaling: ScalingRule,
    /// Optional lines are scaled and shown but may be skipped when
    /// shopping.
    pub optional: bool,
    /// Preparation note, for example "finely chopped". Empty if none.
    pub note: String,
}

/// Whether the cook is busy during a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Attention {
    /// Hands on: chopping, stirring, frying.
    Active,
    /// Waiting: simmering, marinating, baking. Other steps can overlap.
    Passive,
}

/// One step of the method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub instruction: String,
    /// Duration in whole minutes at the original servings.
    pub minutes: u32,
    pub attention: Attention,
    /// Equipment in use for the whole step.
    pub equipment: Vec<EquipmentId>,
}

/// The licenses a recipe source may have. The list is closed on purpose:
/// a source under any other terms cannot be represented, so it cannot be
/// added by accident.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum License {
    /// Copyright expired or never applied.
    PublicDomain,
    /// CC0 1.0 dedication.
    Cc0,
    /// Creative Commons Attribution 4.0.
    CcBy40,
    /// Creative Commons Attribution-ShareAlike 3.0.
    CcBySa30,
    /// Creative Commons Attribution-ShareAlike 4.0.
    CcBySa40,
}

/// Where a recipe came from and what we did to it. Every field is
/// required and must be non-empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// Title of the source work or page.
    pub title: String,
    /// Link to the exact page.
    pub url: String,
    pub license: License,
    /// Author or authors as the source credits them.
    pub author: String,
    /// Date the source was read, `YYYY-MM-DD`.
    pub retrieved: String,
    /// What we changed: unit conversion, chosen quantities, reworded
    /// steps, dropped variants.
    pub changes: String,
}

/// One recipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub id: RecipeId,
    pub name: String,
    /// Lower-case cuisine name, for example `french`.
    pub cuisine: String,
    /// The ingredient a user picks to find this recipe. Must be one of
    /// `lines`.
    pub main_ingredient: IngredientId,
    /// Number of people the amounts in `lines` are for. At least 1.
    pub servings: u32,
    pub lines: Vec<RecipeLine>,
    pub steps: Vec<Step>,
    pub source: Source,
}
