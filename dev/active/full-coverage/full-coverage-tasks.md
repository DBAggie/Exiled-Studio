Last Updated: 2026-12-01

# Full coverage (tasks)

Part of 1.0 since 2026-12-01 (`docs/plan/ACTION-PLAN.md`, "Version 1.0", item 5): everything PoB calculates. Branch `feat/full-coverage` from `dev`, PR #191 (M1).

## Investigation (done 2026-11-28)
- [x] Probe every gem (main, beside a main skill, supports), unique, mod, passive and mastery, and config option through the engine at `8da2177e`.
- [x] Classify every unmapped stat by PoB's own parse (W1 to W8), every gem (G1 to G5, S1 to S3), every config option (C1 to C3), and the other reasons.
- [x] Compare PoB's calculation screen with the slice (536 outputs missing).
- [x] Write the plan, context, and appendix tables.
- [x] Plan review (`plan-reviewer`, 2026-11-28: ready with changes); its changes applied to the plan.
- [x] The maintainer's answers to Q1, Q2, Q4 to Q8 (2026-11-28; plan, "Decisions").

## Before implementation
- [x] ~~1.0 first (Q6).~~ Replaced 2026-12-01: this plan is in 1.0, ahead of the launch. PR #188 and the data run (#189) are merged.
- [x] The maintainer answers Q3 (2026-11-28: option (b), the sidebar first, then the Calcs sections one at a time).
- [x] The maintainer's word to start before the Phase 5 and 6 gates (2026-12-01); recorded in ACTION-PLAN, "Version 1.0", item 5.
- [x] Plan review of the 1.0 rescoping (`plan-reviewer`, 2026-12-01: ready with changes; all applied: gates 7 to 9, the Fallback's 1.0 rule, three risks, the maintainer's section H, the appendix git-ignored, D6 deferred).
- [x] The maintainer answers Q9 to Q11 (2026-12-01: freeze and re-pin at the end, F18; an interim bundle now; legacy variants and PvP out, the hand splits and loot in).

## M1: the tool and the lists (one PR from `dev`)
- [x] F0 (2026-12-01): `tools/coverage/` (`run.sh`, `coverage.py`, README), tables in `tools/coverage/tables/`, allowlist `tools/coverage/allowed.tsv` (15,734 entries). Two runs identical. Corrected tables:
  - PoB's own unique lines, multi-line descriptions joined;
  - "parses to an empty list" classed apart from "unparsed";
  - stats keyed by slot;
  - legacy variants dropped;
  - the subtraction checked by subject;
  - corpus data reduced to counts.

  The allowlist frozen.
- [x] F0b (2026-12-01): the game files do not give a unique's mods. The 3.30.0.1 extraction has `Mods` (16,745 unique-generation mods), `Words`, and `UniqueStashLayout` (name to art and stash tab), but no table links a unique to its base or mods; of 168 extracted files only `Mods` names a unique mod. ADR-005 Amendment 3 is drafted (proposed): PoB's `Data/Uniques` as an input for the unique list only, lines resolved to stat IDs, checked by a `data-parity` table. It waits for the maintainer (maintainer-steps H2).
- [x] F13 (2026-12-01): the check list is `tools/coverage/tables/game-checks.tsv`, written by the tool: 761 stats PoB does not calculate (W6 553, W7 208), 4,025 rows by stat and subject (the unique, mod, or node to look at), the 16 stats real builds use first. Each row's follow-up ID is `GC:<stat>`, which the allowlist names. It is in `maintainer-follow-ups.md`, "In-game checks", and maintainer-steps F14. Q2's `NoEffect` triage of a W6 line is made when its step maps it, with the stat description as evidence (F2).
- [x] F14a (2026-12-01): `tools/coverage/tables/outputs.tsv`, written by the tool from PoB's `BuildDisplayStats.lua` and `CalcSections.lua`: the sidebar (player and minion), then the Calcs sections in Q3's order, each output with its kind (output, main hand, off hand, minion, or a modifier's sum), the modifiers PoB's row names, its slice field, and its state. 818 rows: 151 in the slice, 8 PvP out, 606 distinct outputs to add (loot and the hand splits included, Q11). Each stat's `feeds PoB outputs` column comes from those rows; a W1 stat that feeds one is now a row: W1 104 to 27, W2 943, W3 831.

## M2: states and rows
- [ ] F1 (paused 2026-12-01 at G1 39; the rest are ports with designs of their own, listed below): G1, kinds for the 391 non-main gems (`gem_effects` checks kind). Branch `feat/full-coverage-m2`, PR #193.
  - [x] Batch 1 (2026-12-01): 328 granted effects PoB gives no `GlobalEffect` mod, as `Kind::Inert` (`docs/phase-6/gems.md`, "Full coverage F1").
    - G1 391 to 70, G2 138 to 47, active gems with nothing left 108 to 157.
    - The allowlist went from 15,734 to 15,321 entries.
    - Data-parity is at 0 uncategorized; public and corpus calc-parity at 0 unexpected, with public `Complete` unchanged (63,393).
  - [x] Batch 2 (2026-12-01): the 10 golem variants, each a `Buff` setting its golem condition (their minions checked as the golems' are); G1 70 to 60, G2 47 to 37; 0 unexpected; allowlist 15,321 to 15,301.
  - [x] Batch 3 (2026-12-01): rage from a gem's buff. Chain Hook, Chain Hook of Trarthus, and Cleave of Rage set `CanGainRage` (a `Stack(Rage, CanGain)` flag row), so the config's rage applies as in PoB. Mechanic fixture `rage-from-chain-hook-smite-templar.xml` (average damage equal to PoB's; its Q11 entries DIV-1265 to DIV-1270). G1 60 to 57; 0 unexpected.
  - [x] Batch 4 (2026-12-01): movement speed from Bladestorm (with the config's sandstorm), its variant, Flicker Strike of Power, and Smoke Mine; `NoSlice` for Brand Recall, Shattering Steel of Ammunition, Snipe, Temporal Rift, and Vaal Reap. Fixture `movement-speed-from-smoke-mine-smite-templar.xml` (movement speed equal to PoB's; Q11 entries DIV-1271 to DIV-1276). G1 57 to 48; 0 unexpected.
  - [x] Batch 5 (2026-12-01): Ambush's melee crit buff on you; Spirit Offering's crit buff on minions (as Flesh Offering). Fixture `crit-from-ambush-smite-templar.xml` (crit chance, crit multiplier, and average damage equal to PoB's; Q11 entries DIV-1277 to DIV-1282). G1 48 to 46; 0 unexpected.
  - [x] Batch 6 (2026-12-01): the links (Arcane, Destructive, Flame, Protective, Soul Link) as `EffectType::Link`: nothing on you, as in PoB; with `linkedToMinion` (now a read input) a `link-to-minion` reason. Test `hit.rs::a_link_should_do_nothing_on_you_and_be_a_reason_when_linked_to_a_minion`. G1 46 to 41; 0 unexpected. Vampiric Link waits (its buff on you: no life leech, leech rate).
  - [x] Batch 7 (2026-12-01): exposure debuffs: Pyroclast Mine (as its variant) and Hydrosphere (cold and lightning exposure). Fixture `exposure-from-hydrosphere-smite-templar.xml` (average damage equal to PoB's; Q11 entries DIV-1283 to DIV-1288). G1 41 to 39; 0 unexpected. Icicle and Stormblast Mine go to F7: PoB scales their auras by the active mine count (`effectStackVar` `ActiveMineCount`) up to a limit.
  - [x] Base mods reach the buff loop (2026-12-01, `gems.rs` `add_rows`: `("", 1)` when `pob_skill::skill(id)` has a tagged base mod). Test `hit.rs::a_base_mod_should_reach_the_buff_and_raise_its_reason`.
  - [x] Renamed gaps approved by the maintainer (2026-12-01): Siphoning Trap of Pressure (`Inert`, its `guaranteed-chill` reason) and Vaal Arc (its `lucky-hits` reason). Their three allowlist entries carry the approval tag. G1 39 to 37.
  - [ ] Then the links (5), the mine auras and Vaal impurities (8), the rage-condition skills (4), the one-off buffs (about 20), and the 13 held back.
    - The 13: Cold Snap, Vaal Cold Snap, Glacial Hammer, Vaal Glacial Hammer, Shock Nova, Crackling Lance of Disintegration, Lightning Tendrils of Eccentricity, Wintertide Brand, and Siphoning Trap of Pressure (their chill or shock); Snipe's support part, Dark Ritual and its variant, and Intuitive Link's support part (they trigger skills).
- [x] F2 (2026-12-01): `NoEffect` rows (`mapping::NO_EFFECT`, `docs/phase-6/stat-mop-up.md`, "Full coverage F2").
  - All 27 W1 stats: requirements, weapon and melee range, stun, knockback, brand range, trap duration, brine charges, flask charges.
  - 15 of the 36 W9 stats: item-crafting flags, the tree-allocation flag, the ally-only aura rule.
  - The other 21 W9 stats are not `NoEffect`:
    - headers whose effect is the next line ("While your Passive Skill Tree connects...", "Every 10 seconds:"). The coverage tool keeps only the header when two matched lines run together; for a header PoB parses to nothing, it should class the next line. That is a tool fix (F0 follow-up).
    - lines whose effect PoB ignores (Warlord's Mark on hit, shield bonuses to minions, triggered skills): game checks.
- [ ] F3: C1, W3's states, the dual-wield block condition.
  - [x] Batch 1 (2026-12-01): 77 C1 check inputs settled in `conditions::CHECKS`. Each one's PoB `apply` sets only plain `Condition:` flags (tags at most `Combat` or `Effective`), which only parsed lines and skill data read, and which no engine row reads yet. The inputs count as read; no value moves. W3 to W2 for 82 stats whose condition now exists.
    - Left for later: 7 with a skill-name or flask gate; 7 setting the enemy's condition; 1 on by default; 4 that also set `UsedSkillRecently` (`NAMED_ONLY`'s); `conditionBleeding` (`NO_EFFECT_DEPENDS_ON_INPUTS`).
  - [x] Batch 2 (2026-12-01): 21 C1 count inputs that only set `Multiplier:<name>` BASE to the count, now `stacks::NAMED_COUNTS` with the new `StackKind::Named(name)`. A row per stack of it takes the count; a value that is not a number is a reason. No row reads them yet, so no value moves. Left: counts with a cap or offset (`m_min(val, 10)`, `val - 1`), skill-gated, mixed condition and multiplier, and the enemy's.
  - [x] Performance (2026-12-01): each query context copied the settled states. With F3's conditions that took a quarter of the calculation. `QueryContext` and the actor's states now share one `Rc` map. Public calc-run 3.3 to 1.9 s (2.65 s before F3), documents byte-identical.
  - [x] Batch 3 (2026-12-01): the map shrines.
    - 22 of PoB's 24 shrine options are `buffs::SHRINES`, each through `constant_buff` at effect 1, their effect stats in `SHRINE_DEPENDS_ON`. A lesser shrine applies only without its greater one (`CalcPerform.lua` 138 to 260, `CalcSetup.lua` 102 to 127).
    - Toads and Bats stay `unmodelled-config`.
    - The crit chance `Override` is now read (`hit::crit_chance`, `CalcOffence.lua` 3109 to 3130): 100 is final, another value is the base.
    - Fixtures `shrines-defence-smite-templar.xml` and `shrines-offence-smite-templar.xml`, equal to PoB (Q11 entries registered). Public 759 builds, 0 unexpected.
  - [x] Batch 4 (2026-12-02): 12 checks whose conditions the main skill also sets (skills used recently, channelling, totems, traps) in `conditions::CHECKS`, or-ed with `MainSkillRecently` (`CalcPerform.lua` 359 to 400); the channelling and skills-used counts or-ed in. No row reads them yet; no value moves. Public and corpus 0 unexpected; allowlist 14,993 to 14,981.
  - [x] Batch 5 (2026-12-02): Chaotic Might (`buffs::CHAOTIC_MIGHT_INPUT`) and Rampage (`stacks::RAMPAGE_INPUT`), each with a fixture equal to PoB (DIV-1301 to DIV-1311). Blind on you and Wild Savagery held (`docs/phase-6/stat-mop-up.md`, "batch 5").
  - [x] Batch 6 (2026-12-02): Chill and Freeze on you (`poe1::ailments_on_you`), reasons while the build has a `NoEffect` stat PoB reads for them (`Ingest::has_no_effect_stat`, new). Shock on you held: PoB applies none from the config; an in-game check is on the maintainer's follow-ups. Fixtures equal to PoB (DIV-1312 to DIV-1322).
  - [x] Batch 7 (2026-12-02): the parser-or-data options left by batches 1 and 2: 8 enemy checks, 6 hit-by-kind checks with `BeenHitRecently`, 5 list options with PoB's defaults (`conditions::LISTS`), 7 counts that also set a condition (`COUNTS_SETTING`), 6 capped or offset counts (`stacks::CAPPED_COUNTS`). No value moves. Left: skill- and flask-gated checks, Barkskin, Goreblossom, Spectral Wolf, the default-1 counts, Fleshrend, the enemy's multipliers, `targetBrandedEnemy`. Allowlist 14,975 to 14,943.
  - [x] Batch 8 (2026-12-02): Burning (and Ignited), Scorched, Brittle, Sapped, Poisoned with poisons on you, Unbroken Ward and a tincture (unsettled with an active flask or tincture), the enemy stunned. No value moves; the allowlist 14,943 to 14,934.
  - [x] Batch 9 (2026-12-02): the armour calculation mode (a list option; its rows' stats unmapped) and the warcry mode (Average the engine's way; Max Hit a reason with a warcry, `buffs::warcry_mode`). Pact mode waits for the pacts (F7). No value moves; the allowlist 14,934 to 14,932.
  - [x] Batch 10 (2026-12-02): seven skill counts on you as named multipliers (valour, Snipe stages, curse overlaps, pact minion life, hex doom, Vaal skills in 8 seconds, Voltaxic Burst's casts). The two minion counts (OVERRIDE over PoB's own count) and the enemy's impales, bleeds, and poisons (PoB's ailment code) held. No value moves.
  - [x] Batch 11 (2026-12-02): the impales on the enemy (the configured count capped at the character's and the skill's maximums, as PoB); fixture `smite-impales-on-enemy-templar.xml`, Q11 DIV-1323 to DIV-1328.
  - [x] Batch 12 (2026-12-02): the bleeds on the enemy (the enemy bleeding, the bleed's stacks above 0, as PoB) and the poisons on the enemy (handled: its only read effect, the enemy poisoned, was settled); fixture `smite-bleeds-on-enemy-templar.xml`, Q11 DIV-1329 to DIV-1333.
  - [x] Batch 13 (2026-12-02): four counts on the enemy as `Enemy:` named multipliers (curse expired, curse duration expired, seconds frozen by you, Rupture's stacks). No value moves.
  - [x] Batch 14 (2026-12-02): the checks PoB gives named skills (Barkskin, Bladestorm in a Bloodstorm, Bloodsoaked Banner's and Corrupting Cry's stages, cast on Frostbolt twice) as reasons only with their skill or support; Fanaticism and Wild Savagery named only. No value moves.
  - [x] Batch 15 (2026-12-03): Sacrificial Zeal's added spell physical damage from the mana cost, with a mechanic fixture matching PoB.
  - [x] Batch 16 (2026-12-03): the gem flasks' checks named only; Spectral Wolf, Fleshrend, and Goreblossom as skill checks; targeting the branded enemy applied, with a mechanic fixture matching PoB.
  - [x] Batch 17 (2026-12-03): Blood Shrine of Bats (Enfeeble at level 1 and a curse slot) and of Toads (a skill check); Enfeeble's damage on the enemy's hit modelled (it was dropped before), four mechanic fixtures matching PoB.
  - [x] Batch 18 (2026-12-03): Bleeding on you (a reason only with "You are Chilled while you are Bleeding"); the enemy Excommunicated and affected by Hallowing Flame named only. No value moves.
  - [x] Batch 19 (2026-12-03): the counted-once checks in the full DPS (Absolution, Dominating Blow, Holy Strike); the non-Vaal and permanent minion counts named only. Four full DPS fixtures matching PoB.
  - [x] Batch 20 (2026-12-03): the enemy on shocked ground (shocked, only a guaranteed shock's effect; a reason with Vaal Lightning Trap or Shock Ground) and chilled by your hits (chilled, only a guaranteed chill's effect). Three fixtures matching PoB.
  - [x] Batch 21 (2026-12-03): the non-poisoned check caps the poisons at one hit's; the single bleed check named only. Three poison fixtures matching PoB.
  - [x] Approved by the maintainer and done (2026-12-03): PoB's base export skips the Battle Royale bases (`Export/Scripts/bases.lua` 343, `Royale` in the ID); Driftwood Wand's Royale twin makes the wand probe's base `ambiguous-base`, which leaves the dual-wield block condition unsettled. The fix (filter `!b.id.contains("Royale")` in `CalcData for Bundle::item_base`, with a test) changes no public or corpus build, removes 336 probe reasons, and shows 44 the wand gems' probes never reached (the Kinetic skills', Power Siphon's, Vaal Power Siphon's, and Somatic Shell's own stats, F7): new allowlist entries need the maintainer's `approved` tag. Applied: the 44 entries carry "maintainer, 2026-12-03 (Battle Royale bases)"; the probe 14,887 to 14,595 reasons; one corpus build's block chance 0 to 20, now PoB's (its item and condition reasons gone); public documents byte-identical; 0 unexpected.
  - [ ] Next: the other C1 inputs PoB's calc modules read (about 30: ailments on you and the enemy, ground effects, the counted-once minion skills, flask- and tincture-set conditions, the modes), the counts with caps, then the 7 enemy conditions.
- [x] F16: the per-calculation cache and the full DPS pass (RV-23).
  - [x] Step 1 (2026-12-03): the nested calculations pick their skill by `CalcOptions::skill` on the build itself (no copy); the minion takes the settled conditions; the bundle's index by stat for the body armour's life check. Largest fixture 54.6 to 25.5 ms, every document byte-identical (`docs/phase-5/performance.md`, "The full DPS pass and the nested calculations").
  - [x] Step 2 (2026-12-03): the engine's per-calculation cache (`CalcCache`, shared by the nested calculations; `CalcInput::new`) holds the active skill set's socket matches; the config's checks read one map. Largest fixture 25.5 to 23.1 ms, every document byte-identical. Left for later (the agent list): the nested calculations' collecting and their defence phases.
- [ ] F4: W2 rows from a generated table, by PoB modifier, real-build stats first.
  - [x] Batch 1 (2026-12-03): the table and its generator (`tools/coverage/rows/w2.tsv`, `tools/coverage/w2rows.py`, `poe1/mapping_w2.rs`, checked in CI), and speed: 42 of 58 stats applied, three fixtures matching PoB (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 1").
  - [x] Batch 2 (2026-12-04): damage and critical strikes: 100 of 150 stats applied, three fixtures matching PoB, the keyword attack and spell flags fixed (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 2"; the allowlist 14,487 to 14,175 (10 added with the maintainer's approval, 2026-12-04)).
  - [x] Batch 3 (2026-12-04): added damage: 20 of 44 stats applied, two fixtures matching PoB exactly (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 3"; the allowlist 14,175 to 14,101).
  - [x] Batch 4 (2026-12-04): armour, evasion, energy shield, with PoB's `Global` tag read past: 21 of 34 stats applied, two fixtures matching PoB exactly (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 4"; the allowlist 14,101 to 14,049).
  - [x] Batch 5 (2026-12-04): accuracy, resistances, block, spell block, suppression, regeneration, poison and ignite chance: 55 of 87 stats applied, divisors from the description handlers, two fixtures (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 5"; the allowlist 14,049 to 13,920, 13 added with the maintainer's approval).
  - [x] Batch 6 (2026-12-04): physical damage reduction, double damage, leech, recovery rates, gain as, projectiles, chains, mana cost efficiency: 35 of 56 stats applied, two fixtures (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 6"; the allowlist 13,920 to 13,850).
  - [x] Batch 7 (2026-12-04): the combined defences (`ArmourAndEvasion`, `Defences`, `ElementalResist` as their parts, with Iron Reflexes' shared term), damage taken, damage over time multipliers, mana before life, suppression effect, ailment durations: 22 of 45 stats applied, two fixtures (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 7"; the allowlist 13,850 to 13,805).
  - [x] Batch 8 (2026-12-04): every remaining name with a hand-written row's quantity (deal no damage, armour applying to elemental hits, penetration, leech by type, bleed, ailment duration, recharge, costs, curse limit, impale, brands): 25 of 43 stats applied, two fixtures (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 8"; the allowlist 13,805 to 13,772). What is left of W2 needs a new quantity or a behaviour.
  - [x] Batch 9 (2026-12-04): the condition flags the engine reads (Onslaught, Unholy Might, Chaotic Might, Arcane Surge, Elusive, Tailwind, Withered, never crit), flags under settled states (`poe1::buffs::flag_holds`): 25 of 76 stats applied, two fixtures (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 9"; the allowlist 13,772 to 13,706). The other condition flags need the settle step to read modifiers (Phasing, Fortified, Chilled on you, shrines).
  - [x] Batch 10 (2026-12-04): conditions a stat sets (the settle step reads stats, `poe1::states::modifier_conditions`: Phasing) and other types' ignite and poison (poison's flagged sources): 15 of 19 stats applied, two fixtures (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 10"; the allowlist 13,706 to 13,685).
  - [x] Batch 11 (2026-12-05): Fortified as a settled state (the check or a stat; the stacks read it), the "while Fortified" rows and the maximum: 10 stats applied, two fixtures (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 11"; the allowlist 13,685 to 13,665, six decimal-range entries approved by the maintainer).
  - [x] Batch 12 (2026-12-05): conversion to later types and the elemental and non-chaos gains, the engine's conversion table as it is: 6 stats applied, two fixtures (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 12"; the allowlist 13,665 to 13,650).
  - [x] Batch 13 (2026-12-05): a pool's own degeneration (`PoolDegen`) in the net regeneration, Death's Oath's chaos degeneration, the per-minute values as reasons on those fields only: 8 stats applied, two fixtures, an integration test (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 13"; the allowlist 13,650 to 13,622, one entry approved).
  - [x] Batch 14 (2026-12-05): a damage type's own avoidance (`AvoidDamage`) in the effective health pool: 7 stats applied, two fixtures (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 14"; the allowlist 13,622 to 13,579).
  - [x] Batch 15 (2026-12-05): resistances that cannot be penetrated (`EnemyCannotPen`) in the enemy's hit, lucky crit chance (`CritChanceLucky`): 7 stats applied, two fixtures (`docs/phase-6/stat-mop-up.md`, "Full coverage F4, batch 15"; the allowlist 13,579 to 13,570).
  - [ ] Next batches, by PoB modifier (each: `w2rows.py propose <probe> --mods ... --batch N`, review the values against the lines and PoB's, `gen`, fixtures), each a new quantity first: Chilled on you set by a stat, area of effect and duration with F14's radius outputs, Evasion and Armour and EnergyShield, AreaOfEffect and Duration, regeneration and leech, the rest. Real-build stats first: about 25 W2 stats have public or corpus use, most of them behaviours rather than rows.
- [ ] F5: W3 rows, by state.

## M3: systems and gems
- [ ] F9: W4 systems (granted and triggered skills, socketed supports, gem properties, minion and enemy modifiers, auras, radius jewels, keystones, explosions, extra curses).
- [ ] F6: S1 and S2 supports; Sacred Wisps (S5).
- [ ] F7: G3, G4, G5 by skill family; S5's costs and warcries.
- [ ] F8: G2's main-skill paths; S6 and RV-12.
- [ ] F10: C2 and C3.

## M4: lines, items, the tree
- [ ] F11: lines and items (the maintainer's data run for the missing bases).
- [ ] F12: tree: unconnected nodes, jewels, the five tree packs with the radius check per version.

## M5 and M6
- [ ] F14b: PoB's sidebar fields: about 100 player and 18 minion, in batches.
- [ ] F14c onward: the Calcs sections, one per step:
  1. other defences and damage avoidance;
  2. elemental ailments, then ignite, poison, bleed, impale, and decay;
  3. damage taken;
  4. skill-type stats;
  5. warcries and pacts;
  6. the rest.

  PvP stays out; loot and the main and off hand splits are in (Q11).
- [ ] F15: the application: item making, slots, uniques, new fields (mockups approved first).
- [ ] F19: derived configuration (ADR-019, proposed 2026-12-01; the maintainer: in 1.0, applied to every build, imports included, written to PoB exports; enemy config always the user's).
  - [ ] ADR-019 accepted by the maintainer.
  - [ ] Part 1: `loom_calc::poe1::derive`, the rule table (charges from their generators, buffs from skills, conditions their sources guarantee; flask activation, an equipped flask in use), each rule with its class (`guaranteed` or `sustained`), evidence, and test; the table tests (modelled character targets only, never an enemy input or a condition the engine settles, trigger stats in the bundle).
  - [ ] Part 2: the effective config in `loom-pipeline` (user input, then derived, then placeholder) through the explicit `CalcOptions::derive_config`; off in `calc-run` and the probes, checked; the per-build switch (build v1, additive).
  - [ ] Part 2b: the import review lists what derivation fills, with "keep the file's values"; a round-trip test through export.
  - [ ] Part 2c: the oracle mode through the export (derivation on, PoB on the exported file), a fixture per rule; a corpus run with derivation on showing 0 new reasons.
  - [ ] Part 3: app API, MCP (`get_build`), and calc result v1 additions (`derived-config` with rule and trigger); explicit off and "Reset to automatic" in the app, MCP, and the assistant; PoB export with effective values.
  - [ ] Part 4: the Configuration page (mockups approved first).
- [ ] F18: the final data run and oracle re-pin (Q9); probes and allowlist re-baselined.
- [ ] F17: the report and the gate.
