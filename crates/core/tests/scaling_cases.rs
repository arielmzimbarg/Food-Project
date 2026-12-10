//! Checks the scaling code against the hand-calculated cases in
//! `scaling_cases.txt`.

use food_core::format::{format_micro, parse_micro, parse_rule};
use food_core::model::{
    IngredientId, License, Measure, Recipe, RecipeId, RecipeLine, Source, Unit,
};
use food_core::scaling::scale_recipe;

const CASES: &str = include_str!("scaling_cases.txt");

struct Case {
    line: usize,
    text: String,
    recipe: Recipe,
    to: u32,
    exact: String,
    kitchen: String,
}

fn parse_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for (i, text) in CASES.lines().enumerate() {
        let line = i + 1;
        if text.trim().is_empty() || text.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = text.split(" | ").collect();
        assert_eq!(parts.len(), 5, "line {line}: expected 5 fields: {text}");
        let (amount, unit) = parts[0].split_once(' ').expect("amount and unit");
        let amount = parse_micro(amount).unwrap_or_else(|e| panic!("line {line}: {e}"));
        let unit = Unit::from_symbol(unit).unwrap_or_else(|| panic!("line {line}: unit {unit}"));
        let scaling = parse_rule(parts[1]).unwrap_or_else(|e| panic!("line {line}: {e}"));
        let (from, to) = parts[2].split_once(" -> ").expect("from -> to");
        let from: u32 = from.parse().expect("from servings");
        let to: u32 = to.parse().expect("to servings");
        // Expected values must be canonical decimals, or the comparison
        // below would be comparing spellings.
        for expected in [parts[3], parts[4]] {
            let value = parse_micro(expected).unwrap_or_else(|e| panic!("line {line}: {e}"));
            assert_eq!(format_micro(value), expected, "line {line}");
        }
        let id = IngredientId("thing".to_string());
        let recipe = Recipe {
            id: RecipeId("case".to_string()),
            name: "Case".to_string(),
            cuisine: "test".to_string(),
            kind: "test".to_string(),
            main_ingredient: id.clone(),
            servings: from,
            lines: vec![RecipeLine {
                ingredient: id,
                measure: Measure { amount, unit },
                scaling,
                optional: false,
                note: String::new(),
            }],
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
        };
        cases.push(Case {
            line,
            text: text.to_string(),
            recipe,
            to,
            exact: parts[3].to_string(),
            kitchen: parts[4].to_string(),
        });
    }
    cases
}

#[test]
fn scaling_matches_every_hand_calculated_case() {
    let cases = parse_cases();
    assert!(cases.len() >= 40, "only {} cases found", cases.len());
    let mut failures = Vec::new();
    for case in &cases {
        let scaled = scale_recipe(&case.recipe, case.to).expect("scaling works");
        let line = &scaled.lines[0];
        assert_eq!(line.measure.unit, case.recipe.lines[0].measure.unit);
        let exact = format_micro(line.exact.amount);
        let kitchen = format_micro(line.measure.amount);
        if exact != case.exact || kitchen != case.kitchen {
            failures.push(format!(
                "scaling_cases.txt:{}: {}\n    got exact {exact}, kitchen {kitchen}",
                case.line, case.text
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
    println!("scaling cases checked: {}", cases.len());
}

#[test]
fn the_cases_cover_every_rule_and_unit() {
    let cases = parse_cases();
    for unit in food_core::units::ALL_UNITS {
        assert!(
            cases.iter().any(|c| c.recipe.lines[0].measure.unit == unit),
            "no case uses {}",
            unit.symbol()
        );
    }
    for word in ["| linear |", "| reduced |", "| reduced 3/4 |", "| fixed |"] {
        assert!(cases.iter().any(|c| c.text.contains(word)), "no case with {word}");
    }
    assert!(cases.iter().any(|c| c.to > c.recipe.servings));
    assert!(cases.iter().any(|c| c.to < c.recipe.servings));
    assert!(cases.iter().any(|c| c.to == c.recipe.servings));
}
