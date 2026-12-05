Last Updated: 2026-12-01

# Full coverage (plan)

## Summary
The maintainer's request (2026-11-28): "look at each thing that must be completed for all stats, gems, etc. to be modelled and available in the application. Do not write any code. Just identify what is required to implement the change for each one. This will all be done in a single session for both the investigation and the implementation."

**Now part of 1.0 (maintainer, 2026-12-01):** "I want to include any gems, stats, jewels, passive skills ect that PoB calculates in 1.0. We need to model as much as possible. Make a plan and put this ahead of 1.0 launch." This replaces Q6 (2026-11-28: 1.0 first, this plan after). The plan is item 5 of `docs/plan/ACTION-PLAN.md`, "Version 1.0", and 1.0 is released only after its gate passes. PoE1 only.

**The 1.0 scope: everything PoB calculates.**

| In 1.0 | Owning steps |
|---|---|
| Every gem: kinds when not the main skill, main-skill paths, skill data, own stats, special reasons | F1, F7, F8 |
| Every support gem and its stats | F6 |
| Every stat PoB parses: no-slice rows checked against PoB's modifiers, rows, rows with states, systems, skill data, and the parsed part of partly modelled lines (W1 to W5, W7's parsed part) | F2 to F5, F9 |
| Jewels: radius, timeless, cluster, abyss | F9, F12 |
| The passive tree: every node and mastery, unconnected nodes, the older tree packs | F12 |
| Every config option PoB reads | F3, F10 |
| Item lines and items: ambiguous lines, rewordings, magnitudes, flask properties, bases, slots, unsettled values | F11 |
| PoB's outputs: the sidebar, then the Calcs sections in Q3's order | F14 |
| The application: making items from a base and mods, the unique list, the missing slots, the new fields shown | F15 |
| The engineering that keeps calculation fast as it grows | F16 |

**Not in 1.0** (they stay reasons the calculation marks, as today):
- Lines PoB does not model (W6) and the unparsed rest of partly modelled lines (W7). They need game evidence. F13 still lists them early as game checks, so the checks can run alongside; each one answered before 1.0 is implemented with its `game-truth` entry.
- Legacy unique variants (Q7) and PvP (confirmed 2026-12-01, Q11). The main and off hand splits and loot are in.
- PoE2.

**Order.** The work starts now, on branch `feat/full-coverage` from `dev` (M1, PR #191), one PR per milestone. The maintainer's word of 2026-12-01 is the exception to CLAUDE.md's gate rule that this plan asked for. How it fits with the maintainer's 1.0 steps is in "Sequence with the 1.0 steps" below.

**The 1.x items it takes in.** These are now 1.0 work. Each one has a single owning step, so nothing is tracked twice:
- S5: costs for mines, traps, and totems go to F7. Warcries go to F7 (cries). Sacred Wisps go to F6 (S1).
- S6 and RV-12, the minion's damage over time and the rest of spectres: F8, using F9's minion modifiers.
- RV-23, the agent list: F16.

**Method.** The public and corpus builds show only what those builds use, so the game itself was probed. Throwaway builds went through the engine at `8da2177e` (`local/p6/lpc-d28ed.exe`, bundle `local/p6/packs/b-ig`, calc scope `docs/phase-3/calc-scope-poe1.json`):

| Probe | Builds | What it holds |
|---|---|---|
| Gems as the main skill | 558 | every active gem in PoB's `Data/Gems.lua` (transfigured and Vaal included), level 20, with a fitting weapon |
| Gems beside a main skill | 558 | the same gems in a second group beside Fireball, not in full DPS |
| Supports | 263 | every support gem on a skill whose types it fits |
| Uniques | 3,187 | every unique and variant in PoB's `Data/Uniques`, as PoB's export writes them, in its slot (jewels in a socket). Legacy variants are out of scope (Q7); F0 drops them |
| Mods | 313 | every mod line of PoB's mod tables (explicit, crafted, corrupted, veiled, eldritch, delve, synthesis, scourge, necropolis, foulborn, jewel, abyss, cluster, flask, tincture) on rare items of the bases they roll on |
| Passive tree | 168 | every 3_29 node and every mastery effect, per ascendancy |
| Config options | 578 | each of PoB's config options (the UI's catalogue) set on its own |

Each probe's reasons were credited to the right item: a host skill's own reasons are taken off its supports, and Fireball's off the gems beside it. Every unmapped stat's line was run through PoB's own parser (`tools/oracle/data/pob_parse_lines.lua`, a patched copy for one sparse tag list), which tells whether PoB models it and with which of its modifiers. PoB's calculation screen (`Modules/CalcSections.lua`) was compared with the slice's fields. The probe tools are in `local/p6/fc-probe/tools/` (not committed), and every table is in [`appendix/`](appendix/).

**What the plan review found in the method (2026-11-28), fixed in F0:**
- **W6 is inflated.** The parse used the game's description text split per line, not PoB's own unique line. That counts three kinds of line wrongly:
  - A multi-line description cut off where it wraps ("Non-Spectre Minions' Base Attack time is equal to"); PoB models the full line.
  - Lines PoB deliberately parses to nothing ("While your Passive Skill Tree connects to a class' starting location, you gain:"), counted as unparsed.
  - Wording that differs between the game and PoB (Choir of the Storm).
- **Stats are classed without their slot.** 45 appendix stats are already named in `mapping.rs`, for example `local_attack_speed_+%` in `WEAPON_ROWS`. They show up because of their placement or a local rule, not because a row is missing.
- **The reason subtraction is unverified.** Host and Fireball reasons must be taken off by kind and subject, never by kind alone.
- **The probes count reasons and check no values.** The probe parity gate below adds that check.

**Scale.** Steps 74 to 80 ported about one skill each; G3 alone is 222 gems, G2 136 paths, F9 about 11 systems, F14 about 30 output sections. That makes about **500 to 800 steps**, months of work over many context resets, so the plan runs in milestones (below). These docs keep the state so a session can resume after each reset. Every commit leaves the tree green with 0 unexpected differences.

## F0's baseline (2026-12-01, 3.30.0.1, PoB v2.69.0, tree 3_30)
The tool is `tools/coverage/` (README there), and its tables are `tools/coverage/tables/`. They replace the appendix's counts below.

| Area | Total | Nothing left | Gaps |
|---|---|---|---|
| Active gems | 561 | 108 | G1 391, G2 138, G3 222, G4 276, G5 134 |
| Support gems | 275 | 138 | S1 33, S2 118, S3 20 |
| Unmapped stats | 3,842 | | W1 27, W2 943, W3 831, W4 675, W5 569, W6 553, W7 208, W8 0, W9 36 (after F14a) |
| PoB's outputs | 818 rows: sidebar 189, Calcs 674 | 151 in the slice | 606 distinct outputs to add; 8 PvP rows out (`outputs.tsv`) |
| Config options | 594 | 215 | C1 232, C2 119, C3 28 |
| Uniques | 1,787 current variants (1,503 legacy ones left out) | | `other.tsv` |
| Mods | 15,767 lines on 314 items | | 485 grafts with no slot (F11) |

- **Stats by origin:** uniques 1,796, mods 809, tree 668, gems 400, supports 169.
- **Real builds:** 92 of the stats appear in public builds, 45 in the corpus. 16 appear only in the corpus and in no probe; they are counted, not named.
- **The allowlist:** `tools/coverage/allowed.tsv`, 15,734 entries. By owning step:

  | Step | F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12 | F13 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
  | Entries | 391 | 189 | 266 | 2,858 | 2,318 | 252 | 1,069 | 138 | 1,535 | 147 | 2,433 | 113 | 4,025 |

  F13's 4,025 entries are the lines PoB does not calculate; each names its game check (`GC:<stat>`).
- **F0's corrections, all made:**
  - PoB's own lines, each stat matched to its own line by the bundle's stat descriptions:
    - item lines: a hybrid mod's lines searched, and a line PoB cannot read joined with the next, as `Item.lua` does;
    - node lines: split and joined as `PassiveTree.lua` does, Lua's continued strings included.
    
    W8 fell to 0. 22 stats still match no single line and keep all their node's lines.
  - "Parses to nothing" is W9, apart from "unparsed" (W6).
  - Stats keyed with their slots; legacy variants dropped.
  - The subtraction checked by subject: the gem's own group and gem.
  - Corpus data reduced to counts.
- **A fix found on the way:** the gem probe wrote the Lua table key as `gemId`, where PoB's export writes the entry's `gameId`. With the key, every support showed as not modelled.

## Current state (2026-11-28, `feat/s3-triggers` at `8da2177e`, PR #188)
These counts are from the 3.29 data (bundle `b-ig`) and the oracle at PoB v2.67.2. Since then `dev` moved to the 3.30.0.1 data and PoB v2.69.0 (PR #189). F0 reruns every probe on those and replaces the counts below; the 3.30 run changed no calculation, so they should move little.

- **Public:** 749 builds; 63,237 fields `Complete`; 0 unexpected. **Corpus:** 21 builds, 319 `Complete`; 0 unexpected. (Evidence `local/p6/d28ede`.)
- **The slice:** 124 fields. PoB's calculation screen has 536 distinct outputs with no slice field (`outputs.tsv`).

What the probes found (counts before F0's corrections):

| Area | Total | Nothing left | Gaps (appendix table) |
|---|---|---|---|
| Active gems | 558 | 108 | 388 have no kind when not the main skill; 136 cannot be the main skill; 222 have skill data not vetted; 275 have unmapped stats of their own, 725 gem-and-stat pairs (`gems.tsv`) |
| Support gems | 263 | 134 | 33 not modelled; 110 have 169 unmapped gem-and-stat pairs; 19 cannot be in full DPS; Divine Blessing's reservation as a cost (`gems.tsv`) |
| Unmapped stats | 3,923 distinct | | by work class W1 to W8 below (`stats.tsv`); W5's 556 counts distinct stats, so it is smaller than G4 plus S2's pairs |
| Config options | 578 | 212 | 366 give `unmodelled-config` when set (`config.tsv`) |
| Item and tree reasons | 73 kinds | | lines, bases, slots, jewels, tree versions, unsettled values (`other.tsv`, `lines.tsv`) |
| PoB outputs not in the slice | 536 | | by PoB section (`outputs.tsv`) |

As the main skill, 55 active gems give their damage `Complete` (47 hits, 6 hits with damage over time, 2 damage over time) and 88 non-damage skills (auras, buffs, curses, minions, cries) have no reason left.

## Target state
- Every gem, stat, line, config option, and PoB output in scope is either:
  - modelled: its fields `Complete`, equal to PoB or registered as a divergence with evidence; or
  - kept as a reason that names a maintainer follow-up (a game check or a decision).
- Out of scope, and kept as reasons: legacy unique variants (Q7; ADR-015 Amendment 3, "removed mechanics stay reasons").
- The application can make every current item the game has, from a base and its mods, and every unique (Q1). It shows every new field.
- Public and corpus calc-parity: 0 unexpected throughout.

## The work, by kind
Each kind says what is required and how it is checked. The appendix holds the item-by-item lists.

### Gems (`appendix/gems.tsv`, column `needs`)
- **G1, kind when not the main skill (388 gems).** A non-main active gem gives `unmodelled-gem` unless `poe1::gems::SKILLS` has it.
  - Required: one entry per gem.
  - The entry is `Inert` only when PoB has no effect for the gem on the character in any form: no statMap `GlobalEffect`, no buff, no `baseMods`. Otherwise it is the gem's buff or aura kind (`local/p6/tools/survey_skills.py <id>`).
  - Many Vaal gems fail as the main skill only because their second effect has no kind (Vaal Arc's Arc), so G1 comes first.
  - Check: the beside-Fireball probe has 0 `unmodelled-gem`, and data-parity `gem_effects` checks each gem's kind as well as its presence (`uncategorized` 0).
- **G2, main-skill path (136 gems).** Required: a main-skill path per family (attack, spell, minion, no-damage), from PoB's skill data. Check: the main-skill probe has no `unmodelled-gem` for them. The gems:
  - minions without a path: Raise Spectre and its variant, Summon Reaper, Holy Relic, golem variants, Animate Weapon of Ranged Arms;
  - marks and links as the main skill, banners, totems, guards, Vaal variants;
  - the wand skills: Kinetic Bolt, Blast, Fusillade, Rain, Power Siphon, Somatic Shell;
  - shield skills: Shield Crush of the Chieftain, Spectral Shield Throw variants;
  - Blink and Mirror Arrow, Penance and Storm Brand variants, Flicker Strike variants.
- **G3, skill data vetting (222 gems).** `pob-skill-data`: the skill's PoB functions, parts, base flags, or own stats that the vetting lists (`hit::READ_*`, `dot::pob_dot_vetted`) do not read. Each skill is a port of its `act_*.lua` entry, as in steps 74 to 80 (Arc, Ice Spear, Winter Orb, Tornado, Trauma, Essence Drain). Families:
  - stages: Scorching Ray, Blight, Flameblast, Incinerate, Cremation, Eye of Winter;
  - channelling;
  - traps and mines: Fire Trap, Lightning Trap, Seismic Trap, Pyroclast Mine, with S5's costs;
  - ballistas and totems, with S5's costs;
  - brands, beams;
  - melee strikes and slams with parts: Earthquake, Earthshatter, Sunder, Tectonic Slam, Holy Hammers;
  - bow skills with parts: Barrage, Scourge Arrow, Tornado Shot, Galvanic Arrow;
  - cries, with S5's warcry power.
- **G4, own stats (275 gems, 725 gem-and-stat pairs).** Each needs a hit or skill row, or a `no-slice` row when PoB only displays it. Done with the skill's G3 port.
- **G5, special reasons.**
  - `full-dps-skill`: 76 gems the full DPS pass cannot run; done with their path.
  - `cost-resource`: 8 link skills.
  - `several-stat-sets`: Lightning Strike, Volcanic Fissure, and their Vaal gems.
  - `minion-modifier`: Absolution, Summon Reaper.
  - `ailment-skill-data`: Puncture, Viper Strike.
  - `totem-data`: Searing Bond, Siege Ballista of Splintering.
  - `guaranteed-chill`: Siphoning Trap, Wintertide Brand.
  - `stacking-dot`: Toxic Rain.
  - Vaal Smite over Smite.
  - The wand probe's `ambiguous-base` and dual-wield block condition are item work (below).
- **S1, supports not modelled (33).** Required: a `SUPPORTS` entry with its stats. The supports:
  - Awakened Blasphemy and Generosity, Blessed Call, Bonespire, Companionship, Congregation, Corrupting Cry, Crystalfall, Cursed Ground, Divine Blessing, Divine Sentinel, Exemplar;
  - Fissure, Flamewood, Foulgrasp, Fresh Meat, Kinetic Instability and its greater one, Hex Bloom, Hextoad, Hiveborn, Impending Doom, Living Lightning;
  - Nightblade, Predator, Prismatic Burst, Pyre, Sacred Wisps (S5), Scornful Herald, Shockwave, Void Shockwave, Voidstorm, Windburst.

  The supports that trigger a skill need the triggered skill as its own part (S3's pattern, `docs/phase-6/triggers.md`), on F9's triggered skills: Bonespire, Crystalfall, Fissure, Flamewood, Foulgrasp, Hextoad, Kinetic Instability, Living Lightning, Prismatic Burst, Pyre, Sacred Wisps, Shockwave, Void Shockwave, Voidstorm, Windburst, and Summon Phantasm.
- **S2, support stats (110 supports, 169 gem-and-stat pairs).** Hit and skill rows, as G4.

### Stats (`appendix/stats.tsv`, column `class`)
The 3,923 distinct unmapped stats, classed by PoB's own parse of their lines. F0 redoes this classification as follows:
- use PoB's own unique line or its ModCache entry;
- join multi-line descriptions;
- class "PoB parses to an empty list" apart from "unparsed";
- key by stat and item class or slot;
- drop legacy variants.

| Class | Stats | Required |
|---|---|---|
| W1 no-slice | 76 | PoB parses the line, and its modifiers reach no slice field and no output in scope (loot, light radius, requirements, flask charges, weapon range). Required: a `NoEffect` row after checking PoB's modifiers. Each row records the PoB output it would feed, if any (stun, ailment avoidance, damage avoidance), so F14 can take it back |
| W2 row | 847 | PoB parses it with tags the engine knows. Required: a mapping row (`HIT_ROWS`, `ROWS`, `STATE_ROWS`, `WEAPON_ROWS`) and a fixture against PoB, in batches by PoB modifier (Damage, Speed, CritChance, Life, Armour, Evasion, AreaOfEffect, leech, regeneration, penetration, conversion). Rows come from a reviewed table that generates them, the way `pob_skills.rs` is generated, rather than by hand (`mapping.rs` is already 16,310 lines). Earlier decisions to leave a stat unmapped are revisited, not overridden: `global_minimum_added_fire_damage` is kept `Unmapped` in `mapping.rs` because PoB has no row for it |
| W3 row and state | 797 | As W2, but the tags need a condition, multiplier, or per-stat value the engine lacks (column `vars the engine lacks`: per hand, `CriticalStrike`, `Bleeding`, `Frozen`, charges, `Cursed`, `HaveEnergyShield`, `CorruptedItem`, weapon kinds, `RareOrUnique`, influences, `PerStat`, `StatThreshold`, `SocketedIn`, `ItemCondition`). Required: the state first (`poe1::conditions`, `poe1::states`, `poe1::stacks`), then the rows. The column is a first pass: it compares PoB's variable names with the engine's string literals, so some states already exist under another name |
| W4 system | 652 | PoB's modifier is a system: `ExtraSkill` (137, skills that items and passives grant or trigger), `MinionModifier` (97), `EnemyModifier` (87), `JewelFunc` (73, radius jewels), `ExtraSupport` (61, items that support socketed gems), `ExtraSkillMod` (50) and `GemProperty` (48, socketed gem levels, quality, and effects), `ExtraAura` (35), `Keystone` (15), explosions (22), `ExtraCurse` (10), and a few local item properties. Required: each system's port, then its stats |
| W5 skill data | 556 | gem and support stats (G4, S2) |
| W6 PoB does not model | 614 (before F0) | PoB leaves the line unparsed. Q2 decides what happens (below) |
| W7 PoB models part | 378 | The parsed part is owned by W2 to W4's steps; the unparsed rest goes through Q2's triage. Most are mastery and ascendancy lines with two parts |
| W8 no text | 3 | look at by hand |

By origin: uniques 1,808, mods 881, tree 667 (ascendancy 181, mastery 220, notable 131, keystone 27, small passives 108), gems and supports 556, other item lines 11.

**Q2's triage (maintainer, 2026-11-28: agreed).** A line PoB does not model, or the unparsed part of one:
- gets a `NoEffect` row only when its stat description can reach no slice field and no planned output, with the description as evidence;
- otherwise stays a reason on the maintainer's in-game check list. For example, "Gain a Power Charge on Non-Critical Strike" feeds charges, so it stays a reason.

When a game check answers a line, it is implemented from that evidence with a `game-truth` entry.

### Lines (`appendix/lines.tsv`, `appendix/other.tsv`)
- **`ambiguous`** (241 unique builds, 96 mod items, public 6, corpus 6): a line with a local and a global reading. Required: the item rule that picks one (the item's class and the stat's `local` flag), checked against PoB.
- **`no-template`** (127 uniques, 49 mod items, public 16, corpus 9): an older wording or a line with no stat description. Required:
  - the ADR-015 Amendment 3 rewording table (`tools/rewordings/items.json`);
  - notes for lines that are not modifiers;
  - the rest to the check list.
- **`only-shadowed`, `no-variant-fits`, `no-base`** (5 to 9 each): the resolver's variant rules. The `no-base` lines are on uniques whose base the bundle lacks (`missing-data`: Maelstrom Staff, the Shaper base of Echoes of Creation); those need a maintainer data run.
- **`scaled-line` modifier magnitude** (61 uniques; public 2) and catalysts: the scaling of explicit, implicit, enchantment, and prefix or suffix magnitudes (Nebulis, Stasis Prison, Eyes of the Greatwolf). Required: the magnitude rules on the item, as PoB's item reader applies them.
- **`custom-note`** (76 uniques, public 23) and **`unread-line`**: lines kept as notes. Check that each is not a modifier. Header lines such as `Radius:` are header properties, not notes.
- **`unhandled-kind` item-property** (public and corpus 1 each): flask property lines ("Lasts 6 Seconds", "Consumes 20 of 50 Charges"). Required: read them as the flask's properties.
- **`excluded-line` section** (public 3): class requirements on legacy variants. Out of scope (Q7); check that they stay reasons.

### Items
- **`ambiguous-base`**: a base name in more than one table (wands in the probe, 8 uniques, 10 mod bases). Required: pick by the item's class.
- **`granted-skill-group`** (22 uniques, 13 mod items): items that grant a skill group. Owned by F9 (`ExtraSkill`); F11 only checks it.
- **Other item reasons:**
  - `flask-base`: flask bases the data lacks; maintainer data run.
  - `flask-merge`: two identical flasks.
  - `slot`: a slot the engine does not know.
  - `abyssal-socket`: an abyssal socket without its parent.
  - `jewel-limit`: a unique jewel past its limit.
  - `no-physical-damage`: weapons with none (Nuro's Harp, Storm Cloud, The Tempest, Piscator's Vigil).
- **The dual-wield block condition**: `unmodelled-condition` `DualWielding` on block chance for one-handed weapons with a shield (12 wand gems, 5 uniques). Required: the condition (F3).
- **`unsettled-value`** (41 stats): ranged values the engine cannot settle, nearly all regeneration per second, leech per cent, and flask lines. Required: P3-8b's rolled values (`docs/phase-3/rolled-values.md`) extended to description transforms (per second to per minute, permyriad).

### Passive tree
- **`unconnected-node`**: present in every tree probe, even with every node allocated. Required: find which nodes the engine cannot reach and why (the class starts, Ascendant's paths, the legacy alternate ascendancies PoB removes).
- **`cluster-jewel-node`, `radius-jewel` (26 uniques), `timeless-jewel` (24 uniques), `unresolved-tree-line`, `unknown-node-kind`**: the jewel systems (W4 `JewelFunc`, F9) and the tree packs' unread lines.
- **`tree-version`**: builds on trees the bundle has no pack for: 3_13 (public 5), 3_15, 3_22, 3_23, and one more version seen only in the corpus.
  - Required: tree packs from GGG's export at those versions, through T4's maintainer-run tool (`docs/tree/tree-packs.md`), with new pins in `tools/tree/manifest.json`. The maintainer approved the pins and the fetch on 2026-11-28 (Q4); ADR-005 Amendment 2 already allows older tree versions.
  - 3_13 and 3_15 predate 3.16, so the 1.2 radius factor (`loom_tree::poe1::radius::scaled`) is checked per version.
  - The corpus's two **`missing-data`** passives come with these packs.

### Config options (`appendix/config.tsv`)
366 of 578 options give `unmodelled-config` when set:
- **C1, condition only (222).** PoB's `apply` only sets `Condition:` or `Multiplier:` flags. Owned by F3, together with W3's states. Required: the condition or multiplier as a settled state that its readers use; the input then counts as read (`collect::input_use`).
- **C2, effect (116).** PoB's `apply` adds other modifiers (damage taken, buffs, shrines, charges, the enemy's modifiers). Required: those modifiers, each with a fixture.
- **C3, mode (28).** No `apply`: a calculation module reads the input. Required: that module's branch. The inputs:
  - `ailmentMode`, `physMode`, `armourCalculationMode`, `EHPUnluckyWorstOf`;
  - the empty-socket overrides, `ignoreJewelLimits`;
  - map modifiers, Balance of Terror.

### Outputs (`appendix/outputs.tsv`)
PoB's calculation screen shows 536 outputs that have no slice field. By section:
- damage taken (83);
- skill-type stats (97: minion, totem, trap, mine, and brand limits and times);
- other defences (49), warcries (31), elemental ailments (27), damage avoidance (25);
- hit damage per type (25), poison (20), ignite (20), leech and gain (12), charges (12);
- the rest.

Required, per section:
- slice fields, with a slice revision each (`docs/phase-3/slice-fields.json`);
- the computation, where the engine has no node for it;
- calc-parity rules;
- calc result v1 additions (additive);
- the UI's breakdown and dashboard.

PoB's sidebar (`Modules/BuildDisplayStats.lua`) also lists stats that are not on the Calcs screen, such as culling DPS, the "with ailment" DPS values, reservation DPS, projectile and chain counts, and devotion. They join the set too. The order is Q3's (plan, "Decisions"). The W1 stats that the chosen sections read get real mappings, not `NoEffect` rows: stun, ailment and damage avoidance, light radius, and knockback. Only loot, weapon range, requirements, and similar stats stay W1.

### The application
- **Gems:** the gem picker lists every gem effect of the data (`loom_app::gems::catalog`). Nothing more is required beyond the calculation work.
- **Items:** an item can only be pasted or imported (`loom_app::items::add`), and `items::fits` has no jewel, abyss jewel, or tincture slot (jewels go through `socket-jewel`). Required:
  - making an item from a base and mods (the bundle has every mod with its tiers and spawn tags);
  - the missing slots;
  - the unique list (Q1);
  - UI mockups approved first (maintainer, 2026-11-24).
- **Uniques (Q1, maintainer 2026-11-28: "use it unless the data can be mined from game data").**
  - F0b first checks whether the game files can give each unique's mods: the item, words, and mod tables of build 26530219 in the maintainer's extraction.
  - If they can, the bundle takes them from there.
  - If not, an ADR-005 amendment is written: PoB's `Data/Uniques` becomes an input for the unique list only, each line resolved to the bundle's stat IDs and checked by a data-parity table. The maintainer accepts it before any code reads it.
- **Config:** the configuration page offers all 578 options (`ui/src/data/pob-config-options.json`). Required: nothing beyond C1 to C3.
- **New fields:** shown in the breakdown, the dashboard's cards, and MCP `list_fields` and `get_breakdown` (contract additive).

### Engineering (RV-23, the agent list)
- Two items from the agent list (`dev/active/open-items/agent-items.md`):
  - a per-calculation cache of the resolved main skill and active skills;
  - the full DPS pass without collecting the build again for each skill.
- Both come before the skill ports (F7, F8), since every ported gem grows the full DPS pass.

## Steps
Each step is one commit with its evidence on the PR (ADR-012 Amendment 1). Effort: S under a day, M a few days, L a week, XL more. Each item has one owning step.

| Step | Work | Acceptance | Depends on | Effort |
|---|---|---|---|---|
| F0 | The probes as a tool: `tools/coverage/`. It holds the generators, the analysis, and the frozen allowlist (gate 1). Records the bundle hash, game build, `lpc` commit, and PoB pin. Reruns every probe on the 3.30.0.1 data and PoB v2.69.0. Redoes the classes (Stats, above). Drops legacy variants. Checks the reason subtraction by subject. Keys `stats.tsv` by slot. | Two runs give the same tables. The corrected tables replace the appendix. | PR #189 merged (done) | M |
| F0b | Q1's check: do the game files give each unique's mods? If not, the ADR-005 amendment (proposed) | A written answer with evidence; the amendment accepted by the maintainer, or not needed | F0 | S |
| F13 | W6 and W7's unparsed parts: Q2's triage and the maintainer's in-game check list, issued early because game checks take calendar time | `maintainer-follow-ups.md` lists each line, typed as a game check; the `NoEffect` lines carry their evidence | F0 | M |
| F14a | Q3's output list as data: the sidebar fields and the Calcs sections in order, PoB output to slice field ID; the W1 rows tagged with the output each would feed, and moved to W2 or W3 when a chosen section reads them | The list is committed in `tools/coverage/`; W1 is recounted | F0 | S |
| F1 | G1: kinds for the 388 non-main gems | Beside-Fireball probe has 0 `unmodelled-gem`; `gem_effects` checks kind; `uncategorized` 0 | F0 | L |
| F2 | W1: the no-slice rows outside the chosen outputs | Probe counts fall by the row count; no value moves | F14a | S |
| F3 | C1, W3's states (conditions, multipliers, per-stat values), the dual-wield block condition | The C1 options are read; the states are tested | F0 | L |
| F16 | Engineering: the cache and the full DPS pass (RV-23) | The bench stays within its baseline | F0 | M |
| F4 | W2 rows from the generated table, in batches by PoB modifier (about 20 batches), in order of real-build use first | Each batch's fixtures equal PoB | F3 for some | XL |
| F5 | W3 rows | As F4 | F3 | XL |
| F9 | W4 systems: granted and triggered skills, socketed supports and gem properties, minion modifiers, enemy modifiers, auras, radius jewels, keystones, explosions, extra curses | Each system's stats leave the probes | F3, F16 | XL |
| F6 | S1 and S2: supports, triggered ones on F9's triggered skills; Sacred Wisps (S5) | The support probe has registered reasons only | F1, F9 | L |
| F7 | G3, G4, G5: skill ports by family (about 15 families), with S5's costs and warcries | Each family's main-skill probe is clean; fixtures equal PoB or are registered | F1, F16 | XL |
| F8 | G2: main-skill paths (minion, no-damage, wand, shield, Vaal); S6 and RV-12 | The main-skill probe has 0 `unmodelled-gem` | F1, F7, F9 | XL |
| F10 | C2 and C3 config | The config probe has registered reasons only | F3, F9 | L |
| F11 | Lines and items: ambiguous, rewordings, magnitudes, flask properties, bases (maintainer data run for the missing ones), slots, unsettled values | The unique and mod probes have registered reasons only | F0 | L |
| F12 | Tree: unconnected nodes, jewels, tree packs for 3_13, 3_15, 3_22, 3_23, and 3_26_alternate (maintainer-run fetch), with the radius check per version | The tree probe has no `unconnected-node`; the new packs pass parity | F9 | L |
| F14 | The outputs in Q3's order: F14b the sidebar fields (in batches: damage summary, skill numbers, defences and resources, minion), then F14c onward one Calcs section per step | Each new field is `Complete` in the public run or registered; a slice revision per step | F14a; F7, F8 for the skill and minion numbers | XL |
| F15 | The application: item making, slots, uniques, new fields shown (mockups approved first) | e2e passes; app tests pass | F0b, F14 | L |
| F19 | Derived configuration (ADR-019, proposed 2026-12-01; maintainer: in 1.0, every build, written to exports). Part 1: the rule table, each rule with its trigger, evidence, and test. Part 2: the effective config (user value over derived) in `loom-pipeline`, derivation off in `calc-run` and the probes. Part 3: app API and calc result v1 additions (additive), PoB export writing effective values. Part 4: the Configuration page, mockups first | Each rule's test; precedence tests; parity unchanged with derivation off; the e2e sets an automatic value and overrides it | ADR-019 accepted; F3, F10 (the inputs it fills) | L |
| F18 | The final data run and oracle re-pin (Q9): the installed game's build and PoB's latest release; the probes and allowlist re-baselined | Parity and divergence diff at 0 unexpected; the allowlist only shrinks or carries reviewed new entries | F14, F15 | M |
| F17 | The report and the gate | The gate below | all, F18 | S |

### Milestones (one PR each, from `dev`)
- F19, derived configuration, is its own PR after M3 (it fills the config inputs F3 and F10 model), with its mockups approved first.
- M1, the tool and the lists: F0, F0b, F13, F14a.
- M2, states and rows: F1, F2, F3, F16, F4, F5.
- M3, systems and gems: F9, F6, F7, F8, F10.
- M4, lines, items, and the tree: F11, F12.
- M5, outputs: F14.
- M6, the application: F15.
- F18 (the final data run and re-pin), then F17, close the plan.

Within a milestone, the steps that real builds use come first: the 134 stats seen in public or corpus builds, then current droppable content.

### Sequence with the 1.0 steps
The maintainer's 1.0 steps are in `dev/active/open-items/maintainer-steps.md`. Each one either does not depend on the calculation, or must run on the final calculation and data:

| Can run any time | Waits for this plan's gate |
|---|---|
| A1 and A5 now, as the interim bundle (Q10): the current 3.30 bundle signed and published for `experimental` and 0.9; A2 (`patches.json`); A3 (the bench, re-checked per milestone anyway) | The final signing and publishing: after F18's data run, which also takes in what F0b, F11, and E1 and E2 need |
| B4 (keyboard and screen reader), B6 (the keys offline), G1 to G5 (decisions, the Claude eval) | B2 and B3: the release run and the update from 0.9, on the 1.0 candidate |
| The in-game checks (section F, and F13's list) | C1 to C5 (the tree gate) and D1 (the corpus), on the final signed bundle |
| B5 (the tree's pan and zoom) can run now, but F12 and F15 change the tree and item screens, so a repeat at the end is safer | D3: the merge into `main` for 1.0 |

Merging a finished milestone from `dev` into `experimental` is the maintainer's choice; it gives testers each milestone early.

## Gate
Checkable by script (F0's tool) and CI:
1. **The allowlist only shrinks.** F0 freezes `tools/coverage/allowed.json` from the corrected tables.
   - Each entry is keyed by probe, subject (gem, item line, node, or option), and reason; never by reason kind alone.
   - Each entry names a follow-up ID that exists in `maintainer-follow-ups.md`, typed as a game check or a decision.
   - The tool fails on any probe reason outside the list, and on any new entry without the maintainer's tag.
2. **Every new `NoEffect` row has its evidence.** The tool checks each one against PoB's parse (`pob_parse.json`): no PoB modifier on the line reaches a slice field or a chosen output. A row from Q2's triage needs its stat description instead.
3. **The probe builds match PoB.** The probe builds go through the oracle with calc-parity at 0 unexpected. This runs locally, maintainer-run, per milestone, not in CI (Q8: "maybe not").
4. **Public and corpus calc-parity:** 0 unexpected (`calc-parity`, the register).
5. **The data checks:** data-parity `uncategorized` 0 (`gem_effects` checks kind); `divergence-check` passes.
6. **The build checks:** `sh local/p6/checks.sh` (fmt, clippy, workspace and bundle tests, wasm) and CI's `ci-ok`.
7. **For 1.0, the probes:** every allowlist entry carries its class, computed by F0's tool from PoB's parse, never typed by hand. An entry left at 1.0 is one of these, and no other:
   - a W6 line;
   - the unparsed part of a W7 line (the parsed part is mapped);
   - a legacy variant or PvP;
   - an entry the maintainer moved to 1.x by a recorded decision (Fallback).

   Maintainer data needs (`missing-data` bases, `flask-base`, the older tree packs) and probe artifacts are gone by 1.0, either fixed or moved by such a decision.
8. **For 1.0, the outputs:** every output in F14a's committed list has a slice field that is `Complete` in the public run, or registered. Every output left out names its reason (PvP only). The hand splits and loot outputs are in the list.
9. **For 1.0, the application:** F15's e2e and app tests pass, with the maintainer's mockups approved.

## Fallback if the gate fails
What is left stays a reason, listed with its owner in `maintainer-follow-ups.md`, and the calculation keeps marking the affected fields. Nothing is mapped without evidence just to make the gate pass.

For 1.0, only the maintainer moves an entry PoB calculates out of 1.0, by a recorded decision. The entry is then listed in ACTION-PLAN's "1.x". This keeps gate 7 from holding 1.0 back indefinitely: when a family proves too large, the agent reports it with its counts, and the maintainer decides.

## Risks and mitigations
- **The size.** 500 to 800 steps over many context resets. Mitigation: milestones; the tasks file is updated after every step; the handoff's Next action names the next task.
- **1.0 waits on it.** 1.0 now ships after M1 to M6, months away. Mitigation: each milestone merges into `dev` and can go to `experimental`; the 0.9 stable release stays on `main` until then; the steps real builds use come first in every milestone.
- **The game and PoB move during the run.** A new league or a PoB release before 1.0 makes "current data" (ACTION-PLAN item 2) stale and moves the oracle under the probes' baselines. The rule (Q9, 2026-12-01): the plan works on 3.30.0.1 and PoB v2.69.0, and one final data run and re-pin (F18):
  - is its own named step before the final signing;
  - re-baselines F0's probes and the allowlist;
  - carries its parity and divergence diff (ADR-006).
- **Users on old data, and the feed's schema.** Signing one bundle at the end leaves `main` (0.9) on 3.29 data for months. The work will likely raise the data schema (F0b, E1, E2, F11), and the feed gives each client the newest pack (`docs/phase-5/data-bundles.md`). Mitigation:
  - a test that a 0.9 client refuses a newer-schema pack gracefully and keeps its data;
  - an interim signed 3.30 bundle (schema 6) for `experimental` and 0.9, now (Q10, 2026-12-01).
- **Branches during the run.** A 0.9.x hotfix branched from `dev` would carry unfinished milestone work, so stable hotfixes branch from `main` and are merged back into `dev`. Milestones M2 to M5 are XL, so a milestone may merge in parts at step boundaries, each part one PR (ADR-012 Amendment 1). This limits conflicts in `mapping.rs` and `gems.rs` with other PRs.
- **Corpus data in the appendix.** `appendix/` is git-ignored (`.gitignore`) until F0 reduces corpus data to counts; the plan names corpus items only as counts.
- **Regressions while mapping in bulk.** Mitigation: every commit runs the evidence (`local/p6/evidence.sh`) and needs 0 unexpected; batches stay small enough to bisect; gate 3 checks values on the probes.
- **The classes are approximate until F0 corrects them.** Mitigation: F0's corrections; each batch checks its stats before mapping (`local/p6/tools/desc.py`, PoB's statMap).
- **Bulk `Inert` errors in G1.** A skill whose effect comes through buffs or `baseMods` would be marked `Inert` wrongly. Mitigation: G1's rule above and `gem_effects` checking kind.
- **Probe artifacts.** The probes use one character and one weapon per class, so a gem or line can show a reason a real build would not, or miss one. Mitigation: each step adds a real fixture.
- **Corpus privacy.** `stats.tsv` marks which stats occur in the private corpus (39 stats). ADR-007 allows scrubbed summaries only. Mitigation: F0 reduces corpus data to counts by hash and drops corpus stat names; until then the appendix stays uncommitted.
- **The divergence register's growth.** Mitigation: entries batched by mechanic, one entry per mechanic and its fixtures.
- **CI time and the oracle jobs.** Mitigation: bundled PRs, a commit per step, a push per finished step; the fixture shards are re-balanced per milestone.
- **Compile time, wasm size, and calculation time** as `mapping.rs` and `gems.rs` grow. Mitigation: generated tables; the bench and wasm size checked per milestone.

## Planned PR breakdown
One PR per milestone, each on a new branch from `dev` after the one before it merged (Q5; ADR-012 Amendment 1). M6 (application and UI) waits for its mockups. Each commit carries:
- its fixtures and tests;
- the calc-parity diff, public and corpus (`move_cmp.py`);
- the register entries;
- data-parity when the gem table changes;
- the probe counts before and after.

## Decisions (maintainer, 2026-11-28)
- **Q1, uniques:** use PoB's unique list unless the game data gives the mods (F0b decides; an ADR-005 amendment if PoB's list is used).
- **Q2, lines PoB does not model:** option (b) with the reviewer's limit: `NoEffect` only when the line can reach no field or planned output; the rest go to the check list.
- **Q4, older trees:** fetching GGG's exports for 3_13, 3_15, 3_22, 3_23, and 3_26_alternate is approved.
- **Q5, where the work goes:** a new branch from `dev` after #188 merges, one PR per milestone.
- **Q6, 1.0:** focus on the 1.0 launch first; this plan follows it. **Replaced 2026-12-01:** everything PoB calculates is in 1.0, ahead of the launch (Summary).
- **Q7, legacy unique variants:** not in scope; they stay reasons.
- **Q8, the probes as a committed oracle suite in CI:** "maybe not"; the probe parity runs locally per milestone (gate 3).

- **Q3, outputs:** option (b).
  - First, PoB's sidebar stats that the slice lacks: 109 player and 18 minion stats in `Modules/BuildDisplayStats.lua`. Without the main and off hand splits, PvP, and loot, that is about 100 player and 18 minion fields.
  - Then the Calcs sections one at a time, in this order:
    1. other defences and damage avoidance;
    2. elemental ailments, then ignite, poison, bleed, impale, and decay;
    3. damage taken;
    4. skill-type stats;
    5. warcries and pacts;
    6. the rest.
  - PvP and loot stay out. **Changed 2026-12-01 (Q11):** loot and the main and off hand splits are in; PvP stays out.

## Decisions (maintainer, 2026-12-01)
- **Q9, data and oracle during the run:** freeze, re-pin at the end. The work uses 3.30.0.1 and PoB v2.69.0. One final data run and oracle re-pin is a named step (F18) before the final signed bundle, with its parity and divergence diff (ADR-006), and F0's probes and allowlist re-baselined.
- **Q10, an interim bundle:** yes. The maintainer signs and publishes the current 3.30 bundle (schema 6) now, for `experimental` and 0.9 users. A second signing follows at the gate.
- **Q11, PoB-calculated exclusions:** legacy unique variants and PvP stay out. **The main and off hand splits and loot are in 1.0.** F14's output list includes them, and the W1 loot stats become rows feeding those outputs, not `NoEffect` rows.

## Open questions
None.
