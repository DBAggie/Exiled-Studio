Last Updated: 2026-11-28

# Data run on 3.30 and the oracle at PoB v2.69.0 (plan)

## Summary
This is 1.0's item 2 (`docs/plan/ACTION-PLAN.md`, "Version 1.0": current, complete data in the signed bundle, from a data run on the installed game's build).

The installed game is Steam build **26856720**, PoE1 **3.30.0.1**. Every earlier bundle came from 26530219 (3.29).

**Maintainer decision (2026-11-28, option a):** move the oracle from PoB v2.67.2 (3.29) to **v2.69.0** (`5606cc64fa9f15694e69001a52b90aa968d01a86`, tree `8ae216ee`, released 2026-11-24). 1.0 then ships on the league players are in, and PoB stays a true oracle for 3.30. The rejected options:
- (b) ship 1.0 on 3.29 data;
- (c) 3.30 data checked against the 3.29 oracle, with patch deltas registered.

ADR-001 pins v2.67.2 "initially" and ADR-006 asks that the tag be recorded on every run, so no amendment is needed. The decision is recorded in `docs/parity/oracle-pins.md` (D1), and ACTION-PLAN's 1.0 item 2 points to it.

**Branch and PRs.** Branch `feat/data-run-3-30` from `dev` at `4b088d54` (#188 merged), a commit per step (ADR-012 Amendment 1); PR #189. D0 and D1 go first as their own PR, so the riskiest question, whether the oracle still works, is answered early. D2 onward continue on a second PR from `dev` once the first merges.

## Current state (2026-11-28)
- **Extraction of 26856720:** a clean run needed two changes.
  - The vendored schema, moved to `3feb69da`.
  - The passive graph files' wide layout, which PoE1 uses from 3.30 (`tools/extractor/src/psg.rs`).
- **The bundle:** a 3.30 bundle builds (`local/dr30/b-330`) and `bundle-check` reports no findings.
- **The stat description files:** 3.30 moved them to `.csd`. The engine finds them by stem; `tools/parity-cli/src/lookup.rs` names `.txt` files.
- **The calc scope:** `docs/phase-3/calc-scope-poe1.json` is pinned to 26530219 and tree 3_29.
- **PoB v2.67.2 to v2.69.0:** 203 commits.
  - In `Modules`: the calculation files change about 2,000 lines, `ModParser` 370, `ConfigOptions` 70.
  - `HeadlessWrapper.lua` changes 192 lines, `Build.lua` 1,131, `PassiveSpec.lua` 484, `PassiveTree.lua` 111, and `runtime/lua/xml.lua` now sorts attributes.
  - `spec/TestBuilds` is unchanged.
  - The LuaJIT pin is the same (`2460b3ff`).
- **The oracle runtime:** v2.69.0 is acquired at `local/oracle-269` and passes `oracle-verify`. `tools/oracle/manifest.json` names it (uncommitted). The v2.67.2 runtime stays at `local/oracle` for comparison.

## Rules for this work
- **Citations.** Old `v2.67.2:` citations in code and docs stay as history. Every port that is new or changed in this work cites `v2.69.0:` file and line.
- **The agent's PoB reference.** Read `local/oracle-269/pob` (v2.69.0) from D1 on; read `local/oracle/pob` (v2.67.2) only to compare.
- **The register stays honest.** A gap in our code is never registered as a divergence. It stays a non-`Complete` field with a reason naming the PoB commit.

## Steps
| Step | Work | Acceptance | Effort |
|---|---|---|---|
| D0 | **Extractor:** the schema, the wide graph layout, `.csd` names in parity-cli's lookups, the install check's row sizes recorded (`docs/spikes/spike-a-extraction.md`) | Clean extraction of 26856720, twice identical; extractor and parity-cli tests pass | S |
| D1 | **Oracle pin**, to Spike C's own standard. The pin itself: `manifest.json`, the LuaJIT assert in `tools/parity-cli/src/oracle.rs`, `ui/src/data/POB-LICENSE.txt`'s tag. Each shim re-checked against the moved code: `inflate` (`HeadlessWrapper.lua` and `_SimpleGraphic.def.lua`), `variant_order` (`SkillsTab.lua` about line 470; re-count the 37 gem IDs, retire the shim and raise the adapter protocol if upstream fixed it), `write_guard` (new `io.open` uses). Then the runs, the decision record `docs/parity/oracle-pins.md` with a Spike C addendum, and the agent memory updated | Public fixtures and the corpus, 3 runs on Windows here and 3 on Linux in CI, identical within and across OSes; fresh `docs/spikes/spike-c/corpus-{windows,linux}-report.json` | M |
| D2a | **PoB's data export** on v2.69.0 (`pob_data.lua`), recording which game build PoB's data came from. Then `data-parity` of the 3.30 bundle against it: every rule in `data-parity-rules-poe1.json` re-read (67 cite v2.67.2), and differences that come from PoB's data build marked `data-version` | `uncategorized` 0; tables `gem_effects`, `jewel_radii`, `flavour`, `affixes`, `cluster` included | M |
| D2b | **Generated tables**, committed on their own with calc-parity measured right after: `pob_skills.rs` (`pob-skills`), `pob_minions` (`pob-minions`), `ui/src/data/pob-config-options.json` (`config-options.ps1`), `tools/tree/rewordings.json`, `tools/oracle/sweep/skill_stats.py`, `tools/oracle/data/custom_lines.py`, `minion_skill_globals.py`, the game copies (`pob_items.lua`, `docs/ui/b2-data/game-copies/pob-oracle/`), and the item rewordings check | Each generator's output regenerated and its tests pass | M |
| D2c | **PoB's file format:** the XML writer (`loom-serialization`'s `pob_xml/write.rs` against v2.69.0's sorted attributes), share codes, and import fixtures saved by v2.69.0 | Round trip and share-code tests pass on v2.69.0 saves | S |
| D2d | **Spike B on the `.csd` descriptions:** `resolve-corpus` on the 3.30 bundle | At least 98% resolved, `uncategorized` 0 (ADR-015) | S |
| D3 | **The tree**, before D4 and D5. GGG's 3.30 export pinned (`tools/tree/manifest.json`); `tree-layout` and sprites; 3_29 joins 3_25 to 3_28 as a pack; `tools/tree/parity.sh` for every version against v2.69.0, 3_29 included (`PassiveSpec` and `PassiveTree` changed); the 1.2 radius factor checked; the app's latest-tree default and the league setting's legacy markers moved to 3_30 | Tree parity records match; no `tree-version` reason for 3_25 to 3_30 builds | M |
| D4 | **The calc scope** for 26856720 and 3_30, with its evidence from D2a and D3 | `calc-run` accepts the new bundle | S |
| D5a | **Register re-baseline.** Register format 2 records the oracle tag at the top or per entry. For each of the 1,109 entries: retired when the difference is gone; `oracle_value` re-baselined only when the cause is a data or oracle move and the evidence still holds. Game-truth entries measured in 3.29 (Q11, DIV-0026 onward) are checked against the 3.30 patch notes before they are kept | `divergence-check` passes on format 2; every change listed in the report | L |
| D5b | **Calculation parity:** `calc-run` public and corpus on the 3.30 bundle against v2.69.0. Each unexpected difference is ported from PoB's change (a commit per mechanic, largest first, citing v2.69.0) or registered with evidence | Public and corpus 0 unexpected | XL |
| D6 | **The signed bundle**: data schema 6, tree packs, layout. Built here and signed by the maintainer (`docs/release/signing.md`); the new build's row added to `tools/knowledge-mcp/patches.json`; the bench baseline checked against the larger bundle | `bundle-check` clean; ignored real-bundle tests pass on it | S, plus the maintainer |
| D7 | **Docs:** the pin and build where they are current (CLAUDE.md, `AGENTS.md`, handoff, `tools/oracle/data/README.md`), the report `docs/release/data-run-3-30.md` | Docs name v2.69.0 and 26856720 as current | S |

## Gate
- Extraction, bundle, data-parity (`uncategorized` 0), resolve-corpus (98% or more), and tree parity, all on 26856720 against v2.69.0.
- The oracle's determinism to Spike C's standard (D1).
- Public and corpus calc-parity: 0 unexpected; `divergence-check` passes.
- The checks `local/p6/checks.sh` runs: `cargo fmt --all -- --check`; `cargo clippy --all-targets --all-features --locked -- -D warnings`; `cargo test --workspace --locked`; the wasm32 build of the core crates. Then CI's `ci-ok`, with the oracle jobs on the new pin (label `oracle-full`).

## Fallback
- A mechanic not ported by the cut-off stays a non-`Complete` field, with a reason naming the PoB commit that changed it. It is never registered.
- **Trigger:** when D5b has more than 20 mechanics open after its first full pass, or on 2026-12-12, whichever comes first, the maintainer decides whether 1.0 waits or ships with those reasons.

## Risks
- **The adapter breaks on v2.69.0's startup changes.** Mitigation: D1 first, with the shims re-checked.
- **PoB's data build.** PoB's 3.30 data may come from 3.30.0 rather than 3.30.0.1. Mitigation: D2a records the build; those differences are `data-version`.
- **The register re-baseline hides a real regression.** Mitigation: every re-baselined value lists its cause and evidence in the report.
- **The size of D5b.** Mitigation: triage by PoB commit; the fallback trigger.
- **CI.** The new manifest hash misses the oracle cache once on every leg, and the larger bundle may move the bench baseline.
