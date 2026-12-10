#!/usr/bin/env bash
# Builds everything, runs every test and prints a summary.
# Works offline: the workspace uses the standard library only.
set -u
cd "$(dirname "$0")"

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
    if cargo test --workspace --offline --locked 2>&1 | tee "$log"; then
        tests=ok
    fi
fi

# Add up the "test result:" lines cargo prints, one per test binary.
count() {
    grep '^test result:' "$log" | sed -n "s/.* \([0-9][0-9]*\) $1.*/\1/p" \
        | awk '{ s += $1 } END { print s + 0 }'
}
passed=$(count passed)
failed=$(count failed)
ignored=$(count ignored)
suites=$(grep -c '^test result:' "$log")

echo
echo "== summary =="
echo "build:        $build"
echo "tests:        $tests"
echo "test suites:  $suites"
echo "passed:       $passed"
echo "failed:       $failed"
echo "ignored:      $ignored"

if [ "$build" = ok ] && [ "$tests" = ok ] && [ "$failed" -eq 0 ] && [ "$passed" -gt 0 ]; then
    echo "RESULT: PASS"
    exit 0
fi
echo "RESULT: FAIL"
exit 1
