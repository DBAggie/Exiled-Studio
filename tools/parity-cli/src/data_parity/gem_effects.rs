//! The engine's other-gem tables (`loom_calc::poe1::gems`, P3-12h) against
//! PoB v2.67.2's skill data (the export's format 4 `mods`): table
//! `gem_effects`. Every value compared is in PoB's form; the engine's side
//! is written into the report's `bundle` column (the table is code, not
//! bundle data). Any difference is a defect of the table: no rule covers
//! this table, so `uncategorized` counts it.
//!
//! Per modelled active skill or support (key: its granted effect ID):
//! - `global_stats`: the stats with a `GlobalEffect` mod (`""` for base
//!   mods), sorted, against the table's stats;
//! - `buff`: PoB's `effectType` and buff name (`effectName`, else the
//!   skill's name) of each global mod, against the table's;
//! - `row.<stat>`: each slice row as PoB's mod (name, type, flags read as
//!   attack, spell, cast, hit, projectile, `div` and `mult`, other tags),
//!   against the table's effects in the same form;
//! - `blocked`: PoB's other mods whose name scales buffs or reservation,
//!   sets an ailment's maximum, scales or sets a chill (P3-8m: the
//!   guaranteed chill reads the character's chill effect alone), adds
//!   skill mods, or whose `SkillData` key is not a display key (each a
//!   path the module docs exclude): none;
//! - `types`: PoB's types (active skills) or added types (supports) a
//!   modelled skill may not have (minions, brands, warcries, triggers,
//!   totems, ... per kind; the allowances name each exception and why):
//!   none; `is_trigger`, `add_minions` (Summon Phantasm's own minion
//!   only), and a support level's `manaReservationPercent`.
//!
//! Phase 3 close-out: debuffs, curses, and warcries are kinds of their own
//! (`effectType` `Debuff`, `Curse`, `Warcry`); rows gated by a config check
//! (`effectCond`), by Blood Stance, or by Righteous Fire's `StatThreshold`
//! tags are compared with those tags; a gem's own buff and aura effect
//! stats (`gems::OWN_EFFECT_STATS`) are read by the engine, so their mods
//! are not blocked.

use std::collections::{BTreeMap, BTreeSet};

use loom_calc::poe1::gems::{self, BuffStat, Kind};
use loom_calc::poe1::{DegenOf, LeechSource, Poe1Quantity, Pool, TakenOf, TakenWhen};
use loom_calc::{Flags, Op, Quantity};
use serde_json::{Value, json};

use super::compare::Comparison;
use super::pob::{Export, ModRecord, Skill};

/// The table's name.
pub const TABLE: &str = "gem_effects";

/// Mod names no modelled skill may have outside its buff (module docs).
const BLOCKED_NAMES: &[&str] = &[
    "AuraBuffEffect",
    "AuraEffect",
    "AuraEffectOnSelf",
    "BloodMagicReserved",
    "BuffEffect",
    "BuffEffectOnPlayer",
    "BuffEffectOnSelf",
    "ChillBase",
    "ChillMinimum",
    "ChillOverride",
    "EnemyChillEffect",
    "ExtraAura",
    "ExtraAuraEffect",
    "ExtraSkillMod",
    "ExtraSupport",
    "HasUncancellableReservation",
    "LifeCostGainAsReservation",
    "LifeReservationEfficiency",
    "LifeReserved",
    "ManaCostGainAsReservation",
    "ManaReservationEfficiency",
    "ManaReserved",
    "ReservationEfficiency",
    "Reserved",
    "SkillAuraEffectOnSelf",
    "SupportManaMultiplier",
];

/// `SkillData` keys that set only the skill's own data (its displays,
/// area, duration, base damage, stun, repeat rate) or what allies and
/// enemies get: `skillData` is per active skill, and PoB's other code
/// reads these keys of the skill being calculated only.
const DISPLAY_KEYS: &[&str] = &[
    "ColdMax",
    // The skill's own damage over time (Flame Wall, Righteous Fire, Herald
    // of Ash's burn): no slice field reads a skill's dot (close-out).
    "FireDot",
    "ColdMin",
    "PhysicalMax",
    "PhysicalMin",
    "allowTotemBuff",
    "baseStunDuration",
    "buffAllies",
    "debuff",
    "debuffSecondary",
    "dotIsArea",
    "duration",
    "radius",
    "radiusExtra",
    "radiusLabel",
    "radiusSecondary",
    "radiusSecondaryLabel",
    "radiusTertiary",
    "radiusTertiaryLabel",
    // Open items S2: Vaal Grace's soul gain prevention, read for its own
    // `SoulGainPreventionDuration` only (`CalcOffence.lua` 1577), which no
    // slice field reads.
    "skillEffectAppliesToSoulGainPrevention",
    // Open items S2: Vaal Smite's own hits cannot be evaded, read for the
    // skill being calculated only (`CalcOffence.lua` 2162).
    "cannotBeEvaded",
    // Righteous Fire's own burn (close-out).
    "RFManaMultiplier",
    "repeatFrequency",
    "setOffHandPhysicalMax",
    "setOffHandPhysicalMin",
    "showAverage",
    "thisIsNotABuff",
    // Convocation's buff on minions only (close-out; the engine gives the
    // character nothing of it).
    "buffMinions",
    "buffNotPlayer",
    // A skill's own secondary duration and how its dot scales (close-out).
    "dotIsSpell",
    "durationSecondary",
    // Herald of Ash's burn (close-out).
    "hoaMoreBurn",
    "hoaOverkillPercent",
    // P6-9d: a skill's own base damage, damage over time, hit frequency,
    // and corpse explosion data; PoB reads them only from the skill's own
    // `skillData` (`CalcOffence.lua`), never from another skill's.
    "ChaosDot",
    "ChaosMax",
    "ChaosMin",
    "ColdDot",
    "FireMax",
    "FireMin",
    "LightningMax",
    "LightningMin",
    "PhysicalDot",
    "corpseExplosionLifeMultiplier",
    "damageInterval",
    "dotIsProjectile",
    "dpsMultiplier",
    "explodeCorpse",
    "fixedCastTime",
    "hitChanceIsExplodeChance",
    "hitFrequency",
];

/// Types an inert skill may not have; a buff skill may reserve
/// (`HasReservation`) and be a buff, aura, or herald. A totem's or a
/// minion's type is allowed: PoB counts them only into named multipliers
/// and conditions (`TotemsSummoned`, minion counts,
/// `HaveDamageableMinion`: `CalcPerform.lua` 1334 to 1430), which only
/// modifiers read, and no mapping row reads a named condition (its row
/// types hold flags only).
const INERT_FORBIDDEN: &[&str] = &[
    "Aura",
    "Brand",
    "Buff",
    "Herald",
    "Hex",
    "Mark",
    "Triggered",
    "Trigger",
    "Warcry",
];
const BUFF_FORBIDDEN: &[&str] = &[
    "Brand",
    "CreatesMinion",
    "Hex",
    "Mark",
    "Minion",
    "ReservationBecomesCost",
    "SummonsTotem",
    "Totem",
    "Triggered",
    "Trigger",
    "Warcry",
];
/// Types a debuff skill may not have (close-out).
const DEBUFF_FORBIDDEN: &[&str] = &[
    "Aura",
    "Brand",
    "Buff",
    "CreatesMinion",
    "HasReservation",
    "Herald",
    "Hex",
    "Mark",
    "Minion",
    "SummonsTotem",
    "Totem",
    "Triggered",
    "Trigger",
    "Warcry",
];
/// Types a curse skill may not have (close-out): an aura curse, a curse a
/// totem, trap, or minion casts. A mark is modelled with PoB's mark rule
/// (`gems::curse_slots`, P6-9e).
const CURSE_FORBIDDEN: &[&str] = &[
    "Aura",
    "Brand",
    "CreatesMinion",
    "HasReservation",
    "Minion",
    "SummonsTotem",
    "Totem",
    "Triggered",
    "Trigger",
    "Warcry",
];
/// Types a warcry skill may not have (close-out).
const WARCRY_FORBIDDEN: &[&str] = &[
    "Aura",
    "Brand",
    "CreatesMinion",
    "HasReservation",
    "Hex",
    "Mark",
    "Minion",
    "SummonsTotem",
    "Totem",
    "Triggered",
    "Trigger",
];

/// Stats the engine's table lists for a skill PoB gives no global mod
/// (the agent list, 2026-11-27): Vaal Grace's "Suppressed Spell Damage
/// dealt to you is Unlucky", which PoB's stat map leaves out and the engine
/// keeps as a reason (open items S2, `docs/phase-6/gems.md`).
const ENGINE_ONLY_GLOBAL: &[(&str, &str)] =
    &[("VaalGrace", "damage_taken_from_suppressed_hits_is_unlucky")];

/// Types a modelled active skill may have after all, with why
/// (close-out): golems, Herald of Purity, and Convocation create or buff
/// minions, whose own skills give the character nothing but Lightning
/// Golem's Wrath (`gems::wrath`); Shockwave Support's attack is triggered
/// and hits on its own.
const ALLOWED_TYPES: &[(&str, &str)] = &[
    // Open items S3, part 7: the skills items grant and trigger
    // (`poe1::triggers`, their item's line and PoB's config).
    ("BoneNova", "Triggered"),
    ("GoreShockwave", "Triggered"),
    ("IcicleBurst", "Triggered"),
    ("TentacleSmash", "Triggered"),
    ("TriggeredMoltenStrike", "Triggered"),
    ("TriggeredStarfall", "Triggered"),
    // P6-11fs: a brand beside the main skill has no global effect (the
    // brands attached are the config's, P6-11ed); Combust and the Frost
    // enchantment are triggered by their own rule.
    ("ArmageddonBrand", "Brand"),
    // Open items S3: Arcanist Brand, the spells it triggers reading its
    // activation in its own context (`poe1::triggers`).
    ("BrandSupport", "Brand"),
    ("Combust", "Triggered"),
    ("EnchantmentOfFrostOnKill4", "Triggered"),
    ("PenanceBrand", "Brand"),
    // P6-11fr: Primal Aegis is triggered by its own rule.
    ("PrimalAegis", "Triggered"),
    // P6-11fr: Bloodrend, an item's triggered spell.
    ("TriggeredBloodrend", "Triggered"),
    // P6-11fg: Pyroclast Mine of Sabotage's aura is a debuff on the enemy
    // (`AuraDebuff`), its reservation the mine's (`gems::reservation`, for
    // every kind); the non-curse aura effect makes it a reason.
    ("PyroclastMineAltX", "Aura"),
    ("PyroclastMineAltX", "HasReservation"),
    // Full coverage F1, batch 7: as its variant.
    ("PyroclastMine", "Aura"),
    ("PyroclastMine", "HasReservation"),
    // The offerings buff minions alone (P6-9e).
    ("BoneOffering", "Minion"),
    ("Convocation", "Minion"),
    ("FleshOffering", "Minion"),
    // Full coverage F1, batch 5: as the offerings above.
    ("SpiritOffering", "Minion"),
    ("HeraldOfPurity", "CreatesMinion"),
    ("HeraldOfPurity", "Minion"),
    // P6-9e: their minions' skills have no `GlobalEffect` mod
    // (`tools/oracle/data/minion_skill_globals.py`).
    ("SummonCarrionGolem", "CreatesMinion"),
    ("SummonCarrionGolem", "Minion"),
    ("SummonChaosGolem", "CreatesMinion"),
    ("SummonChaosGolem", "Minion"),
    ("SummonFlameGolem", "CreatesMinion"),
    ("SummonFlameGolem", "Minion"),
    ("SummonIceGolem", "CreatesMinion"),
    ("SummonIceGolem", "Minion"),
    ("SummonLightningGolem", "CreatesMinion"),
    ("SummonLightningGolem", "Minion"),
    ("SummonStoneGolem", "CreatesMinion"),
    ("SummonStoneGolem", "Minion"),
    ("SummonStoneGolemAltY", "CreatesMinion"),
    ("SummonStoneGolemAltY", "Minion"),
    // Open items: Summon Skitterbots' minions are no hit of the character's;
    // its shock and chill are `gems::skitterbots`'.
    ("SummonSkitterbots", "CreatesMinion"),
    ("SummonSkitterbots", "Minion"),
    ("SupportBluntWeaponShockwave", "Triggered"),
    // Full coverage F1 (2026-12-01): skills beside the main skill that PoB's
    // export gives no `GlobalEffect` mod, so their type gives the character
    // nothing. Brands, as Armageddon and Penance Brand above (the brands
    // attached are the config's); Wintertide Brand, which chills, is not
    // here.
    ("ArmageddonBrandAltX", "Brand"),
    ("ArmageddonBrandAltY", "Brand"),
    ("PenanceBrandAltX", "Brand"),
    ("PenanceBrandAltY", "Brand"),
    ("StormBrand", "Brand"),
    ("StormBrandAltX", "Brand"),
    // Hex-typed spells with no `Curse` mod: Bane's curses are its linked
    // hexes' (each its own gem's entry), Hexblast consumes hexes.
    ("Bane", "Hex"),
    ("BaneAltX", "Hex"),
    ("Hexblast", "Hex"),
    ("HexblastAltX", "Hex"),
    ("HexblastAltY", "Hex"),
    // Buff-typed skills whose buff PoB does not model as a global mod.
    ("CorruptingFever", "Buff"),
    ("IntuitiveLink", "Buff"),
    ("PactOfBeidat", "Buff"),
    ("PactOfGhorr", "Buff"),
    ("PactOfKtash", "Buff"),
    ("PactOfLycia", "Buff"),
    ("RejuvenationTotem", "Aura"),
    ("RejuvenationTotem", "Buff"),
    ("StaticStrikeAltX", "Buff"),
    ("VigilantStrike", "Buff"),
    // Triggered parts of other skills, as the triggered skills above.
    ("KineticRainKineticInstability", "Triggered"),
    ("ThunderstormMiniTornados", "Triggered"),
    ("TriggeredHeavensScourge", "Triggered"),
    // Full coverage F1, batch 2: the golem variants, as the golems above
    // (their minions' skills have no `GlobalEffect` mod).
    ("SummonCarrionGolemAltX", "CreatesMinion"),
    ("SummonCarrionGolemAltX", "Minion"),
    ("SummonCarrionGolemAltY", "CreatesMinion"),
    ("SummonCarrionGolemAltY", "Minion"),
    ("SummonChaosGolemAltX", "CreatesMinion"),
    ("SummonChaosGolemAltX", "Minion"),
    ("SummonChaosGolemAltY", "CreatesMinion"),
    ("SummonChaosGolemAltY", "Minion"),
    ("SummonFlameGolemAltX", "CreatesMinion"),
    ("SummonFlameGolemAltX", "Minion"),
    ("SummonFlameGolemAltY", "CreatesMinion"),
    ("SummonFlameGolemAltY", "Minion"),
    ("SummonIceGolemAltX", "CreatesMinion"),
    ("SummonIceGolemAltX", "Minion"),
    ("SummonIceGolemAltY", "CreatesMinion"),
    ("SummonIceGolemAltY", "Minion"),
    ("SummonLightningGolemAltX", "CreatesMinion"),
    ("SummonLightningGolemAltX", "Minion"),
    ("SummonStoneGolemAltX", "CreatesMinion"),
    ("SummonStoneGolemAltX", "Minion"),
];

/// Active skills whose minions the engine knows (their skills give the
/// character nothing, or Wrath, which `gems::wrath` models). P6-9c: the
/// summoning skills modelled as inert, each checked against PoB's export:
/// no minion of theirs has a skill with a `GlobalEffect` mod
/// (`docs/phase-6/gems.md`, "P6-9c").
const ALLOWED_MINIONS: &[&str] = &[
    "Absolution",
    "AbsolutionAltX",
    "AnimateGuardian",
    "AnimateGuardianAltX",
    "AnimateWeapon",
    "AnimateWeaponAltY",
    "DominatingBlow",
    "DominatingBlowAltX",
    "HeraldOfPurity",
    "HolyStrike",
    "RaiseZombie",
    "RaiseZombieAltX",
    "RaiseZombieAltY",
    "SummonCarrionGolem",
    "SummonChaosGolem",
    "SummonFlameGolem",
    "SummonHolyRelicAltX",
    "SummonIceGolem",
    "SummonLightningGolem",
    "SummonRagingSpirit",
    "SummonRagingSpiritAltX",
    // P6-9f: its minion's template has no skill (PoB's `GuardianSentinel`).
    "SummonSentinelOfRadiance",
    "SummonSkeletons",
    "SummonSkeletonsAltX",
    "SummonSkeletonsAltY",
    // Open items: the Skitterbots' skills (`SkitterbotWait`,
    // `SkitterbotDetonateMines`) have no `GlobalEffect` mod; PoB gives their
    // auras in `CalcPerform.lua` 1360 to 1394 (`gems::skitterbots`).
    "SummonSkitterbots",
    "SummonStoneGolem",
    "SummonStoneGolemAltY",
    "SummonVoidSpawn",
    "VaalSummonSkeletons",
    // Full coverage F1 (2026-12-01): checked with
    // `tools/oracle/data/minion_skill_globals.py` on PoB v2.69.0's export,
    // no minion skill of theirs has a `GlobalEffect` mod.
    "AnimateWeaponAltX",
    "BlinkArrow",
    "BlinkArrowAltX",
    "BlinkArrowAltY",
    "MirrorArrow",
    "MirrorArrowAltX",
    "MirrorArrowAltY",
    "VaalAnimateWeapon",
    // Full coverage F1, batch 2: the golem variants (same check).
    "SummonCarrionGolemAltX",
    "SummonCarrionGolemAltY",
    "SummonChaosGolemAltX",
    "SummonChaosGolemAltY",
    "SummonFlameGolemAltX",
    "SummonFlameGolemAltY",
    "SummonIceGolemAltX",
    "SummonIceGolemAltY",
    "SummonLightningGolemAltX",
    "SummonStoneGolemAltX",
];

/// A skill's buff identities besides its kind's, with why: Flesh and
/// Stone's Blood Stance mod is an `AuraDebuff` on the enemy and its Sand
/// Stance mod a `Buff` on the character (the engine scales the Blood
/// Stance row as an aura's, which PoB's `AuraDebuff` scale also reads).
const EXTRA_BUFFS: &[(&str, &str)] = &[
    // P6-11fx: Sigil of Power's enemy less damage is a `Debuff` of its
    // name; Wave of Conviction's three exposures are each a `Debuff` of the
    // exposure's name (each a reason when chosen).
    ("SigilOfPower", "Buff Sigil of Power"),
    ("SigilOfPower", "Debuff Sigil of Power"),
    ("WaveOfConviction", "Debuff Cold Exposure"),
    ("WaveOfConviction", "Debuff Fire Exposure"),
    ("WaveOfConviction", "Debuff Lightning Exposure"),
    // P6-11fw: a banner's planted flag (`AffectedByPlacedBanner`) is a
    // `Buff` of its name beside its aura; both act only when planted.
    ("DefianceBanner", "Aura Defiance Banner"),
    ("DefianceBanner", "Buff Defiance Banner"),
    ("WarBanner", "Aura War Banner"),
    ("WarBanner", "Buff War Banner"),
    // Blood and Sand's two stances are two buffs in PoB (`effectName`
    // "Blood" and "Sand"; P6-11dw), one skill buff here.
    ("BloodAndSand", "Buff Blood"),
    ("BloodAndSand", "Buff Sand"),
    ("FleshAndStone", "AuraDebuff Flesh and Stone"),
    ("FleshAndStone", "Buff Flesh and Stone"),
    // Pride's mods are an `AuraDebuff` on the enemy (P6-9e), scaled as an
    // aura's, as Flesh and Stone's Blood Stance row.
    ("Pride", "AuraDebuff Pride"),
    // A warcry's `UsesWarcryPower` flag is a `Buff` of its name; General's
    // Cry has no other global mod (P6-9e).
    ("GeneralsCry", "Buff General's Cry"),
    ("BattlemagesCry", "Buff Battlemage's Cry"),
    ("BattlemagesCry", "Warcry Battlemage's Cry"),
    ("EnduringCry", "Buff Enduring Cry"),
    ("EnduringCry", "Warcry Enduring Cry"),
    ("IntimidatingCry", "Buff Intimidating Cry"),
    ("IntimidatingCry", "Warcry Intimidating Cry"),
    ("RallyingCry", "Buff Rallying Cry"),
    ("RallyingCry", "Warcry Rallying Cry"),
    // P6-11fd.
    // P6-11fg: Pyroclast Mine of Sabotage's exposure, an `AuraDebuff`.
    (
        "PyroclastMineAltX",
        "AuraDebuff Pyroclast Mine Fire Exposure",
    ),
    // Full coverage F1, batch 7: as its variant.
    ("PyroclastMine", "AuraDebuff Pyroclast Mine Fire Exposure"),
    ("AncestralCry", "Buff Ancestral Cry"),
    ("AncestralCry", "Warcry Ancestral Cry"),
    ("InfernalCry", "Buff Infernal Cry"),
    ("InfernalCry", "Warcry Infernal Cry"),
    ("SeismicCry", "Buff Seismic Cry"),
    ("SeismicCry", "Warcry Seismic Cry"),
];

/// Support mods outside the buff the engine models, with why: Guardian's
/// Blessing's reservation of 0 for an aura (`gems::NO_RESERVATION_SUPPORTS`).
/// PoB mods that come with a row's flag and act only through it, by stat
/// and mod name: left out of the row comparison.
const POB_ROW_COMPANIONS: &[(&str, &str)] = &[
    // P6-11fl: Hexpass sets the enemy's `NeverCrit` and the condition of
    // the same name; the condition is read only by mods conditioned on the
    // enemy never critting, which none of the engine's rows are.
    (
        "hexed_enemies_cannot_deal_critical_strikes",
        "Condition:NeverCrit",
    ),
];

const ALLOWED_BLOCKED: &[(&str, &str)] = &[
    // Full coverage F1, batch 4: Smoke Mine's mine duration on its own buff.
    ("SmokeMine", "mineDurationAppliesToSkill"),
    // Full coverage F1, batch 3: Cleave of Rage's double hits when dual
    // wielding are its own hits' (its main-skill path is vetted on its own).
    ("CleaveAltX", "doubleHitsWhenDualWielding"),
    // P6-11fw: a banner's `AuraEffect` MORE, -100 unless planted and per
    // Valour when planted: its rows are reasons when planted
    // (`gems::BANNER_PLANTED_INPUT`), nothing otherwise.
    ("DefianceBanner", "AuraEffect"),
    ("WarBanner", "AuraEffect"),
    // P6-11fv: Bonechill's flag is `gems::BONECHILL_SUPPORT` (the chill as
    // cold damage taken); its chill effect on a chilling area is a
    // `skill-chill-effect` reason (`gems::guaranteed_chill`).
    ("SupportBonechill", "EnemyChillEffect"),
    // Open items: Summon Skitterbots' own chill effect, which its chill
    // override reads (`gems::skitterbots`).
    ("SummonSkitterbots", "EnemyChillEffect"),
    ("SupportBonechill", "supportBonechill"),
    // Open items S2: Unbound Ailments' non-damaging ailment effect, the
    // supported skill's own: read for Summon Skitterbots' auras
    // (`gems::skitterbots`), a `skill-chill-effect` reason on a chilling
    // area (`gems::guaranteed_chill`).
    ("SupportUnboundAilments", "EnemyChillEffect"),
    // P6-11ft: Generosity's aura does not affect you
    // (`gems::AURA_NOT_ON_SELF_SUPPORTS`); its aura effect is the skill's own
    // (`gems::OWN_EFFECT_STATS`).
    ("SupportGenerosity", "auraCannotAffectSelf"),
    // P6-11ft: Manaforged Arrows triggers the skill it supports, and Mirage
    // Archer's mirage uses it; the skill's own kind says what it does.
    (
        "SupportManaforgedArrows",
        "ManaForgedArrowsPercentThreshold",
    ),
    ("SupportManaforgedArrows", "triggeredByManaforged"),
    ("SupportMirageArcher", "triggeredByMirageArcher"),
    // P6-11fs: the skill's own data, beside the main skill no global effect
    // (Cremation's fire rate, Dark Pact's life as damage, Vaal Righteous
    // Fire's burning and sacrifice and its soul key); the Frost enchantment
    // triggers itself.
    ("Cremation", "cremationFireRate"),
    ("Cremation", "cremationFireRateIncrease"),
    ("DarkPact", "lifeDealtAsChaos"),
    ("EnchantmentOfFrostOnKill4", "triggered"),
    ("VaalRighteousFire", "RFMultiplier"),
    ("VaalRighteousFire", "percentSacrificed"),
    (
        "VaalRighteousFire",
        "skillEffectAppliesToSoulGainPrevention",
    ),
    // P6-11fr: Primal Aegis triggers itself (an item's skill), with no
    // stat map.
    ("PrimalAegis", "triggered"),
    // P6-11fn: Ensnaring Arrow's quality (`BuffEffect`): PoB scales a
    // `Debuff` by `DebuffEffect` alone (`CalcPerform.lua` 2589 to 2593).
    ("EnsnaringArrow", "BuffEffect"),
    // P6-11fm: Battlemage's Cry's support triggers the spell it supports
    // (as Automation's); the spell's own kind says what it does.
    ("BattlemagesCrySupport", "triggeredByBattleMageCry"),
    // P6-11fk: Frost Shield's quality, its own chill effect: the engine's
    // guaranteed chill makes it a `skill-chill-effect` reason
    // (`gems::guaranteed_chill`).
    ("FrostShield", "EnemyChillEffect"),
    // Automation's trigger of the skill it supports, whose own kind says
    // what it does.
    ("SupportAutomation", "triggered"),
    // P6-11dy: Autoexertion uses its warcry automatically; the warcry's own
    // kind and Autoexertion's buff rule (`gems::AUTOEXERTION_SUPPORT`) say
    // what it does.
    ("SupportAutoexertion", "triggeredByAutoexertion"),
    ("SupportAutomation", "triggeredByAutomation"),
    // P6-9f: Arrogance's reservation of life instead of mana, which
    // `gems::LIFE_RESERVATION_SUPPORTS` reads (a mod name, not a key).
    ("SupportArrogance", "BloodMagicReserved"),
    ("SupportGuardiansBlessing", "lifeReservationFlat"),
    ("SupportGuardiansBlessing", "lifeReservationPercent"),
    ("SupportGuardiansBlessing", "manaReservationFlat"),
    ("SupportGuardiansBlessing", "manaReservationPercent"),
    // P6-9g: Eternal Blessing's aura reserves nothing, as Guardian's
    // Blessing's (`gems::NO_RESERVATION_SUPPORTS`).
    ("SupportEternalBlessing", "lifeReservationFlat"),
    ("SupportEternalBlessing", "lifeReservationPercent"),
    ("SupportEternalBlessing", "manaReservationFlat"),
    ("SupportEternalBlessing", "manaReservationPercent"),
    // P6-9g: Mark On Hit triggers the mark it supports on hitting a rare or
    // unique enemy; the mark's curse applies as PoB applies it, in a curse
    // slot, whatever triggers it.
    ("SupportMarkOnHit", "triggerMarkOnRareOrUnique"),
    // P6-11ds: Hextouch triggers the hex it supports on hit; the hex's curse
    // applies as PoB applies it, in a curse slot, whatever triggers it, at
    // Hextouch's less curse effect (`gems::HEXTOUCH_CURSE_EFFECT_STAT`).
    ("SupportCurseOnHitCurse", "triggeredByCurseOnHit"),
    // Righteous Fire's own burn (P6-2b): its `SkillData` multipliers make
    // its damage over time when it is the main skill (`poe1::dot`); as
    // another skill only its buff acts.
    ("RighteousFire", "RFESMultiplier"),
    ("RighteousFire", "RFLifeMultiplier"),
    // Molten Shell's reflected fire damage (P6-9e): its own hit's data.
    ("MoltenShell", "moltenShellReflect"),
    // P6-11du: the Vaal auras' soul gain prevention duration, no slice field.
    // P6-11fr: Vaal Blight and Vaal Earthquake, the same soul key.
    ("VaalBlight", "skillEffectAppliesToSoulGainPrevention"),
    ("VaalDiscipline", "skillEffectAppliesToSoulGainPrevention"),
    ("VaalEarthquake", "skillEffectAppliesToSoulGainPrevention"),
    ("VaalHaste", "skillEffectAppliesToSoulGainPrevention"),
    ("VaalMoltenShell", "moltenShellReflect"),
    // P6-9f: inert skills' own data, read only when each is the main skill:
    // Forbidden Rite's damage from life and energy shield and its cost to
    // the caster, the Sentinel's minion level, the Mirage Warriors'
    // trigger, Whirling Blades' double hit when dual wielding.
    ("ForbiddenRite", "SelfDamageTakenES"),
    ("ForbiddenRite", "SelfDamageTakenLife"),
    ("ForbiddenRite", "energyShieldDealtAsChaos"),
    ("ForbiddenRite", "lifeDealtAsChaos"),
    ("ForbiddenRiteAltX", "SelfDamageTakenES"),
    ("ForbiddenRiteAltX", "energyShieldDealtAsChaos"),
    ("SummonSentinelOfRadiance", "minionLevelIsPlayerLevel"),
    ("UniqueMirageWarriors", "triggered"),
    ("UniqueMirageWarriors", "triggeredBySaviour"),
    ("WhirlingBlades", "doubleHitsWhenDualWielding"),
    // A Vaal skill's soul gain prevention duration (P6-9e): no slice field.
    ("VaalMoltenShell", "skillEffectAppliesToSoulGainPrevention"),
    // Open items S3: Spellslinger's support part: `hit::wand_damage_to_spells`
    // reads the wand damage share, `poe1::triggers` the trigger mark.
    ("SupportSpellslinger", "gainPercentBaseWandDamageToSpells"),
    ("SupportSpellslinger", "triggeredBySpellSlinger"),
    // Open items S3: Arcanist Brand's support part, the trigger mark
    // (`poe1::triggers`).
    ("SupportBrandSupport", "triggeredByBrand"),
    // Open items S3: Cast on Death's marks, read by its support's ID
    // (`poe1::triggers`: PoB's stand-in time and `showAverage`).
    ("SupportCastOnDeath", "triggered"),
    // Open items S3, part 7: two skills items grant and trigger, PoB's
    // `triggered` mark (`poe1::triggers` reads the item's line).
    ("BoneNova", "triggered"),
    ("IcicleBurst", "triggered"),
    // Open items S3, part 8: Kitava's Thirst's, Maloney's Mechanism's, and
    // the crafted Focus line's supports and The Hidden Blade's skill, their
    // marks (`poe1::triggers` reads the support or the item's line).
    ("SupportCastOnManaSpent", "triggeredByKitavaThirst"),
    ("SupportTriggerBowSkillOnBowAttack", "triggeredByUnique"),
    ("SupportTriggerSpellFromHelmet", "chanceToTriggerOnFocus"),
    ("UnseenStrike", "triggeredByUnique"),
    ("SupportCastOnDeath", "triggeredOnDeath"),
    // Open items S3, part 5: the item trigger supports' marks, read by
    // the support's ID (`poe1::triggers`: the rotation, the crit chance).
    (
        "SupportTriggerFireSpellOnHit",
        "triggeredBySettlersEnchantTrigger",
    ),
    ("SupportTriggerSpellOnAttack", "triggeredByUnique"),
    ("SupportTriggerSpellOnBowAttack", "triggeredByUnique"),
    (
        "SupportTriggerSpellOnBowAttackFreezeHit",
        "triggeredByUnique",
    ),
    (
        "SupportTriggerSpellOnUnarmedMeleeCriticalHit",
        "triggerOnCrit",
    ),
    (
        "SupportTriggerSpellOnUnarmedMeleeCriticalHit",
        "triggeredBySevenTeachings",
    ),
    (
        "SupportUniqueCosprisMaliceColdSpellsCastOnMeleeCriticalStrike",
        "triggerOnCrit",
    ),
    (
        "SupportUniqueCosprisMaliceColdSpellsCastOnMeleeCriticalStrike",
        "triggeredByCospris",
    ),
    (
        "SupportUniqueMjolnerLightningSpellsCastOnHit",
        "triggeredByMjolner",
    ),
    // The trigger supports' `SkillData` (P6-8a): `poe1::triggers` reads
    // their stats (the chance on crit, the threshold, the triggered marks).
    (
        "SupportAwakenedCastOnCriticalStrike",
        "chanceToTriggerOnCrit",
    ),
    ("SupportCastOnCritTriggered", "triggerOnCrit"),
    ("SupportCastOnCritTriggered", "triggered"),
    ("SupportCastOnCritTriggered", "triggeredByCoc"),
    ("SupportCastOnCritTriggeredPlus", "triggerOnCrit"),
    ("SupportCastOnCritTriggeredPlus", "triggered"),
    ("SupportCastOnCritTriggeredPlus", "triggeredByCoc"),
    ("SupportCastOnCriticalStrike", "chanceToTriggerOnCrit"),
    ("SupportCastWhenDamageTaken", "triggered"),
    ("SupportCastWhenDamageTaken", "triggeredByDamageTaken"),
    ("SupportAwakenedCastWhileChannelling", "triggerTime"),
    ("SupportCastOnMeleeKill", "chanceToTriggerOnMeleeKill"),
    ("SupportCastOnMeleeKillTriggered", "triggered"),
    ("SupportCastOnMeleeKillTriggered", "triggeredByMeleeKill"),
    ("SupportCastOnWardBreak", "chanceToTriggerOnWardBreak"),
    ("SupportCastOnWardBreak", "triggered"),
    ("SupportCastWhileChannelling", "triggerTime"),
    ("SupportCastWhileChannellingTriggered", "triggered"),
    (
        "SupportCastWhileChannellingTriggered",
        "triggeredWhileChannelling",
    ),
    ("SupportCastWhileChannellingTriggeredPlus", "triggered"),
    (
        "SupportCastWhileChannellingTriggeredPlus",
        "triggeredWhileChannelling",
    ),
    // Check 4 (2026-11-26): the crafted socketed-spell trigger, ported as
    // PoB's "trigger craft" (`triggers::Config::SkillUse`).
    ("SupportTriggerSpellOnSkillUse", "triggeredByCraft"),
    // Tempest Shield's counterattack trigger on block (P6-9e): a `SkillData`
    // for attack skills (`SkillType` 2) it triggers, none of its own.
    ("TempestShield", "chanceToTriggerCounterattackOnBlock"),
];

/// Types a modelled support may not add.
const SUPPORT_FORBIDDEN: &[&str] = &[
    "AppliesCurse",
    "Aura",
    "Brand",
    "Buff",
    "CreatesMinion",
    "HasReservation",
    "Herald",
    "Hex",
    "Mark",
    "Minion",
    "ReservationBecomesCost",
    "SummonsTotem",
    "Totem",
    "Trigger",
    "Triggered",
    "Warcry",
];

/// PoB mod names a `NoSlice` buff stat may give: each reaches no slice
/// field (regeneration, recharge, movement, degeneration, leech, freeze,
/// damage taken by you).
const NO_SLICE_NAMES: &[&str] = &[
    // Full coverage F1, batch 4: brand range, a skill's own stage limit,
    // blood charges, and two outputs the slice does not have yet (projectile
    // block, your debuffs' expiry; F14 adds the outputs).
    "BloodChargesMax",
    "BrandAttachmentRange",
    "Multiplier:SnipeStagesMax",
    "ProjectileBlockChance",
    "SelfDebuffExpirationRate",
    // P6-11fx: Sigil of Power's stage limit, read only with its stages.
    "Multiplier:SigilOfPowerMaxStages",
    // P6-11fk: Frost Shield's stage limit, read only with its stages.
    "Multiplier:FrostShieldMaxStages",
    // P6-11ho: Frost Shield's energy shield drain, read only by the net
    // regeneration (`CalcDefence.lua` 1288 to 1292, 3397).
    "EnergyShieldDegen",
    "AreaOfEffect",
    // P6-11fd: Seismic Cry's stun threshold.
    "StunThreshold",
    "ArcaneSurgeManaRegen",
    // Summon Carrion Golem's and Summon Chaos Golem's (P6-9e).
    "Condition:HaveCarrionGolem",
    "Condition:HaveChaosGolem",
    "Condition:HaveColdGolem",
    "Condition:HaveFireGolem",
    "Condition:HaveLightningGolem",
    "Condition:HavePhysicalGolem",
    // Withering Step's Elusive (P6-11aq): Elusive is the `buffElusive`
    // input, a named condition; its effect acts only with it.
    "Condition:CanBeElusive",
    "ElusiveEffect",
    "DamageTakenWhenHit",
    "Dummy",
    // P6-11du: Vaal Discipline's, a `DUMMY` mod PoB's calculation never
    // reads.
    "EnergyShieldRechargeNotDelayedByDamage",
    // Smite's aura's shock chance (P6-8a): the engine applies shock only
    // from a guaranteed source, never a chance (`base_chance_to_shock_%`).
    "EnemyShockChance",
    // Steelskin's bleed avoidance and the guards' absorption (P6-9e).
    "AvoidBleed",
    "GuardAbsorbLimit",
    "GuardAbsorbRate",
    "Multiplier:GuardAbsorbMax",
    // Summon Carrion Golem's added damage for your other minions (P6-9e).
    "MinionModifier",
    // A skill effect duration (Malevolence's, P6-9d).
    "Duration",
    // Purity of Elements' immunity (P6-9): no slice field reads it.
    "ElementalAilmentImmune",
    "FireDegen",
    "EnergyShieldRecharge",
    "FireDamageTakenWhenHit",
    "FreezeImmune",
    "LifeRegen",
    // Open items S2: Petrified Blood's loss over time, which no PoB module
    // reads.
    "LifeLossBelowHalfLost",
    // Enduring Cry's regeneration per warcry power (P6-9d).
    "LifeRegenPercent",
    "ManaRegen",
    "MovementSpeed",
    "PhysicalDamageLifeLeech",
    "PhysicalDamageTakenWhenHit",
    "PhysicalDegen",
    "RallyingCryAllyDamageBonusPer5Power",
    "SelfElementalAilmentDuration",
    "SelfFreezeChance",
    "SelfFreezeDuration",
    // Tempest Shield's shock immunity (P6-9e).
    "ShockImmune",
    "UsesWarcryPower",
];

/// PoB mod names a curse's `NoSlice` stat may give besides
/// [`NO_SLICE_NAMES`] (P6-9b): on the enemy they reach no slice field (its
/// accuracy, damage, action speed, buff duration, shock and freeze).
const ENEMY_NO_SLICE_NAMES: &[&str] = &[
    "Accuracy",
    "BuffExpireFaster",
    // The enemy's own damage (Enfeeble): no field computes the enemy's
    // offence. If one ever does, this name must leave this list.
    "Damage",
    "SelfFreezeChance",
    "SelfFreezeDuration",
    "SelfShockChance",
    "SelfShockDuration",
    "TemporalChainsActionSpeed",
    // The marks' on-kill and on-hit gains and Sniper's Mark's split
    // (P6-9e): no slice field.
    "SelfLifeOnHit",
    "SelfLifeOnKill",
    "SelfManaOnHit",
    "SelfManaOnKill",
    "SelfSplitCount",
];

/// The `GlobalEffect` tag's fields a slice row may have: any other
/// (`effectCond`, `modCond`, `applyNotPlayer`, a stack variable, ...)
/// makes PoB apply the mod only sometimes, which the engine does not model.
const PLAIN_GLOBAL_FIELDS: &[&str] = &["effectName", "effectType", "type"];

/// Types a modelled support may add after all: Momentum makes its skill a
/// buff (its own movement-speed buff, `NoSlice`); Summon Phantasm makes it
/// create its phantasm (`ALLOWED_ADD_MINIONS`; a minion type only counts
/// into named conditions, as an inert skill's may).
const ALLOWED_ADD_TYPES: &[(&str, &str)] = &[
    // P6-11ft: Manaforged Arrows triggers the bow skill it supports.
    ("SupportManaforgedArrows", "Triggered"),
    // P6-11fm: Battlemage's Cry's support triggers the spell it supports;
    // the spell's own kind says what it does.
    ("BattlemagesCrySupport", "Triggered"),
    // Automation triggers the skill it supports (close-out): the skill's
    // own kind says what it does.
    ("SupportAutomation", "Triggered"),
    // P6-11dy: Autoexertion triggers its warcry, which reserves its share
    // (`RESERVING_SUPPORTS`).
    ("SupportAutoexertion", "Triggered"),
    ("SupportAutoexertion", "HasReservation"),
    // Blasphemy makes the hex it supports an aura that reserves (P6-11r,
    // `poe1::gems`): the curse takes the aura priority, and its reservation
    // is Blasphemy's share (`RESERVING_SUPPORTS`).
    ("SupportBlasphemy", "Aura"),
    ("SupportBlasphemy", "HasReservation"),
    // P6-11fq: Eldritch Blasphemy, as Blasphemy.
    ("SupportEldritchBlasphemy", "Aura"),
    ("SupportEldritchBlasphemy", "HasReservation"),
    // The trigger supports the engine ports (P6-8a, `poe1::triggers`): the
    // trigger sets the supported spell's rate.
    ("SupportCastOnCritTriggered", "Triggered"),
    ("SupportCastOnCritTriggeredPlus", "Triggered"),
    ("SupportCastWhenDamageTaken", "Triggered"),
    ("SupportCastOnMeleeKillTriggered", "Triggered"),
    ("SupportCastOnWardBreak", "Triggered"),
    ("SupportCastWhileChannellingTriggered", "Triggered"),
    ("SupportCastWhileChannellingTriggeredPlus", "Triggered"),
    // P6-11ds: Hextouch triggers its hex (see `ALLOWED_BLOCKED`).
    ("SupportCurseOnHitCurse", "Triggered"),
    // P6-9g: Mark On Hit triggers its mark (see `ALLOWED_BLOCKED`).
    ("SupportMarkOnHit", "Triggered"),
    // Open items S3: Spellslinger triggers the spell it supports
    // (`poe1::triggers`), which reserves its level's share
    // (`RESERVING_SUPPORTS`).
    ("SupportSpellslinger", "Triggered"),
    ("SupportSpellslinger", "HasReservation"),
    // Open items S3: Arcanist Brand triggers the spells it supports
    // (`poe1::triggers`).
    ("SupportBrandSupport", "Triggered"),
    // Open items S3: Cast on Death's spell (`poe1::triggers`).
    ("SupportCastOnDeath", "Triggered"),
    // Check 4 (2026-11-26): the crafted socketed-spell trigger.
    ("SupportTriggerSpellOnSkillUse", "Triggered"),
    // Open items S3, part 5: the supports an item's trigger line gives
    // its socketed spells (`poe1::triggers`).
    ("SupportTriggerElementalSpellOnBlock", "Triggered"),
    ("SupportTriggerFireSpellOnHit", "Triggered"),
    ("SupportTriggerSpellOnAttack", "Triggered"),
    ("SupportTriggerSpellOnBowAttack", "Triggered"),
    ("SupportTriggerSpellOnBowAttackFreezeHit", "Triggered"),
    ("SupportTriggerSpellOnUnarmedMeleeCriticalHit", "Triggered"),
    (
        "SupportUniqueCosprisMaliceColdSpellsCastOnMeleeCriticalStrike",
        "Triggered",
    ),
    ("SupportUniqueMjolnerLightningSpellsCastOnHit", "Triggered"),
    ("SupportUniqueVirulenceSpellsCastOnBlock", "Triggered"),
    // Open items S3, part 8.
    ("SupportCastOnManaSpent", "Triggered"),
    ("SupportTriggerBowSkillOnBowAttack", "Triggered"),
    ("SupportTriggerSpellFromHelmet", "Triggered"),
    ("SupportMomentum", "Buff"),
    ("SupportSummonPhantasm", "CreatesMinion"),
];

/// Supports whose level rows carry a mana reservation share, which the
/// engine takes in place of the supported skill's (P6-11r, `poe1::gems`'s
/// reservation, as PoB's `CalcActiveSkill.lua` 516 and 517).
const RESERVING_SUPPORTS: &[&str] = &[
    "SupportAutoexertion",
    "SupportBlasphemy",
    "SupportEldritchBlasphemy",
    // Open items S3: the spell Spellslinger supports reserves its share.
    "SupportSpellslinger",
];

/// Supports that add a minion to the skill they support, and the minion:
/// its own skills grant the character nothing (Summon Phantasm: the
/// phantasm attacks; PoB's minion code counts it for modifiers that read
/// minion counts, which are reasons).
const ALLOWED_ADD_MINIONS: &[(&str, &str)] = &[("SupportSummonPhantasm", "SummonedPhantasm")];

fn global(m: &ModRecord) -> Option<&BTreeMap<String, Value>> {
    m.global_effect()
}

fn ailment_max(name: &str) -> bool {
    name.ends_with("Max")
        && [
            "Shock", "Chill", "Scorch", "Brittle", "Sap", "Freeze", "Ignite", "Bleed", "Poison",
        ]
        .iter()
        .any(|a| name == format!("{a}Max"))
}

/// PoB's negated `AffectedByVaalSmite` condition (Smite's aura).
fn is_not_vaal_smite(t: &BTreeMap<String, Value>) -> bool {
    t.get("type").and_then(Value::as_str) == Some("Condition")
        && t.get("var").and_then(Value::as_str) == Some("AffectedByVaalSmite")
        && t.get("neg") == Some(&Value::Bool(true))
        && t.len() == 3
}

/// PoB's `SkillType.Melee` tag (`SkillType.Melee = 20`, `Data/Global.lua`
/// 237; P6-11dw).
/// PoB's negated `SkillType.SummonsTotem` tag (26), `Flags::SKILL_NOT_TOTEM`
/// (P6-11fo).
fn is_not_totem_skill_type(t: &BTreeMap<String, Value>) -> bool {
    t.get("type").and_then(Value::as_str) == Some("SkillType")
        && t.get("skillType").and_then(Value::as_i64) == Some(26)
        && t.get("neg").and_then(Value::as_bool) == Some(true)
        && t.len() == 3
}

fn is_melee_skill_type(t: &BTreeMap<String, Value>) -> bool {
    t.get("type").and_then(Value::as_str) == Some("SkillType")
        && t.get("skillType").and_then(Value::as_i64) == Some(20)
        && t.len() == 2
}

/// PoB's tag for a `notMinionStat` mod: the actor has no parent.
fn is_not_minion(t: &BTreeMap<String, Value>) -> bool {
    t.get("type").and_then(Value::as_str) == Some("ActorCondition")
        && t.get("actor").and_then(Value::as_str) == Some("parent")
        && t.get("neg") == Some(&Value::Bool(true))
        && t.len() == 3
}

/// PoB's minions' copy of a buff row (the agent list, 2026-11-27: Sigil of
/// Power): a `Multiplier` read from the parent (`actor = "parent"`), the
/// count the config sets on the character. The engine gives a buff's rows
/// to minions through the minion actor with the character's count, so the
/// copy is not a row of its own.
fn is_parent_multiplier(t: &BTreeMap<String, Value>) -> bool {
    t.get("type").and_then(Value::as_str) == Some("Multiplier")
        && t.get("actor").and_then(Value::as_str) == Some("parent")
}

/// A mod in a canonical form both sides share.
fn pob_form(m: &ModRecord, div: Option<f64>, mult: Option<f64>) -> String {
    let flags = m.flags.unwrap_or(0);
    let kw = m.keyword_flags.unwrap_or(0);
    let mut f = Vec::new();
    if flags & 1 != 0 || kw & 0x1_0000 != 0 {
        f.push("attack");
    }
    if flags & 2 != 0 || kw & 0x2_0000 != 0 {
        f.push("spell");
    }
    if flags & 4 != 0 {
        f.push("hit");
    }
    if flags & 16 != 0 {
        f.push("cast");
    }
    if flags & 1024 != 0 {
        f.push("projectile");
    }
    // `ModFlag.Dot` (P6-9d: Malevolence).
    if flags & 8 != 0 {
        f.push("dot");
    }
    // `ModFlag.Area` (P6-11dw: Blood and Sand).
    if flags & 512 != 0 {
        f.push("area");
    }
    // The `Melee` skill type tag (P6-11dw), `Flags::SKILL_MELEE`.
    if m.tags.iter().any(is_melee_skill_type) {
        f.push("skill-melee");
    }
    // `ModFlag.Melee` (P6-11fo: Phase Run).
    if flags & 256 != 0 {
        f.push("melee");
    }
    // `KeywordFlag.Poison` (P6-11fy: Plague Bearer), `Flags::POISON`.
    if kw & 0x20_0000 != 0 {
        f.push("poison");
    }
    // The negated `SummonsTotem` tag (P6-11fo), `Flags::SKILL_NOT_TOTEM`.
    if m.tags.iter().any(is_not_totem_skill_type) {
        f.push("skill-not-totem");
    }
    let rest = flags & !(1 | 2 | 4 | 8 | 16 | 256 | 512 | 1024);
    let rest_kw = kw & !(0x1_0000 | 0x2_0000 | 0x20_0000);
    let mut tags: Vec<String> = m
        .tags
        .iter()
        .filter(|t| t.get("type").and_then(Value::as_str) != Some("GlobalEffect"))
        // `notMinionStat`'s tag (`ActorCondition` `parent`, negated): the
        // mod is not a minion's; every row here is the character's.
        .filter(|t| !is_not_minion(t))
        .filter(|t| !is_melee_skill_type(t))
        .filter(|t| !is_not_totem_skill_type(t))
        // Smite's aura's `AffectedByVaalSmite` condition, negated (P6-8a):
        // `gems::apply` drops Smite's aura while Vaal Smite's applies (open
        // items S2), so the rows carry no condition of their own.
        .filter(|t| !is_not_vaal_smite(t))
        .map(|t| serde_json::to_string(t).unwrap_or_default())
        .collect();
    if let Some(g) = m.global_effect() {
        let extra: BTreeMap<&String, &Value> = g
            .iter()
            .filter(|(k, _)| !PLAIN_GLOBAL_FIELDS.contains(&k.as_str()))
            .collect();
        if !extra.is_empty() {
            tags.push(format!(
                "global {}",
                serde_json::to_string(&extra).unwrap_or_default()
            ));
        }
    }
    // A flag's `true` is the flag itself (P6-11fl: Hexpass's `NeverCrit`).
    if let Some(v) = m
        .value
        .as_ref()
        .filter(|v| !(m.kind == "FLAG" && **v == Value::Bool(true)))
    {
        tags.push(format!("value {v}"));
    }
    format!(
        "{} {} [{}]{}{}{}{}",
        m.name,
        m.kind,
        f.join(","),
        if rest != 0 || rest_kw != 0 {
            format!(" other-flags {rest}/{rest_kw}")
        } else {
            String::new()
        },
        div.map_or(String::new(), |d| format!(" div {d}")),
        mult.map_or(String::new(), |d| format!(" mult {d}")),
        if tags.is_empty() {
            String::new()
        } else {
            format!(" tags {}", tags.join(";"))
        }
    )
}

/// PoB's mod name of one of our quantities, for the rows the tables use.
fn pob_name(q: Quantity) -> String {
    match q {
        Quantity::Accuracy => "Accuracy".into(),
        Quantity::CritChance => "CritChance".into(),
        Quantity::CritMultiplier => "CritMultiplier".into(),
        Quantity::BlockChance => "BlockChance".into(),
        Quantity::DotMultiplier => "DotMultiplier".into(),
        // Punishment's (P6-9e).
        Quantity::Poe1(Poe1Quantity::EnemyDamageTaken) => "DamageTaken".into(),
        // The 1.0 data run: Bloodrend's Fleshrend debuff, on the enemy.
        Quantity::Poe1(Poe1Quantity::EnemyDamageTakenOverTime) => "DamageTakenOverTime".into(),
        // The marks' rows on the enemy (P6-9e).
        Quantity::Poe1(Poe1Quantity::EnemyProjectileDamageTaken) => "ProjectileDamageTaken".into(),
        Quantity::Poe1(Poe1Quantity::EnemyTrapMineDamageTaken) => "TrapMineDamageTaken".into(),
        // P6-11fn: Ensnaring Arrow's.
        Quantity::Poe1(Poe1Quantity::EnemyProjectileAttackDamageTaken) => {
            "ProjectileAttackDamageTaken".into()
        }
        // P6-11fl: Hexpass's, on the enemy.
        Quantity::Poe1(Poe1Quantity::EnemyNeverCrit) => "NeverCrit".into(),
        // P6-11ga: Flame Surge's burning ground.
        Quantity::Poe1(Poe1Quantity::IgniteDpsAsBurningGround) => "IgniteDpsAsBurningGround".into(),
        Quantity::Poe1(Poe1Quantity::EnemyPhysicalDamageReduction) => {
            "PhysicalDamageReduction".into()
        }
        Quantity::Speed => "Speed".into(),
        Quantity::EnergyShield => "EnergyShield".into(),
        Quantity::Armour => "Armour".into(),
        Quantity::Evasion => "Evasion".into(),
        // The character's resistances and their maximums (P6-9: the
        // purities).
        Quantity::Resistance(t) => format!("{}Resist", title(t.name())),
        Quantity::MaximumResistance(t) => format!("{}ResistMax", title(t.name())),
        Quantity::Poe1(Poe1Quantity::EnemyResistance(t)) => format!("{}Resist", title(t.name())),
        Quantity::Poe1(Poe1Quantity::SkillExposure(t)) => format!("{}Exposure", title(t.name())),
        Quantity::Poe1(Poe1Quantity::GainAs(a, b)) => {
            format!("{}DamageGainAs{}", title(a.name()), title(b.name()))
        }
        Quantity::Poe1(Poe1Quantity::EnemyTypeDamageTaken(t)) => {
            format!("{}DamageTaken", title(t.name()))
        }
        Quantity::Poe1(Poe1Quantity::ArcaneSurgeCastSpeed) => "ArcaneSurgeCastSpeed".into(),
        // Flesh and Stone's Sand Stance (P6-11x).
        Quantity::Poe1(Poe1Quantity::SelfDamageTaken(TakenWhen::Hit, TakenOf::All)) => {
            "DamageTakenWhenHit".into()
        }
        // A guard's (P6-11ae).
        Quantity::Poe1(Poe1Quantity::GuardAbsorbRate) => "GuardAbsorbRate".into(),
        Quantity::Poe1(Poe1Quantity::GuardAbsorbLimit | Poe1Quantity::GuardAbsorbPerArmour) => {
            "GuardAbsorbLimit".into()
        }
        Quantity::Poe1(Poe1Quantity::GuardAbsorbMax) => "Multiplier:GuardAbsorbMax".into(),
        // Summon Stone Golem of Safeguarding's (P6-11ar).
        Quantity::Poe1(Poe1Quantity::TakenFromStoneGolem) => "takenFromStoneGolemBeforeYou".into(),
        // P6-11ho: Frost Shield.
        Quantity::Poe1(Poe1Quantity::FrostShieldLife) => "FrostGlobeHealth".into(),
        Quantity::Poe1(Poe1Quantity::FrostShieldShare) => "FrostGlobeDamageMitigation".into(),
        // Arctic Armour's (P6-11z).
        Quantity::Poe1(Poe1Quantity::SelfDamageTaken(TakenWhen::Hit, TakenOf::Type(t))) => {
            format!("{}DamageTakenWhenHit", title(t.name()))
        }
        // Immortal Call's (P6-11dv).
        Quantity::Poe1(Poe1Quantity::SelfDamageTaken(TakenWhen::Always, TakenOf::Type(t))) => {
            format!("{}DamageTaken", title(t.name()))
        }
        Quantity::Poe1(Poe1Quantity::SelfDamageTaken(TakenWhen::Always, TakenOf::Elemental)) => {
            "ElementalDamageTaken".into()
        }
        Quantity::Poe1(Poe1Quantity::SpellBlockChance) => "SpellBlockChance".into(),
        // P6-10b: regeneration.
        Quantity::Poe1(Poe1Quantity::Regen(p)) => format!("{}Regen", title(p.name())),
        Quantity::Poe1(Poe1Quantity::RegenPercent(p)) => format!("{}RegenPercent", title(p.name())),
        Quantity::Poe1(Poe1Quantity::ArcaneSurgeManaRegen) => "ArcaneSurgeManaRegen".into(),
        Quantity::Poe1(Poe1Quantity::EnergyShieldRecharge) => "EnergyShieldRecharge".into(),
        Quantity::Poe1(Poe1Quantity::MovementSpeed) => "MovementSpeed".into(),
        // Open items S2: Vaal Grace's.
        Quantity::Poe1(Poe1Quantity::EvadeChance) => "EvadeChance".into(),
        // Open items S2: Petrified Blood's.
        Quantity::Poe1(Poe1Quantity::ManaCostAsLifeCost) => "ManaCostAsLifeCost".into(),
        Quantity::Poe1(Poe1Quantity::LifeLossBelowHalfPrevented) => {
            "LifeLossBelowHalfPrevented".into()
        }
        // P6-10b parts 11 and 12: a curse's on the enemy.
        Quantity::Poe1(Poe1Quantity::EnemyAccuracy) => "Accuracy".into(),
        Quantity::Poe1(Poe1Quantity::EnemyDamage) => "Damage".into(),
        // The agent list (2026-11-27): a type's degeneration.
        Quantity::Poe1(Poe1Quantity::Degen(t, _)) => format!("{}Degen", title(t.name())),
        // P6-11cv: Temporal Chains' on the enemy.
        Quantity::Poe1(Poe1Quantity::EnemyBuffExpireFaster) => "BuffExpireFaster".into(),
        // P6-11dt: Berserk's rage effect.
        Quantity::Poe1(Poe1Quantity::Stack(
            loom_calc::poe1::stacks::StackKind::Rage,
            loom_calc::poe1::stacks::StackValue::Effect,
        )) => "RageEffect".into(),
        // Full coverage F1, batch 3: a skill's buff that lets you gain rage.
        Quantity::Poe1(Poe1Quantity::Stack(
            loom_calc::poe1::stacks::StackKind::Rage,
            loom_calc::poe1::stacks::StackValue::CanGain,
        )) => "Condition:CanGainRage".into(),
        // P6-10b part 9: leech.
        Quantity::Poe1(Poe1Quantity::DamageLeech(p, source)) => {
            let pool = match p {
                Pool::Life => "Life",
                Pool::Mana => "Mana",
                Pool::EnergyShield => "EnergyShield",
            };
            match source {
                LeechSource::Any => format!("Damage{pool}Leech"),
                LeechSource::Type(t) => format!("{}Damage{pool}Leech", title(t.name())),
                LeechSource::Elemental => format!("ElementalDamage{pool}Leech"),
            }
        }
        Quantity::Damage => "Damage".into(),
        Quantity::AddedDamage(t, b) => {
            let t = t.name();
            let mut c = t.chars();
            let t = c.next().map_or(String::new(), |f| {
                f.to_uppercase().collect::<String>() + c.as_str()
            });
            format!("{t}{}", if b.name() == "min" { "Min" } else { "Max" })
        }
        other => format!("<{other}>"),
    }
}

/// A word with its first letter in upper case.
fn title(word: &str) -> String {
    let mut c = word.chars();
    c.next().map_or(String::new(), |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

/// Rows PoB writes as one mod (close-out): the three elemental
/// resistances as `ElementalResist`, energy shield, armour, and evasion
/// increased as `Defences`.
fn collapse(effects: &[(Quantity, Op, f64, Flags, Flags)]) -> Option<String> {
    use loom_calc::DamageType as D;
    // The engine's marker of an increase shared by armour and evasion
    // (P6-11ek: Iron Reflexes counts it once) is no PoB mod of its own.
    let shared = Quantity::Poe1(Poe1Quantity::ArmourAndEvasionShared);
    let kept: Vec<Row> = effects.iter().copied().filter(|e| e.0 != shared).collect();
    let effects = kept.as_slice();
    let res = |t| Quantity::Poe1(Poe1Quantity::EnemyResistance(t));
    let same = |qs: [Quantity; 3]| {
        effects.len() == 3
            && effects.iter().zip(qs).all(|(e, q)| e.0 == q)
            && effects.iter().all(|e| {
                e.1 == effects[0].1 && e.2 == 1.0 && e.3 == Flags::NONE && e.4 == Flags::NONE
            })
    };
    let kind = effects.first().map(|e| op_name(e.1))?;
    if same([res(D::Fire), res(D::Cold), res(D::Lightning)]) {
        return Some(format!("ElementalResist {kind} []"));
    }
    let own = Quantity::Resistance;
    if same([own(D::Fire), own(D::Cold), own(D::Lightning)]) {
        return Some(format!("ElementalResist {kind} []"));
    }
    let max = Quantity::MaximumResistance;
    if same([max(D::Fire), max(D::Cold), max(D::Lightning)]) {
        return Some(format!("ElementalResistMax {kind} []"));
    }
    if same([Quantity::EnergyShield, Quantity::Armour, Quantity::Evasion]) {
        return Some(format!("Defences {kind} []"));
    }
    None
}

fn op_name(op: Op) -> &'static str {
    match op {
        Op::Base => "BASE",
        Op::Increased => "INC",
        Op::More => "MORE",
        Op::Flag => "FLAG",
        Op::Override => "OVERRIDE",
    }
}

/// One row of a table (`poe1::mapping::HitEffect`).
type Row = (Quantity, Op, f64, Flags, Flags);

/// Our rows of a stat as PoB's mods, with the tags its variant stands for.
fn variant_form(b: &BuffStat, enemy: bool) -> Vec<String> {
    let (rows, suffix): (&[Row], String) = match b {
        BuffStat::Rows(r) => (r, String::new()),
        BuffStat::WhenInput {
            condition, rows, ..
        } => (
            rows,
            format!(" tags global {}", json!({ "effectCond": condition })),
        ),
        BuffStat::BloodStance(rows) => (
            rows,
            format!(" tags global {}", json!({ "effectCond": "BloodStance" })),
        ),
        BuffStat::SandStance(rows) => (
            rows,
            format!(" tags global {}", json!({ "effectCond": "SandStance" })),
        ),
        // A guard's rows (P6-11ae): `unscalable`, Molten Shell's limit per
        // armour with its `PerStat` tag (PoB's export keeps its stat alone).
        BuffStat::Unscalable(rows) => (
            rows,
            if rows
                .iter()
                .any(|r| r.0 == Quantity::Poe1(Poe1Quantity::GuardAbsorbPerArmour))
            {
                format!(
                    " tags {};global {}",
                    json!({ "stat": "Armour", "type": "PerStat" }),
                    json!({ "unscalable": true })
                )
            } else {
                format!(" tags global {}", json!({ "unscalable": true }))
            },
        ),
        // The agent list (2026-11-27): Sigil of Power's less enemy damage.
        BuffStat::AtCount { var, rows, .. } => (
            rows,
            format!(
                " tags {}",
                json!({ "actor": "enemy", "type": "MultiplierThreshold", "var": var })
            ),
        ),
        BuffStat::PerCount { var, rows, .. } => (
            rows,
            format!(" tags {}", json!({ "type": "Multiplier", "var": var })),
        ),
        // PoB's stack variable and limit on the `GlobalEffect` tag (P6-11fn).
        BuffStat::PerStack {
            var, limit, rows, ..
        } => (
            rows,
            format!(
                " tags global {}",
                json!({ "effectStackLimit": limit, "effectStackVar": var })
            ),
        ),
        // The skill's condition at its maximum stages (P6-11gb).
        BuffStat::AtMaxStages {
            condition, rows, ..
        } => (
            rows,
            format!(" tags global {}", json!({ "effectCond": condition })),
        ),
        BuffStat::Threshold(rows) => (
            rows,
            format!(
                " tags {};{}",
                json!({ "stat": "LifeUnreserved", "threshold": 2, "type": "StatThreshold" }),
                json!({ "stat": "Mana", "threshold": 1, "type": "StatThreshold" })
            ),
        ),
        BuffStat::LifeThreshold(rows) => (
            rows,
            format!(
                " tags {}",
                json!({ "stat": "LifeUnreserved", "threshold": 2, "type": "StatThreshold" })
            ),
        ),
        BuffStat::MinionOnly(rows) => (rows, String::new()),
        // The enemy's condition (P6-11ho), negated with `neg`.
        BuffStat::EnemyCheck { var, neg, rows, .. } => (
            rows,
            format!(
                " tags {}",
                if *neg {
                    json!({ "actor": "enemy", "neg": true, "type": "ActorCondition", "var": var })
                } else {
                    json!({ "actor": "enemy", "type": "ActorCondition", "var": var })
                }
            ),
        ),
        // A warcry's rows per power (P6-11bs): PoB's `GlobalEffect` tag
        // carries the step and the cap.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the step and the cap are small whole numbers"
        )]
        BuffStat::PerPower { div, limit, rows } => (
            rows,
            format!(
                " tags global {}",
                json!({ "div": *div as i64, "limit": *limit as i64 })
            ),
        ),
        BuffStat::WhenState { state, var, rows } => (
            rows,
            format!(
                " tags {}{}",
                // A state named `Not<var>` is PoB's condition negated (open
                // items S2: Petrified Blood's `NotLowLife`).
                if *state == format!("Not{var}") {
                    json!({ "neg": true, "type": "Condition", "var": var })
                } else {
                    json!({ "type": "Condition", "var": var })
                },
                // Cyclone's and Petrified Blood's buffs are `unscalable`
                // (P6-8a, open items S2; `poe1::gems::UNSCALABLE`).
                if *var == "ChannellingCyclone"
                    || *state == loom_calc::poe1::conditions::NOT_LOW_LIFE
                {
                    format!(";global {}", json!({ "unscalable": true }))
                } else {
                    String::new()
                }
            ),
        ),
        // Full coverage F3, batch 17: PoB's condition negated (Enfeeble's
        // damage against an enemy that is not rare or unique).
        BuffStat::UnlessState { var, rows, .. } => (
            rows,
            format!(
                " tags {}",
                json!({ "neg": true, "type": "Condition", "var": var })
            ),
        ),
        BuffStat::ConfigIs {
            condition, rows, ..
        }
        | BuffStat::CheckModCond {
            condition, rows, ..
        } => (
            rows,
            format!(" tags global {}", json!({ "modCond": condition })),
        ),
        BuffStat::NoSlice(_)
        | BuffStat::Defence(_)
        | BuffStat::Gated(_)
        | BuffStat::Reason(_)
        | BuffStat::ReasonWhenInput { .. } => {
            return Vec::new();
        }
    };
    // A field's reason marker (P6-10b: warcry power): PoB's mod is not
    // modelled, so there is nothing to compare.
    if rows.iter().all(|r| {
        matches!(
            r.0,
            Quantity::Poe1(
                Poe1Quantity::RegenReason(..)
                    | Poe1Quantity::MovementReason(_)
                    // Frost Shield's energy shield loss (the agent list,
                    // 2026-11-27): the net regeneration fields' reason.
                    | Poe1Quantity::NetRegenReason(_)
            )
        )
    }) {
        return Vec::new();
    }
    if let Some(one) = collapse(rows) {
        return vec![one + &suffix];
    }
    our_form(rows, enemy)
        .into_iter()
        .zip(rows)
        .map(|(f, row)| {
            // Arcane Surge's cast speed: PoB's MAX mod, `unscalable`; the
            // engine keeps the largest (`poe1::buffs`).
            if row.0 == Quantity::Poe1(Poe1Quantity::ArcaneSurgeCastSpeed)
                || row.0 == Quantity::Poe1(Poe1Quantity::ArcaneSurgeManaRegen)
                // P6-11ga: Flame Surge's burning ground, MAX as well.
                || row.0 == Quantity::Poe1(Poe1Quantity::IgniteDpsAsBurningGround)
            {
                return f.replacen(" BASE ", " MAX ", 1)
                    + &format!(" tags global {}", json!({ "unscalable": true }));
            }
            // A degeneration per point of a pool (the agent list,
            // 2026-11-27: Blood Rage, Righteous Fire): PoB's `PerStat` tag,
            // before the variant's tags.
            if let Quantity::Poe1(Poe1Quantity::Degen(_, of)) = row.0 {
                let stat = match of {
                    DegenOf::Flat => None,
                    DegenOf::Life => Some("Life"),
                    DegenOf::EnergyShield => Some("EnergyShield"),
                    DegenOf::Mana => Some("Mana"),
                };
                if let Some(stat) = stat {
                    let per = json!({ "div": 1, "stat": stat, "type": "PerStat" });
                    let mut out = match suffix.strip_prefix(" tags ") {
                        Some(rest) => format!("{f} tags {per};{rest}"),
                        None => format!("{f} tags {per}"),
                    };
                    // Per point of mana PoB also needs mana (Righteous Fire
                    // of Arcane Devotion), which the per-point value implies.
                    if of == DegenOf::Mana {
                        out.push_str(&format!(
                            ";{}",
                            json!({ "stat": "Mana", "threshold": 1, "type": "StatThreshold" })
                        ));
                    }
                    return out;
                }
            }
            f + &suffix
        })
        .collect()
}

/// `enemy`: the rows are a curse's or a debuff's on the enemy, whose added
/// damage, ailment chances, and ailment durations PoB names `Self...`
/// (P6-9b).
fn our_form(effects: &[(Quantity, Op, f64, Flags, Flags)], enemy: bool) -> Vec<String> {
    effects
        .iter()
        .map(|&(q, op, divisor, all, any)| {
            // An effect per herald affecting you (P6-11fz: Herald of the
            // Breach): PoB's `Multiplier` tag `Herald` on the target's mod.
            if let (
                Quantity::Poe1(Poe1Quantity::Stack(
                    loom_calc::poe1::stacks::StackKind::Herald,
                    loom_calc::poe1::stacks::StackValue::Per(p),
                )),
                Op::Base,
            ) = (q, op)
            {
                let (tq, top, tall, tany) = p.target();
                let mut f = our_form(&[(tq, top, divisor, tall | all, tany | any)], enemy);
                for s in &mut f {
                    s.push_str(&format!(
                        " tags {}",
                        json!({ "type": "Multiplier", "var": "Herald" })
                    ));
                }
                return f.remove(0);
            }
            // The enemy's elemental ailment duration (Elemental Weakness,
            // P6-2b): our condition names the ailments PoB's name does.
            let elemental_duration =
                q == Quantity::Poe1(Poe1Quantity::EnemyAilmentDuration) && any == Flags::IGNITE;
            let any = if elemental_duration { Flags::NONE } else { any };
            // A damage type's more or increased (Herald of Purity's
            // `PhysicalDamage` MORE): the type is the name.
            let typed = [
                (Flags::PHYSICAL, "Physical"),
                (Flags::FIRE, "Fire"),
                (Flags::COLD, "Cold"),
                (Flags::LIGHTNING, "Lightning"),
                (Flags::CHAOS, "Chaos"),
            ]
            .into_iter()
            .find(|(f, _)| q == Quantity::Damage && all.contains(*f));
            let (name, all) = match typed {
                Some((f, t)) => (format!("{t}Damage"), all.without(f)),
                None if elemental_duration => ("SelfElementalAilmentDuration".to_owned(), all),
                None => match (q, enemy) {
                    (Quantity::AddedDamage(..), true) => (format!("Self{}", pob_name(q)), all),
                    // Assassin's Mark (P6-9e).
                    (Quantity::CritChance | Quantity::CritMultiplier, true) => {
                        (format!("Self{}", pob_name(q)), all)
                    }
                    (Quantity::Poe1(Poe1Quantity::AilmentChance(a)), true) => {
                        (format!("Self{}Chance", title(a.name())), all)
                    }
                    (Quantity::Poe1(Poe1Quantity::EnemyAilmentDuration), true)
                        if all == Flags::IGNITE || all == Flags::BLEED =>
                    {
                        let a = if all == Flags::IGNITE {
                            "Ignite"
                        } else {
                            "Bleed"
                        };
                        (format!("Self{a}Duration"), Flags::NONE)
                    }
                    _ => (pob_name(q), all),
                },
            };
            let kind = match op {
                Op::Base => "BASE",
                Op::Increased => "INC",
                Op::More => "MORE",
                Op::Flag => "FLAG",
                Op::Override => "OVERRIDE",
            };
            let mut f = Vec::new();
            if all.contains(Flags::ATTACK) {
                f.push("attack");
            }
            if all.contains(Flags::SPELL) {
                f.push("spell");
            }
            if all.contains(Flags::HIT) {
                f.push("hit");
            }
            if all.contains(Flags::CAST) {
                f.push("cast");
            }
            if all.contains(Flags::PROJECTILE) {
                f.push("projectile");
            }
            if all.contains(Flags::DOT) {
                f.push("dot");
            }
            if all.contains(Flags::AREA) {
                f.push("area");
            }
            if all.contains(Flags::SKILL_MELEE) {
                f.push("skill-melee");
            }
            if all.contains(Flags::MELEE) {
                f.push("melee");
            }
            if all.contains(Flags::SKILL_NOT_TOTEM) {
                f.push("skill-not-totem");
            }
            if all.contains(Flags::POISON) {
                f.push("poison");
            }
            let other = !any.is_empty()
                || !(Flags::ATTACK
                    | Flags::SPELL
                    | Flags::HIT
                    | Flags::CAST
                    | Flags::PROJECTILE
                    | Flags::DOT
                    | Flags::AREA
                    | Flags::SKILL_MELEE
                    | Flags::MELEE
                    | Flags::SKILL_NOT_TOTEM
                    | Flags::POISON)
                    .contains(all);
            // Keyword flags PoB writes as numbers (open items: Summon
            // Skitterbots' trap or mine damage, `KeywordFlag.Trap` 0x1000
            // and `Mine` 0x2000, `Data/Global.lua` 149 and 150), when they
            // are a row's only "any" flags and its "all" flags are known.
            let keyword_bits = [
                (Flags::KEYWORD_TRAP, 0x1000_u32),
                (Flags::KEYWORD_MINE, 0x2000),
            ];
            let known_all = (Flags::ATTACK
                | Flags::SPELL
                | Flags::HIT
                | Flags::CAST
                | Flags::PROJECTILE
                | Flags::DOT
                | Flags::AREA
                | Flags::SKILL_MELEE
                | Flags::MELEE
                | Flags::SKILL_NOT_TOTEM
                | Flags::POISON)
                .contains(all);
            let keywords = (known_all
                && !any.is_empty()
                && (Flags::KEYWORD_TRAP | Flags::KEYWORD_MINE).contains(any))
            .then(|| {
                keyword_bits
                    .iter()
                    .filter(|(flag, _)| any.contains(*flag))
                    .map(|(_, bit)| bit)
                    .sum::<u32>()
            });
            let other_text = match keywords {
                Some(bits) => format!(" other-flags 0/{bits}"),
                None if other => " other-flags".to_owned(),
                None => String::new(),
            };
            format!(
                "{} {kind} [{}]{}{}",
                name,
                f.join(","),
                other_text,
                // A divisor of -1 is PoB's `mult = -1` (a "-%" stat).
                if divisor == 1.0 {
                    String::new()
                } else if divisor == -1.0 {
                    " mult -1".to_owned()
                } else {
                    format!(" div {divisor}")
                }
            )
        })
        .collect()
}

fn strings(items: impl IntoIterator<Item = String>) -> Value {
    Value::Array(items.into_iter().map(Value::String).collect())
}

/// What a checked table entry is (P6-9b): a support, an active skill on
/// the character, or a curse or debuff on the enemy (whose rows PoB names
/// `Self...`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Support,
    OnCharacter,
    OnEnemy,
}

/// What a table entry's kind allows: the PoB types it may not have, and
/// whether its own `SkillData` is local to it (an inert entry, full coverage
/// F1: it is used only when the skill is not the main skill).
#[derive(Clone, Copy)]
struct KindRules {
    forbidden: &'static [&'static str],
    inert: bool,
}

fn check_one(
    out: &mut Comparison,
    id: &str,
    skill: &Skill,
    stats: &[(&str, BuffStat)],
    buff: Option<(&str, &str)>,
    rules: KindRules,
    role: Role,
) {
    let KindRules { forbidden, inert } = rules;
    let support = role == Role::Support;
    let enemy = role == Role::OnEnemy;
    let own_effect: Vec<&str> = gems::OWN_EFFECT_STATS.iter().map(|(s, _)| *s).collect();
    // Global stats.
    let pob_global: BTreeSet<String> = skill
        .mods
        .iter()
        .filter(|s| s.mods.iter().any(|m| global(m).is_some()))
        .map(|s| s.stat.clone())
        .collect();
    let ours: BTreeSet<String> = stats
        .iter()
        .filter(|(s, _)| !ENGINE_ONLY_GLOBAL.contains(&(id, *s)))
        .map(|(s, _)| (*s).to_owned())
        .collect();
    out.check(
        TABLE,
        id,
        "global_stats",
        strings(ours),
        strings(pob_global),
    );
    // Buff identity.
    if let Some((name, effect)) = buff {
        let mut pob: BTreeSet<String> = BTreeSet::new();
        for s in &skill.mods {
            for m in &s.mods {
                if let Some(g) = global(m) {
                    let t = g.get("effectType").and_then(Value::as_str).unwrap_or("");
                    let n = g
                        .get("effectName")
                        .and_then(Value::as_str)
                        .or(skill.name.as_deref())
                        .unwrap_or("");
                    pob.insert(format!("{t} {n}"));
                }
            }
        }
        out.check(
            TABLE,
            id,
            "buff",
            {
                let extra: Vec<String> = EXTRA_BUFFS
                    .iter()
                    .filter(|(s, _)| *s == id)
                    .map(|(_, b)| (*b).to_owned())
                    .collect();
                if extra.is_empty() {
                    strings([format!("{effect} {name}")])
                } else {
                    strings(extra)
                }
            },
            strings(pob),
        );
    }
    // `NoSlice` and `Gated` stats: what PoB's mods are, and when.
    for (stat, b) in stats {
        let mods = || {
            skill
                .mods
                .iter()
                .filter(|s| s.stat == *stat)
                .flat_map(|s| s.mods.iter())
        };
        match b {
            BuffStat::NoSlice(_) | BuffStat::Defence(_) => {
                // Only the global mods form the buff; a skill's other mods
                // act on itself (close-out: base mods share the stat "").
                let bad: Vec<String> = mods()
                    .filter(|m| global(m).is_some())
                    .filter(|m| {
                        !NO_SLICE_NAMES.contains(&m.name.as_str())
                            && !(enemy && ENEMY_NO_SLICE_NAMES.contains(&m.name.as_str()))
                    })
                    .map(|m| m.name.clone())
                    .collect();
                out.check(
                    TABLE,
                    id,
                    format!("no_slice.{stat}"),
                    strings(Vec::new()),
                    strings(bad),
                );
            }
            BuffStat::Gated(cond)
            | BuffStat::WhenInput {
                condition: cond, ..
            } => {
                let conds: BTreeSet<String> = mods()
                    .map(|m| {
                        global(m)
                            .and_then(|g| g.get("effectCond"))
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned()
                    })
                    .collect();
                out.check(
                    TABLE,
                    id,
                    format!("gated.{stat}"),
                    strings([(*cond).to_owned()]),
                    strings(conds),
                );
            }
            BuffStat::Reason(_)
            | BuffStat::ReasonWhenInput { .. }
            | BuffStat::Rows(_)
            | BuffStat::BloodStance(_)
            | BuffStat::SandStance(_)
            | BuffStat::Unscalable(_)
            | BuffStat::PerCount { .. }
            | BuffStat::PerStack { .. }
            | BuffStat::AtMaxStages { .. }
            | BuffStat::AtCount { .. }
            | BuffStat::CheckModCond { .. }
            | BuffStat::Threshold(_)
            | BuffStat::LifeThreshold(_)
            | BuffStat::WhenState { .. }
            | BuffStat::UnlessState { .. }
            | BuffStat::MinionOnly(_)
            | BuffStat::PerPower { .. }
            | BuffStat::EnemyCheck { .. }
            | BuffStat::ConfigIs { .. } => {}
        }
    }
    // Rows.
    for (stat, b) in stats {
        let ours = variant_form(b, enemy);
        if ours.is_empty() {
            continue;
        }
        let pob: Vec<String> = skill
            .mods
            .iter()
            .filter(|s| s.stat == *stat)
            .flat_map(|s| {
                s.mods
                    .iter()
                    .filter(|m| !POB_ROW_COMPANIONS.contains(&(*stat, m.name.as_str())))
                    .filter(|m| !m.tags.iter().any(is_parent_multiplier))
                    .map(move |m| pob_form(m, s.div, s.mult))
            })
            .collect();
        out.check(
            TABLE,
            id,
            format!("row.{stat}"),
            strings(ours),
            strings(pob),
        );
    }
    // Blocked mods outside the buff.
    let mut blocked = Vec::new();
    for s in &skill.mods {
        for m in &s.mods {
            if global(m).is_some() {
                continue;
            }
            let key = m
                .value_fields
                .as_ref()
                .and_then(|v| v.get("key"))
                .and_then(Value::as_str);
            // A gem's own buff or aura effect stat is read by the engine.
            if own_effect.contains(&s.stat.as_str()) {
                continue;
            }
            if key.is_some_and(|k| ALLOWED_BLOCKED.contains(&(id, k)))
                || ALLOWED_BLOCKED.contains(&(id, m.name.as_str()))
            {
                continue;
            }
            // Full coverage F1 (2026-12-01): an inert skill's `SkillData`
            // sets its own skill data, which only its own calculation reads,
            // and an inert entry is used only when the skill is not the main
            // skill (its main-skill path is vetted on its own: `hit::READ_*`).
            let bad = BLOCKED_NAMES.contains(&m.name.as_str())
                || ailment_max(&m.name)
                || (m.name == "SkillData"
                    && !inert
                    && !key.is_some_and(|k| DISPLAY_KEYS.contains(&k)));
            if bad {
                blocked.push(format!(
                    "{}:{} {}{}",
                    s.stat,
                    m.name,
                    m.kind,
                    key.map_or(String::new(), |k| format!(" {k}"))
                ));
            }
        }
    }
    out.check(TABLE, id, "blocked", strings(Vec::new()), strings(blocked));
    // Types.
    let types = if support {
        &skill.add_types
    } else {
        &skill.types
    };
    let bad: Vec<String> = types
        .iter()
        .filter(|t| forbidden.contains(&t.as_str()))
        .filter(|t| !ALLOWED_ADD_TYPES.contains(&(id, t.as_str())))
        .filter(|t| !ALLOWED_TYPES.contains(&(id, t.as_str())))
        .cloned()
        .collect();
    out.check(TABLE, id, "types", strings(Vec::new()), strings(bad));
    out.check(
        TABLE,
        id,
        "is_trigger",
        json!(ALLOWED_ADD_TYPES.contains(&(id, "Triggered")) && support),
        json!(skill.is_trigger),
    );
    let allowed: Vec<String> = ALLOWED_ADD_MINIONS
        .iter()
        .filter(|(s, _)| *s == id)
        .map(|(_, m)| (*m).to_owned())
        .collect();
    out.check(
        TABLE,
        id,
        "add_minions",
        strings(allowed),
        strings(skill.add_minions.clone()),
    );
    if !support {
        let minions = if ALLOWED_MINIONS.contains(&id) {
            Vec::new()
        } else {
            skill.minions.clone()
        };
        out.check(TABLE, id, "minions", strings(Vec::new()), strings(minions));
    } else {
        let percent: Vec<String> = skill
            .levels
            .iter()
            .filter(|(_, l)| {
                l.mana_reservation_percent.is_some() || l.life_reservation_percent.is_some()
            })
            .map(|(k, _)| k.clone())
            .collect();
        let percent = if RESERVING_SUPPORTS.contains(&id) {
            Vec::new()
        } else {
            percent
        };
        out.check(
            TABLE,
            id,
            "level_reservation",
            strings(Vec::new()),
            strings(percent),
        );
    }
}

/// Compares every table entry the bundle has (`effects`: its granted
/// effect IDs; an entry the bundle lacks can act on no build) with PoB's
/// export (module docs).
pub fn compare_gem_effects(out: &mut Comparison, export: &Export, effects: &BTreeSet<&str>) {
    for (id, kind) in gems::SKILLS {
        if !effects.contains(id) {
            continue;
        }
        let Some(skill) = export.skills.get(*id) else {
            out.check(TABLE, id, "row", json!("present"), Value::Null);
            continue;
        };
        let forbidden = match kind {
            Kind::Inert => INERT_FORBIDDEN,
            Kind::Buff { .. } => BUFF_FORBIDDEN,
            Kind::Debuff { .. } => DEBUFF_FORBIDDEN,
            Kind::Curse { .. } => CURSE_FORBIDDEN,
            Kind::Warcry { .. } => WARCRY_FORBIDDEN,
        };
        let buff = kind.buff().map(|(effect, name)| (name, effect));
        let role = if matches!(kind, Kind::Curse { .. } | Kind::Debuff { .. }) {
            Role::OnEnemy
        } else {
            Role::OnCharacter
        };
        let rules = KindRules {
            forbidden,
            inert: matches!(kind, Kind::Inert),
        };
        check_one(out, id, skill, kind.stats(), buff, rules, role);
    }
    for (id, stats) in gems::SUPPORTS {
        if !effects.contains(id) {
            continue;
        }
        // A support acting through the hex it supports checks its curse
        // rows (P6-11fl, `gems::CURSE_SUPPORTS`).
        let stats = gems::CURSE_SUPPORTS
            .iter()
            .find(|(s, _)| s == id)
            .map_or(*stats, |(_, s)| *s);
        let Some(skill) = export.skills.get(*id) else {
            out.check(TABLE, id, "row", json!("present"), Value::Null);
            continue;
        };
        check_one(
            out,
            id,
            skill,
            stats,
            None,
            KindRules {
                forbidden: SUPPORT_FORBIDDEN,
                inert: false,
            },
            Role::Support,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PoB's Precision as the export writes it (the parts the check reads).
    fn precision() -> Value {
        json!({
            "name": "Precision",
            "stats": ["accuracy_rating", "skill_buff_grants_critical_strike_chance_+%"],
            "types": ["Aura", "Buff", "HasReservation", "Spell"],
            "constant_stats": {}, "quality_stats": {}, "levels": {},
            "minions": {}, "add_types": {}, "add_minions": {}, "is_trigger": false,
            "mods": [
                {"stat": "accuracy_rating", "own": true, "mods": [
                    {"name": "Accuracy", "type": "BASE", "flags": 0, "keywordFlags": 0,
                     "tags": [{"type": "GlobalEffect", "effectType": "Aura"}]}]},
                {"stat": "skill_buff_grants_critical_strike_chance_+%", "own": true, "mods": [
                    {"name": "CritChance", "type": "INC", "flags": 0, "keywordFlags": 0,
                     "tags": [{"type": "GlobalEffect", "effectType": "Aura"}]}]},
                {"stat": "", "own": true, "mods": [
                    {"name": "SkillData", "type": "LIST", "value_fields": {"key": "radius", "value": 40}, "tags": {}}]}
            ]
        })
    }

    fn export(skill: Value) -> Export {
        let doc = json!({
            "format": super::super::pob::FORMAT,
            "pob": {"version": "2.67.2"},
            "tree_version": "3_29",
            "skill_types": {},
            "skills": {"Precision": skill},
            "gems": {}, "bases": {}, "base_requirements": {}, "flasks": {}, "minions": {}, "minion_mods": {}, "minion_templates": {}, "duplicates": {"mod_lists": {}, "templates": {}}, "mods": {},
            "monster_tables": {}, "game_constants": {},
            "character_constants": {}, "monster_constants": {}, "bosses": {}, "pantheons": {}, "jewel_radii": {}, "flavour_text": {},
            "cluster_jewels": {"jewels": {}, "notable_sort_order": {}, "keystones": {}, "orbit_offsets": {}},
            "tree": {"classes": {}, "nodes": {}}
        });
        super::super::pob::parse(&serde_json::to_vec(&doc).unwrap()).unwrap()
    }

    fn run(skill: Value) -> Comparison {
        let mut out = Comparison::default();
        compare_gem_effects(&mut out, &export(skill), &BTreeSet::from(["Precision"]));
        out
    }

    fn fields(out: &Comparison) -> Vec<String> {
        out.differences.iter().map(|d| d.field.clone()).collect()
    }

    #[test]
    fn the_table_should_equal_pobs_precision() {
        let out = run(precision());
        assert_eq!(out.differences, []);
        assert!(out.tables[TABLE].compared > 5);
    }

    #[test]
    fn a_changed_row_a_new_global_stat_or_a_blocked_mod_should_differ() {
        let mut s = precision();
        s["mods"][0]["mods"][0]["type"] = json!("INC");
        assert_eq!(fields(&run(s)), ["row.accuracy_rating"]);

        let mut s = precision();
        s["mods"][0]["mods"][0]["tags"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type": "Condition", "var": "x"}));
        assert_eq!(fields(&run(s)), ["row.accuracy_rating"], "another tag");

        let mut s = precision();
        s["mods"][2]["mods"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "AuraEffect", "type": "INC", "tags": {}}));
        assert_eq!(fields(&run(s)), ["blocked"]);

        let mut s = precision();
        s["mods"][2]["mods"][0]["value_fields"]["key"] = json!("manaReservationFlat");
        assert_eq!(
            fields(&run(s)),
            ["blocked"],
            "a SkillData key that is not local"
        );

        let mut s = precision();
        s["mods"][2]["mods"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "Life", "type": "BASE", "tags": [{"type": "GlobalEffect", "effectType": "Buff"}]}));
        assert_eq!(
            fields(&run(s)),
            ["global_stats", "buff"],
            "a global base mod"
        );

        let mut s = precision();
        s["types"].as_array_mut().unwrap().push(json!("Warcry"));
        s["minions"] = json!(["X"]);
        assert_eq!(fields(&run(s)), ["types", "minions"]);
    }

    #[test]
    fn an_entry_the_bundle_lacks_should_not_be_compared() {
        let mut out = Comparison::default();
        compare_gem_effects(&mut out, &export(precision()), &BTreeSet::new());
        assert!(out.tables.is_empty());
        let mut out = Comparison::default();
        let doc = export(precision());
        let mut empty = doc;
        empty.skills.clear();
        compare_gem_effects(&mut out, &empty, &BTreeSet::from(["Precision"]));
        assert_eq!(fields(&out), ["row"], "a modelled skill PoB lacks");
    }

    #[test]
    fn our_form_should_name_pobs_mods() {
        assert_eq!(
            pob_name(Quantity::AddedDamage(
                loom_calc::DamageType::Cold,
                loom_calc::Bound::Min
            )),
            "ColdMin"
        );
        assert_eq!(
            our_form(
                &[(
                    Quantity::Speed,
                    Op::Increased,
                    1.0,
                    Flags::CAST,
                    Flags::NONE
                )],
                false
            ),
            ["Speed INC [cast]"]
        );
        assert!(ailment_max("ShockMax"));
        assert!(!ailment_max("ColdMax"));
    }
}
