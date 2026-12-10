//! The text format for ingredient and recipe files.
//!
//! Line-based, one fact per line, so every problem can be reported with a
//! file name and a line number. The reader is strict about spelling
//! (canonical numbers, single spaces) so that a file that loads is written
//! back byte for byte; only blank lines are free.
//!
//! Ingredients file, any number of blocks:
//!
//! ```text
//! ingredient onion
//! name: Onion
//! category: vegetable
//! base: mass
//! units: g kg each ml
//! density: 0.6
//! unit-mass: 150
//! yield: 90%
//! ```
//!
//! `density` is in grams per milliliter and `unit-mass` in grams per
//! piece; both are optional. `yield` is the edible share.
//!
//! Recipe file, one recipe:
//!
//! ```text
//! recipe example
//! name: Example
//! cuisine: french
//! kind: vegetable
//! servings: 4
//! main: onion
//!
//! source-title: ...
//! source-url: https://...
//! source-permalink: https://...
//! source-license: CC-BY-SA-4.0
//! source-author: ...
//! source-retrieved: 2026-12-10
//! source-changes: ...
//!
//! ingredients
//! 2 each onion | linear | finely chopped
//! 0.5 tsp salt | reduced
//! 1 tsp pepper | reduced 3/4 optional
//!
//! steps
//! 10 min | active | knife, cutting-board | Chop the onions.
//! 30 min | passive | - | Wait.
//! ```
//!
//! An ingredient line is `<amount> <unit> <ingredient> | <rule>` with an
//! optional ` | <note>`. The rule is `linear`, `fixed`, `reduced` (factor
//! 1/2) or `reduced N/D`, optionally followed by ` optional`.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use crate::model::{
    Attention, Category, Dimension, EquipmentId, Ingredient, IngredientId, License, Micro, Ratio,
    Recipe, RecipeId, RecipeLine, ScalingRule, Source, Step, Unit,
};
use crate::model::Measure;

/// A problem in a data file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError {
    pub file: String,
    /// 1-based line number; 0 if the problem is with the file as a whole.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}: {}", self.file, self.message)
        } else {
            write!(f, "{}:{}: {}", self.file, self.line, self.message)
        }
    }
}

impl std::error::Error for FormatError {}

struct Errors<'a> {
    file: &'a str,
    list: Vec<FormatError>,
}

impl<'a> Errors<'a> {
    fn new(file: &'a str) -> Self {
        Errors {
            file,
            list: Vec::new(),
        }
    }

    fn add(&mut self, line: usize, message: impl Into<String>) {
        self.list.push(FormatError {
            file: self.file.to_string(),
            line,
            message: message.into(),
        });
    }

    fn finish<T>(mut self, value: Option<T>) -> Result<T, Vec<FormatError>> {
        match value {
            Some(v) if self.list.is_empty() => Ok(v),
            _ => {
                if self.list.is_empty() {
                    self.add(0, "could not be read");
                }
                self.list.sort_by_key(|e| e.line);
                Err(self.list)
            }
        }
    }
}

// ---------------------------------------------------------------------
// Words used in the files
// ---------------------------------------------------------------------

const CATEGORIES: [(Category, &str); 17] = [
    (Category::Poultry, "poultry"),
    (Category::Meat, "meat"),
    (Category::Fish, "fish"),
    (Category::Dairy, "dairy"),
    (Category::Egg, "egg"),
    (Category::Vegetable, "vegetable"),
    (Category::Fruit, "fruit"),
    (Category::Grain, "grain"),
    (Category::Legume, "legume"),
    (Category::Nut, "nut"),
    (Category::Herb, "herb"),
    (Category::Spice, "spice"),
    (Category::Oil, "oil"),
    (Category::Condiment, "condiment"),
    (Category::Baking, "baking"),
    (Category::Liquid, "liquid"),
    (Category::Other, "other"),
];

const DIMENSIONS: [(Dimension, &str); 3] = [
    (Dimension::Mass, "mass"),
    (Dimension::Volume, "volume"),
    (Dimension::Count, "count"),
];

const LICENSES: [(License, &str); 5] = [
    (License::PublicDomain, "public-domain"),
    (License::Cc0, "CC0-1.0"),
    (License::CcBy40, "CC-BY-4.0"),
    (License::CcBySa30, "CC-BY-SA-3.0"),
    (License::CcBySa40, "CC-BY-SA-4.0"),
];

const ATTENTIONS: [(Attention, &str); 2] = [
    (Attention::Active, "active"),
    (Attention::Passive, "passive"),
];

fn word_of<T: PartialEq + Copy>(table: &[(T, &'static str)], value: T) -> &'static str {
    table
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, w)| *w)
        .expect("every value has a word")
}

fn value_of<T: Copy>(table: &[(T, &'static str)], word: &str) -> Option<T> {
    table.iter().find(|(_, w)| *w == word).map(|(v, _)| *v)
}

fn words<T>(table: &[(T, &'static str)]) -> String {
    table.iter().map(|(_, w)| *w).collect::<Vec<_>>().join(", ")
}

/// The word used in files for a license.
pub fn license_word(license: License) -> &'static str {
    word_of(&LICENSES, license)
}

// ---------------------------------------------------------------------
// Small pieces: numbers, ids, text
// ---------------------------------------------------------------------

/// Reads an exact decimal such as `2`, `0.5` or `1.25` as millionths.
/// At most six decimal places; no sign, no leading or trailing zeros.
pub fn parse_micro(text: &str) -> Result<Micro, String> {
    let bad = || format!("'{text}' is not a number like 2, 0.5 or 1.25");
    let (int, frac) = match text.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (text, None),
    };
    if int.is_empty() || !int.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad());
    }
    if int.len() > 1 && int.starts_with('0') {
        return Err(format!("'{text}' has a leading zero"));
    }
    if int.len() > 12 {
        return Err(format!("'{text}' is too large"));
    }
    let mut value = int.parse::<i64>().map_err(|_| bad())? * 1_000_000;
    if let Some(frac) = frac {
        if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        if frac.len() > 6 {
            return Err(format!("'{text}' has more than 6 decimal places"));
        }
        if frac.ends_with('0') {
            return Err(format!("'{text}' has trailing zeros after the decimal point"));
        }
        let mut scaled = frac.parse::<i64>().map_err(|_| bad())?;
        for _ in frac.len()..6 {
            scaled *= 10;
        }
        value += scaled;
    }
    Ok(Micro(value))
}

/// Writes millionths as the shortest exact decimal: `Micro(1_500_000)`
/// is `1.5`.
pub fn format_micro(value: Micro) -> String {
    let sign = if value.0 < 0 { "-" } else { "" };
    let abs = value.0.unsigned_abs();
    let int = abs / 1_000_000;
    let frac = abs % 1_000_000;
    if frac == 0 {
        format!("{sign}{int}")
    } else {
        let digits = format!("{frac:06}");
        format!("{sign}{int}.{}", digits.trim_end_matches('0'))
    }
}

fn parse_u32(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if text.len() > 1 && text.starts_with('0') {
        return None;
    }
    text.parse().ok()
}

/// Lower-case letters and digits in groups joined by single dashes.
fn is_id(text: &str) -> bool {
    !text.is_empty()
        && text.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

const ID_RULE: &str = "use lower-case letters, digits and single dashes";

fn check_text(what: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("{what} is empty"));
    }
    if value.trim() != value {
        return Err(format!("{what} has extra spaces at the start or end"));
    }
    if value.chars().any(|c| c.is_control()) {
        return Err(format!("{what} contains a control character"));
    }
    Ok(())
}

fn check_url(what: &str, value: &str) -> Result<(), String> {
    check_text(what, value)?;
    if !value.starts_with("https://") || value.len() <= "https://".len() || value.contains(' ') {
        return Err(format!("{what} must be an https:// link without spaces"));
    }
    Ok(())
}

fn check_date(value: &str) -> Result<(), String> {
    let b = value.as_bytes();
    let shape = b.len() == 10
        && b.iter()
            .enumerate()
            .all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() });
    let ok = shape && {
        let month: u32 = value[5..7].parse().unwrap_or(0);
        let day: u32 = value[8..10].parse().unwrap_or(0);
        (1..=12).contains(&month) && (1..=31).contains(&day)
    };
    if ok {
        Ok(())
    } else {
        Err(format!("'{value}' is not a date like 2026-12-10"))
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// Reads a scaling rule: `linear`, `fixed`, `reduced` or `reduced N/D`.
pub fn parse_rule(text: &str) -> Result<ScalingRule, String> {
    match text {
        "linear" => return Ok(ScalingRule::Linear),
        "fixed" => return Ok(ScalingRule::Fixed),
        "reduced" => return Ok(ScalingRule::Reduced(Ratio::HALF)),
        _ => {}
    }
    let Some(fraction) = text.strip_prefix("reduced ") else {
        return Err(format!(
            "unknown scaling rule '{text}': use linear, fixed, reduced or reduced N/D"
        ));
    };
    let parsed = fraction
        .split_once('/')
        .and_then(|(n, d)| Some((parse_u32(n)?, parse_u32(d)?)));
    let Some((num, den)) = parsed else {
        return Err(format!("'{fraction}' is not a fraction like 3/4"));
    };
    if num == 0 || den == 0 || num > den {
        return Err(format!(
            "reduced factor {num}/{den} must be greater than 0 and at most 1"
        ));
    }
    if gcd(num, den) != 1 {
        return Err(format!("reduced factor {num}/{den} is not in lowest terms"));
    }
    let ratio = Ratio { num, den };
    if ratio == Ratio::HALF {
        return Err("write 'reduced' alone for the default factor 1/2".to_string());
    }
    Ok(ScalingRule::Reduced(ratio))
}

/// Writes a scaling rule the way [`parse_rule`] reads it.
pub fn format_rule(rule: ScalingRule) -> String {
    match rule {
        ScalingRule::Linear => "linear".to_string(),
        ScalingRule::Fixed => "fixed".to_string(),
        ScalingRule::Reduced(r) if r == Ratio::HALF => "reduced".to_string(),
        ScalingRule::Reduced(r) => format!("reduced {}/{}", r.num, r.den),
    }
}

type Fields<'a> = BTreeMap<&'a str, (usize, &'a str)>;

/// Reads one `key: value` line into `fields`, reporting unknown and
/// repeated keys.
fn read_field<'a>(
    line: &'a str,
    number: usize,
    known: &[&str],
    fields: &mut Fields<'a>,
    errs: &mut Errors,
) {
    let (key, value) = match line.split_once(": ") {
        Some(pair) => pair,
        None => match line.strip_suffix(':') {
            Some(key) => (key, ""),
            None => {
                errs.add(number, format!("expected 'key: value', found '{line}'"));
                return;
            }
        },
    };
    if !known.contains(&key) {
        errs.add(
            number,
            format!("unknown key '{key}' (known keys: {})", known.join(", ")),
        );
        return;
    }
    if let Some((first, _)) = fields.get(key) {
        errs.add(
            number,
            format!("'{key}' is given twice (first on line {first})"),
        );
        return;
    }
    fields.insert(key, (number, value));
}

fn required<'a>(
    fields: &Fields<'a>,
    key: &str,
    header: usize,
    errs: &mut Errors,
) -> Option<(usize, &'a str)> {
    let found = fields.get(key).copied();
    if found.is_none() {
        errs.add(header, format!("missing '{key}:' line"));
    }
    found
}

fn required_text(fields: &Fields, key: &str, header: usize, errs: &mut Errors) -> Option<String> {
    let (number, value) = required(fields, key, header, errs)?;
    match check_text(key, value) {
        Ok(()) => Some(value.to_string()),
        Err(message) => {
            errs.add(number, message);
            None
        }
    }
}

// ---------------------------------------------------------------------
// Ingredients
// ---------------------------------------------------------------------

const INGREDIENT_KEYS: [&str; 7] = [
    "name",
    "category",
    "base",
    "units",
    "density",
    "unit-mass",
    "yield",
];

/// Reads a decimal with at most three places as thousandths: `0.53`
/// grams per milliliter is 530 mg per ml.
fn parse_milli(what: &str, text: &str) -> Result<u32, String> {
    let micro = parse_micro(text)?;
    if micro.0 % 1000 != 0 {
        return Err(format!("{what} '{text}' has more than 3 decimal places"));
    }
    if micro.0 == 0 {
        return Err(format!("{what} must be greater than zero"));
    }
    u32::try_from(micro.0 / 1000).map_err(|_| format!("{what} '{text}' is too large"))
}

fn parse_yield(text: &str) -> Result<u16, String> {
    let Some(percent) = text.strip_suffix('%') else {
        return Err(format!("yield '{text}' must be a percentage like 90%"));
    };
    let micro = parse_micro(percent)?;
    if micro.0 % 100_000 != 0 {
        return Err(format!("yield '{text}' has more than 1 decimal place"));
    }
    let permille = micro.0 / 100_000;
    if !(1..=1000).contains(&permille) {
        return Err(format!("yield '{text}' must be above 0% and at most 100%"));
    }
    Ok(permille as u16)
}

/// Reads an ingredients file. `file` is only used in error messages.
/// Every problem found is reported, each with its line.
pub fn parse_ingredients(file: &str, text: &str) -> Result<Vec<Ingredient>, Vec<FormatError>> {
    let mut errs = Errors::new(file);
    let mut out: Vec<Ingredient> = Vec::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let header = i + 1;
        let line = lines[i];
        i += 1;
        if line.trim().is_empty() {
            continue;
        }
        let Some(id) = line.strip_prefix("ingredient ") else {
            errs.add(header, format!("expected 'ingredient <id>', found '{line}'"));
            // Skip the rest of this block so one mistake gives one error.
            while i < lines.len()
                && !lines[i].trim().is_empty()
                && !lines[i].starts_with("ingredient ")
            {
                i += 1;
            }
            continue;
        };
        let errors_before = errs.list.len();
        if !is_id(id) {
            errs.add(header, format!("invalid ingredient id '{id}': {ID_RULE}"));
        } else if let Some(first) = seen.get(id) {
            errs.add(
                header,
                format!("duplicate ingredient '{id}' (first defined on line {first})"),
            );
        } else {
            seen.insert(id.to_string(), header);
        }

        let mut fields: Fields = BTreeMap::new();
        while i < lines.len() && !lines[i].trim().is_empty() && !lines[i].starts_with("ingredient ")
        {
            read_field(lines[i], i + 1, &INGREDIENT_KEYS, &mut fields, &mut errs);
            i += 1;
        }

        let name = required_text(&fields, "name", header, &mut errs);
        let category = required(&fields, "category", header, &mut errs).and_then(|(n, v)| {
            let found = value_of(&CATEGORIES, v);
            if found.is_none() {
                errs.add(
                    n,
                    format!("unknown category '{v}' (known: {})", words(&CATEGORIES)),
                );
            }
            found
        });
        let base = required(&fields, "base", header, &mut errs).and_then(|(n, v)| {
            let found = value_of(&DIMENSIONS, v);
            if found.is_none() {
                errs.add(n, format!("unknown base '{v}' (known: {})", words(&DIMENSIONS)));
            }
            found
        });
        let units = required(&fields, "units", header, &mut errs).and_then(|(n, v)| {
            let mut units: Vec<Unit> = Vec::new();
            let mut ok = true;
            for word in v.split(' ') {
                match Unit::from_symbol(word) {
                    Some(u) if units.contains(&u) => {
                        errs.add(n, format!("unit '{word}' is listed twice"));
                        ok = false;
                    }
                    Some(u) => units.push(u),
                    None => {
                        errs.add(n, format!("unknown unit '{word}'"));
                        ok = false;
                    }
                }
            }
            ok.then_some((n, units))
        });
        let optional_milli = |key: &str, what: &str, errs: &mut Errors| -> Option<u32> {
            let (n, v) = fields.get(key).copied()?;
            match parse_milli(what, v) {
                Ok(value) => Some(value),
                Err(message) => {
                    errs.add(n, message);
                    None
                }
            }
        };
        let density = optional_milli("density", "density", &mut errs);
        let unit_mass = optional_milli("unit-mass", "unit-mass", &mut errs);
        let yield_permille = required(&fields, "yield", header, &mut errs).and_then(|(n, v)| {
            parse_yield(v)
                .map_err(|message| errs.add(n, message))
                .ok()
        });

        if errs.list.len() != errors_before {
            continue;
        }
        let (Some(name), Some(category), Some(base), Some((units_line, units)), Some(yield_permille)) =
            (name, category, base, units, yield_permille)
        else {
            continue;
        };

        // A unit of another kind than the base needs a way to get there.
        let mut ok = true;
        if !units.iter().any(|u| u.dimension() == base) {
            errs.add(
                units_line,
                format!(
                    "units must include at least one {} unit, because base is {}",
                    word_of(&DIMENSIONS, base),
                    word_of(&DIMENSIONS, base)
                ),
            );
            ok = false;
        }
        for unit in &units {
            let kind = unit.dimension();
            if kind == base {
                continue;
            }
            let needs_unit_mass = kind == Dimension::Count || base == Dimension::Count;
            let needs_density = kind == Dimension::Volume || base == Dimension::Volume;
            if needs_density && density.is_none() {
                errs.add(
                    units_line,
                    format!("unit '{}' needs a 'density:' line", unit.symbol()),
                );
                ok = false;
            }
            if needs_unit_mass && unit_mass.is_none() {
                errs.add(
                    units_line,
                    format!("unit '{}' needs a 'unit-mass:' line", unit.symbol()),
                );
                ok = false;
            }
        }
        if !ok {
            continue;
        }
        out.push(Ingredient {
            id: IngredientId(id.to_string()),
            name,
            category,
            base,
            allowed_units: units,
            density_mg_per_ml: density,
            unit_mass_mg: unit_mass,
            yield_permille,
        });
    }
    errs.finish(Some(out))
}

/// Writes ingredients the way [`parse_ingredients`] reads them.
pub fn write_ingredients(ingredients: &[Ingredient]) -> String {
    let mut out = String::new();
    for (i, ing) in ingredients.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&format!("ingredient {}\n", ing.id.0));
        out.push_str(&format!("name: {}\n", ing.name));
        out.push_str(&format!("category: {}\n", word_of(&CATEGORIES, ing.category)));
        out.push_str(&format!("base: {}\n", word_of(&DIMENSIONS, ing.base)));
        let units: Vec<&str> = ing.allowed_units.iter().map(|u| u.symbol()).collect();
        out.push_str(&format!("units: {}\n", units.join(" ")));
        if let Some(d) = ing.density_mg_per_ml {
            out.push_str(&format!("density: {}\n", format_micro(Micro(d as i64 * 1000))));
        }
        if let Some(m) = ing.unit_mass_mg {
            out.push_str(&format!("unit-mass: {}\n", format_micro(Micro(m as i64 * 1000))));
        }
        out.push_str(&format!(
            "yield: {}%\n",
            format_micro(Micro(ing.yield_permille as i64 * 100_000))
        ));
    }
    out
}

// ---------------------------------------------------------------------
// Recipes
// ---------------------------------------------------------------------

const RECIPE_KEYS: [&str; 12] = [
    "name",
    "cuisine",
    "kind",
    "servings",
    "main",
    "source-title",
    "source-url",
    "source-permalink",
    "source-license",
    "source-author",
    "source-retrieved",
    "source-changes",
];

const LINE_SHAPE: &str = "expected '<amount> <unit> <ingredient> | <rule>' with an optional ' | <note>'";
const STEP_SHAPE: &str = "expected '<minutes> min | active or passive | <equipment or -> | <instruction>'";

fn parse_line(text: &str, index: &BTreeMap<&str, &Ingredient>) -> Result<RecipeLine, String> {
    let mut parts = text.splitn(3, " | ");
    let head = parts.next().unwrap_or("");
    let rule_text = parts.next().ok_or(format!("missing scaling rule: {LINE_SHAPE}"))?;
    let note = parts.next();

    let tokens: Vec<&str> = head.split(' ').collect();
    let [amount, unit_word, id] = tokens[..] else {
        return Err(LINE_SHAPE.to_string());
    };
    let amount = parse_micro(amount)?;
    if amount.0 <= 0 {
        return Err("amount must be greater than zero".to_string());
    }
    let unit = Unit::from_symbol(unit_word).ok_or(format!("unknown unit '{unit_word}'"))?;
    let ingredient = index
        .get(id)
        .ok_or(format!("unknown ingredient '{id}'"))?;
    if !ingredient.allowed_units.contains(&unit) {
        let allowed: Vec<&str> = ingredient.allowed_units.iter().map(|u| u.symbol()).collect();
        return Err(format!(
            "unit '{unit_word}' is not allowed for ingredient '{id}' (allowed: {})",
            allowed.join(" ")
        ));
    }
    let (rule_word, optional) = match rule_text.strip_suffix(" optional") {
        Some(rest) => (rest, true),
        None => (rule_text, false),
    };
    let scaling = parse_rule(rule_word)?;
    let note = match note {
        Some(note) => {
            check_text("note", note)?;
            note.to_string()
        }
        None => String::new(),
    };
    Ok(RecipeLine {
        ingredient: IngredientId(id.to_string()),
        measure: Measure { amount, unit },
        scaling,
        optional,
        note,
    })
}

fn format_line(line: &RecipeLine) -> String {
    let mut out = format!(
        "{} {} {} | {}",
        format_micro(line.measure.amount),
        line.measure.unit.symbol(),
        line.ingredient.0,
        format_rule(line.scaling)
    );
    if line.optional {
        out.push_str(" optional");
    }
    if !line.note.is_empty() {
        out.push_str(" | ");
        out.push_str(&line.note);
    }
    out
}

fn parse_step(text: &str) -> Result<Step, String> {
    let parts: Vec<&str> = text.splitn(4, " | ").collect();
    let [time, attention, equipment, instruction] = parts[..] else {
        return Err(STEP_SHAPE.to_string());
    };
    let minutes = time
        .strip_suffix(" min")
        .and_then(parse_u32)
        .ok_or(format!("'{time}' is not a time like '10 min'"))?;
    let attention = value_of(&ATTENTIONS, attention)
        .ok_or(format!("'{attention}' must be active or passive"))?;
    let mut ids: Vec<EquipmentId> = Vec::new();
    if equipment != "-" {
        for id in equipment.split(", ") {
            if !is_id(id) {
                return Err(format!("invalid equipment '{id}': {ID_RULE}, or '-' for none"));
            }
            if ids.iter().any(|e| e.0 == id) {
                return Err(format!("equipment '{id}' is listed twice"));
            }
            ids.push(EquipmentId(id.to_string()));
        }
    }
    check_text("instruction", instruction)?;
    Ok(Step {
        instruction: instruction.to_string(),
        minutes,
        attention,
        equipment: ids,
    })
}

fn format_step(step: &Step) -> String {
    let equipment = if step.equipment.is_empty() {
        "-".to_string()
    } else {
        step.equipment
            .iter()
            .map(|e| e.0.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "{} min | {} | {} | {}",
        step.minutes,
        word_of(&ATTENTIONS, step.attention),
        equipment,
        step.instruction
    )
}

/// Reads a recipe file and checks it against the known ingredients.
/// `file` is only used in error messages. Every problem found is
/// reported, each with its line.
pub fn parse_recipe(
    file: &str,
    text: &str,
    ingredients: &[Ingredient],
) -> Result<Recipe, Vec<FormatError>> {
    #[derive(PartialEq)]
    enum Section {
        Start,
        Header,
        Ingredients,
        Steps,
    }
    let index: BTreeMap<&str, &Ingredient> =
        ingredients.iter().map(|i| (i.id.0.as_str(), i)).collect();
    let mut errs = Errors::new(file);
    let mut section = Section::Start;
    let mut id: Option<String> = None;
    let mut header = 1;
    let mut fields: Fields = BTreeMap::new();
    let mut lines: Vec<RecipeLine> = Vec::new();
    let mut steps: Vec<Step> = Vec::new();
    let mut ingredients_at = 0;
    let mut steps_at = 0;
    let mut last = 0;
    let mut line_errors = false;

    for (i, line) in text.lines().enumerate() {
        let number = i + 1;
        if line.trim().is_empty() {
            continue;
        }
        last = number;
        match section {
            Section::Start => {
                header = number;
                match line.strip_prefix("recipe ") {
                    Some(value) if is_id(value) => id = Some(value.to_string()),
                    Some(value) => {
                        errs.add(number, format!("invalid recipe id '{value}': {ID_RULE}"))
                    }
                    None => errs.add(
                        number,
                        format!("expected 'recipe <id>' on the first line, found '{line}'"),
                    ),
                }
                section = Section::Header;
            }
            Section::Header => match line {
                "ingredients" => {
                    section = Section::Ingredients;
                    ingredients_at = number;
                }
                "steps" => {
                    errs.add(number, "'steps' must come after an 'ingredients' section");
                    section = Section::Steps;
                    ingredients_at = number;
                    steps_at = number;
                    line_errors = true;
                }
                _ => read_field(line, number, &RECIPE_KEYS, &mut fields, &mut errs),
            },
            Section::Ingredients => {
                if line == "steps" {
                    section = Section::Steps;
                    steps_at = number;
                } else {
                    match parse_line(line, &index) {
                        Ok(parsed) => lines.push(parsed),
                        Err(message) => {
                            errs.add(number, message);
                            line_errors = true;
                        }
                    }
                }
            }
            Section::Steps => match parse_step(line) {
                Ok(step) => steps.push(step),
                Err(message) => {
                    errs.add(number, message);
                    line_errors = true;
                }
            },
        }
    }

    match section {
        Section::Start => {
            errs.add(0, "file is empty: expected 'recipe <id>'");
            return errs.finish(None);
        }
        Section::Header => errs.add(last, "missing 'ingredients' section after this line"),
        Section::Ingredients => errs.add(last, "missing 'steps' section after this line"),
        Section::Steps => {}
    }
    if section != Section::Header && lines.is_empty() && !line_errors {
        errs.add(ingredients_at, "the recipe has no ingredient lines");
    }
    if section == Section::Steps && steps.is_empty() && !line_errors {
        errs.add(steps_at, "the recipe has no steps");
    }

    let name = required_text(&fields, "name", header, &mut errs);
    let cuisine = required(&fields, "cuisine", header, &mut errs).and_then(|(n, v)| {
        if is_id(v) {
            Some(v.to_string())
        } else {
            errs.add(n, format!("invalid cuisine '{v}': {ID_RULE}"));
            None
        }
    });
    let kind = required(&fields, "kind", header, &mut errs).and_then(|(n, v)| {
        if is_id(v) {
            Some(v.to_string())
        } else {
            errs.add(n, format!("invalid kind '{v}': {ID_RULE}"));
            None
        }
    });
    let servings = required(&fields, "servings", header, &mut errs).and_then(|(n, v)| {
        match parse_u32(v) {
            Some(s) if s >= 1 => Some(s),
            _ => {
                errs.add(n, format!("servings '{v}' must be a whole number, 1 or more"));
                None
            }
        }
    });
    let main = required(&fields, "main", header, &mut errs).and_then(|(n, v)| {
        if !index.contains_key(v) {
            errs.add(n, format!("unknown main ingredient '{v}'"));
            None
        } else if !line_errors && section != Section::Header && !lines.iter().any(|l| l.ingredient.0 == v)
        {
            errs.add(
                n,
                format!("main ingredient '{v}' is not in the ingredient lines"),
            );
            None
        } else {
            Some(IngredientId(v.to_string()))
        }
    });
    let title = required_text(&fields, "source-title", header, &mut errs);
    let link = |key: &str, errs: &mut Errors| -> Option<String> {
        let (n, v) = required(&fields, key, header, errs)?;
        match check_url(key, v) {
            Ok(()) => Some(v.to_string()),
            Err(message) => {
                errs.add(n, message);
                None
            }
        }
    };
    let url = link("source-url", &mut errs);
    let permalink = link("source-permalink", &mut errs);
    let license = required(&fields, "source-license", header, &mut errs).and_then(|(n, v)| {
        let found = value_of(&LICENSES, v);
        if found.is_none() {
            errs.add(
                n,
                format!(
                    "license '{v}' is not an accepted open license (accepted: {})",
                    words(&LICENSES)
                ),
            );
        }
        found
    });
    let author = required_text(&fields, "source-author", header, &mut errs);
    let retrieved = required(&fields, "source-retrieved", header, &mut errs).and_then(|(n, v)| {
        check_date(v)
            .map(|()| v.to_string())
            .map_err(|message| errs.add(n, message))
            .ok()
    });
    let changes = required_text(&fields, "source-changes", header, &mut errs);

    let recipe = (|| {
        Some(Recipe {
            id: RecipeId(id?),
            name: name?,
            cuisine: cuisine?,
            kind: kind?,
            main_ingredient: main?,
            servings: servings?,
            lines,
            steps,
            source: Source {
                title: title?,
                url: url?,
                permalink: permalink?,
                license: license?,
                author: author?,
                retrieved: retrieved?,
                changes: changes?,
            },
        })
    })();
    errs.finish(recipe)
}

/// Writes a recipe the way [`parse_recipe`] reads it.
pub fn write_recipe(recipe: &Recipe) -> String {
    let mut out = String::new();
    out.push_str(&format!("recipe {}\n", recipe.id.0));
    out.push_str(&format!("name: {}\n", recipe.name));
    out.push_str(&format!("cuisine: {}\n", recipe.cuisine));
    out.push_str(&format!("kind: {}\n", recipe.kind));
    out.push_str(&format!("servings: {}\n", recipe.servings));
    out.push_str(&format!("main: {}\n", recipe.main_ingredient.0));
    out.push('\n');
    let s = &recipe.source;
    out.push_str(&format!("source-title: {}\n", s.title));
    out.push_str(&format!("source-url: {}\n", s.url));
    out.push_str(&format!("source-permalink: {}\n", s.permalink));
    out.push_str(&format!("source-license: {}\n", license_word(s.license)));
    out.push_str(&format!("source-author: {}\n", s.author));
    out.push_str(&format!("source-retrieved: {}\n", s.retrieved));
    out.push_str(&format!("source-changes: {}\n", s.changes));
    out.push_str("\ningredients\n");
    for line in &recipe.lines {
        out.push_str(&format_line(line));
        out.push('\n');
    }
    out.push_str("\nsteps\n");
    for step in &recipe.steps {
        out.push_str(&format_step(step));
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------

fn read_file(path: &Path) -> Result<String, Vec<FormatError>> {
    std::fs::read_to_string(path).map_err(|e| {
        vec![FormatError {
            file: path.display().to_string(),
            line: 0,
            message: format!("cannot read file: {e}"),
        }]
    })
}

/// Loads an ingredients file from disk.
pub fn load_ingredients(path: &Path) -> Result<Vec<Ingredient>, Vec<FormatError>> {
    let text = read_file(path)?;
    parse_ingredients(&path.display().to_string(), &text)
}

/// Loads a recipe file from disk. The recipe id must match the file name
/// (`coq-au-vin.txt` holds `recipe coq-au-vin`).
pub fn load_recipe(path: &Path, ingredients: &[Ingredient]) -> Result<Recipe, Vec<FormatError>> {
    let text = read_file(path)?;
    let file = path.display().to_string();
    let recipe = parse_recipe(&file, &text, ingredients)?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if recipe.id.0 != stem {
        let line = 1 + text.lines().take_while(|l| l.trim().is_empty()).count();
        return Err(vec![FormatError {
            file,
            line,
            message: format!(
                "recipe id '{}' does not match the file name '{stem}'",
                recipe.id.0
            ),
        }]);
    }
    Ok(recipe)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INGREDIENTS: &str = "\
ingredient onion
name: Onion
category: vegetable
base: mass
units: g kg each ml
density: 0.6
unit-mass: 150
yield: 90%

ingredient salt
name: Salt
category: spice
base: mass
units: g tsp tbsp
density: 1.2
yield: 100%

ingredient egg
name: Egg
category: egg
base: count
units: each
yield: 87.5%
";

    const RECIPE: &str = "\
recipe example
name: Example onions
cuisine: french
kind: vegetable
servings: 4
main: onion

source-title: Cookbook:Example
source-url: https://example.invalid/wiki/Example
source-permalink: https://example.invalid/w/index.php?title=Example&oldid=1
source-license: CC-BY-SA-4.0
source-author: Example contributors
source-retrieved: 2026-12-10
source-changes: Converted to metric units: reworded | the steps.

ingredients
2 each onion | linear | finely chopped | or sliced
0.5 tsp salt | reduced
1.25 g salt | reduced 3/4 optional | to finish
1 each egg | fixed optional

steps
10 min | active | knife, cutting-board | Chop the onions.
30 min | passive | - | Wait | and rest.
";

    fn ingredients() -> Vec<Ingredient> {
        parse_ingredients("ingredients.txt", INGREDIENTS).unwrap()
    }

    /// Replaces line `number` (1-based) of `text`.
    fn with_line(text: &str, number: usize, replacement: &str) -> String {
        let mut lines: Vec<&str> = text.lines().collect();
        lines[number - 1] = replacement;
        lines.join("\n") + "\n"
    }

    fn without_line(text: &str, number: usize) -> String {
        let mut lines: Vec<&str> = text.lines().collect();
        lines.remove(number - 1);
        lines.join("\n") + "\n"
    }

    fn line_of(text: &str, needle: &str) -> usize {
        1 + text.lines().position(|l| l.contains(needle)).expect(needle)
    }

    /// Number of the line that is exactly `line`.
    fn exact_line(text: &str, line: &str) -> usize {
        1 + text.lines().position(|l| l == line).expect(line)
    }

    /// Adds `extra` as a new line `number`, pushing the rest down.
    fn with_extra_line(text: &str, number: usize, extra: &str) -> String {
        let mut lines: Vec<&str> = text.lines().collect();
        lines.insert(number - 1, extra);
        lines.join("\n") + "\n"
    }

    #[test]
    fn unknown_keys_and_stray_text_are_reported() {
        assert_one(
            ingredient_errors(&with_extra_line(INGREDIENTS, 3, "colour: white")),
            3,
            "unknown key 'colour'",
        );
        assert_one(
            ingredient_errors(&with_extra_line(INGREDIENTS, 3, "just some words")),
            3,
            "expected 'key: value'",
        );
        assert_one(
            recipe_errors(&with_extra_line(RECIPE, 4, "source-notes: none")),
            4,
            "unknown key 'source-notes'",
        );
        assert_one(
            recipe_errors(&with_extra_line(RECIPE, 4, "name: Again")),
            4,
            "'name' is given twice (first on line 2)",
        );
    }

    fn ingredient_errors(text: &str) -> Vec<(usize, String)> {
        parse_ingredients("data/i.txt", text)
            .unwrap_err()
            .into_iter()
            .map(|e| {
                assert_eq!(e.file, "data/i.txt");
                (e.line, e.message)
            })
            .collect()
    }

    fn recipe_errors(text: &str) -> Vec<(usize, String)> {
        parse_recipe("data/r.txt", text, &ingredients())
            .unwrap_err()
            .into_iter()
            .map(|e| {
                assert_eq!(e.file, "data/r.txt");
                (e.line, e.message)
            })
            .collect()
    }

    /// One error, on the expected line, containing the expected words.
    fn assert_one(errors: Vec<(usize, String)>, line: usize, needle: &str) {
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].0, line, "{errors:?}");
        assert!(errors[0].1.contains(needle), "{errors:?}");
    }

    #[test]
    fn decimals_parse_and_format_exactly() {
        for (text, micro) in [
            ("0", 0),
            ("2", 2_000_000),
            ("0.5", 500_000),
            ("1.25", 1_250_000),
            ("0.125", 125_000),
            ("0.000001", 1),
            ("1234.567891", 1_234_567_891),
            ("999999999999", 999_999_999_999_000_000),
        ] {
            assert_eq!(parse_micro(text), Ok(Micro(micro)), "{text}");
            assert_eq!(format_micro(Micro(micro)), text);
        }
        for bad in [
            "", ".", ".5", "5.", "1.50", "01", "00.5", "1,5", "-1", "+1", "1e3", "1/2",
            "0.0000001", "1 ", " 1", "1.2.3", "1234567890123",
        ] {
            assert!(parse_micro(bad).is_err(), "should reject {bad:?}");
        }
        assert_eq!(format_micro(Micro(-1_500_000)), "-1.5");
    }

    #[test]
    fn rules_parse_and_format() {
        for (text, rule) in [
            ("linear", ScalingRule::Linear),
            ("fixed", ScalingRule::Fixed),
            ("reduced", ScalingRule::Reduced(Ratio::HALF)),
            ("reduced 3/4", ScalingRule::Reduced(Ratio { num: 3, den: 4 })),
            ("reduced 1/3", ScalingRule::Reduced(Ratio { num: 1, den: 3 })),
            ("reduced 1/1", ScalingRule::Reduced(Ratio { num: 1, den: 1 })),
        ] {
            assert_eq!(parse_rule(text), Ok(rule), "{text}");
            assert_eq!(format_rule(rule), text);
        }
        for bad in [
            "", "Linear", "reduced ", "reduced 1/2", "reduced 2/4", "reduced 0/3", "reduced 3/2",
            "reduced 1/0", "reduced 0.5", "reduced 01/3", "reduced 1/3 ", "half",
        ] {
            assert!(parse_rule(bad).is_err(), "should reject {bad:?}");
        }
    }

    #[test]
    fn ingredients_load_and_write_back_identically() {
        let parsed = ingredients();
        assert_eq!(parsed.len(), 3);
        let onion = &parsed[0];
        assert_eq!(onion.id.0, "onion");
        assert_eq!(onion.name, "Onion");
        assert_eq!(onion.category, Category::Vegetable);
        assert_eq!(onion.base, Dimension::Mass);
        assert_eq!(
            onion.allowed_units,
            vec![Unit::Gram, Unit::Kilogram, Unit::Each, Unit::Milliliter]
        );
        assert_eq!(onion.density_mg_per_ml, Some(600));
        assert_eq!(onion.unit_mass_mg, Some(150_000));
        assert_eq!(onion.yield_permille, 900);
        assert_eq!(parsed[1].unit_mass_mg, None);
        assert_eq!(parsed[2].density_mg_per_ml, None);
        assert_eq!(parsed[2].yield_permille, 875);
        assert_eq!(write_ingredients(&parsed), INGREDIENTS);
    }

    #[test]
    fn recipe_loads_and_writes_back_identically() {
        let recipe = parse_recipe("r.txt", RECIPE, &ingredients()).unwrap();
        assert_eq!(recipe.id.0, "example");
        assert_eq!(recipe.servings, 4);
        assert_eq!(recipe.kind, "vegetable");
        assert_eq!(recipe.main_ingredient.0, "onion");
        assert_eq!(recipe.source.license, License::CcBySa40);
        assert_eq!(recipe.source.changes, "Converted to metric units: reworded | the steps.");
        assert_eq!(recipe.lines.len(), 4);
        assert_eq!(recipe.lines[0].note, "finely chopped | or sliced");
        assert_eq!(recipe.lines[1].measure, Measure { amount: Micro(500_000), unit: Unit::Teaspoon });
        assert_eq!(recipe.lines[1].scaling, ScalingRule::Reduced(Ratio::HALF));
        assert!(!recipe.lines[1].optional);
        assert_eq!(recipe.lines[2].scaling, ScalingRule::Reduced(Ratio { num: 3, den: 4 }));
        assert!(recipe.lines[2].optional);
        assert_eq!(recipe.lines[2].note, "to finish");
        assert_eq!(recipe.lines[3].scaling, ScalingRule::Fixed);
        assert!(recipe.lines[3].optional);
        assert_eq!(recipe.steps.len(), 2);
        assert_eq!(recipe.steps[0].minutes, 10);
        assert_eq!(recipe.steps[0].attention, Attention::Active);
        assert_eq!(recipe.steps[0].equipment.len(), 2);
        assert_eq!(recipe.steps[1].attention, Attention::Passive);
        assert!(recipe.steps[1].equipment.is_empty());
        assert_eq!(recipe.steps[1].instruction, "Wait | and rest.");
        assert_eq!(write_recipe(&recipe), RECIPE);
    }

    #[test]
    fn blank_lines_are_free() {
        let spaced = RECIPE.replace("\n\n", "\n\n\n").replace("servings", "\nservings");
        let recipe = parse_recipe("r.txt", &spaced, &ingredients()).unwrap();
        assert_eq!(write_recipe(&recipe), RECIPE);
    }

    #[test]
    fn error_display_gives_file_and_line() {
        let text = with_line(INGREDIENTS, 3, "category: mineral");
        let errors = parse_ingredients("data/ingredients/ingredients.txt", &text).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert!(errors[0]
            .to_string()
            .starts_with("data/ingredients/ingredients.txt:3: unknown category 'mineral'"));
    }

    #[test]
    fn ingredient_errors_point_at_the_line() {
        let l = |needle| line_of(INGREDIENTS, needle);
        let check = |line: usize, replacement: &str, needle: &str| {
            assert_one(ingredient_errors(&with_line(INGREDIENTS, line, replacement)), line, needle);
        };
        check(1, "ingredient Onion", "invalid ingredient id");
        check(1, "ingredient green--onion", "invalid ingredient id");
        check(l("ingredient salt"), "ingredient onion", "duplicate ingredient 'onion' (first defined on line 1)");
        check(l("base: mass"), "base: weight", "unknown base 'weight'");
        check(l("units: g kg each ml"), "units: g oz", "unknown unit 'oz'");
        check(l("units: g kg each ml"), "units: g g", "listed twice");
        check(l("units: g kg each ml"), "units: each ml", "at least one mass unit");
        check(l("density: 0.6"), "density: 0", "greater than zero");
        check(l("density: 0.6"), "density: 0.6001", "more than 3 decimal places");
        check(l("density: 0.6"), "density: heavy", "not a number");
        check(l("unit-mass: 150"), "unit-mass: 150.0", "trailing zeros");
        check(l("yield: 90%"), "yield: 90", "percentage");
        check(l("yield: 90%"), "yield: 0%", "above 0%");
        check(l("yield: 90%"), "yield: 100.5%", "at most 100%");
        check(l("yield: 90%"), "yield: 90.25%", "more than 1 decimal place");
        check(l("name: Onion"), "name:", "name is empty");
        check(l("name: Onion"), "name: Onion ", "extra spaces");
    }

    #[test]
    fn missing_ingredient_facts_are_reported_at_the_block() {
        // Without a density, the ml unit cannot be converted.
        let text = without_line(INGREDIENTS, line_of(INGREDIENTS, "density: 0.6"));
        assert_one(ingredient_errors(&text), 5, "unit 'ml' needs a 'density:' line");
        let text = without_line(INGREDIENTS, line_of(INGREDIENTS, "unit-mass: 150"));
        assert_one(ingredient_errors(&text), 5, "unit 'each' needs a 'unit-mass:' line");
        // A missing required key is reported on the block's first line.
        let salt = line_of(INGREDIENTS, "ingredient salt");
        let text = without_line(INGREDIENTS, salt + 2);
        assert_one(ingredient_errors(&text), salt, "missing 'category:' line");
        // Text before any block.
        let text = format!("name: Lost\ncategory: other\n\n{INGREDIENTS}");
        assert_one(ingredient_errors(&text), 1, "expected 'ingredient <id>'");
    }

    #[test]
    fn several_ingredient_errors_are_all_reported_in_order() {
        let text = with_line(INGREDIENTS, 3, "category: mineral");
        let text = with_line(&text, 8, "yield: lots");
        let text = with_line(&text, line_of(&text, "units: each"), "units: cup");
        let errors = ingredient_errors(&text);
        let lines: Vec<usize> = errors.iter().map(|e| e.0).collect();
        let units = line_of(&text, "units: cup");
        assert_eq!(lines, vec![3, 8, units, units, units], "{errors:?}");
    }

    #[test]
    fn recipe_errors_point_at_the_line() {
        let l = |needle| line_of(RECIPE, needle);
        let check = |line: usize, replacement: &str, needle: &str| {
            assert_one(recipe_errors(&with_line(RECIPE, line, replacement)), line, needle);
        };
        check(1, "recipe Example", "invalid recipe id");
        check(1, "example", "expected 'recipe <id>'");
        check(l("cuisine:"), "cuisine: French", "invalid cuisine");
        check(l("kind:"), "kind: Root Vegetable", "invalid kind");
        check(l("servings:"), "servings: 0", "1 or more");
        check(l("servings:"), "servings: four", "1 or more");
        check(l("main:"), "main: leek", "unknown main ingredient 'leek'");
        check(l("main:"), "main: egg ", "unknown main ingredient 'egg '");
        check(l("source-url:"), "source-url: example.invalid", "https://");
        check(l("source-permalink:"), "source-permalink: http://example.invalid/?oldid=1", "https://");
        check(l("source-license:"), "source-license: all-rights-reserved", "not an accepted open license");
        check(l("source-author:"), "source-author:", "source-author is empty");
        check(l("source-retrieved:"), "source-retrieved: 10/12/2026", "not a date");
        check(l("source-retrieved:"), "source-retrieved: 2026-13-01", "not a date");

        check(l("2 each onion"), "2 each leek | linear", "unknown ingredient 'leek'");
        check(l("2 each onion"), "2 cup onion | linear", "unit 'cup' is not allowed for ingredient 'onion' (allowed: g kg each ml)");
        check(l("2 each onion"), "2 oz onion | linear", "unknown unit 'oz'");
        check(l("2 each onion"), "two each onion | linear", "not a number");
        check(l("2 each onion"), "0 each onion | linear", "greater than zero");
        check(l("2 each onion"), "2 each onion", "missing scaling rule");
        check(l("2 each onion"), "2  each onion | linear", "expected '<amount> <unit> <ingredient> | <rule>'");
        check(l("2 each onion"), "2 each onion | double", "unknown scaling rule 'double'");
        check(l("0.5 tsp salt"), "0.5 tsp salt | reduced 2/4", "not in lowest terms");
        check(l("0.5 tsp salt"), "0.5 tsp salt | reduced 5/4", "at most 1");
        check(l("0.5 tsp salt"), "0.5 tsp salt | reduced | ", "note is empty");

        check(l("10 min"), "ten min | active | - | Chop.", "not a time");
        check(l("10 min"), "10 | active | - | Chop.", "not a time");
        check(l("10 min"), "10 min | busy | - | Chop.", "must be active or passive");
        check(l("10 min"), "10 min | active | Big Knife | Chop.", "invalid equipment 'Big Knife'");
        check(l("10 min"), "10 min | active | knife, knife | Chop.", "listed twice");
        check(l("10 min"), "10 min | active | knife", "expected '<minutes> min");
    }

    #[test]
    fn recipe_structure_errors() {
        let l = |needle| line_of(RECIPE, needle);
        // The main ingredient must be used.
        let text = with_line(RECIPE, l("main:"), "main: egg");
        let text = without_line(&text, l("1 each egg"));
        assert_one(recipe_errors(&text), l("main:"), "main ingredient 'egg' is not in the ingredient lines");
        // A missing key is reported on the 'recipe' line.
        assert_one(recipe_errors(&without_line(RECIPE, l("source-license:"))), 1, "missing 'source-license:' line");
        assert_one(recipe_errors(&without_line(RECIPE, l("source-permalink:"))), 1, "missing 'source-permalink:' line");
        // Missing sections.
        let no_steps: String = RECIPE.lines().take(exact_line(RECIPE, "steps") - 1).map(|x| format!("{x}\n")).collect();
        assert_one(recipe_errors(&no_steps), l("1 each egg"), "missing 'steps' section");
        let header_only: String = RECIPE.lines().take(exact_line(RECIPE, "ingredients") - 1).map(|x| format!("{x}\n")).collect();
        assert_one(recipe_errors(&header_only), l("source-changes:"), "missing 'ingredients' section");
        let empty_steps: String = RECIPE.lines().take(exact_line(RECIPE, "steps")).map(|x| format!("{x}\n")).collect();
        assert_one(recipe_errors(&empty_steps), exact_line(RECIPE, "steps"), "no steps");
        assert_one(recipe_errors(""), 0, "file is empty");
        // Several problems at once, in line order.
        let text = with_line(RECIPE, l("servings:"), "servings: 0");
        let text = with_line(&text, l("0.5 tsp salt"), "0.5 cup salt | reduced");
        let text = with_line(&text, l("30 min"), "30 min | sleepy | - | Wait.");
        let lines: Vec<usize> = recipe_errors(&text).iter().map(|e| e.0).collect();
        assert_eq!(lines, vec![l("servings:"), l("0.5 tsp salt"), l("30 min")]);
    }

    #[test]
    fn loading_checks_the_file_name_and_reports_missing_files() {
        let dir = std::env::temp_dir().join(format!("food-core-format-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ingredients_path = dir.join("ingredients.txt");
        std::fs::write(&ingredients_path, INGREDIENTS).unwrap();
        let loaded = load_ingredients(&ingredients_path).unwrap();
        assert_eq!(loaded, ingredients());

        let good = dir.join("example.txt");
        std::fs::write(&good, RECIPE).unwrap();
        assert_eq!(load_recipe(&good, &loaded).unwrap().id.0, "example");

        let misnamed = dir.join("other.txt");
        std::fs::write(&misnamed, RECIPE).unwrap();
        let errors = load_recipe(&misnamed, &loaded).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].line, 1);
        assert!(errors[0].message.contains("does not match the file name 'other'"));
        assert!(errors[0].to_string().contains("other.txt:1: "));

        let errors = load_recipe(&dir.join("missing.txt"), &loaded).unwrap_err();
        assert_eq!(errors[0].line, 0);
        assert!(errors[0].message.contains("cannot read file"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
