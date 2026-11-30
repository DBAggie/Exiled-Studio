# The 1.0 data run: 3.30 and PoB v2.69.0 (report)

Last Updated: 2026-11-30

This is item 2 of 1.0 (`docs/plan/ACTION-PLAN.md`, "Version 1.0"): current, complete data in the signed bundle, from a data run on the installed game. The plan and task list are in `dev/active/data-run-3-30/`, the branch is `feat/data-run-3-30` (base `dev`), and the PR is #189.

- **The game:** Steam build **26856720**, PoE1 **3.30.0.1**. Every earlier bundle came from 26530219.
- **The oracle:** PoB **v2.69.0** (`5606cc64`, tree `8ae216ee`), moved from v2.67.2 by the maintainer's decision of 2026-11-28, option (a). The decision record is `docs/parity/oracle-pins.md`.

## The gate

| Gate item | Result | Where |
|---|---|---|
| Extraction of 26856720 | Clean, and twice identical | `docs/spikes/spike-a-extraction.md`, section 22 |
| The bundle | Builds (data schema 6, tree packs 3_25 to 3_29, layout), and `bundle-check` reports no findings | D0, D3 |
| Data-parity against v2.69.0 | **0 uncategorized**, 0 failed rules | `docs/phase-3/data-parity.md`, "Steam build 26856720" |
| Spike B on 3.30 (`resolve-corpus`) | **98.7%** (98% needed), `uncategorized` 0 | `docs/spikes/spike-b-resolution.md`, 6a |
| Tree parity, 3_25 to 3_30 against v2.69.0 | Every record has **0 differences** | `docs/tree/parity.md`, "3.30 and PoB v2.69.0" |
| Oracle determinism (Spike C's standard) | 749 of 750 public fixtures 3/3 on Windows, the one failure being `malformed.xml` as expected. Corpus 3/3 on Windows and Linux, identical | `docs/parity/oracle-pins.md`; `docs/spikes/spike-c-oracle.md`, addendum |
| Public and corpus calc-parity | **0 unexpected**, public and corpus | below |
| `divergence-check` on register format 2 | Passes | `docs/parity/README.md`, "Format 2" |
| `local/p6/checks.sh` and CI's `ci-ok` | Checks pass locally; CI is on PR #189 | the PR |

**Calculation parity**, on the 3.30 bundle with the tree packs, against v2.69.0:
- **Public:** 753 builds. 561 have no difference, 191 have only registered differences, and 1 is an expected failure (`malformed.xml`). 0 are unexpected. 62,283 fields match.
- **Corpus:** 21 builds with no difference; 319 fields match.

At the start of D5b, public had 444 unexpected differences and 467 builds without a difference.

## What changed

**Extraction and data (D0, D2):**
- The vendored schema moved to `3feb69da`, and the extractor reads the passive graph files' wide layout.
- 3.30's stat descriptions are `.csd` files, found by stem.
- 3.30 writes the lines a mod's granted effect gives ("Socketed Gems are Supported by Level # … Support", "Grants Level # …") from client strings. The bundle writes descriptions for them, and a reviewed rule reads PoB's older wording (D2e). That wording is read case-folded too (D5b).
- Timeless jewels' conqueror names come from a table of 3.29's descriptions, because no 3.30 table holds them (`tools/timeless/keystones.json`).

**The tree (D3):**
- GGG's 3.30 export is pinned, and 3_29 joins the packs.
- Older packs read "nearby" lines through a reviewed rule (the maintainer's decision of 2026-11-30), and pack nodes take the 3.30 node's buffs when their lines match.
- **Putrid Seed growth.** The 72 passives a Putrid Seed grows are kept off the graph until a seed grows them, as PoB v2.69.0 does (`docs/tree/tree-packs.md`, "Growing them from a Putrid Seed").

**The calculation (D5b), ported from v2.69.0, each citing its lines:**
- **Rounding:** converted damage stays fractional, conversions are whole percents, crit chance is rounded to a permyriad, and upfront costs are rounded after efficiency.
- A trap's rate is capped by its cooldown.
- A disabled skill reserves nothing.
- EHP clamps life before each hit only when life is missing.
- Minion energy shield uses the game constant.
- Bloodrend's Fleshrend debuff.
- The Tailwind aura.
- `skill_is_spell_totemified`.
- The Life Mastery condition on items that are not unique.

**Modifier lines (ADR-015):**
- **Amendment 5**, accepted by the maintainer on 2026-11-30, applies the reviewed rewordings to custom and config lines. 9 "nearby" item rewordings were added.
- A Putrid Seed's four anointment stats share one text. They are numbered in line order, as the game and PoB number them.

**The register (D5a):**
- **Format 2:** the oracle pin at the top, and a history on each entry.
- 1,115 entries in total: 1,103 accepted (1,094 game truth, 9 PoB bugs) and 12 retired.
- In this run: 182 entries re-baselined, each with the same difference and cause measured again; 11 retired; 6 added (DIV-1259 to DIV-1264, the breakdown's one-decimal print of a Q11 difference).
- Each change is in that entry's `history`.
- The 3.30.0 patch notes change neither game-truth mechanic: the attack rate in whole milliseconds (Q11), and Vaal Summon Skeletons' minion level.

**Fixtures:**
- Three new mechanic fixtures for Putrid Seed growth, made and saved by the pinned PoB.
- `ice-nova-item-increased-critical-damage-witch.xml` is now the game's corrupted dagger implicit at level 14. Before, it was a level 20 line on a magic body armour that no game mod rolls.

## Left for the maintainer (D6)
The full ordered list of the maintainer's steps, these first, is `dev/active/open-items/maintainer-steps.md`.

- **The signed bundle:** build it from the 3.30 extract with the tree packs and layout, then sign it (`docs/release/signing.md`). The evidence bundle here is `local/dr30/r4-3_25`, rebuilt by `sh local/dr30/rebuild.sh <tag>`.
- **`tools/knowledge-mcp/patches.json`:** a row for 26856720 (3.30.0.1), which the maintainer sets.
  - The table's one row maps 26530219 to "3.30.0", while the project's docs call 26530219 the 3.29 build. Please check that row too.
- **The bench baseline** against the larger bundle (CI's `bench` job).
