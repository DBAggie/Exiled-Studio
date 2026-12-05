#!/bin/sh
# The checks to run before every push (maintainer decision 2026-12-01,
# docs/release/ci.md). A pull request's CI runs on Linux only; this script
# runs the same checks on the workstation, which is Windows, so a Windows
# break is caught before the push. The push to dev after a merge runs the
# Windows jobs in CI as well.
#
#   sh tools/ci/local-checks.sh [--quick] [<base-branch>]
#
# From the repository root, in Git Bash. --quick leaves out the oracle and
# the round-trip (for a push that changes no engine, parser, or fixture).
# The oracle needs the pinned runtime at local/oracle (tools/oracle/README.md).
# With LOOM_BUNDLE_DIR set, the real-bundle tests (#[ignore]) run too.
# Logs go to out/local-checks/. Exits 1 when any check failed.
set -u
quick=0
[ "${1:-}" = "--quick" ] && { quick=1; shift; }
base="${1:-dev}"
log=out/local-checks
rm -rf "$log"; mkdir -p "$log"
failed=""

check() { # <name> <command...>: runs it, logs it, records a failure
  name="$1"; shift
  start=$(date +%s)
  if "$@" > "$log/$name.log" 2>&1; then r=ok; else r=FAILED; failed="$failed $name"; fi
  printf '%-12s %-6s %4ss  (%s)\n' "$name" "$r" "$(( $(date +%s) - start ))" "$log/$name.log"
}

cli=target/release/loom-parity-cli
check fmt cargo fmt --all --check
check clippy cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
check test cargo test --workspace --all-features --locked
if [ -n "${LOOM_BUNDLE_DIR:-}" ]; then
  check bundle-tests cargo test -p loom-calc --locked -- --ignored
fi
check wasm cargo build --locked --target wasm32-unknown-unknown \
  -p loom-domain -p loom-data -p loom-parser -p loom-calc -p loom-serialization -p loom-pipeline -p loom-tree
check cli cargo build --release --locked -p loom-parity-cli
check divergence "$cli" divergence-check docs/parity/divergence-register.json
# Full coverage F4: the generated W2 rows are the reviewed table's.
py=$(command -v python || command -v python3)
check w2rows "$py" tools/coverage/w2rows.py check

if [ "$quick" = 0 ]; then
  round_trip() (
    set -e
    "$cli" build-round-trip tools/oracle/fixtures tools/oracle/fixtures/community \
      --expect-import-error malformed.xml --out "$log/round-trip/public"
    "$cli" build-round-trip tools/parity-cli/testdata/build-round-trip/synthetic-poe1.xml \
      --bundle crates/loom-data/tests/fixtures/bundle-poe1 --out "$log/round-trip/poe1"
    "$cli" build-round-trip tools/parity-cli/testdata/build-round-trip/synthetic-poe2.json \
      --bundle crates/loom-data/tests/fixtures/bundle-poe2 --out "$log/round-trip/poe2"
  )
  check round-trip round_trip
  oracle() (
    set -e
    # The fixtures a pull request against <base> would run (smoke set and
    # changed fixtures), in one shard.
    git fetch -q origin "$base" || true
    # Written beside the fixtures (git-ignored), since its paths are relative to its folder.
    manifest=$(python -I .github/scripts/oracle-select.py pull_request "$base" '[]' tools/oracle/fixtures/selected-local.json 1 1)
    "$cli" oracle-verify tools/oracle/manifest.json local/oracle
    "$cli" oracle-run tools/oracle/manifest.json local/oracle --out "$log/oracle" "$manifest"
  )
  if [ -d local/oracle ]; then
    check oracle oracle
  else
    echo "oracle       skipped (no runtime at local/oracle)"
  fi
fi

frontend() (
  set -e
  cd ui
  pnpm install --frozen-lockfile
  pnpm format:check
  pnpm lint
  pnpm build
  pnpm test
)
check frontend frontend

if [ -n "$failed" ]; then
  echo "FAILED:$failed"
  exit 1
fi
echo "all checks passed"
