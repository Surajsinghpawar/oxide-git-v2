#!/usr/bin/env bash
# Runs the OxideGit diff/status/conflict parser fuzz target for 15 minutes inside WSL (Linux)
# and copies any crash inputs into crates/oxide-core/tests/fuzz_crashes/ as regression fixtures.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DURATION_SECS="${1:-900}" # default 15 minutes
OUT_DIR="$REPO_ROOT/crates/oxide-core/tests/fuzz_crashes"
mkdir -p "$OUT_DIR"

if ! command -v rustup >/dev/null 2>&1; then
  echo "rustup is required in WSL. Install via https://rustup.rs" >&2
  exit 1
fi

rustup toolchain install nightly --profile minimal
cargo +nightly install cargo-fuzz --locked

cd "$REPO_ROOT"
echo "Running fuzz_diff_parser for ${DURATION_SECS}s..."
set +e
cargo +nightly fuzz run --fuzz-dir "$REPO_ROOT/fuzz" fuzz_diff_parser -- \
  -max_total_time="$DURATION_SECS" \
  -artifact_prefix="$OUT_DIR/"
STATUS=$?
set -e

if [ "$STATUS" -ne 0 ]; then
  echo "CRASH(ES) FOUND! Saved artifacts under: $OUT_DIR"
  ls -la "$OUT_DIR"
  echo "Reproduce with: cargo +nightly fuzz run --fuzz-dir fuzz fuzz_diff_parser <artifact-file>"
  echo "Add a unit test in crates/oxide-core/tests/hostile_names_and_props.rs using include_bytes!(...)."
  exit "$STATUS"
fi

echo "No crashes found in ${DURATION_SECS}s."
