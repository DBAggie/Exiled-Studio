# Oracle pins

The regression oracle is one tagged Path of Building Community release (ADR-001, "initially v2.67.2"). Every oracle run records the tag (ADR-006). The pin is in `tools/oracle/manifest.json`, and `oracle-verify` checks the acquired runtime against it.

| From | Pin | Commit | Game | Why |
|---|---|---|---|---|
| 2026-11-08 (Spike C) | v2.67.2 | `b32759ab0f31a1c8499a0d420cb0f0633d4fe478` | 3.29, Steam build 26530219 | The first pin (`docs/spikes/spike-c-oracle.md`) |
| 2026-11-28 | v2.69.0 | `5606cc64fa9f15694e69001a52b90aa968d01a86` (tree `8ae216ee43098a5ce2b9f1507e56d0a4ca2682e0`) | 3.30, Steam build 26856720 | 1.0's data run on the installed game (below) |

## The move to v2.69.0 (2026-11-28)
**Decision.** The installed game patched to PoE1 3.30.0.1. Measured against the 3.29 oracle, a bundle from that build would make every 3.30 balance change an unexpected difference. The maintainer weighed three options and chose (a):
- (a) move the oracle to v2.69.0, which supports 3.30;
- (b) ship 1.0 on 3.29 data;
- (c) keep the 3.29 oracle and register each 3.30 change as a patch difference.

Plan: `dev/active/data-run-3-30/`.

**No ADR changes.** ADR-001 names v2.67.2 as the initial pin, and ADR-006 asks that the tag be recorded on every run. Neither fixes the version.

**What stayed the same:**
- The LuaJIT pin (`2460b3ff`, the same commit v2.69.0's own Dockerfile builds).
- The defines (`LUAJIT_SECURITY_PRNG=0`), luautf8 0.1.6, the zlib libraries.
- Adapter protocol 4.

**What changed in the adapter:**
- **Opaque keys.** v2.69.0 adds `output.ReqStrItem`, `ReqDexItem`, and `ReqIntItem`, which hold `sourceSkill`: the whole active skill, its actor, and its socket group's skill lists. Encoded as data, one build's output grew from 29 KB to 1.6 GB. `sourceSkill` joins `sourceGem` in the manifest's `opaque_keys` and is written as `{"$opaque": "sourceSkill"}`, as `sourceGem` already was. It is a reference to a skill, not a value the comparison reads.
- **The shims,** checked against the moved code:
  - `inflate` is still needed. The stub moved from `HeadlessWrapper.lua` to `_SimpleGraphic.def.lua` line 374, still `return ""`. The wrapper loads that file with `dofile`, and the adapter installs its `Inflate` after the wrapper, as before. Jewel data is still read only when a build loads: `DataJewelFileLoader.lua` line 84, now also for the abyss jewel tables (`DataAbyssJewelLookUpTableHelper.lua`).
  - `variant_order` is still needed. `SkillsTab:Load`'s lookup is unchanged; it moved from lines 446-451 to 467-479.
  - `write_guard`: unchanged. The guard refuses every write mode, and the run reports any refusal.

**Determinism, to Spike C's standard.** Public fixtures: 749 of 750 `ok` with 3 identical runs on Windows (the last is the expected import failure), and on both platforms in CI. Corpus: 21 `ok` with 3 identical runs on Windows and on Linux, and 0 differences between them. Recorded in `docs/spikes/spike-c-oracle.md`, "Addendum: the v2.69.0 pin".

**What the move re-baselines:** data-parity against v2.69.0's export, the generated tables, the divergence register (format 2 records the oracle each value is from), and the calculation parity. The plan lists them; the report `docs/release/data-run-3-30.md` records the outcome.
