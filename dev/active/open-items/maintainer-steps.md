Last Updated: 2026-11-30

# Maintainer steps

The steps only the maintainer can do, in the order to do them. Compiled 2026-11-30 from:
- the 1.0 data run's report (`docs/release/data-run-3-30.md`, "Left for the maintainer");
- `maintainer-follow-ups.md` (the full background for each item);
- the UI revamp's follow-ups (`dev/active/ux-improvements/ui-revamp-follow-ups.md`);
- `docs/plan/ACTION-PLAN.md`, "Version 1.0".

Tick a step when it is done, and tell the next agent session; it records the result where the step says. Items an agent can do are not here (they are in `agent-items.md` and `open-items-tasks.md`).

## A. Finish the 1.0 data run (PR #189, D6)
- [ ] A1. **Build and sign the 3.30 bundle.**
  - The bundle: data schema 6, tree packs 3_25 to 3_29, and the layout, from Steam build 26856720.
  - Steps: `docs/release/signing.md`.
  - The local evidence bundle is `local/dr30/r4-3_25`; rebuild it with `sh local/dr30/rebuild.sh <tag>`.
  - Check: `bundle-check` is clean, and the ignored real-bundle tests pass on it.
- [ ] A2. **Update `tools/knowledge-mcp/patches.json`.**
  - Add the row for 26856720: patch 3.30.0.1 and its league.
  - Fix the 26530219 row if it is wrong. It says "3.30.0", but the docs call that build 3.29.
- [ ] A3. **Check CI's `bench` job** against the larger bundle, and re-baseline the bench if its numbers moved.
- [ ] A4. **Review and merge PR #189** into `dev`.
- [ ] A5. **Publish the signed bundle to the data feed.** The application then fetches it at start (`docs/phase-5/data-bundles.md`, "The data feed").

## B. Release checks (Phase 5 gate)
- [ ] B1. **Merge `dev` into `experimental`** for the next experimental release.
- [ ] B2. **Record a `release` run (RV-16).**
  - Run `release.yml` on a tag, or by hand from `main`.
  - Check that it makes no portable zip, and that the download page lists four packages.
  - Record the run in `docs/phase-5/packaging.md`. This is gate 6; the tagged 0.9 runs, 43822600359 and 43866901437, can stand as the record instead if you accept them.
- [ ] B3. **Test a real update from 0.9 (RV-19).** Install 0.9, update it to the new release, and follow `docs/phase-5/updates.md`, "Not tested here".
- [ ] B4. **The keyboard and screen reader pass (RV-18 and B2).** Steps: `docs/phase-5/maintainer-tests.md`.
- [ ] B5. **The tree's pan and zoom on the test laptop (part A5), and RV-09's hover timing.** Steps: `docs/phase-5/maintainer-tests.md`, "D. After the revamp".
  - Budget: no frame over 16.6 ms while panning.
  - Also measure the hover's numbers on the largest build.
- [ ] B6. **Copy the private signing keys offline, twice** (`docs/release/signing.md`, "First keys").

## C. Passive tree gate (`docs/tree/tree-report.md`, "Maintainer-run" 1 to 5)
Run these on A1's signed bundle:
- [ ] C1. Confirm the signed bundle carries the packs.
- [ ] C2. Run `data-parity` for each pack.
- [ ] C3. Run the private corpus on the packs.
- [ ] C4. Check T3's three cluster items (gate 3).
- [ ] C5. Run `TREES="3_25 3_26 3_27 3_28 3_29" tools/tree/parity.sh <signed bundle>`.

## D. Phase 6 gate
- [ ] D1. **Run the private corpus** on the signed bundle and check its fields are `Complete` (`docs/phase-6/phase-6-report.md`). The 3.30 run had 21 corpus builds with 0 differences and 319 fields matching.
- [ ] D2. **When B, C, and D1 pass:** tell the agent to move `dev/active/passive-tree-and-phase-5/` and `dev/active/phase-6-mechanics/` to `dev/completed/`.
- [ ] D3. **Merge into `main`** for the 1.0 release.

## E. Data the bundle still lacks (another extraction, or a check in the game)
Check A1's bundle first; some of these may be in it already.
- [ ] E1. **`IndexableSkillGems`.** The 3.30 extraction has it (287 rows). If the bundle ships it, tell the agent to map "+# to Level of all <gem> Gems". If not, add it to the bundle.
- [ ] E2. **Extract the missing tables:**
  - `VaalSouls` (soul costs);
  - Skitterbots' minion data;
  - the Holy Relic's Nova level requirements;
  - PoB's boss skills table (`Data/BossSkills.lua`'s source data; 54 fields of `holy-flame-totem-hierophant`).
- [ ] E3. **Duskblight's Stalking Pustule level.** Look at the skill's tooltip on Duskblight in the game, or extract its level 1 row.
- [ ] E4. **The 28 Fated uniques without flavour text** (`dev/active/ux-improvements/ux-improvements-notes.md`, "Maintainer tasks").

## F. In-game checks
Each check lets an agent map the line with a `game-truth` register entry. Background: `maintainer-follow-ups.md`, "In-game checks".
- [ ] F1. The 68 lines on the game-truth list (`docs/phase-6/phase-6-report.md`, "The maintainer's game-truth list").
- [ ] F2. Focal Point: "more Damage taken from other Enemies near your Marked Enemy".
- [ ] F3. Mageblood: "Magic Utility Flasks cannot be Used".
- [ ] F4. "Take no Extra Damage from Critical Strikes if you have taken a Critical Strike Recently".
- [ ] F5. "increased Damage taken while Leeching".
- [ ] F6. "#% increased (or reduced) Extra Damage from Critical Strikes per Endurance Charge". Check the Defences panel, or enemy crits, with endurance charges.
- [ ] F7. "#% increased Damage with Hits against Rare monsters".
- [ ] F8. "#% increased Effect of Impales you inflict with Two Handed Weapons on Non-Impaled Enemies".
- [ ] F9. Lightning Trap's crit chance against a shocked enemy.
- [ ] F10. Aggravated bleeding: what an aggravated bleed does to bleeding DPS (both the attack line and the exerted-attack line).
- [ ] F11. The keystones Corrupted Defences, Soul Tether, Quiet Might, and Nature's Presence.
- [ ] F12. Vaal Summon Skeletons' minion level. The game's data says 68 at gem level 20, PoB says 70 (DIV-0111 to DIV-0113, DIV-0174). Your check of 2026-11-26 was inconclusive.
- [ ] F13. Q12 (optional, does not block): where global and skill attack speed enter (`docs/phase-3/attack-hits.md`).

## G. Decisions
- [ ] G1. **Claude in the application, before 1.0** (decided 2026-11-30; plan `dev/active/claude-in-app/`). Still yours:
  - [ ] Accept ADR-017 Amendment 2 (`docs/adr/017-mcp-reference-addon.md`, proposed 2026-11-30), or ask for changes. No code starts before this.
  - [ ] Check that Anthropic's current terms allow a desktop app to run the user's own installed Claude Code (the plan's open question 1), and tell the agent the date and the answer. If not, the Claude Code engine moves to 1.x.
  - [ ] Choose a spending warning (the default) or a hard per-session cap (open question 4), before the mockups.
  - [ ] Approve the panel's mockups (step C2) and the consent wording, when the agent shows them.
  - [ ] Run the eval (step C9): 20 build questions, with your API key and with Claude Code. This costs a little API spend.
- [ ] G2. **RV-15, the pull request test build.** Keep CI's zip with the `portable` marker, or make the test build an installer and remove the marker code (`loom_tauri::release`, `tools/knowledge-mcp`). ADR-018's text was reworded on 2026-11-30 to match Amendment 1: no portable zip ships.
- [ ] G3. **RV-10.** Held by you: specific reasons on "Lines to review" (the nearest current line for an older wording).
- [ ] G4. **RV-25.** Repowise's optional parts: the PR bot's review, runtime evidence uploads, and a line in `AGENTS.md`.
- [ ] G5. **RV-17.** macOS pull request jobs are sometimes not picked up by a runner. Either accept an occasional rerun, or drop macOS from pull request runs.
