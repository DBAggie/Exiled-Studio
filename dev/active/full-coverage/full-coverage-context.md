Last Updated: 2026-12-01

# Full coverage (context)

## Key files
- **Engine tables:** `crates/loom-calc/src/poe1/mapping.rs` (`HIT_ROWS`, `ROWS`, `STATE_ROWS`, `WEAPON_ROWS`, `NO_EFFECT`, `NO_EFFECT_DEPENDS_ON`); `poe1/gems.rs` (`SKILLS` at the `pub const SKILLS` line, `SUPPORTS`, `kind`, `support`; `one_skill` raises `unmodelled-gem` for a gem without a kind); `poe1/hit.rs` and `poe1/dot.rs` (the vetting lists `READ_OWN_STATS`, `READ_PART_FUNCTIONS`, `READ_BASE_FLAGS`, `pob_dot_vetted`); `poe1/conditions.rs`, `poe1/states.rs`, `poe1/stacks.rs` (conditions and multipliers); `poe1/collect.rs` (item, slot, and passive reasons; `input_use` for config); `poe1/flasks.rs`; `ingest.rs` (`unsettled-value`); `poe1/pob_skills.rs` (generated PoB skill table).
- **Application:** `crates/loom-app/src/gems.rs` (`catalog`), `items.rs` (`add`, `fits`), `ui/src/data/pob-config-options.json` (578 options), `ui/src/screens/` (GemPicker, Items, Config, Breakdown, Dashboard).
- **Slice:** `docs/phase-3/slice-fields.json` (124 fields, `not_in_slice`).
- **PoB (read only; the probes of 2026-11-28 used v2.67.2, now at `local/oracle-2.67.2`; F0 and every later step use the current pin, v2.69.0 at `local/oracle/pob`, `docs/parity/oracle-pins.md`):** `local/oracle/pob/src/Data/Gems.lua`, `Data/Skills/*.lua`, `Data/SkillStatMap.lua`, `Data/Uniques/`, `Data/Mod*.lua`, `Data/ModCache.lua`, `Modules/ConfigOptions.lua`, `Modules/CalcSections.lua`, `TreeData/3_29/tree.lua`.
- **Appendix (this folder):** `gems.tsv` (821 gems, what each needs), `stats.tsv` (3,923 stats: class, origin, seen in real builds, sample text, PoB's parse, PoB modifiers and tags, the variables the engine may lack, the skills or nodes), `config.tsv` (366 options: class, PoB's `apply` modifiers, the skills PoB shows it for, the modules reading it), `lines.tsv` (line texts by reason, public and probes only), `other.tsv` (73 reason kinds by run), `outputs.tsv` (536 PoB outputs by section).
- **Probe tools (not committed):** `local/p6/fc-probe/tools/`: `gen_gems.py`, `gen_uniques.py`, `gen_mods.py`, `gen_tree.py`, `gen_config.py` (generators); `analyse_gems.py`, `other_nofull.py`, `gems_final.py`, `analyse_uniques.py`, `stats_all.py`, `stats_classify.py`, `texts_out.py`, `stats_final.py`, `config_final.py`, `other_final.py` (analysis). PoB's parse of the 4,438 sample lines: `local/p6/fc-probe/pob_parse.json` (from the patched copy `local/p6/fc-probe/data/pob_parse_lines.lua`).

## How to rerun the probes
From the repository root, with `S` a scratch folder:
1. `python local/p6/fc-probe/tools/gen_gems.py local/oracle/pob/src local/p6/packs/b-ig $S/probe/gems`, then `calc-run` each of `main`, `other`, `support` into `$S/probe/run-<name>` (`--bundle local/p6/packs/b-ig`). Make `other-nofull` from `other` with `includeInFullDPS="false"` on the second group.
2. `gen_uniques.py local/oracle/pob/src $S/probe/uniques`, `gen_mods.py local/oracle/pob/src local/p6/packs/b-ig $S/probe/mods`, `gen_tree.py local/p6/packs/b-ig $S/probe/tree`, `gen_config.py ui/src/data/pob-config-options.json $S/probe/config`; `calc-run` each `xml` folder with `--scope docs/phase-3/calc-scope-poe1.json`.
3. `analyse_gems.py $S/probe`, `gems_final.py $S/probe <out>`; `stats_all.py $S <stats_all.json>`, `texts_out.py`, PoB's parse (see below), `stats_final.py`; `config_final.py $S/probe <out>`; `other_final.py $S <summary> <lines>`.
4. PoB's parse needs Windows paths for luajit and an output inside the repository: `O=$(cygpath -m $(pwd)/local/oracle)`, `R=$(cygpath -m $(pwd))`, then in `local/oracle/pob/src`: `env -i SystemRoot=$SYSTEMROOT LUA_PATH='./?.lua;../runtime/lua/?.lua;../runtime/lua/?/init.lua' LUA_CPATH=$O/bin/?.dll $O/bin/luajit.exe $R/local/p6/fc-probe/data/pob_parse_lines.lua <in> <out>`.

## Probe settings, and the artifacts they remove
- A level 90 Scion (gems) or Witch (uniques, mods) with the `jewel-witch` fixture's path so jewels sit in a socket. Weapons use Elemental Hit of the Spectrum as the main skill, the rest Fireball; full DPS off.
- Unique text written as PoB's export does: the base resolved for the chosen variant, `Variant:` lines then `Selected Variant:`, `Implicits: 0` when PoB's list has none, `{range:0.5}` on ranged lines, `League:` and `Source:` dropped. Without these the run shows `unread-line`, `no-base`, and `unsettled-value` that real exports do not have.
- A support's reasons are counted after taking off its host skill's own; a gem beside Fireball after taking off Fireball's.
- Corpus line texts are left out of every table (the corpus is private); only counts by hash are kept.

## Decisions and their reasons
- **Probe the game, not only the builds.** The builds show 98 public and 39 corpus unmapped stats; the probes show 3,923. "All stats and gems" needs the game's list.
- **Classify by PoB's own parse.** PoB is the oracle (ADR-001, ADR-006): a line PoB models can be ported and checked; a line it does not model needs game evidence. This also decides which items go to the maintainer.
- **No ADR is contradicted by the plan.** Q1 needs an ADR-005 amendment only if the game files cannot give the unique mods (F0b). Q4 needs none: ADR-005 Amendment 2 already allows older tree versions, through the maintainer-run `tools/tree/`.
- **The plan review (2026-11-28, `plan-reviewer`: ready with changes).** Its changes are in the plan:
  - the allowlist as a ratchet keyed by subject, with checks on the evidence for `NoEffect` rows and probe parity;
  - F0's corrections to W6 and to keying by slot;
  - F13 moved early, Q3 before F2, F9 before F6, F8, and F11's granted skills, F16 before F7;
  - the estimate raised to 500 to 800 steps, in milestones;
  - the 1.x items mapped to steps (S5, S6, RV-12, RV-23).
- **The maintainer's answers (2026-11-28):** the plan, "Decisions", Q1 to Q8.

## ADRs touched
ADR-001 and ADR-006 (game truth, PoB as the oracle, the divergence register), ADR-005 (data sources: Q1), ADR-008 (UI, mockups first), ADR-012 Amendment 1 (bundled PRs), ADR-015 (stat IDs, nothing dropped silently; Amendment 3 rewordings), ADR-016 (core crates stay wasm32).

## Open questions
None left before implementation. Every answer, Q3's option (b) included, is in the plan, "Decisions".

## External references
- PoB v2.69.0 at `local/oracle/pob` since 2026-11-28 (the pinned oracle; v2.67.2, which the first probes used, at `local/oracle-2.67.2`; the checkout at `D:\POE Dev\PathOfBuilding` is never read).
- GGG's tree exports at pinned commits (`tools/tree/manifest.json`), for Q4.
