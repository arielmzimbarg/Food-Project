#!/usr/bin/env bash
# Builds everything, runs every test, checks that planted bugs are caught,
# and prints a summary.
#
#   ./run.sh           everything
#   ./run.sh --quick   skip the planted-bug check (it rebuilds 20 times)
#
# Works offline: the workspace uses the standard library only.
set -u
cd "$(dirname "$0")"

quick=no
for arg in "$@"; do
    case "$arg" in
        --quick) quick=yes ;;
        *) echo "usage: ./run.sh [--quick]" >&2; exit 2 ;;
    esac
done

if ! command -v cargo >/dev/null 2>&1; then
    echo "error: cargo not found. Install Rust from https://rustup.rs" >&2
    exit 1
fi

log="$(mktemp)"
trap 'rm -f "$log"' EXIT

echo "== build =="
if cargo build --workspace --all-targets --offline --locked; then
    build=ok
else
    build=FAILED
fi

echo
echo "== test =="
tests=FAILED
if [ "$build" = ok ]; then
    # --nocapture lets the data tests print their counts.
    if cargo test --workspace --offline --locked -- --nocapture 2>&1 | tee "$log"; then
        tests=ok
    fi
fi

echo
echo "== planted bugs =="
planted="not run"
if [ "$quick" = yes ]; then
    planted="skipped (--quick)"
    echo "skipped (--quick)"
elif [ "$tests" = ok ]; then
    if bash ./planted-bugs.sh | tee -a "$log"; then
        planted=ok
    else
        planted=FAILED
    fi
fi

# Add up the "test result:" lines cargo prints, one per test binary.
count() {
    grep '^test result:' "$log" | sed -n "s/.* \([0-9][0-9]*\) $1.*/\1/p" \
        | awk '{ s += $1 } END { print s + 0 }'
}
# The first line starting with a label that a data test printed.
fact() {
    grep -m1 "^$1" "$log" | sed "s/^$1 *//"
}
passed=$(count passed)
failed=$(count failed)
ignored=$(count ignored)
suites=$(grep -c '^test result:' "$log")

echo
echo "== summary =="
echo "build:               $build"
echo "tests:               $tests"
echo "test programs:       $suites"
echo "tests passed:        $passed"
echo "tests failed:        $failed"
echo "tests ignored:       $ignored"
echo "sample ingredients:  $(fact 'sample ingredients:')"
echo "sample recipes:      $(fact 'sample recipes:')"
echo "per kind:            $(fact 'dishes and cuisines per kind:')"
echo "scaling cases:       $(fact 'scaling cases checked:')"
echo "round trips:         $(fact 'same-kind round trips checked:')"
echo "density conversions: $(fact 'cross-kind conversions checked:')"
echo "planted bugs:        $planted$(grep -m1 '^planted bugs caught:' "$log" | sed 's/^planted bugs caught:/, caught/')"

if [ "$build" = ok ] && [ "$tests" = ok ] && [ "$failed" -eq 0 ] && [ "$passed" -gt 0 ] \
    && [ "$planted" != FAILED ] && [ "$planted" != "not run" ]; then
    echo "RESULT: PASS"
    exit 0
fi
echo "RESULT: FAIL"
exit 1
