//! Checks on the sample recipe data in `data/recipes`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use food_core::format::{load_ingredients, load_recipe, write_recipe};
use food_core::model::{Ingredient, License, Recipe, ScalingRule};
use food_core::scaling::scale_recipe;
use food_core::units::to_ingredient_base;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn show(errors: &[food_core::format::FormatError]) -> String {
    errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")
}

fn ingredients() -> Vec<Ingredient> {
    load_ingredients(&data_dir().join("ingredients/ingredients.txt"))
        .unwrap_or_else(|e| panic!("sample ingredients do not load:\n{}", show(&e)))
}

/// Recipe files, sorted by name so the order never depends on the disk.
fn recipe_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(data_dir().join("recipes"))
        .expect("data/recipes exists")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "txt"))
        .collect();
    files.sort();
    files
}

fn recipes(ingredients: &[Ingredient]) -> Vec<Recipe> {
    recipe_files()
        .iter()
        .map(|path| {
            load_recipe(path, ingredients)
                .unwrap_or_else(|e| panic!("sample recipe does not load:\n{}", show(&e)))
        })
        .collect()
}

#[test]
fn sample_recipes_load_validate_and_write_back_identically() {
    let ingredients = ingredients();
    let files = recipe_files();
    assert!(files.len() >= 40, "only {} recipe files", files.len());
    for path in &files {
        let recipe = load_recipe(path, &ingredients)
            .unwrap_or_else(|e| panic!("sample recipe does not load:\n{}", show(&e)));
        let text = std::fs::read_to_string(path).unwrap();
        assert_eq!(write_recipe(&recipe), text, "{}", path.display());
    }
    println!("sample recipes: {}", files.len());
}

#[test]
fn only_recipe_files_and_a_license_live_in_the_recipes_folder() {
    let mut other: Vec<String> = std::fs::read_dir(data_dir().join("recipes"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .filter(|name| !name.ends_with(".txt"))
        .collect();
    other.sort();
    // No images or anything else: recipe text files and the license only.
    assert_eq!(other, vec!["LICENSE".to_string()]);
}

#[test]
fn the_sample_set_has_the_promised_spread() {
    let ingredients = ingredients();
    let recipes = recipes(&ingredients);
    let cuisines: BTreeSet<&str> = recipes.iter().map(|r| r.cuisine.as_str()).collect();
    assert!(cuisines.len() >= 4, "cuisines: {cuisines:?}");
    let chicken = recipes
        .iter()
        .filter(|r| r.main_ingredient.0.starts_with("chicken"))
        .count();
    assert!(chicken >= 3, "only {chicken} chicken recipes");
    let ids: BTreeSet<&str> = recipes.iter().map(|r| r.id.0.as_str()).collect();
    assert_eq!(ids.len(), recipes.len(), "recipe ids are unique");
    println!(
        "cuisines: {} ({}); chicken recipes: {chicken}",
        cuisines.len(),
        cuisines.into_iter().collect::<Vec<_>>().join(", ")
    );
}

/// The kinds of food a user can pick. Each must offer a real choice.
const KINDS_WITH_A_FULL_CHOICE: [&str; 8] = [
    "chicken", "beef", "pork", "fish", "egg", "rice", "pasta", "beans",
];

#[test]
fn every_main_kind_has_at_least_five_dishes_from_different_regions() {
    let ingredients = ingredients();
    let recipes = recipes(&ingredients);
    let mut report = Vec::new();
    for kind in KINDS_WITH_A_FULL_CHOICE {
        let dishes: Vec<&Recipe> = recipes.iter().filter(|r| r.kind == kind).collect();
        let cuisines: BTreeSet<&str> = dishes.iter().map(|r| r.cuisine.as_str()).collect();
        assert!(dishes.len() >= 5, "{kind}: only {} dishes", dishes.len());
        assert!(cuisines.len() >= 4, "{kind}: only {} cuisines: {cuisines:?}", cuisines.len());
        report.push(format!("{kind} {}/{}", dishes.len(), cuisines.len()));
    }
    // Every recipe has a kind from the known list.
    for recipe in &recipes {
        assert!(
            KINDS_WITH_A_FULL_CHOICE.contains(&recipe.kind.as_str()) || recipe.kind == "vegetable",
            "{}: unknown kind '{}'",
            recipe.id.0,
            recipe.kind
        );
    }
    println!("dishes and cuisines per kind: {}", report.join(", "));
}

#[test]
fn every_recipe_records_an_open_source_with_a_permanent_link() {
    let ingredients = ingredients();
    for recipe in recipes(&ingredients) {
        let s = &recipe.source;
        let id = &recipe.id.0;
        assert_eq!(s.license, License::CcBySa40, "{id}");
        assert!(s.url.starts_with("https://en.wikibooks.org/wiki/Cookbook:"), "{id}");
        assert!(
            s.permalink.starts_with("https://en.wikibooks.org/w/index.php?title=Cookbook:"),
            "{id}"
        );
        let revision = s.permalink.rsplit_once("&oldid=").map(|(_, r)| r).unwrap_or("");
        assert!(
            !revision.is_empty() && revision.bytes().all(|b| b.is_ascii_digit()),
            "{id}: permalink must end in a revision number"
        );
        assert_eq!(s.author, "Wikibooks contributors", "{id}");
        assert!(s.changes.len() >= 40, "{id}: say what was changed");
        assert!(s.changes.contains("scaling rules"), "{id}");
    }
}

#[test]
fn every_recipe_has_steps_with_time_and_all_three_scaling_rules_are_used() {
    let ingredients = ingredients();
    let recipes = recipes(&ingredients);
    let mut linear = 0;
    let mut reduced = 0;
    let mut fixed = 0;
    for recipe in &recipes {
        assert!(recipe.steps.len() >= 3, "{}", recipe.id.0);
        assert!(recipe.steps.iter().map(|s| s.minutes).sum::<u32>() > 0, "{}", recipe.id.0);
        assert!(recipe.steps.iter().any(|s| !s.equipment.is_empty()), "{}", recipe.id.0);
        for line in &recipe.lines {
            match line.scaling {
                ScalingRule::Linear => linear += 1,
                ScalingRule::Reduced(_) => reduced += 1,
                ScalingRule::Fixed => fixed += 1,
            }
        }
    }
    assert!(linear > 0 && reduced > 0 && fixed > 0);
    println!("ingredient lines: {linear} linear, {reduced} reduced, {fixed} fixed");
}

#[test]
fn every_ingredient_is_used_by_some_recipe() {
    let ingredients = ingredients();
    let used: BTreeSet<String> = recipes(&ingredients)
        .iter()
        .flat_map(|r| r.lines.iter().map(|l| l.ingredient.0.clone()))
        .collect();
    let unused: Vec<&str> = ingredients
        .iter()
        .map(|i| i.id.0.as_str())
        .filter(|id| !used.contains(*id))
        .collect();
    assert!(unused.is_empty(), "unused ingredients: {unused:?}");
}

#[test]
fn every_recipe_scales_to_any_number_of_people() {
    let ingredients = ingredients();
    let mut scaled_lines = 0;
    for recipe in recipes(&ingredients) {
        for people in 1..=24 {
            let scaled = scale_recipe(&recipe, people).unwrap();
            assert_eq!(scaled.lines.len(), recipe.lines.len());
            assert_eq!(scaled, scale_recipe(&recipe, people).unwrap(), "deterministic");
            for (line, original) in scaled.lines.iter().zip(&recipe.lines) {
                let id = &recipe.id.0;
                assert!(line.measure.amount.0 > 0, "{id} for {people}");
                assert_eq!(line.measure.unit, original.measure.unit, "{id}");
                // The scaled amount can still be converted for shopping.
                let ing = ingredients.iter().find(|i| i.id == line.ingredient).unwrap();
                assert!(to_ingredient_base(line.measure, ing).is_ok(), "{id}");
                match original.scaling {
                    ScalingRule::Fixed => assert_eq!(line.measure, original.measure, "{id}"),
                    _ if people == recipe.servings => {
                        assert_eq!(line.measure, original.measure, "{id}")
                    }
                    // More people never means less, fewer never means more.
                    _ if people > recipe.servings => {
                        assert!(line.exact.amount >= original.measure.amount, "{id}")
                    }
                    _ => assert!(line.exact.amount <= original.measure.amount, "{id}"),
                }
                scaled_lines += 1;
            }
        }
    }
    println!("scaled ingredient lines checked: {scaled_lines}");
}
