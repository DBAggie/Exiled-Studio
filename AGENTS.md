# AGENTS.md - working in Exiled Studio (`loom`)

Rules for anyone contributing, human or AI agent. `CLAUDE.md` adds Claude Code specifics. The ADRs in `docs/adr/` are authoritative; `docs/plan/ACTION-PLAN.md` sets the order of work.

## Hard rules
- The game is the truth; PoB v2.69.0 is the pinned regression oracle (`docs/parity/oracle-pins.md`). Every difference from PoB needs evidence and a divergence-register entry (ADR-001/006).
- Never modify the legacy PoB repository. Legacy source is fetched at a pinned public tag, never copied in (ADR-006).
- Game files are read only to derive data. Never commit GGG art, audio, other assets, or raw game files (ADR-000). GGG's published passive tree export (data and sprite sheets) is fetched at pinned commits by `tools/tree/` into `local/` and shipped only inside signed data bundles (ADR-005 Amendment 2). Local game data and extractor output go in `local/` or `out/` (both ignored).
- Modifiers are `(stat_id, values)`. Text parsing lives only in import adapters; unresolved content is quarantined and shown, never dropped (ADR-015).
- No telemetry. Network access only in `loom-integrations` (ADR-011). Exceptions outside the crates: the maintainer and CI acquire scripts in `tools/oracle/` fetch the pinned oracle sources with `git`, and the maintainer's `tools/tree/` scripts fetch GGG's passive tree export at pinned commits with `git` (ADR-005 Amendment 2); no Rust code fetches (Spike C plan step 1, accepted by the maintainer 2026-11-10; the scripts are not application code, so ADR-011 is unchanged). The application's own network paths (Phase 5): the data feed and pack downloads in `loom-integrations::data_feed`, the update check and download through `tauri-plugin-updater` in `loom-tauri::updates` (plan decision P-d, the one path outside `loom-integrations`), and the MCP server on loopback; strict-offline mode refuses the first two before connecting. The assistant's Messages API client in `loom-integrations::claude::api` (ADR-017 Amendment 2) connects only to `https://api.anthropic.com` and only with a `Connect` value, which strict offline never makes; the shell's `assistant_send` (`loom-tauri::assistant`) makes the `Connect` from the update mode, and switching to strict offline cancels a running answer (`docs/assistant/README.md`). The assistant also starts the shipped knowledge server as a local child process over stdio (no network). The `release` workflow's scripts in `tools/package/` download the shipped bundle named by `release/bundle.json`. The experimental application reads its update and data feeds from the project site (`https://dbaggie.github.io/Exiled-Studio/experimental/`, GitHub Pages), which `pages.yml` fills from the newest pre-release (`docs/release/channels.md`).
- Do not contradict an ADR. Propose an amendment and wait for the maintainer.

## Layout
```
crates/
  loom-domain         core   build aggregate, IDs, value objects
  loom-data           core   canonical game-data model, abstract bundle source
  loom-parser         core   text -> stat-ID resolution, import parsing
  loom-calc           core   calculations over immutable snapshots
  loom-serialization  core   versioned DTOs (build, calc result, app API), migrations, legacy XML adapters
  loom-pipeline       core   text to calc result: import, resolution, settled values, engine (calc-run and the app)
  loom-tree           core   the passive tree: graph, kinds, positions, allocation rules, tree URL (the editor)
  loom-bundles        host   installed bundles, read only: directory source, trust lists, status and scan, full check (ADR-018)
  loom-persistence    host   files, recovery snapshots, recent list (SQLite indexes later)
  loom-app            host   command/query/event API, single-writer build task, background calculation, local logs, crash records, diagnostic package (docs/phase-5/logs.md)
  loom-integrations   host   network adapters, the local MCP server (loopback)
  loom-tauri          shell  Tauri 2 desktop app
tools/
  extractor           loom-extractor: maintainer-run Bundles2 extractor
  parity-cli          loom-parity-cli: maintainer-run oracle and corpus harnesses
  schema-gen          loom-schema-gen: writes schemas/ from the successor DTOs (loom-serialization `schema` feature)
  oracle              not a crate: PoB oracle manifest, acquire scripts, adapter, output schema, fixtures (Spike C)
  tree                not a crate: GGG's passive tree export, pinned (manifest.json) and fetched into local/tree-export/ by acquire.{ps1,sh} (ADR-005 Amendment 2)
  knowledge-mcp       loom-knowledge-mcp: the knowledge MCP server over stdio, read-only, no network; shipped (ADR-018)
  release             loom-release: data keys, signatures, signed bundle packs, the data feed (docs/release/signing.md)
  bench               loom-bench: the core paths' instruction counts (CI) and wall clock (docs/phase-5/performance.md)
  package             not a crate: installers, the PR test zip, smoke runs, release workflow scripts, the release channel (docs/phase-5/packaging.md, docs/release/channels.md)
  site                not a crate: build.py fills site/ from GitHub's releases for the download page (docs/release/channels.md)
fuzz/                 cargo-fuzz targets of the hostile-input readers; its own workspace (docs/phase-5/security.md)
release/              trust lists and public keys compiled into the app; bundle.json names the shipped bundle (the maintainer's)
site/                 the download page on GitHub Pages: template and style (pages.yml publishes it; docs/release/channels.md)
schemas/              generated JSON Schemas: build, calc result, app API (do not edit; CI checks freshness); mcp-tools.v1.json, the MCP tool contract, and knowledge-mcp-tools.v1.json, the knowledge MCP's (each rewritten by its test, below)
ui/                   React + TypeScript + Vite (pnpm)
docs/                 ADRs, plans, handoff, spikes; parity/ holds the divergence register (ADR-006)
```

### Crate boundaries
Dependencies flow one way, with no cycles:
- `loom-domain` <- `loom-data` <- `loom-parser`, `loom-calc`
- `loom-domain` <- `loom-serialization` <- `loom-persistence`
- `loom-calc` <- `loom-serialization` (the calc result document, Phase 3 step 13; `loom-calc` never depends on serialization)
- `loom-parser`, `loom-calc`, `loom-serialization`, `loom-tree` <- `loom-pipeline` (Phase 4 plan, decision 0; the resolved passive set, passive tree plan T-e)
- `loom-data` <- `loom-tree` (passive tree plan, T-e; `loom-calc` does not depend on it: `loom-pipeline` resolves the spec with it and hands the engine the result)
- `loom-domain`, `loom-data` <- `loom-bundles` (host, read only; ADR-018)
- all of the above <- `loom-app` <- `loom-integrations` <- `loom-tauri`
- `tools/*` depend on core crates only, except `loom-release` and `loom-bench`, which use `loom-app`'s pack writing and `tree::rules_spec` (tools, never shipped), and `loom-knowledge-mcp`, which ships and so uses `loom-bundles` instead of `loom-app` (ADR-018).
- Dev-dependencies (tests only) may point only to another core crate, and never from a crate to one that depends on it. None does today: gate 3b's JSON round-trip of resolved builds runs in `loom-parity-cli build-round-trip` (P2-8).

**Core crates** (loom-domain, loom-data, loom-parser, loom-calc, loom-serialization, loom-pipeline, loom-tree) must:
- build for `wasm32-unknown-unknown` (CI checks every PR; ADR-016);
- not use the filesystem, threads, clocks, environment, or network. Each has a `clippy.toml` that bans these; hosts inject them;
- depend only on other core crates and pure, wasm-compatible libraries;
- carry no PoE1-only assumptions in shared types (ADR-001).

Adding a crate to the core set means updating the CI `wasm` job, this list, and copying the core `clippy.toml` into the crate.

## Commands
Toolchain: Rust pinned by `rust-toolchain.toml`; Node per `.node-version`; pnpm per `packageManager` in `ui/package.json`. Windows needs the MSVC C++ build tools and a Windows SDK; Linux needs the Tauri system packages listed in `.github/workflows/ci.yml`.

**Before every push, run `sh tools/ci/local-checks.sh`** (maintainer decision 2026-12-01, `docs/release/ci.md`). A pull request's CI runs on Linux only, so this script is where Windows is checked before a merge: fmt, clippy, the workspace tests, wasm, the divergence register, the round-trip, the oracle on the fixtures a pull request would run, and the frontend. `--quick` leaves out the round-trip and the oracle, for a push that changes no engine, parser, or fixture. With `LOOM_BUNDLE_DIR` set, the real-bundle tests run too. Say in the PR's **Tests** section that it passed.

```sh
# Rust (same as CI)
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo build --locked --target wasm32-unknown-unknown -p loom-domain -p loom-data -p loom-parser -p loom-calc -p loom-serialization -p loom-pipeline -p loom-tree
# Dependency licenses, bans, sources (policy in deny.toml; once: cargo install --locked cargo-deny@0.20.2)
cargo deny --all-features --locked check licenses bans sources
# RustSec advisories (CI job `advisories`; each ignore in deny.toml has its reason; docs/phase-5/security.md):
cargo deny --all-features --locked check advisories
# Secrets in the history (CI job `secrets`; gitleaks 8.30.1 from its GitHub release, checksum in ci.yml):
gitleaks git --no-banner --redact --exit-code 1 .
# Generated schemas (Phase 2 decision 11): after changing a DTO in loom-serialization::dto (build v1, calc::v1), regenerate both;
# CI (schema freshness) fails on any difference:
cargo run -p loom-schema-gen            # writes schemas/*.schema.json (--check: exit 1 if stale)
(cd ui && pnpm generate:schema)       # writes ui/src/generated/*.ts from the schema
# The v1 build document of every PoB build in some folders: SHA-256 per document, checks a second run
# and the read-back; CI compares Windows with Linux (dto cross-platform):
cargo run -p loom-parity-cli -- dto-hashes tools/oracle/fixtures tools/oracle/fixtures/community
# Phase 2 round-trip gate (plan step 8): import, resolve, JSON, export, re-import, checks (a) to (d), and the
# unknown-content mutation set; writes summary.json (scrubbed) and report.json; exit 0 pass, 1 a build failed,
# 2 usage, 3 the run cannot start. Release: the mutation set is slow in debug. CI (build round-trip) runs:
cargo run --release -p loom-parity-cli -- build-round-trip tools/oracle/fixtures tools/oracle/fixtures/community --expect-import-error malformed.xml --out <dir>
cargo run --release -p loom-parity-cli -- build-round-trip tools/parity-cli/testdata/build-round-trip/synthetic-poe1.xml --bundle crates/loom-data/tests/fixtures/bundle-poe1 --out <dir>
cargo run --release -p loom-parity-cli -- build-round-trip tools/parity-cli/testdata/build-round-trip/synthetic-poe2.json --bundle crates/loom-data/tests/fixtures/bundle-poe2 --out <dir>

# Maintainer only: extractor tests against a local game install (not in CI).
# Needs the Oodle decoder installed separately (never a dependency; docs/spikes/spike-a-extraction.md):
#   cargo install --locked oozextract@0.5.7 --features cli
# Set LOOM_POE1_INSTALL and/or LOOM_POE2_INSTALL to the game folders, then:
cargo test -p loom-extractor --test install_decompress -- --ignored --nocapture
cargo test --release -p loom-extractor --test install_index -- --ignored --nocapture
cargo test --release -p loom-extractor --test install_dat -- --ignored --nocapture
# List an install's files (counts, index SHA-256, unmatched entries; --all prints every file):
cargo run --release -p loom-extractor -- list-files "<game folder>" [--decoder <program>] [--sample <n> | --all]
# Extract the Spike A tables (and every table they reference), the stat-description files, and the passive skill graphs (*.psg) to JSON plus manifest.json; <dir> must not exist:
cargo run --release -p loom-extractor -- extract "<game folder>" --game poe1|poe2 --out local/extract/<game>/<steam build id>
# Determinism check: two extract runs, byte comparison (Git Bash; output in local/determinism/<game>/):
tools/extractor/scripts/check-determinism.sh "<game folder>" poe1|poe2
# Cross-check an extract output against a PoB checkout cloned into local/ (never the legacy repo);
# writes report.json and summary.json, exits 1 while the gate is not met:
cargo run --release -p loom-extractor -- cross-check local/extract/<game>/<build> local/pob/<checkout> --game poe1|poe2 --out local/cross-check/<game>/<build>
# Convert an extract (PoE1 or PoE2) into a data bundle of format 2 (loom_data::bundle, with the skill tables; <dir> must not exist);
# loads it back and prints a scrubbed summary (row counts, hashes). Two runs give byte-identical output (P2-3b):
cargo run --release -p loom-parity-cli -- bundle local/extract/<game>/<build> --out <dir>
# Validate a bundle, format 1 or 2 (hashes, sizes, unlisted files, schema, references, unique IDs, item rules, scopes, skill levels; P2-4, P3-1a);
# prints the findings as JSON; exit 0 valid, 1 not:
cargo run --release -p loom-parity-cli -- bundle-check <bundle-dir>
# Load an extract's stat-description files through loom-data; prints counts as JSON, exits 1 if a check fails:
cargo run --release -p loom-parity-cli -- load-statdesc local/extract/<game>/<build>
# The passive tree's layout constants and sprites (docs/tree/layout.md): fetch GGG's export at the pinned commit, then write a
# copy of <bundle> with data/passive_tree_layout.json, data/passive_tree_sprites.json, and the export's sprite sheets in
# trees/assets/ added (<dir> must not exist; the sheets are never committed); the rules and layout against that bundle:
powershell -ExecutionPolicy Bypass -File tools/tree/acquire.ps1      # or tools/tree/acquire.sh
cargo run --release -p loom-parity-cli -- tree-layout tools/tree/manifest.json local/tree-export <bundle> --out <dir>
cargo test -p loom-tree --test real_bundle -- --ignored --nocapture          # LOOM_TREE_BUNDLE, else local/tree/bundle-poe1-tree-a
cargo test -p loom-app --test tree_workflow -- --ignored --nocapture
# The tree against PoB (docs/tree/parity.md; needs the oracle, tools/oracle/acquire): layout, 2,000 seeded allocations, and PoB
# reading edited exports back, through tools/oracle/data/pob_tree.lua (outside the adapter protocol) and
# `loom-parity-cli tree-parity layout|alloc-requests|alloc|readback`; writes docs/tree/records/, exit 0 when all match:
tools/tree/parity.sh [bundle-dir]                                            # default local/tree/bundle-poe1-tree-a
# Render every stat-description variant and resolve it back; writes summary.json and report.json (<dir> must not exist):
cargo run --release -p loom-parity-cli -- round-trip local/extract/<game>/<build> --out <dir>
# Compare the renderer with PoB's exported mod text (PoE1; PoB checkout in local/pob/); exits 1 on an uncategorized difference:
cargo run --release -p loom-parity-cli -- render-check local/extract/poe1/<build> local/pob/<checkout> --out <dir>
# Resolve every item line of the PoB builds (*.xml) in <builds-dir> (PoE1 extract with item_types/, manifest format 4 or 5);
# ambiguous lines go through the Mods filter, resolved lines get mod-backed, every other line gets a
# category; summary.json is scrubbed (builds by content hash, no item names or author text); exits 1
# while the Spike B gate is not met. Each --pob is a `git archive <tag> src/Data` of the legacy repo
# (read-only), the legacy-text evidence; Spike B used the six tags listed in docs/spikes/spike-b-resolution.md:
cargo run --release -p loom-parity-cli -- resolve-corpus "<builds-dir>" local/extract/poe1/<build> --out <dir> --pob <tag>=local/pob-<tag> [--pob ...]
cargo run --release -p loom-parity-cli -- resolve-corpus ... --bundle <bundle-dir>   # pipeline data from a bundle (plan step 6)
cargo run --release -p loom-parity-cli -- bundle-equal <extract-dir> <bundle-dir>
# The round-trip gate on the corpus with the PoE1 bundle (gate 1b; builds named by SHA-256):
cargo run --release -p loom-parity-cli -- build-round-trip "<builds-dir>" --bundle <bundle-dir> --anonymous --out <dir>

# PoB oracle (Spike C). Acquire: fetch PoB, LuaJIT and luautf8 at the commits in tools/oracle/manifest.json
# into local/oracle/ and build the runtime there (network: git fetch only; nothing installed elsewhere).
# Windows needs Visual Studio with the C++ workload; Linux needs git, make, cc, python3:
powershell -ExecutionPolicy Bypass -File tools/oracle/acquire.ps1    # or: tools/oracle/acquire.sh
# Verify (offline): PoB commit, tree, clean checkout including ignored files, runtime sources, built
# files against local/oracle/build.json, runtime version and build flags; JSON report on stdout;
# exits 10 (ORACLE_ACQUISITION) or 11 (ORACLE_ENVIRONMENT) on failure:
cargo run --release -p loom-parity-cli -- oracle-verify tools/oracle/manifest.json local/oracle
# PoB's configuration options for the configuration page (verifies the oracle first; writes
# ui/src/data/pob-config-options.json, PoB's MIT notice beside it):
powershell -ExecutionPolicy Bypass -File tools/oracle/config-options.ps1
# Run fixtures through the adapter (tools/oracle/adapter/oracle.lua, protocol 4: it sets PoB's CALCS view, the
# breakdowns' source, to the main view before loading (probe.calcs_view; docs/phase-3/calc-parity.md), with the shims in
# shims.lua: Inflate through zlib, variant_order (sorted pairs for PoB's ambiguous old-format Vaal gem
# lookup; see docs/parity/README.md), io.open write guard) on the pinned runtime, 3 times each (offline;
# verifies first; checks the checkout after each fixture). Writes report.json, summary.md, outputs/,
# runs/ to <dir> (must not exist); exits with the smallest failing class (10-18), else 4 if a fixture
# did not have the outcome its fixture manifest names, else 3 if a fixture is partial. The public
# fixtures from their manifest (PoB's 3.13 builds pinned by git blob, ours and the credited community
# builds in tools/oracle/fixtures/community/ (SOURCES.md, ADR-007 Amendment 1) by SHA-256, each with
# its expected outcome; exit 0 when all are met). CI runs the same in the required `oracle` job
# (Linux under `unshare -rn`, Windows) and compares the two platforms with oracle-compare, which
# fails on an unregistered difference (exit 20); both jobs are in ci-ok since Spike C's C5;
# on a pull request the job runs only the smoke set (every fixture not mechanic or community) and the
# fixtures the pull request adds or changes, and every fixture when it touches the oracle itself or has the
# label oracle-full, and when the base branch cannot be compared with; pushes to dev, experimental, main
# run all (.github/scripts/oracle-select.py; the script itself is not an "oracle changed" path):
cargo run --release -p loom-parity-cli -- oracle-run tools/oracle/manifest.json local/oracle --out <dir> tools/oracle/fixtures/fixtures.json
# The maintainer's corpus (local only, ADR-007): --anonymous names builds by SHA-256, so the report
# holds no file names; commit only scrubbed summaries (docs/spikes/spike-c/):
cargo run --release -p loom-parity-cli -- oracle-run tools/oracle/manifest.json local/oracle --out <dir> --anonymous "<builds-dir>"
# Compare two outputs (oracle-run's outputs/<id>.json) or two oracle-run directories field by field,
# classified with the divergence register (docs/parity/README.md); exits 0 identical, 19 only
# registered differences, 20 an unregistered one. The intentional discrepancy pair:
cargo run --release -p loom-parity-cli -- oracle-compare <dir>/outputs/minimal-level1.xml.json <dir>/outputs/discrepancy-movement-speed.xml.json --out <dir2> [--register tools/oracle/fixtures/discrepancy-register.json]
# Validate the divergence register (also checked by cargo test); exit 1 if invalid:
cargo run --release -p loom-parity-cli -- divergence-check docs/parity/divergence-register.json
# Fake adapters, the real adapter on the synthetic fixtures (a partial result without zlib, the
# discrepancy pair through oracle-compare), and the Lua tests of json.lua and shims.lua, all on the
# real runtime (ignored in plain `cargo test`; Windows
# paths handed to LuaJIT must be ASCII). LOOM_ORACLE_DIR must be absolute (cargo test runs in the crate):
LOOM_ORACLE_DIR="$PWD/local/oracle" cargo test -p loom-parity-cli -- --ignored

# PoB XML round-trip on a local folder of builds (P2-5; the corpus stays local, ADR-007; LOOM_XML_DIR absolute):
LOOM_XML_DIR="<abs-dir>" cargo test -p loom-serialization --test pob_xml_fixtures -- --ignored --nocapture
# Make a share code with PoB itself on the oracle runtime (P2-10; maintainer-run, not in CI): the command and why runs differ
# are in tools/oracle/fixtures/share-codes/README.md; the committed codes are checked by the share_code_fixtures test.
# Data parity (P3-2; maintainer-run, not in CI): export the pinned PoB's data on the oracle runtime with
# tools/oracle/data/pob_data.lua (command in tools/oracle/data/README.md; outside the adapter protocol), then
# compare a PoE1 bundle of format 2 with it. Every difference needs a rule in the rules file (patch-delta,
# pob-derivation, representation, not-carried, with evidence); writes summary.json, report.json, overlay.json
# (<dir> must not exist); exit 0 when nothing is uncategorized and every rule matched, 1 otherwise, 3 when an input does not read:
cargo run --release -p loom-parity-cli -- data-parity <bundle-dir> <pob-export.json> --rules docs/phase-3/data-parity-rules-poe1.json --out <dir>
# (PoB export format 8: table jewel_radii checks the bundle's poe1/jewel_radii.json, PassiveJewelRadii, times the tree scale 1.2, against data.jewelRadius;
#  table flavour_text checks poe1/unique_flavour.json, cleaned as PoB's exporter cleans it, against data.flavourText.)
# Custom modifier lines against PoB's own parse (Phase 3 close-out, ADR-015 Amendment 2; maintainer-run): every custom line
# of the fixtures read as a build does (notes, patterns, stats, unresolved) and compared with pob-parse.json
# (tools/oracle/data/pob_parse_lines.lua; docs/phase-3/custom-lines.md); exit 1 when a note is a line PoB applies or a
# pattern differs from PoB's mod:
cargo run --release -p loom-parity-cli -- custom-lines <bundle-dir> docs/phase-3/custom-lines/pob-parse.json --out <dir>
# Item rewording table against PoB's parse (ADR-015 Amendment 3; maintainer-run, not in CI; docs/phase-6/item-rewordings.md):
# `lines` writes each pair at sample numbers plus further item lines; pob_parse_lines.lua parses them; `check` exits 1 when an
# accepted pair's wordings parse differently in PoB, its current wording reads through no description, or an item note is a
# line PoB applies. A change to tools/rewordings/items.json reruns it:
cargo run --release -p loom-parity-cli -- item-rewordings lines tools/rewordings/items.json --out <lines.txt> [<item-lines.txt>...]
cargo run --release -p loom-parity-cli -- item-rewordings check <bundle-dir> tools/rewordings/items.json <pob-parse.json> --out <dir>
# Calc scope survey (P3-3; maintainer-run, not in CI): main skill, archetype rules, tree version, excluded mechanics
# (docs/phase-3/calc-scope-poe1.json), and mechanic inventory per build; writes summary.json and report.json
# (<dir> must not exist; --anonymous for the corpus); exit 0 when every chosen skill has the minimum of in-scope
# builds (or none is chosen yet), 1 otherwise, 3 when an input does not read (docs/phase-3/calc-survey.md):
cargo run --release -p loom-parity-cli -- calc-survey <builds>... --bundle <bundle-dir> --scope docs/phase-3/calc-scope-poe1.json --data-rules docs/phase-3/data-parity-rules-poe1.json --out <dir>
# Calc runs (P3-5): import, resolve, calculate; each build's calc result document v1 in <dir>/documents/,
# report.json, summary.json (counts), timing.json (time per build); ids as oracle-run's (file name, or
# SHA-256 with --anonymous); --data-overlay takes data-parity's overlay.json for this bundle (PoB's values;
# a row the engine reads but cannot apply refuses the run); --scope takes calc-survey's scope file for this
# bundle's Steam build, whose tree_version the engine checks each build's against (P3-6; without it a build
# with passives is partial, unchecked-tree-version; another tree version is indeterminate).
# Exit 0 every build has a document, 1 one failed (malformed.xml does), 2 usage, 3 the run cannot start.
# CI (build round-trip) runs it on the synthetic builds; dto-compare diffs the documents' SHA-256:
cargo run --release -p loom-parity-cli -- calc-run <builds>... --bundle <bundle-dir> --out <dir> [--anonymous] [--data-overlay <overlay.json>] [--scope docs/phase-3/calc-scope-poe1.json]
# Compare a calc run with an oracle run per slice field (docs/phase-3/slice-fields.json): complete fields by
# their rule, the ten breakdowns term by term at their printed decimals; partial and not-computed fields
# listed, never passed; register as oracle-compare, a data-version entry only when --overlay-run matches;
# --manifest checks mechanic fixtures' targets. Exit 0, 19, 20, or a failure class (17: an unknown breakdown
# line); 5 when a build is incomplete (nothing complete, or a complete field's breakdown not compared): not a
# pass; 2 usage, 3 an input does not read (docs/phase-3/calc-parity.md):
cargo run --release -p loom-parity-cli -- calc-parity <oracle-run-dir> <calc-run-dir> --slice docs/phase-3/slice-fields.json --out <dir> [--register docs/parity/divergence-register.json] [--overlay-run <calc-run-dir>] [--manifest tools/oracle/fixtures/fixtures.json]

# Frontend (in ui/)
pnpm install --frozen-lockfile
pnpm format:check && pnpm lint && pnpm build
pnpm test              # vitest: UI workflow, axe on every screen, keyboard, error states, contrast
pnpm licenses:check    # JS dependency licenses (OSI allow-list and named exceptions in ui/scripts/check-licenses.mjs; its test is scripts/check-licenses.test.mjs, run by pnpm test)

# Desktop app in dev mode: run `pnpm dev` in ui/, then in another terminal (LOOM_BUNDLE_DIR names a
# bundle folder, else the one chosen in the app; LOOM_DATA_DIR overrides the app's data folder):
cargo run -p loom-tauri
# Outside the shell (`pnpm dev` in a browser) the UI runs on an in-memory fake API with sample data.

# MCP tool contract (Phase 4): a change to the tool list is a reviewed diff of schemas/mcp-tools.v1.json:
LOOM_WRITE_MCP_CONTRACT=1 cargo test -p loom-integrations --test mcp_contract
# Knowledge MCP contract (ADR-018), the same way: schemas/knowledge-mcp-tools.v1.json:
LOOM_WRITE_KNOWLEDGE_CONTRACT=1 cargo test -p loom-knowledge-mcp --test contract
# The knowledge MCP server over stdio (ADR-018): the newest trusted installed bundle of the game (--data-dir, default
# the app's data folder), or a bundle folder served unsigned (--bundle), with the knowledge repo's economy snapshots:
cargo run --release -p loom-knowledge-mcp -- --game poe1 --bundle <bundle-dir> --snapshots <knowledge repo>/plugins/poe1-expert/skills/poe1-economy/snapshots
# The real app under WebDriver (CI e2e job; needs tauri-driver 2.1.0, and WebKitWebDriver on Linux or
# msedgedriver on Windows): build ui/, then the app with the e2e picker, then run the workflow:
cargo build -p loom-tauri --features e2e,tauri/custom-protocol
# (runs on the synthetic tree bundle crates/loom-data/tests/fixtures/bundle-poe1-tree, which make_bundles.py writes)
ui/e2e/run.sh target/debug/loom-tauri                                   # Linux
pwsh ui/e2e/run.ps1 target/debug/loom-tauri.exe <msedgedriver.exe>      # Windows (PowerShell, not Git Bash)

# Release (Phase 5; docs/phase-5/packaging.md, docs/release/signing.md, docs/phase-5/data-bundles.md):
cargo run -p loom-release -- <keygen|trust|trust-add|sign|verify|test-trust|test-sign|pack|feed> ...   # usage: no arguments
cargo run -p loom-release -- pack <bundle-dir> --test-key --out <x.loombundle>   # a pack debug and e2e builds trust
pwsh tools/package/portable.ps1 <loom-tauri.exe> <out-dir> [<version>]           # the PR test zip (not released)
pwsh tools/package/smoke.ps1 <package> <kind> <version>                           # start a package, check its build info
LOOM_CHANNEL=experimental cargo build ...                                         # an experimental build (docs/release/channels.md)
python3 -m unittest discover -s tools/site -p 'test_*.py'                         # the download page builder
# Performance (docs/phase-5/performance.md): wall clock of the core paths, and CI's instruction counts (Linux, valgrind):
cargo run --release -p loom-bench -- wall [--bundle <dir>] [--build <file>] [--runs <n>]
bash tools/bench/count.sh [--update]      # fails on a count 10% over tools/bench/baseline.json
# Fuzzing (docs/phase-5/security.md; Linux, nightly, cargo-fuzz 0.13.2; libFuzzer does not link on Windows MSVC):
bash fuzz/seed.sh && cargo +nightly-2026-11-01 fuzz run <target> -- -max_total_time=600
```

## Code expectations
- Rust follows `.claude/skills/rust-best-practices`. Workspace lints are errors in CI.
- No `unwrap`/`expect` outside tests (ADR-014). Use typed errors with stable codes.
- Use `#[expect(lint, reason = "...")]`, never `#[allow(...)]` (enforced by clippy).
- Every `TODO` links an issue: `// TODO(#42): ...`.
- Tests: descriptive names (`resolve_should_quarantine_unknown_line`), deterministic, no network and no game install. Fixtures from real builds are scrubbed of account names and machine paths (ADR-007).

## Bundled PRs: leave a handoff
**Bundle related work into one PR where possible** (ADR-012 Amendment 1, maintainer 2026-11-25: CI takes a long time, and it runs for every PR). The tasks of one list or the steps of one plan go on one branch, **a commit per step**, each with its evidence. Continue the open PR when there is one that fits; open a new one only when the work is unrelated to it, or it is already merged or in the middle of the maintainer's review. Push when a step (or a few) is done, not after every small change: each push starts CI again.

Sessions are still fresh, and nothing carries over except what is in the repository. A PR may span several sessions, and a session may do several steps. **A push is not finished until the next session can pick up where it left off from the documents alone.** In the same PR, update every document that it made stale:

| Document | Update when |
|---|---|
| `docs/handoff/SUCCESSOR-HANDOFF.md` | Every PR: rewrite **Current state** (what is done, what is in flight, open questions, blockers) and **Next action** (the exact next PR or step). |
| `CLAUDE.md` **Status** | The current phase/spike or its next step changes. |
| `docs/plan/ACTION-PLAN.md` **Next action** / gate status | A gate passes or fails, or the next step changes. Changing the sequence itself needs the maintainer. |
| `dev/active/<task>/` | Every PR in a planned task: run `/dev-docs-update`; tick tasks, record decisions and exact next steps. When the task closes, move its folder to `dev/completed/` (maintainer decision 2026-11-09). |
| `AGENTS.md` | Commands, crate boundaries, layout, or rules change. |
| `README.md` | User-visible status or build steps change. |
| `docs/adr/README.md` | An ADR or amendment is added (with maintainer approval). |

When to update:
1. **Before opening the PR:** commit every update in the table on the PR branch, writing the PR as "open, in review".
2. **Right after `gh pr create`, before any other work:** push a follow-up commit to the same branch that writes the new PR number (`PR #N, open, branch <name>`) into the handoff **Current state** and into every other document that names the PR (`CLAUDE.md` Status, `docs/plan/ACTION-PLAN.md`, `dev/active/<task>/`, where the "Open PR" task is ticked with the number). The PR number does not exist until the PR is opened, and without it the next session cannot find the PR.
3. **On every later push to the PR** (review fixes, rebases): keep the handoff true in the same push.
4. **The merge is recorded by the next session:** first thing, it checks the PR's state (`gh pr view <N>`), and if it merged, its own PR records the squash commit and the CI run in **Current state**.

Write state as facts with dates and links (PR numbers, CI runs, file paths), not as "see conversation". Record anything learned that is hard to rediscover from the code: failed approaches, environment quirks, open decisions waiting on the maintainer.

## Pull requests (ADR-012 evidence rule)
- One coherent body of work, bundled where possible, a commit per step (ADR-012 Amendment 1; "Bundled PRs" above); branch from `dev` and target `dev` (maintainer decision 2026-11-11). `dev` is the permanent integration branch, and the maintainer keeps it open.
  - The maintainer merges approved states of `dev` into `experimental`, which holds the experimental installers. Experimental releases are tagged there.
  - The maintainer merges into `main`, which always holds the stable application. Stable releases are tagged there.
  - Both are protected alike (maintainer decision 2026-11-15; `docs/release/channels.md`).
- Fill in every evidence section of `.github/pull_request_template.md`: **Tests**, **Parity / divergence**, **Coverage touched**, and **Handoff** (which documents above were updated). CI fails a PR with an empty section. Write `None: <reason>` when a section does not apply.
- What CI runs (`docs/release/ci.md`):
  - **A pull request:** Linux only. A PR that changes only Markdown outside the source trees skips the builds.
  - **The label `full-ci`:** adds Windows, the packages, and the e2e. Use it for packaging, platform, or UI shell changes.
  - **The push to `dev` after a merge:** runs everything on Linux and Windows.
  - **macOS:** runs on pushes to `main` and `experimental`, weekly, and by hand.
- All CI checks green. Two checks are required: `ci-ok` (`.github/workflows/ci.yml`) and `PR evidence` (`.github/workflows/pr-evidence.yml`). `PR evidence` re-runs when the description is edited, so fix an empty section by editing the PR, not by pushing. The check logic is `.github/scripts/check-pr-evidence.sh`; test it with `bash .github/scripts/test-check-pr-evidence.sh`. The maintainer reviews and merges; `main` is protected.
- Architectural changes need an ADR or amendment (`docs/adr/README.md`).

## Dependencies
- Licenses must be open source (OSI-approved; maintainer decision 2026-11-13, which widened the permissive-only rule): the allow-lists are `deny.toml` (Rust; the `cargo-deny` CI job checks the whole tree) and `ui/scripts/check-licenses.mjs` (JavaScript; `pnpm licenses:check` in CI). Strong copyleft (GPL, AGPL, LGPL) stays off both lists: ADR-005 keeps GPL-derived code out of the shipped app, so such a dependency needs the maintainer. Anything else outside the lists gets a per-package exception with a reason, only with maintainer approval. A bundled asset (a font) ships with its license text next to it (`ui/public/licenses/`).
- crates.io only; git or other registries need an explicit `deny.toml` entry.
