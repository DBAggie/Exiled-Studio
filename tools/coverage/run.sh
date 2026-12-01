#!/bin/sh
# Full coverage probes (plan dev/active/full-coverage, step F0). Maintainer-run
# and agent-run, not in CI. From the repository root, in Git Bash on Windows:
#
#   sh tools/coverage/run.sh <out> <bundle> [lpc]
#
# <out> is a scratch folder (it is emptied); <bundle> a data bundle folder;
# lpc the engine's CLI (default target/release/loom-parity-cli). With CORPUS
# set to the private corpus folder, its builds are counted too (counts only).
# Then: python tools/coverage/coverage.py check <out> (gate 1).
set -eu
out="$1"; bundle="$2"; lpc="${3:-target/release/loom-parity-cli}"
tree="${TREE:-3_30}"
scope=docs/phase-3/calc-scope-poe1.json
public="tools/oracle/fixtures tools/oracle/fixtures/mechanic tools/oracle/fixtures/community local/oracle/pob/spec/TestBuilds/3.13"
py="python tools/coverage/coverage.py"
rm -rf "$out"; mkdir -p "$out"

$py gen "$out" --bundle "$bundle" --tree "$tree"
run() { # <label> <xml dir>
  "$lpc" calc-run "$2" --bundle "$bundle" --scope "$scope" --out "$out/$1" > "$out/$1.log" 2>&1 || {
    echo "calc-run $1 failed: $out/$1.log" >&2; exit 1; }
}
run run-main "$out/probe/gems/main"
run run-other "$out/probe/gems/other"
run run-other-nofull "$out/probe/gems/other-nofull"
run run-support "$out/probe/gems/support"
run run-uniques "$out/probe/uniques/xml"
run run-mods "$out/probe/mods/xml"
run run-tree "$out/probe/tree/xml"
run run-config "$out/probe/config/xml"
# The real builds: a build that fails (the public set's malformed.xml does on
# purpose) only leaves out its document, so the exit code is not fatal here.
# shellcheck disable=SC2086
"$lpc" calc-run $public --bundle "$bundle" --scope "$scope" --out "$out/public" > "$out/public.log" 2>&1 || true
corpus_arg=""
if [ -n "${CORPUS:-}" ]; then
  "$lpc" calc-run "$CORPUS" --anonymous --bundle "$bundle" --scope "$scope" --out "$out/corpus" > "$out/corpus.log" 2>&1 || true
  corpus_arg="--corpus $out/corpus"
fi
tail -1 "$out/public.log"

# PoB's own parse of every line the unmapped stats come from.
$py texts "$out" --bundle "$bundle" --tree "$tree"
R="$(cygpath -m "$PWD" 2>/dev/null || pwd)"; O="$R/local/oracle"
lines="$(cygpath -m "$PWD/$out/pob-lines.txt" 2>/dev/null || echo "$PWD/$out/pob-lines.txt")"
parsed="$(cygpath -m "$PWD/$out/pob-parse.json" 2>/dev/null || echo "$PWD/$out/pob-parse.json")"
ext=dll; [ -f "$O/bin/luajit.exe" ] && lj="$O/bin/luajit.exe" || { lj="$O/bin/luajit"; ext=so; }
(cd local/oracle/pob/src && env -i SystemRoot="${SYSTEMROOT:-}" \
  LUA_PATH='./?.lua;../runtime/lua/?.lua;../runtime/lua/?/init.lua' LUA_CPATH="$O/bin/?.$ext" \
  "$lj" "$R/tools/oracle/data/pob_parse_lines.lua" "$lines" "$parsed" </dev/null)

# shellcheck disable=SC2086
$py tables "$out" --bundle "$bundle" --tree "$tree" --public "$out/public" $corpus_arg \
  --tables "${TABLES:-tools/coverage/tables}"
