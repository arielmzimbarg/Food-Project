#!/usr/bin/env bash
# Plants bugs in the conversion and scaling code, one at a time, in a
# throwaway copy of the repository, and checks that the tests notice
# each one. The real source files are never touched.
#
# A planted bug counts as caught only if the changed code still compiles
# and the tests then fail. Prints one line per bug and exits non-zero if
# any bug survives or could not be planted.
set -u
cd "$(dirname "$0")"
repo="$(pwd)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/repo"
# Copy everything except build output and git history.
tar -C "$repo" --exclude=./target --exclude=./.git -cf - . | tar -C "$work/repo" -xf -
export CARGO_TARGET_DIR="$work/target"
cd "$work/repo"

# The unit tests of the core crate are the tests that must catch these
# bugs. The other test targets are left out to save time.
targets="--lib"
run_tests() { cargo test -p food-core $targets --offline --locked -q >/dev/null 2>&1; }
compiles()  { cargo test -p food-core $targets --offline --locked -q --no-run >/dev/null 2>&1; }

if ! run_tests; then
    echo "planted bugs: the tests do not pass before planting anything" >&2
    echo "planted bugs caught: 0/0"
    exit 1
fi

total=0
caught=0
problems=0

# plant <description> <file> <original text> <buggy text>
plant() {
    local what="$1" file="$2" from="$3" to="$4"
    total=$((total + 1))
    local original
    original="$(cat "$file"; printf x)"
    original="${original%x}"
    if [[ "$original" != *"$from"* ]]; then
        echo "  NOT PLANTED  $what (text not found in $file)"
        problems=$((problems + 1))
        return
    fi
    printf '%s' "${original/"$from"/"$to"}" > "$file"
    if ! compiles; then
        echo "  NOT PLANTED  $what (the changed code does not compile)"
        problems=$((problems + 1))
    elif run_tests; then
        echo "  MISSED       $what"
        problems=$((problems + 1))
    else
        echo "  caught       $what"
        caught=$((caught + 1))
    fi
    printf '%s' "$original" > "$file"
}

units=crates/core/src/units.rs
scaling=crates/core/src/scaling.rs

echo "conversion:"
plant "a cup is 250 ml instead of 240" "$units" \
    "Unit::Cup => 240," "Unit::Cup => 250,"
plant "a teaspoon is 6 ml instead of 5" "$units" \
    "Unit::Teaspoon => 5," "Unit::Teaspoon => 6,"
plant "a kilogram is 100 g instead of 1000" "$units" \
    "Unit::Kilogram => 1000," "Unit::Kilogram => 100,"
plant "volume to mass divides by the density instead of multiplying" "$units" \
    "(Dimension::Volume, Dimension::Mass) => (density()?, 1000)," \
    "(Dimension::Volume, Dimension::Mass) => (1000, density()?),"
plant "mass to volume multiplies by the density instead of dividing" "$units" \
    "(Dimension::Mass, Dimension::Volume) => (1000, density()?)," \
    "(Dimension::Mass, Dimension::Volume) => (density()?, 1000),"
plant "pieces to mass ignores the mass of one piece" "$units" \
    "(Dimension::Count, Dimension::Mass) => (unit_mass()?, 1000)," \
    "(Dimension::Count, Dimension::Mass) => (1000, 1000),"
plant "rounding sends exact halves down instead of up" "$units" \
    "if 2 * remainder.abs() >= den {" "if 2 * remainder.abs() > den {"
plant "rounding always rounds down" "$units" \
    "if 2 * remainder.abs() >= den {" "if false {"
plant "an inexact unit change is silently truncated" "$units" \
    "if qty.amount.0 % factor != 0 {" "if false {"
plant "a unit the ingredient does not allow is accepted" "$units" \
    "if !ingredient.allowed_units.contains(&measure.unit) {" "if false {"

echo "scaling:"
plant "linear scaling is upside down" "$scaling" \
    "ScalingRule::Linear => (to, from)," "ScalingRule::Linear => (from, to),"
plant "fixed lines are scaled like linear ones" "$scaling" \
    "ScalingRule::Fixed => (1, 1)," "ScalingRule::Fixed => (to, from),"
plant "reduced scaling ignores its factor and scales fully" "$scaling" \
    "(from * d + (to - from) * n, from * d)" "(from * d + (to - from) * d, from * d)"
plant "reduced scaling does not scale at all" "$scaling" \
    "(from * d + (to - from) * n, from * d)" "(from * d, from * d)"
plant "a small amount can round away to nothing" "$scaling" \
    "div_round(measure.amount.0 as i128, step as i128).max(1);" \
    "div_round(measure.amount.0 as i128, step as i128).max(0);"
plant "teaspoons round to quarters below one teaspoon" "$scaling" \
    "            if a < ONE {
                125_000" \
    "            if a < ONE {
                250_000"
plant "grams under 100 round to 10 instead of 5" "$scaling" \
    "(100, 5)," "(100, 10),"
plant "fixed lines get kitchen rounding" "$scaling" \
    "servings == recipe.servings || line.scaling == ScalingRule::Fixed;" \
    "servings == recipe.servings;"
plant "unchanged servings still get kitchen rounding" "$scaling" \
    "servings == recipe.servings || line.scaling == ScalingRule::Fixed;" \
    "line.scaling == ScalingRule::Fixed;"
plant "pieces always round to whole numbers" "$scaling" \
    "            if a < 2 * ONE {
                500_000" \
    "            if a < 2 * ONE {
                ONE"

echo "planted bugs caught: $caught/$total"
[ "$problems" -eq 0 ] && [ "$caught" -eq "$total" ] && [ "$total" -gt 0 ]
