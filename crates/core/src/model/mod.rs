//! The data model. Types only, no logic.
//!
//! Reading order: [`quantity`] and [`money`] are the number types
//! everything else is built from; [`ingredient`] and [`recipe`] are what
//! this step uses; [`market`] and [`city`] are for the next steps.

pub mod city;
pub mod ingredient;
pub mod market;
pub mod money;
pub mod quantity;
pub mod recipe;

pub use city::{CityMap, FuelProfile, Node, NodeId, Road};
pub use ingredient::{Category, Ingredient, IngredientId};
pub use market::{
    Listing, Market, MarketId, PackageSize, Product, ProductId, Promotion, PromotionKind, Store,
    StoreId,
};
pub use money::Centavos;
pub use quantity::{BaseQty, Dimension, Measure, Micro, Unit};
pub use recipe::{
    Attention, EquipmentId, License, Ratio, Recipe, RecipeId, RecipeLine, ScalingRule, Source,
    Step,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Not a logic test: it shows that one small, complete example can be
    /// written down with these types, as a readable reference.
    #[test]
    fn a_complete_example_fits_the_model() {
        let salt = Ingredient {
            id: IngredientId("salt".to_string()),
            name: "Salt".to_string(),
            category: Category::Spice,
            base: Dimension::Mass,
            allowed_units: vec![Unit::Gram, Unit::Kilogram, Unit::Teaspoon, Unit::Tablespoon],
            density_mg_per_ml: Some(1_200),
            unit_mass_mg: None,
            yield_permille: 1_000,
        };
        let chicken = Ingredient {
            id: IngredientId("chicken-thigh".to_string()),
            name: "Chicken thigh, bone in".to_string(),
            category: Category::Poultry,
            base: Dimension::Mass,
            allowed_units: vec![Unit::Gram, Unit::Kilogram],
            density_mg_per_ml: None,
            unit_mass_mg: None,
            yield_permille: 700,
        };

        let recipe = Recipe {
            id: RecipeId("example-salted-chicken".to_string()),
            name: "Example salted chicken".to_string(),
            cuisine: "example".to_string(),
            kind: "chicken".to_string(),
            main_ingredient: chicken.id.clone(),
            servings: 4,
            lines: vec![
                RecipeLine {
                    ingredient: chicken.id.clone(),
                    measure: Measure {
                        amount: Micro(800_000_000),
                        unit: Unit::Gram,
                    },
                    scaling: ScalingRule::Linear,
                    optional: false,
                    note: "cut into pieces".to_string(),
                },
                RecipeLine {
                    ingredient: salt.id.clone(),
                    // Half a teaspoon.
                    measure: Measure {
                        amount: Micro(500_000),
                        unit: Unit::Teaspoon,
                    },
                    scaling: ScalingRule::Reduced(Ratio::HALF),
                    optional: false,
                    note: String::new(),
                },
            ],
            steps: vec![Step {
                instruction: "Salt the chicken and roast it.".to_string(),
                minutes: 45,
                attention: Attention::Passive,
                equipment: vec![EquipmentId("oven".to_string())],
            }],
            source: Source {
                title: "Example".to_string(),
                url: "https://example.invalid/".to_string(),
                permalink: "https://example.invalid/?oldid=1".to_string(),
                license: License::Cc0,
                author: "Nobody".to_string(),
                retrieved: "2026-12-10".to_string(),
                changes: "Written for this test.".to_string(),
            },
        };
        assert_eq!(recipe.lines.len(), 2);
        assert_eq!(recipe.lines[1].measure.amount, Micro(Micro::ONE.0 / 2));

        let market = Market {
            id: MarketId("mercado-exemplo".to_string()),
            name: "Mercado Exemplo".to_string(),
        };
        let store = Store {
            id: StoreId("mercado-exemplo-centro".to_string()),
            market: market.id.clone(),
            name: "Mercado Exemplo Centro".to_string(),
            node: NodeId(0),
        };
        let product = Product {
            id: ProductId("sal-refinado-1kg".to_string()),
            name: "Sal refinado 1 kg".to_string(),
            brand: "Marca Inventada".to_string(),
            package: PackageSize {
                quantity: BaseQty {
                    dimension: Dimension::Mass,
                    amount: Micro(1_000 * Micro::ONE.0),
                },
            },
        };
        let listing = Listing {
            store: store.id.clone(),
            product: product.id.clone(),
            price: Centavos(349),
            in_stock: true,
        };
        let promotion = Promotion {
            store: store.id.clone(),
            product: product.id.clone(),
            kind: PromotionKind::TakeXPayY { take: 3, pay: 2 },
            first_day: 1,
            last_day: 7,
        };
        assert_eq!(listing.price, Centavos(349));
        assert_eq!(promotion.kind, PromotionKind::TakeXPayY { take: 3, pay: 2 });

        let city = CityMap {
            name: "Cidade Exemplo".to_string(),
            seed: 42,
            nodes: vec![
                Node { id: NodeId(0), name: "Centro".to_string(), x_m: 0, y_m: 0 },
                Node { id: NodeId(1), name: "Casa".to_string(), x_m: 1_200, y_m: -400 },
            ],
            roads: vec![Road { from: NodeId(0), to: NodeId(1), length_m: 1_500, one_way: false }],
            home: NodeId(1),
            fuel: FuelProfile {
                consumption_ml_per_km: 100,
                price_per_liter: Centavos(599),
            },
        };
        assert_eq!(city.nodes.len(), 2);
    }
}
