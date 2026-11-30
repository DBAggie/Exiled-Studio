Last Updated: 2026-11-28

# Data run on 3.30 and the oracle at PoB v2.69.0 (tasks)

- [x] D0: extraction of 26856720 (schema, wide graphs, `.csd` handlers, reference placeholders, determinism script, cross-check gate met).
- [x] D1: the oracle at v2.69.0 (manifest, opaque `sourceSkill`, shims re-checked, the decision record, determinism on both platforms, the corpus records from a clean tree).
- [x] D2a: data-parity against v2.69.0. Export format 17. The rules moved to 26856720 and v2.69.0. 1 uncategorized left, which D5b closes.
- [x] D2b: `pob_skills.rs`, `pob_minions.rs`.
- [ ] D2b rest:
  - the config options catalogue (`tools/oracle/config-options.ps1`) and `ui/src/data/POB-LICENSE.txt`;
  - the game copies (`pob_items.lua`);
  - `tools/tree/rewordings.json` citations;
  - `skill_stats.py`, `custom_lines.py`, `minion_skill_globals.py`;
  - the item rewordings check.
- [ ] D2c: the XML writer and share codes against v2.69.0's sorted attributes; import fixtures saved by v2.69.0.
- [ ] D2d: Spike B's `resolve-corpus` on the 3.30 bundle (98% or more, `uncategorized` 0).
- [x] D3 part 1: GGG's 3.30.0 export pinned, `tree-layout`, link markup in packs, the app's tree table.
- [x] D3 part 2: the maintainer's decision (2026-11-30): option 1, a reviewed "nearby" rule. `tree-pack`: ranged templates, nodes read whole after rewordings, every accepted rewording applies, the `stats` list. Packs 3_29 to 3_25 under 1% with nothing unreviewed. The Blightcore passives (`Passive::ui_art`, cluster areas). `tools/tree/parity.sh` for every version against v2.69.0 (`docs/tree/tree-packs.md`, "3.30").
- [x] The 1.2 radius check on 3_30: data-parity's `jewel_radii` against v2.69.0, 15 compared, 0 differences (D2a's run).
- [ ] Putrid Seed: grow the Blightcore passives from the socketed jewel (PoB v2.69.0 `PassiveSpec:BuildBlightcoreSubgraph`), with D5b.
- [x] D4: the calc scope for 26856720 and 3_30.
- [ ] D5a: register format 2 with the oracle tag; the re-baseline; game-truth entries checked against the 3.30 notes.
- [ ] D5b: public and corpus calc-parity 0 unexpected. Known ports:
  - minion energy shield (`EnergyShieldRatioOfLife`, the floor, a spectre's table; `CalcPerform.lua` 1204-1210);
  - Bloodrend's Fleshrend debuff.
- [ ] D6: the signed bundle (the maintainer signs); `patches.json`'s row for 26856720; the bench.
- [ ] D7: docs and the report `docs/release/data-run-3-30.md`.
