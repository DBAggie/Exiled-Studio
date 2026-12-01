Last Updated: 2026-11-30

# Data run on 3.30 and the oracle at PoB v2.69.0 (tasks)

- [x] D0: extraction of 26856720 (schema, wide graphs, `.csd` handlers, reference placeholders, determinism script, cross-check gate met).
- [x] D1: the oracle at v2.69.0 (manifest, opaque `sourceSkill`, shims re-checked, the decision record, determinism on both platforms, the corpus records from a clean tree).
- [x] D2a: data-parity against v2.69.0. Export format 17. The rules moved to 26856720 and v2.69.0. 1 uncategorized left, which D5b closes.
- [x] D2b: `pob_skills.rs`, `pob_minions.rs`.
- [x] D2b rest (2026-11-30):
  - the config options catalogue: 578 to 594 options (16 new 3.30 inputs, for D5b), the notice at v2.69.0;
  - the game copies: `pob_items.lua` takes v2.69.0's `new("Item"):Item(raw)`; Lethal Pride is a fifth listed difference (v2.69.0's parser no longer reads "Akoya(...)", so the seed takes the 0.5 default; ours is the game's 13927);
  - `tools/tree/rewordings.json`: the ignite citation checked on v2.69.0;
  - `skill_stats.py`'s conditions on the 153 `skill_no_output` stats: none is named by v2.69.0 (nor v2.67.2); `minion_skill_globals.py`: identical on both exports;
  - `custom_lines.py` over every fixture (802 lines; 242 before): the check now compares a pattern's skill tag; 46 notes, 7 patterns, exit 0 (`docs/phase-3/custom-lines.md`, "The 3.30 data run");
  - the item rewordings check: exit 0; the Spectres pair accepted (v2.69.0 reads both wordings the same) (`docs/phase-6/item-rewordings.md`, "The 3.30 data run").
- [x] D2c: share codes made by v2.69.0 (now reproducible byte for byte: v2.69.0 sorts attributes); its saves round-trip (`pob_xml_fixtures`) and import (`share_code_fixtures`); our writer's attribute order kept (PoB's reader does not depend on it).
- [x] D2d: Spike B's `resolve-corpus` on the 3.30 extract (it finds `.csd` descriptions): gate met, 98.7% (99.7% on 26530219), `uncategorized` 0, 46 unresolved of 68 allowed (`docs/spikes/spike-b-resolution.md`, section 6a).
- [x] D2e (maintainer 2026-11-30: build the templates): the bundle describes 346 granted-effect display stats from `ModGrantsSupportEffectWithLevel` and `ModGrantsEffectWithLevel` in its own included file and fills 1,193 mod levels (`bundle/granted.rs`); `reword::granted_effect` reads the older form (no "Support", or "Skill"), also for ambiguous lines. Public match 58,632 to 58,719, unexpected 444 unchanged; corpus match 85 to 138 (`docs/spikes/spike-b-resolution.md`, 6a).
- [x] cargo-deny: RUSTSEC-2026-0620 (`curve25519-dalek` 4.1.3): `ed25519-dalek` 3.0, `curve25519-dalek` 5.1.
- [x] D3 part 1: GGG's 3.30.0 export pinned, `tree-layout`, link markup in packs, the app's tree table.
- [x] D3 part 2: the maintainer's decision (2026-11-30): option 1, a reviewed "nearby" rule. `tree-pack`: ranged templates, nodes read whole after rewordings, every accepted rewording applies, the `stats` list. Packs 3_29 to 3_25 under 1% with nothing unreviewed. The Blightcore passives (`Passive::ui_art`, cluster areas). `tools/tree/parity.sh` for every version against v2.69.0 (`docs/tree/tree-packs.md`, "3.30").
- [x] The 1.2 radius check on 3_30: data-parity's `jewel_radii` against v2.69.0, 15 compared, 0 differences (D2a's run).
- [x] Putrid Seed: grow the Blightcore passives from the socketed jewel (PoB v2.69.0 `PassiveSpec:BuildBlightcoreSubgraph`), with D5b: `loom_tree::poe1::blight`, `loom_pipeline::seeds`, the parser's numbered families; three PoB-made mechanic fixtures match (`docs/tree/tree-packs.md`, "Growing them from a Putrid Seed").
- [x] D4: the calc scope for 26856720 and 3_30.
- [x] D5a (the register, 2026-11-30): format 2 (the oracle pin; each entry's history), `divergence-check` reads 1 and 2 (`docs/parity/README.md`, "Format 2"). 170 entries rebaselined (168 Q11, 2 PoB full-DPS; the same sign and size), 11 retired (`TotalDPS` breakdown totals now equal). 39 left in place: 34 fields partial, 5 breakdowns absent, from lines 3.30 words differently (custom "Nearby" lines, the timeless jewels; the maintainer's question). Game-truth entries against the 3.30.0 notes: both mechanics (Q11, Vaal Summon Skeletons' minion level) unchanged; every entry kept (`docs/parity/README.md`, "Format 2").
- [x] D5b: public and corpus calc-parity 0 unexpected. Done (2026-11-30), PoB v2.69.0 ported, each citing its lines:
  - converted damage fractional until its final type (`calcDamage` `convDst`);
  - each conversion destination a whole percent, the kept share from their sum;
  - crit chance rounded to a permyriad;
  - upfront costs rounded to a whole number after efficiency;
  - not ported (no slice field): the area of effect's client integer stages.
  Result with the register re-baselined: public unexpected differences 444 to 34; builds without a difference 467 to 520; corpus 0. Left:
  - [x] the timeless jewels' lines (maintainer 2026-11-30: a table from 3.29): `tools/timeless/keystones.json`, `bundle/timeless.rs`; builds without a difference 520 to 532;
  - [x] custom "Nearby" lines: ADR-015 Amendment 5 accepted 2026-11-30 ("I accept any rewording that was necessary"), applied to custom and config lines; 9 "nearby" pairs plus 3 accepted over PoB's differing parse (`pob_differs`); a pattern for "#% more Maximum Physical Attack Damage" (3.30's Viscera stats);
  - [x] more v2.69.0 ports: a trap's throwing rate capped by its cooldown (always rounded up to a tick); a disabled skill (Tempest Shield without a shield) reserves nothing; EHP's per-hit clamp only with missing life; "You and Allies within 6 metres have Tailwind" grants Tailwind (a tree pack reads Gathering Winds' line so); `skill_is_spell_totemified` in `skill_no_output`;
  - [x] the register: 4 + 8 more entries rebaselined, 6 breakdown entries added (DIV-1259 to DIV-1264, the Q11 difference printed to one decimal);
  - [x] tree packs read a node whole with the 3.30 node's buffs when its stats and buffs print as its lines (`docs/tree/tree-packs.md`, "Buffs"); the engine reads a pack node's buffs;
  - [x] the Life Mastery condition: on an item that is not unique, a unique mod counts only as the base's implicit (3.30's Viscera mods carry `base_maximum_life` untagged); corpus complete fields 138 to 319;
  - Result: public and corpus **0 unexpected differences**; 557 builds without a difference.
  - [x] the critical-damage fixture: `ice-nova-item-increased-critical-damage-witch.xml` had "Socketed Gems are supported by Level 20 Increased Critical Damage" on a magic Plate Vest, a line no game mod rolls. It is now the game's corrupted dagger implicit at level 14 (`SupportedByCriticalMultiplierCorrupted`), re-run on the oracle: 87 targets match. The granted-effect rewording now case-folds its current form (PoB writes "supported by"; `docs/spikes/spike-b-resolution.md`, D2e).
  - [x] minion energy shield: `floor(floor(table x life) x energyShield x EnergyShieldRatioOfLife / 100)`, a spectre on its monster table (v2.69.0 `CalcPerform.lua` 1204 to 1211);
  - [x] Bloodrend's Fleshrend debuff: the enemy's `DamageTakenOverTime` INC per stack, at most 3 (`fleshrendStacks`), read by damage over time; data-parity 0 uncategorized;
  - [x] Putrid Seed growth (PoB v2.69.0 `PassiveSpec:BuildBlightcoreSubgraph`): three mechanic fixtures, 231 fields matching.
- [ ] D6: the signed bundle (the maintainer signs); `patches.json`'s row for 26856720; the bench. Signing is deferred to the full-coverage gate (maintainer 2026-12-01; `dev/active/open-items/maintainer-steps.md`, A1 and H); the row and the bench can be done any time.
- [x] D7: docs and the report `docs/release/data-run-3-30.md` (2026-11-30); `AGENTS.md`, `CLAUDE.md`, the handoff, and `tools/oracle/data/README.md` name v2.69.0 and 26856720. The report lists what D6 leaves for the maintainer.
