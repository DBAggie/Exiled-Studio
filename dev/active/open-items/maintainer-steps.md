Last Updated: 2026-12-01

# Maintainer steps

The steps only the maintainer can do, in the order to do them. Compiled 2026-11-30 from:
- the 1.0 data run's report (`docs/release/data-run-3-30.md`, "Left for the maintainer");
- `maintainer-follow-ups.md` (the full background for each item);
- the UI revamp's follow-ups (`dev/active/ux-improvements/ui-revamp-follow-ups.md`);
- `docs/plan/ACTION-PLAN.md`, "Version 1.0".

Tick a step when it is done, and tell the next agent session; it records the result where the step says. Items an agent can do are not here (they are in `agent-items.md` and `open-items-tasks.md`).

**Changed 2026-12-01: 1.0 now includes everything PoB calculates** (`docs/plan/ACTION-PLAN.md`, "Version 1.0", item 5; plan `dev/active/full-coverage/`, months of agent work). Some steps below must run on its final calculation and data, so they wait for its gate. The full table is in the plan, "Sequence with the 1.0 steps".
- **Do any time:** A2, A3, B4, B6, the in-game checks (section F), E3, E4, and the decisions (section G). F's answers before 1.0 go into 1.0.
- **Now (Q10, 2026-12-01):** A1 and A5 as an interim bundle, the current 3.30 bundle, for `experimental` and 0.9 users.
- **Wait for the plan's gate:**
  - H9: the final signing and publishing, after the plan's final data run and re-pin (F18, Q9), which takes in F0b, F11, E1, and E2.
  - B2 and B3: the release run and the update from 0.9, on the 1.0 candidate.
  - C1 to C5, D1, D2, D3.
  - B5: it can run now, but repeat it at the end, since the tree and item screens change.

## A. Finish the 1.0 data run (D6; PR #189 merged as `e0466e94`; A1 and A5 now as the interim bundle, the final one is H9)
- [ ] A1. **Build and sign the 3.30 bundle.**
  - The bundle: the data schema at that time (6 today), every tree pack the final bundle carries (3_25 to 3_30 today, plus full coverage's older packs), and the layout, from the build Q9 settles (Steam build 26856720 today).
  - Steps: `docs/release/signing.md`.
  - The local evidence bundle is `local/dr30/r4-3_25`; rebuild it with `sh local/dr30/rebuild.sh <tag>`.
  - Check: `bundle-check` is clean, and the ignored real-bundle tests pass on it.
- [ ] A2. **Update `tools/knowledge-mcp/patches.json`.**
  - Add the row for 26856720: patch 3.30.0.1 and its league.
  - Fix the 26530219 row if it is wrong. It says "3.30.0", but the docs call that build 3.29.
- [ ] A3. **Check CI's `bench` job** against the larger bundle, and re-baseline the bench if its numbers moved.
- [x] A4. **Review and merge PR #189** into `dev`. Done 2026-11-30 (`e0466e94`).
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
- [ ] C5. Run `TREES="<every pack the signed bundle carries>" tools/tree/parity.sh <signed bundle>`.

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
- [ ] F14. **Full coverage's check list** (F13, 2026-12-01): `tools/coverage/tables/game-checks.tsv`, 761 lines PoB does not calculate, sorted with the 16 that real builds use first. Each row names the unique, mod, or node to look at. These are not required for 1.0; each one answered before 1.0 goes in with its `game-truth` entry. Many overlap F1 to F12.
- [ ] F13. Q12 (optional, does not block): where global and skill attack speed enter (`docs/phase-3/attack-hits.md`).

## G. Decisions
- [ ] G1. **Claude in the application, before 1.0** (decided 2026-11-30; plan `dev/active/claude-in-app/`). Still yours:
  - [x] Accept ADR-017 Amendment 2. Done 2026-11-30, as written.
  - [ ] Check that Anthropic's current terms allow a desktop app to run the user's own installed Claude Code (the plan's open question 1), and tell the agent the date and the answer. If not, the Claude Code engine moves to 1.x.
  - [x] Spending: a warning only. Done 2026-11-30.
  - [x] Approve the panel's mockups (step C2) and the consent wording: approved 2026-11-30.
  - [ ] Run the eval (step C9): 20 build questions, with your API key and with Claude Code. This costs a little API spend.
- [ ] G2. **RV-15, the pull request test build.** Keep CI's zip with the `portable` marker, or make the test build an installer and remove the marker code (`loom_tauri::release`, `tools/knowledge-mcp`). ADR-018's text was reworded on 2026-11-30 to match Amendment 1: no portable zip ships.
- [ ] G3. **RV-10.** Held by you: specific reasons on "Lines to review" (the nearest current line for an older wording).
- [ ] G4. **RV-25.** Repowise's optional parts: the PR bot's review, runtime evidence uploads, and a line in `AGENTS.md`.
- [x] G5. **RV-17.** macOS pull request jobs are sometimes not picked up by a runner. Decided 2026-12-01 with the CI streamlining (`docs/release/ci.md`): macOS leaves pull requests and runs on pushes to `main` and `experimental`, weekly, and by hand.

## H. Full coverage (`dev/active/full-coverage/`, in 1.0 since 2026-12-01)
- [x] H1. **The plan's open questions,** answered 2026-12-01:
  - Q9: freeze on 3.30.0.1 and PoB v2.69.0, then one final data run and re-pin at the end (F18).
  - Q10: an interim bundle now (A1, A5).
  - Q11: legacy variants and PvP out; the hand splits and loot in.
- [ ] H2. **F0b:** accept or decline ADR-005 Amendment 3, drafted 2026-12-01 (`docs/adr/005-build-and-data-compatibility.md`). The game files do not link a unique to its mods, so the amendment makes PoB's unique list an input for uniques only, its lines resolved to stat IDs and checked against the game's unique mods. Without it, F15's unique list waits.
- [ ] H3. **F12:** run the tree-pack fetch for the older versions (`tools/tree/`, pins in `tools/tree/manifest.json`; approved 2026-11-28, Q4).
- [ ] H4. **F11 and section E:** the missing bases and flask bases, and E1 and E2's tables, in the one data run that A1 waits for.
- [ ] H5. **Gate 3, per milestone:** the probe builds through the oracle, at 0 unexpected.
- [ ] H6. **F13:** the in-game check list it issues joins section F.
- [ ] H7. **F15:** approve the mockups for item making, the unique list, the slots, and the new fields.
- [ ] H8. **Review and merge each milestone PR** (M1 to M6, or their parts) into `dev`.
- [ ] H10. **ADR-019, derived configuration** (proposed 2026-12-01, `docs/adr/019-derived-configuration.md`): accept or amend. Its timing, scope, and export follow your answers of 2026-12-01; then its mockups (Configuration page) for approval.
- [ ] H9. **The final bundle:** after F18's data run and re-pin, sign and publish it (A1's steps again), then run B2, B3, C, and D on it.
