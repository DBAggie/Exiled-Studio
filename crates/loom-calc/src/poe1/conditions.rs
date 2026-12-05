//! Named conditions the config settles (Phase 3 plan, step 8; P3-8n):
//! PoB's condition checks that only modifiers read, settled from the
//! active config set as [`super::states`] settles the weapon conditions.
//!
//! **PoB v2.67.2** (`Modules/ConfigOptions.lua`): each check option's
//! `apply` adds a `Condition:<name>` flag (the enemy's for an enemy
//! condition), conditioned on `Condition:Combat` or `Condition:Effective`,
//! both on in PoB's main view, and `BuildModList` applies a check only
//! when it is on (`Classes/ConfigTab.lua`). So an unset or `false` check
//! is a settled `false` (none of these is a `defaultState = true` option,
//! which PoB saves only when off: those are `config::DEFAULT_ON`):
//! - `conditionShockedEnemyRecently`: `ShockedEnemyRecently` (1340);
//! - `conditionShatteredEnemyRecently`: `ShatteredEnemyRecently` (1331);
//! - `conditionAtCloseRange`: `AtCloseRange` (1765);
//! - `conditionBlockedRecently`, `conditionBlockedAttackRecently`,
//!   `conditionBlockedSpellRecently`: `BlockedRecently`, set by any of the
//!   three (1410 to 1420; P6-11g), and the last two's own
//!   `BlockedAttackRecently` and `BlockedSpellRecently`;
//! - `conditionOnBurningGround`: `OnBurningGround` (1163; P6-11w; its
//!   implied `Burning` is the UI's alone);
//! - `conditionFullLife`: `FullLife` (174; P6-11ai; Chaos Inoculation's
//!   too, `states`' since P6-11ej);
//! - `conditionEnemyFullLife`: the enemy's `FullLife` (1774);
//! - `conditionEnemyBurning`, `conditionEnemyIgnited`: the enemy's `Burning`
//!   (1849, 1852; P6-11dk): an ignited enemy is burning (`implyCond`, and
//!   `CalcSetup.lua` 72's `Burning` flag from `Ignited`);
//! - `conditionEnemyLowLife`: the enemy's `LowLife` (1777; P6-9e, read by
//!   Punishment's hex, `gems::SKILLS`);
//! - `conditionEnemyRareOrUnique`: the enemy's `RareOrUnique` (2057), which
//!   the `Boss`, `Pinnacle`, and `Uber` boss kinds also set (2095, 2129,
//!   2162; the kind as [`super::enemy`] reads it, PoB's default
//!   `Pinnacle` too);
//! - `buffArcaneSurge`: `Condition:ArcaneSurge` (1002), which
//!   `CalcPerform.lua` (686) turns into `AffectedByArcaneSurge` (the buff's
//!   own effect is [`super::buffs`]');
//! - `conditionFocused`: `Focused` (992; P6-11gk), which no skill or
//!   modifier PoB reads sets;
//! - `conditionUsedMinionSkillRecently`: `UsedMinionSkillRecently` (1526;
//!   P6-11cm), which `CalcPerform.lua` (249) also sets from the main skill
//!   ([`used_minion_skill`]). Its implied `UsedSkillRecently` is the UI's.
//!
//! A value of another type (PoB would read it otherwise) leaves the
//! condition unsettled, so an effect that needs it is a reason, and
//! [`handles`] leaves the input to `collect`'s `unmodelled-config`.
//!
//! The modifiers that read these conditions are mapping rows with a state
//! (`mapping::STATE_ROWS`). A W2 row's `SetsCondition` sets one of them
//! after the checks (Phasing, Fortified; full coverage F4, batches 10
//! and 11: `poe1::states::modifier_conditions`). A condition a mapped
//! modifier can also set (being on consecrated ground while stationary)
//! is not settled here: its input stays in `config::NAMED_ONLY`.

use std::collections::BTreeMap;

use loom_domain::{ConfigInputKind, ConfigSet, ConfigValue};

use super::config::last_input as last;
use super::enemy::{self, BossKind};
use crate::condition::ConditionKey;
use crate::input::CalcInput;

/// "if you've used a Minion Skill Recently" (PoB's `UsedMinionSkillRecently`;
/// P6-11cm): its check, or the main skill (module docs).
pub const USED_MINION_SKILL_RECENTLY: &str = "UsedMinionSkillRecently";
/// "if you've Attacked Recently" (PoB's `AttackedRecently`; P6-11em): its
/// check (`ConfigOptions.lua` 1485), or a main skill that attacks
/// ([`main_skill_recently`]).
pub const ATTACKED_RECENTLY: &str = "AttackedRecently";
/// "if you've Cast a Spell Recently" (PoB's `CastSpellRecently`; P6-11em):
/// its check (1489), or a main skill that is a spell and no attack.
pub const CAST_SPELL_RECENTLY: &str = "CastSpellRecently";

/// "if you've Consumed a corpse Recently" (PoB's `ConsumedCorpseRecently`;
/// P6-11gp): its check, or the check of a corpse consumed in the past 2
/// seconds (`implyCond`, `ConfigOptions.lua` 1599 to 1603).
pub const CONSUMED_CORPSE_RECENTLY: &str = "ConsumedCorpseRecently";

/// "#% chance to gain Arcane Surge when you Kill an Enemy" (P6-11gs).
pub const ARCANE_SURGE_ON_KILL_STAT: &str = "gain_arcane_surge_on_kill_chance_%";

/// The count of corpses consumed recently (P6-11gp), which sets
/// [`CONSUMED_CORPSE_RECENTLY`] too.
pub const CORPSES_CONSUMED_INPUT: &str = "multiplierCorpseConsumedRecently";

/// "while on Caustic Ground" (PoB's `OnCausticGround`; P6-11gp): its check
/// (`ConfigOptions.lua` 1157).
pub const ON_CAUSTIC_GROUND: &str = "OnCausticGround";

/// Ngamahu's Flames' Magmatic Strikes (PoB's `NgamahuFlamesAdvance`;
/// P6-11gp): its check (`ConfigOptions.lua` 1469).
pub const NGAMAHU_FLAMES_ADVANCE: &str = "NgamahuFlamesAdvance";

/// "while not Ignited, Frozen or Shocked" (P6-11gp): the engine's key for
/// PoB's condition that none of `Ignited`, `Frozen`, `Shocked` holds
/// (`ModParser.lua`'s `neg` `varList`), settled from their checks
/// ([`settle`]).
pub const NOT_IGNITED_FROZEN_SHOCKED: &str = "NotIgnitedFrozenShocked";

/// The checks that set `Ignited`, `Frozen`, or `Shocked` on you
/// (`ConfigOptions.lua` 1171, 1181, 1193, 1199).
const IGNITED_FROZEN_SHOCKED_INPUTS: [&str; 4] = [
    "conditionFrozen",
    "conditionIgnited",
    "conditionOnShockedGround",
    "conditionShocked",
];

/// "if you've cast Elemental Weakness in the past 10 seconds" (PoB's
/// `SelfCastElementalWeakness`; P6-11gz): [`self_cast`]'s.
pub const SELF_CAST_ELEMENTAL_WEAKNESS: &str = "SelfCastElementalWeakness";
/// "if you've cast Flammability in the past 10 seconds" (P6-11gz).
pub const SELF_CAST_FLAMMABILITY: &str = "SelfCastFlammability";
/// "if you've cast Frostbite in the past 10 seconds" (P6-11gz).
pub const SELF_CAST_FROSTBITE: &str = "SelfCastFrostbite";
/// "if you've cast Conductivity in the past 10 seconds" (P6-11gz).
pub const SELF_CAST_CONDUCTIVITY: &str = "SelfCastConductivity";

/// The state key of a curse cast by you (PoB's `SelfCast<Curse>`, the name
/// without spaces).
#[must_use]
pub fn self_cast(curse: &str) -> String {
    format!("SelfCast{}", curse.replace(' ', ""))
}

/// "while Focused" (PoB's `Focused`; P6-11gk): its check alone
/// (`ConfigOptions.lua` 992).
pub const FOCUSED: &str = "Focused";

/// "if you've used a Life Flask in the past 10 seconds", "during effect of
/// any Life Flask" (PoB's `UsingLifeFlask`; P6-11cq): from the active
/// flasks ([`super::flasks::using_life_flask`]).
pub const USING_LIFE_FLASK: &str = "UsingLifeFlask";

/// "during any Flask Effect" (PoB's `UsingFlask`; P6-11dz): its check
/// `conditionUsingFlask`, or an active flask
/// ([`super::flasks::using_flask`]).
pub const USING_FLASK: &str = "UsingFlask";

/// "while you are affected by a Herald" (PoB's `AffectedByHerald`;
/// P6-11ct): a herald among the skills (`CalcPerform.lua` 2117 to 2120,
/// [`super::gems::herald_and_aura_counts`]).
pub const AFFECTED_BY_HERALD: &str = "AffectedByHerald";

/// The enemy is cursed (PoB's enemy `Cursed`; P6-11cu): its check, or a
/// curse the gem table applies ([`super::gems::curses_enemy`]).
pub const ENEMY_CURSED: &str = "Enemy:Cursed";

/// The enemy is marked (PoB's enemy `Marked`, set only by a mark in a
/// curse slot; P6-11de): [`super::gems::marks_enemy`], unsettled when the
/// slots' priorities decide. No config check sets it.
pub const ENEMY_MARKED: &str = "Enemy:Marked";

/// The enemy is burning (PoB's enemy `Burning`; P6-11dk): its check, or
/// the ignited check (an ignited enemy burns).
pub const ENEMY_BURNING: &str = "Enemy:Burning";

/// The enemy is bleeding (PoB's enemy `Bleeding`, set only by its config
/// check `conditionEnemyBleeding`, `ConfigOptions.lua`; P6-11dp).
pub const ENEMY_BLEEDING: &str = "Enemy:Bleeding";

/// The enemy's conditions set only by their config checks (close-out M1;
/// `ConfigOptions.lua`): poisoned (1798), taunted (1840), frozen (1898),
/// shocked (1917; PoB also shocks it with Skitterbots, an unmodelled
/// skill), ignited (1852), and on consecrated ground (1986).
pub const ENEMY_POISONED: &str = "Enemy:Poisoned";
/// The count of poisons on the enemy (`ConfigOptions.lua` 1801), which
/// also poisons it at 1 or more ([`ENEMY_POISONED`]).
pub const POISON_ON_ENEMY_INPUT: &str = "multiplierPoisonOnEnemy";
/// The count of bleeds on the enemy (`ConfigOptions.lua` 1687; full
/// coverage F3), which also makes it bleed ([`ENEMY_BLEEDING`]) and takes
/// the place of the bleed's stacks (`ailment::damaging`).
pub const BLEEDS_ON_ENEMY_INPUT: &str = "multiplierBleedsOnEnemy";
/// See [`ENEMY_POISONED`].
pub const ENEMY_TAUNTED: &str = "Enemy:Taunted";
/// "Enemies Taunted by your Warcries" (close-out M5; PoB's enemy
/// `Taunted` with `UsedWarcryRecently`): both settled true, else false
/// when either is false.
pub const ENEMY_TAUNTED_BY_WARCRY: &str = "Enemy:Taunted+UsedWarcryRecently";
/// See [`ENEMY_POISONED`].
pub const ENEMY_FROZEN: &str = "Enemy:Frozen";
/// See [`ENEMY_POISONED`].
pub const ENEMY_SHOCKED: &str = "Enemy:Shocked";
/// See [`ENEMY_POISONED`].
pub const ENEMY_IGNITED: &str = "Enemy:Ignited";
/// See [`ENEMY_POISONED`].
pub const ENEMY_ON_CONSECRATED_GROUND: &str = "Enemy:OnConsecratedGround";

/// "while on Full Energy Shield" (close-out M1; PoB's `FullEnergyShield`,
/// set only by its check, `ConfigOptions.lua` 186).
pub const FULL_ENERGY_SHIELD: &str = "FullEnergyShield";

/// "if you've Consumed a corpse in the past 2 seconds" (PoB's
/// `ConsumedCorpseInPast2Sec`; P6-11gp, a const since close-out M1).
pub const CONSUMED_CORPSE_IN_PAST_2_SEC: &str = "ConsumedCorpseInPast2Sec";

/// "if you've Hit with a Spell Recently" (close-out M1; PoB's
/// `HitSpellRecently`): its check (`ConfigOptions.lua` 1236), or a main
/// skill that hits as a spell and is no trap, mine, or totem
/// (`CalcPerform.lua` 259 to 263; [`main_skill_recently`]).
pub const HIT_SPELL_RECENTLY: &str = "HitSpellRecently";
/// "if your Totems have Hit with a Spell Recently" (close-out M1; its
/// check, `ConfigOptions.lua` 1295).
pub const TOTEMS_HIT_SPELL_RECENTLY: &str = "TotemsHitSpellRecently";
/// PoB's `varList` of [`HIT_SPELL_RECENTLY`] and
/// [`TOTEMS_HIT_SPELL_RECENTLY`] (close-out M1): either holds.
pub const HIT_SPELL_BY_YOU_OR_TOTEMS: &str = "HitSpellRecently|TotemsHitSpellRecently";

/// "while affected by Malevolence" (close-out M1): one of
/// [`AFFECTED_BY`]'s, named for the curse limit's reader
/// (`poe1::gems`).
pub const AFFECTED_BY_MALEVOLENCE: &str = "AffectedByMalevolence";

/// The enemy is blinded (PoB's enemy `Blinded`, from its config check
/// `conditionEnemyBlinded`, `ConfigOptions.lua` 1835; P6-11hr). PoB's
/// other sources are modifiers giving the enemy the condition, unmapped
/// stats, so reasons.
pub const ENEMY_BLINDED: &str = "Enemy:Blinded";

/// The enemy is maimed (PoB's enemy `Maimed`, set only by its config check
/// `conditionEnemyMaimed`, `ConfigOptions.lua` 1825; P6-11ec).
pub const ENEMY_MAIMED: &str = "Enemy:Maimed";

/// The check of [`USED_MINION_SKILL_RECENTLY`].
pub const USED_MINION_SKILL_INPUT: &str = "conditionUsedMinionSkillRecently";

/// "if you have Shocked an Enemy Recently".
pub const SHOCKED_ENEMY_RECENTLY: &str = "ShockedEnemyRecently";
/// "if you've Shattered an Enemy Recently".
pub const SHATTERED_ENEMY_RECENTLY: &str = "ShatteredEnemyRecently";
/// "at Close Range".
pub const AT_CLOSE_RANGE: &str = "AtCloseRange";
/// "while stationary" (PoB's `Condition:Stationary`, set when the config's
/// `conditionStationary` count is above 0; P6-10b).
pub const STATIONARY: &str = "Stationary";
/// "if you've stopped taking Damage Over Time Recently" (P6-10b).
pub const STOPPED_TAKING_DOT_RECENTLY: &str = "StoppedTakingDamageOverTimeRecently";
/// "if you've Blocked Recently" (P6-11g).
pub const BLOCKED_RECENTLY: &str = "BlockedRecently";
/// "if you haven't Blocked Recently": [`BLOCKED_RECENTLY`] negated,
/// unsettled when it is (P6-11eg).
pub const NOT_BLOCKED_RECENTLY: &str = "NotBlockedRecently";
/// "if you haven't dealt a Critical Strike Recently": [`CRIT_RECENTLY`]
/// negated, unsettled when it is (P6-11fb).
pub const NOT_CRIT_RECENTLY: &str = "NotCritRecently";
/// "if you haven't Killed Recently": [`KILLED_RECENTLY`] negated,
/// unsettled when it is (P6-11fb).
pub const NOT_KILLED_RECENTLY: &str = "NotKilledRecently";
/// "if you've Summoned a Totem Recently" (PoB's `SummonedTotemRecently`;
/// P6-11hu): its check (`ConfigOptions.lua` 1109), or a main skill that
/// is a totem (`CalcPerform.lua` 265 to 267, [`summoned_totem`]).
pub const SUMMONED_TOTEM_RECENTLY: &str = "SummonedTotemRecently";
/// "Disable Emperor's Vigilance Bypass" (PoB's `Condition:EVBypass`,
/// `ConfigOptions.lua` 245; P6-11hy).
pub const EV_BYPASS: &str = "EVBypass";
/// [`EV_BYPASS`] negated (P6-11hy): Emperor's Vigilance's lines need it.
pub const NOT_EV_BYPASS: &str = "NotEVBypass";
/// The main skill is used by you: not of the `SummonsTotem`,
/// `RemoteMined`, or `Trapped` type (with its supports' added types),
/// and not the mirage's (P6-11hv; PoB's negated `SkillType` list and
/// negated `usedByMirage` of Ancestral Bond's "You can't deal Damage with
/// Skills yourself", `ModParser.lua` 5252). Settled from the main skill
/// ([`skill_used_by_you`]).
pub const SKILL_USED_BY_YOU: &str = "SkillUsedByYou";
/// "against Enemies that are on Full Life": the enemy's `FullLife`.
pub const ENEMY_FULL_LIFE: &str = "Enemy:FullLife";
/// The enemy is on low life: the enemy's `LowLife` (P6-9e).
pub const ENEMY_LOW_LIFE: &str = "Enemy:LowLife";
/// "against Enemies that are not on Low Life": [`ENEMY_LOW_LIFE`] negated,
/// unsettled when it is (P6-11ik; PoB's negated `ActorCondition`).
pub const ENEMY_NOT_LOW_LIFE: &str = "Enemy:NotLowLife";
/// "while there is at most one Rare or Unique Enemy nearby" (P6-11ik;
/// PoB's `AtMostOneNearbyRareOrUniqueEnemy`, which the config's count sets
/// when at most 1, `ConfigOptions.lua` 1230): false without the count.
pub const AT_MOST_ONE_RARE_OR_UNIQUE_NEARBY: &str = "AtMostOneNearbyRareOrUniqueEnemy";
/// "while there are at least two Rare or Unique Enemies nearby" (P6-11ik;
/// PoB's `MultiplierThreshold` `NearbyRareOrUniqueEnemies` 2): the
/// config's count at least 2, false without it.
pub const AT_LEAST_TWO_RARE_OR_UNIQUE_NEARBY: &str = "AtLeastTwoNearbyRareOrUniqueEnemies";
/// "against Unique Enemies": the enemy's `RareOrUnique`.
pub const ENEMY_RARE_OR_UNIQUE: &str = "Enemy:RareOrUnique";
/// "while a Rare or Unique Enemy is Nearby" (P6-10b; PoB's enemy
/// `ActorCondition` on either `NearbyRareOrUniqueEnemy` or `RareOrUnique`,
/// `ModParser.lua` 1776): the enemy's [`ENEMY_RARE_OR_UNIQUE`], or the
/// config's count of nearby rare or unique enemies at least 1
/// (`ConfigOptions.lua` 1231).
pub const ENEMY_RARE_OR_UNIQUE_NEARBY: &str = "Enemy:RareOrUniqueNearby";

/// The config's count of nearby rare or unique enemies.
pub const NEARBY_RARE_OR_UNIQUE_INPUT: &str = "multiplierNearbyRareOrUniqueEnemies";
/// "if you've dealt a Critical Strike Recently" (PoB's `CritRecently`,
/// from `conditionCritRecently`, `ConfigOptions.lua` 1240; close-out).
pub const CRIT_RECENTLY: &str = "CritRecently";
/// "while Leeching" (P6-11bv; PoB's `Leeching`: the config's four
/// leeching checks, `ConfigOptions.lua` 1068 to 1081; since the agent list
/// also [`LEECH_AT_FULL_LIFE_STATS`] and [`LEECH_AT_FULL_ES_STATS`]).
pub const LEECHING: &str = "Leeching";
/// "while Leeching Energy Shield" (P6-11bv).
pub const LEECHING_ENERGY_SHIELD: &str = "LeechingEnergyShield";
/// "while Leeching Life" (P6-11bv).
pub const LEECHING_LIFE: &str = "LeechingLife";
/// "Life Leech effects are not removed when Unreserved Life is Filled"
/// (PoB's `CanLeechLifeOnFullLife`, `ModParser.lua` 2998, 2999): leeching
/// life always (`CalcPerform.lua` 873 to 876), unless [`GHOST_REAVER_STAT`].
pub const LEECH_AT_FULL_LIFE_STATS: [&str; 1] = ["life_leech_does_not_stop_at_full_life"];
/// "Leech Energy Shield instead of Life" (PoB's `GhostReaver`,
/// `ModParser.lua` 2306).
pub const GHOST_REAVER_STAT: &str = "leech_energy_shield_instead_of_life";
/// "Energy Shield Leech effects are not removed when Energy Shield is
/// Filled" and its attacks form (PoB's `CanLeechEnergyShieldOnFullEnergyShield`,
/// `ModParser.lua` 3000, 3013): leeching energy shield always (877 to
/// 880).
pub const LEECH_AT_FULL_ES_STATS: [&str; 2] = [
    "energy_shield_leech_does_not_stop_on_full_energy_shield",
    "energy_shield_leech_from_attacks_does_not_stop_on_full_energy_shield",
];
/// "while you have Arcane Surge" (PoB's `AffectedByArcaneSurge`).
pub const ARCANE_SURGE: &str = "AffectedByArcaneSurge";

/// Blood Stance (PoB's `Condition:BloodStance`, on unless Sand Stance,
/// `CalcSetup.lua` 538; the agent list, 2026-11-27): settled from the
/// config's `bloodSandStance` ([`super::gems::STANCE_INPUT`]), Blood unless
/// it is `SAND`.
pub const BLOOD_STANCE: &str = "BloodStance";
/// Sand Stance (PoB's `Condition:SandStance` from `bloodSandStance` `SAND`,
/// `ConfigOptions.lua` 643 to 646).
pub const SAND_STANCE: &str = "SandStance";
/// "if you've changed Stance recently" (PoB's `ChangedStanceRecently`,
/// from the config's `changedStance`, `ConfigOptions.lua` 648; the agent
/// list, 2026-11-27).
pub const CHANGED_STANCE_RECENTLY: &str = "ChangedStanceRecently";

/// "if you've been Hit Recently" (PoB's `BeenHitRecently`, from
/// `conditionBeenHitRecently` or a `multiplierBeenHitRecently` above 0;
/// P6-10b part 13).
pub const BEEN_HIT_RECENTLY: &str = "BeenHitRecently";
/// "if you haven't been Hit Recently": [`BEEN_HIT_RECENTLY`] negated.
pub const NOT_HIT_RECENTLY: &str = "NotBeenHitRecently";
/// "if you've Killed Recently" (PoB's `KilledRecently`, from
/// `conditionKilledRecently`; P6-11p).
pub const KILLED_RECENTLY: &str = "KilledRecently";
/// "when you Kill a Rare or Unique Enemy" (PoB's `KilledUniqueEnemy`, from
/// `conditionKilledUniqueEnemy`, `ConfigOptions.lua` 1631; P6-11if).
pub const KILLED_UNIQUE_ENEMY: &str = "KilledUniqueEnemy";
/// "while moving" (PoB's `Moving`, from `conditionMoving`; P6-10b part 13).
pub const MOVING: &str = "Moving";
/// "while on Burning Ground" (PoB's `OnBurningGround`, from
/// `conditionOnBurningGround`, `ConfigOptions.lua` 1163; P6-11w).
pub const ON_BURNING_GROUND: &str = "OnBurningGround";
/// "while on Full Life" (PoB's `FullLife`, from `conditionFullLife`,
/// `ConfigOptions.lua` 174; P6-11ai). PoB sets it otherwise only for Chaos
/// Inoculation (`CalcPerform.lua` 79 to 83), which `states` reads from the
/// allocated keystone (P6-11ej).
pub const FULL_LIFE: &str = "FullLife";
/// "when on Low Life" (PoB's `LowLife`, from `conditionLowLife`,
/// `ConfigOptions.lua` 177; P6-11ei). PoB sets it from no other source in
/// its calc modules: life reserved past the threshold (`CalcPerform.lua`
/// 546) reads `LowLifePercentage` for display only.
pub const LOW_LIFE: &str = "LowLife";
/// "while not on Low Life": [`LOW_LIFE`] negated (open items S2: Petrified
/// Blood's life cost, PoB's `Condition` `LowLife` with `neg`).
pub const NOT_LOW_LIFE: &str = "NotLowLife";
/// "while Ignited" (PoB's `Ignited`, from `conditionIgnited`,
/// `ConfigOptions.lua` 1181; P6-11ei). It implies `Burning`
/// (`CalcSetup.lua` 88; full coverage F3).
pub const IGNITED: &str = "Ignited";
/// "while Poisoned" on you (PoB's `Poisoned`; full coverage F3): its check
/// `conditionPoisoned`, or a count of poisons on you of at least 1
/// (`CalcSetup.lua` 89, `PoisonStack`), [`COUNTS_SETTING`].
pub const POISONED: &str = "Poisoned";
/// "while you have unbroken Ward" (PoB's `UnbrokenWard`; full coverage F3):
/// its check, which PoB also sets from an active Iron Flask that refills
/// on Ward break (`CalcPerform.lua` 1852 to 1860) and from "Ward does not
/// break during Flask effect" (`ModParser.lua` 5137). The engine models
/// neither, so an active flask leaves it unsettled ([`settle`]).
pub const UNBROKEN_WARD: &str = "UnbrokenWard";
/// "while using a Tincture" (PoB's `UsingTincture`; full coverage F3): its
/// check, which PoB also sets from an active tincture (`CalcPerform.lua`
/// 1983). The engine models no tincture, so an active one leaves it
/// unsettled ([`settle`]).
pub const USING_TINCTURE: &str = "UsingTincture";
/// The count of hits taken recently, which sets [`BEEN_HIT_RECENTLY`]
/// above 0 (`ConfigOptions.lua`).
pub const HIT_RECENTLY_COUNT_INPUT: &str = "multiplierBeenHitRecently";
/// The count of enemies killed recently, which sets [`KILLED_RECENTLY`]
/// above 0 (`ConfigOptions.lua`).
pub const KILLED_RECENTLY_COUNT_INPUT: &str = "multiplierKilledRecently";
/// "if you've used a Warcry Recently" (PoB's `UsedWarcryRecently`, from
/// `conditionUsedWarcryRecently` or a `multiplierWarcryUsedRecently` above
/// 0, `ConfigOptions.lua` 1558, 1612; P6-11ev).
pub const USED_WARCRY_RECENTLY: &str = "UsedWarcryRecently";
/// "if you've Warcried in the past 8 seconds" (PoB's
/// `UsedWarcryInPast8Seconds`; P6-11hz): its check
/// (`ConfigOptions.lua` 1563), or [`USED_WARCRY_RECENTLY`] and its count,
/// which imply it (1558, 1612).
pub const USED_WARCRY_IN_PAST_8_SECONDS: &str = "UsedWarcryInPast8Seconds";
/// The count of warcries used recently, which sets
/// [`USED_WARCRY_RECENTLY`] above 0.
pub const WARCRY_RECENTLY_COUNT_INPUT: &str = "multiplierWarcryUsedRecently";

/// The auras whose `AffectedBy<Name>` condition a row reads (P6-11o),
/// each with its condition: PoB sets it while the aura affects the
/// character (`CalcPerform.lua` 2417 to 2419; a Vaal aura's too, its name
/// without "Vaal "). Settled from the gem table's auras
/// ([`super::gems::affected_by`]).
pub const AFFECTED_BY: [(&str, &str); 8] = [
    ("Anger", "AffectedByAnger"),
    ("Determination", "AffectedByDetermination"),
    ("Grace", "AffectedByGrace"),
    ("Hatred", "AffectedByHatred"),
    ("Malevolence", AFFECTED_BY_MALEVOLENCE),
    ("Precision", "AffectedByPrecision"),
    ("Pride", "AffectedByPride"),
    ("Wrath", "AffectedByWrath"),
];

/// PoB's `Condition:Lifetap`, from its config check `buffLifetap`
/// (`ConfigOptions.lua`; P6-10b part 8: Lifetap's more damage while
/// buffed).
pub const LIFETAP: &str = "Lifetap";

/// PoB's `Condition:ChannellingCyclone`, from its config check
/// `channellingCycloneCheck` (`ConfigOptions.lua` 375; P6-8a: Cyclone's
/// movement speed buff, `poe1::gems`).
pub const CHANNELLING_CYCLONE: &str = "ChannellingCyclone";

/// PoB's `Condition:Phasing`, from its config check `buffPhasing`
/// (`ConfigOptions.lua` 1025; open items S3, part 8: The Hidden Blade).
pub const PHASING: &str = "Phasing";

/// PoB's `Condition:Fortified`, from its config check `buffFortification`
/// (`ConfigOptions.lua` 1062) or a stat ("You have your maximum
/// Fortification"); `CalcSetup.lua` 94 turns it into the `Fortified` flag
/// that gives the stacks (`CalcPerform.lua` 668 to 696; full coverage F4,
/// batch 11).
pub const FORTIFIED: &str = "Fortified";

/// "while Channelling" (PoB's `Channelling`; full coverage F3): its check
/// (`ConfigOptions.lua` 1294), a channelling count above 0 (1297), or a
/// channelled main skill (`CalcPerform.lua` 376).
pub const CHANNELLING: &str = "Channelling";
/// "while you have a Totem" (PoB's `HaveTotem`; F3): its check (1140) or a
/// totem main skill (`CalcPerform.lua` 386).
pub const HAVE_TOTEM: &str = "HaveTotem";
/// "if your Totems have Hit Recently" (PoB's `TotemsHitRecently`; F3): its
/// check (1326) or a totem main skill that hits (`CalcPerform.lua` 389).
pub const TOTEMS_HIT_RECENTLY: &str = "TotemsHitRecently";
/// "if you've Triggered a Trap Recently" (PoB's `TriggeredTrapsRecently`;
/// F3): its check (1619) or a trap main skill (`CalcPerform.lua` 399).
pub const TRIGGERED_TRAPS_RECENTLY: &str = "TriggeredTrapsRecently";
/// "if you've used a Movement Skill Recently" (PoB's
/// `UsedMovementSkillRecently`; F3): its check (1582), the travel and Dash
/// checks (1571, 1576), or a movement main skill (`CalcPerform.lua` 367).
pub const USED_MOVEMENT_SKILL_RECENTLY: &str = "UsedMovementSkillRecently";
/// "if you've used a Vaal Skill Recently" (PoB's `UsedVaalSkillRecently`;
/// F3): its check (1586) or a Vaal main skill (`CalcPerform.lua` 373).
pub const USED_VAAL_SKILL_RECENTLY: &str = "UsedVaalSkillRecently";
/// "if you've used a Skill Recently" (PoB's `UsedSkillRecently`; F3): its
/// check (1519), the checks whose `apply` also adds it (cold, fire,
/// movement, travel, Dash, Vaal, retaliation), or a count of skills or
/// warcries used recently above 0 (1522, 1612). The main skill does not
/// set it in PoB.
pub const USED_SKILL_RECENTLY: &str = "UsedSkillRecently";
/// The count of skills used recently, which sets [`USED_SKILL_RECENTLY`]
/// above 0 (`ConfigOptions.lua` 1522).
pub const SKILLS_USED_RECENTLY_INPUT: &str = "multiplierSkillUsedRecently";

/// A list option: its input, PoB's default value, and each value with the
/// condition it sets ([`LISTS`]).
pub type ListOption = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// PoB's list options that only set conditions (full coverage F3;
/// `ConfigOptions.lua` 217, 224, 1474, 1481, 1498): each input, PoB's
/// default value (an unsaved option takes it, `ConfigTab.lua` 675 to 682),
/// and each value with the condition it sets; sorted by input (a test).
/// Only parsed lines and skill data read the conditions.
pub const LISTS: &[ListOption] = &[
    // The armour calculation mode (`ConfigOptions.lua` 233; no default, so
    // unsaved it sets nothing). Only PoB's `ArmourDefense` rows read its
    // conditions (`ModParser.lua` 2493 to 2520, `CalcDefence.lua` 1632 to
    // 1634), whose stats are all unmapped (reasons of their own).
    (
        "armourCalculationMode",
        "MIN",
        &[("AVERAGE", "ArmourAvg"), ("MAX", "ArmourMax")],
    ),
    (
        "buffConflux",
        "0",
        &[
            ("ALL", "ChillingConflux"),
            ("ALL", "IgnitingConflux"),
            ("ALL", "ShockingConflux"),
            ("CHILLING", "ChillingConflux"),
            ("IGNITING", "IgnitingConflux"),
            ("SHOCKING", "ShockingConflux"),
        ],
    ),
    (
        "buffHeartstopper",
        "0",
        &[
            ("AVERAGE", "HeartstopperAVERAGE"),
            ("DOT", "HeartstopperDOT"),
            ("HIT", "HeartstopperHIT"),
        ],
    ),
    (
        "buffPendulum",
        "0",
        &[
            ("AREA", "PendulumOfDestructionAreaOfEffect"),
            ("DAMAGE", "PendulumOfDestructionElementalDamage"),
        ],
    ),
    (
        "lifeRegenMode",
        "MIN",
        &[
            ("AVERAGE", "LifeRegenBurstAvg"),
            ("FULL", "LifeRegenBurstFull"),
        ],
    ),
    (
        "resourceGainMode",
        "AVERAGE",
        &[
            ("AVERAGE", "AverageResourceGain"),
            ("MAX", "MaxResourceGain"),
        ],
    ),
];

/// The counts that also set a condition (full coverage F3): the input, the
/// condition, and the least count that sets it (`ConfigOptions.lua` 1284,
/// 1336, 1346, 1555, 1665; a count of 0 is not applied, `ConfigTab.lua`
/// 1147). Each condition has its check in [`CHECKS`], or-ed with it; the
/// multiplier is `stacks::NAMED_COUNTS`'.
pub const COUNTS_SETTING: &[(&str, &str, f64)] = &[
    ("multiplierCritRecently", "SkillCritRecently", 1.0),
    (
        "multiplierEnduranceChargesLostRecently",
        "LostEnduranceChargeInPast8Sec",
        f64::MIN_POSITIVE,
    ),
    (
        "multiplierHitsSuppressedRecently",
        "SuppressedRecently",
        f64::MIN_POSITIVE,
    ),
    (
        "multiplierMinionsKilledRecently",
        "MinionsKilledRecently",
        f64::MIN_POSITIVE,
    ),
    ("multiplierPoisonOnSelf", POISONED, 1.0),
    (
        "multiplierTotemsKilledRecently",
        "TotemsKilledRecently",
        f64::MIN_POSITIVE,
    ),
];

/// Siphoning Trap's count of affected enemies, which sets
/// `SiphoningTrapSiphoning` whatever its value (`ConfigOptions.lua` 648,
/// untagged); no check sets it.
pub const SIPHONING_TRAP_INPUT: &str = "siphoningTrapAffectedEnemies";

/// The check inputs and the condition each sets (module docs), sorted by
/// input (a test checks); an input may set several, and several inputs
/// one: the condition holds when any of its inputs is on (P6-11g).
pub const CHECKS: &[(&str, &str)] = &[
    // Full coverage F3: PoB's check sets `Condition:BrandLastHalf` alone; only parsed lines
    // and skill data read it.
    ("BrandsInLastHalf", "BrandLastHalf"),
    // Full coverage F3: PoB's check sets `Condition:BrandLastHalf` alone; only parsed lines
    // and skill data read it.
    ("BrandsInLastQuarter", "BrandLastHalf"),
    // Full coverage F3: PoB's check sets `Condition:BrandLastQuarter` alone; only parsed lines
    // and skill data read it.
    ("BrandsInLastQuarter", "BrandLastQuarter"),
    // Full coverage F3: PoB's check sets `Condition:Disgorged` alone; only parsed lines
    // and skill data read it.
    ("Disgorged", "Disgorged"),
    // P6-11hy: Emperor's Vigilance's bypass disabled.
    ("EVBypass", EV_BYPASS),
    // Full coverage F3: PoB's check sets `Condition:LostNonVaalBuffRecently` alone; only parsed lines
    // and skill data read it.
    ("LostNonVaalBuffRecently", "LostNonVaalBuffRecently"),
    // Full coverage F3: its check, or the main skill (`settle`).
    ("TriggeredTrapsRecently", TRIGGERED_TRAPS_RECENTLY),
    // Full coverage F3: PoB's check sets `Condition:Unbound` alone; only parsed lines
    // and skill data read it.
    ("Unbound", "Unbound"),
    // Full coverage F3: PoB's check sets `Condition:AnimatingLingeringBlades` alone; only parsed lines
    // and skill data read it.
    ("animateWeaponLingeringBlade", "AnimatingLingeringBlades"),
    // Full coverage F3: PoB's check sets `Condition:AviansFlightActive` alone; only parsed lines
    // and skill data read it.
    ("aspectOfTheAvianAviansFlight", "AviansFlightActive"),
    // Full coverage F3: PoB's check sets `Condition:AviansMightActive` alone; only parsed lines
    // and skill data read it.
    ("aspectOfTheAvianAviansMight", "AviansMightActive"),
    // Full coverage F3: PoB's check sets `Condition:CatsAgilityActive` alone; only parsed lines
    // and skill data read it.
    ("aspectOfTheCatCatsAgility", "CatsAgilityActive"),
    // Full coverage F3: PoB's check sets `Condition:CatsStealthActive` alone; only parsed lines
    // and skill data read it.
    ("aspectOfTheCatCatsStealth", "CatsStealthActive"),
    // Full coverage F3: PoB's check sets `Condition:BloodSacramentReservationEHP` alone; only parsed lines
    // and skill data read it.
    (
        "bloodSacramentReservationEHP",
        "BloodSacramentReservationEHP",
    ),
    ("buffArcaneSurge", ARCANE_SURGE),
    // Full coverage F3: PoB's check sets `Condition:BastionOfHopeActive` alone; only parsed lines
    // and skill data read it.
    ("buffBastionOfHope", "BastionOfHopeActive"),
    // Full coverage F3: PoB's check sets `Condition:Divinity` alone; only parsed lines
    // and skill data read it.
    ("buffDivinity", "Divinity"),
    // Full coverage F4, batch 11: Fortified, which a stat can set too
    // (`poe1::states::modifier_conditions`); the stacks read it
    // (`poe1::enemy_hit::fortification_stacks`).
    ("buffFortification", FORTIFIED),
    ("buffLifetap", LIFETAP),
    // P6-11gp: Magmatic Strikes.
    ("buffNgamahuFlamesAdvance", NGAMAHU_FLAMES_ADVANCE),
    // Open items S3, part 8: phasing (The Hidden Blade's trigger,
    // `poe1::triggers`, and the "while Phasing" lines).
    ("buffPhasing", PHASING),
    // Full coverage F3: PoB's check sets `Condition:CarrionEqualChaosGolem` alone; only parsed lines
    // and skill data read it.
    ("carrionGolemEqualsChaosGolem", "CarrionEqualChaosGolem"),
    // The agent list (2026-11-27): a stance changed recently.
    ("changedStance", CHANGED_STANCE_RECENTLY),
    ("channellingCycloneCheck", CHANNELLING_CYCLONE),
    // Full coverage F3: PoB's check sets `Condition:ChaosEqualStoneGolem` alone; only parsed lines
    // and skill data read it.
    ("chaosGolemEqualsStoneGolem", "ChaosEqualStoneGolem"),
    // Full coverage F3: PoB's check sets `Condition:CombatRushActive` alone; only parsed lines
    // and skill data read it.
    ("closeCombatCombatRush", "CombatRushActive"),
    ("conditionAtCloseRange", AT_CLOSE_RANGE),
    // P6-11em: attacked recently; the main skill too (`settle`).
    ("conditionAttackedRecently", ATTACKED_RECENTLY),
    // Full coverage F3: PoB's check sets `Condition:BeenCritRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionBeenCritRecently", "BeenCritRecently"),
    // Full coverage F3: PoB's check sets `Condition:BeenHitByAttackRecently` alone; only parsed lines
    // and skill data read it.
    (
        "conditionBeenHitByAttackRecently",
        "BeenHitByAttackRecently",
    ),
    ("conditionBeenHitRecently", BEEN_HIT_RECENTLY),
    ("conditionBeenSavageHitRecently", BEEN_HIT_RECENTLY),
    // Full coverage F3: PoB's check sets its condition and `BeenHitRecently`.
    ("conditionBeenSavageHitRecently", "BeenSavageHitRecently"),
    // Full coverage F3: PoB's check sets the enemy's condition alone (`Effective`); only parsed
    // lines and skill data read it.
    (
        "conditionBetweenYouAndLinkedTarget",
        "Enemy:BetweenYouAndLinkedTarget",
    ),
    ("conditionBlockedAttackRecently", "BlockedAttackRecently"),
    ("conditionBlockedAttackRecently", BLOCKED_RECENTLY),
    // Full coverage F3: PoB's check sets `Condition:BlockedHitFromUniqueEnemyInPast10Sec` alone; only parsed lines
    // and skill data read it.
    (
        "conditionBlockedHitFromUniqueEnemyInPast10Sec",
        "BlockedHitFromUniqueEnemyInPast10Sec",
    ),
    ("conditionBlockedRecently", BLOCKED_RECENTLY),
    ("conditionBlockedSpellRecently", BLOCKED_RECENTLY),
    ("conditionBlockedSpellRecently", "BlockedSpellRecently"),
    // Full coverage F3: PoB's check sets its condition alone (`ConfigOptions.lua` 1209 to 1250);
    // only parsed lines read it.
    ("conditionBrittle", "Brittle"),
    // Full coverage F3: PoB's check sets its condition alone (`ConfigOptions.lua` 1209 to 1250);
    // only parsed lines read it.
    ("conditionBurning", "Burning"),
    // Full coverage F3: PoB's check sets `Condition:CastLast1Seconds` alone; only parsed lines
    // and skill data read it.
    ("conditionCastLast1Seconds", "CastLast1Seconds"),
    // Full coverage F3: PoB's check sets `Condition:CastMarkRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionCastMarkRecently", "CastMarkRecently"),
    // P6-11em: cast a spell recently; the main skill too (`settle`).
    ("conditionCastSpellRecently", CAST_SPELL_RECENTLY),
    // Full coverage F3: PoB's check sets `Condition:StanceChangeLastSecond` alone; only parsed lines
    // and skill data read it.
    ("conditionChangedStanceLastSecond", "StanceChangeLastSecond"),
    // Full coverage F3: its check, or the main skill (`settle`).
    ("conditionChannelling", CHANNELLING),
    // Full coverage F3: PoB's check sets `Condition:Consumed12SteelShardsRecently` alone; only parsed lines
    // and skill data read it.
    (
        "conditionConsumed12SteelShardsRecently",
        "Consumed12SteelShardsRecently",
    ),
    // Full coverage F3: PoB's check sets `Condition:Consumed8SteelShardsRecently` alone; only parsed lines
    // and skill data read it.
    (
        "conditionConsumed8SteelShardsRecently",
        "Consumed8SteelShardsRecently",
    ),
    // P6-11gp: a corpse consumed recently (the past 2 seconds implies it).
    (
        "conditionConsumedCorpseInPast2Sec",
        CONSUMED_CORPSE_IN_PAST_2_SEC,
    ),
    (
        "conditionConsumedCorpseInPast2Sec",
        CONSUMED_CORPSE_RECENTLY,
    ),
    ("conditionConsumedCorpseRecently", CONSUMED_CORPSE_RECENTLY),
    ("conditionCritRecently", CRIT_RECENTLY),
    // Full coverage F3: PoB's check sets `Condition:CritWithHeraldSkillRecently` alone; only parsed lines
    // and skill data read it.
    (
        "conditionCritWithHeraldSkillRecently",
        "CritWithHeraldSkillRecently",
    ),
    // Full coverage F3: PoB's check sets `Condition:CursedEnemyRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionCursedEnemyRecently", "CursedEnemyRecently"),
    ("conditionEnemyBleeding", ENEMY_BLEEDING),
    // P6-11hr: blinded, for the rows against a blinded enemy (the blind's
    // less evasion is `damage_taken`'s).
    ("conditionEnemyBlinded", ENEMY_BLINDED),
    ("conditionEnemyBurning", ENEMY_BURNING),
    // Full coverage F3: chilled by your hits sets the enemy's chill
    // (`super::damage_taken::chilled`) and `ChilledByYourHits`, which
    // only parsed lines read.
    ("conditionEnemyChilledByYourHits", "Enemy:ChilledByYourHits"),
    ("conditionEnemyCursed", ENEMY_CURSED),
    // Close-out M1: the enemy frozen.
    ("conditionEnemyFrozen", ENEMY_FROZEN),
    ("conditionEnemyFullLife", ENEMY_FULL_LIFE),
    // Full coverage F3: PoB's check sets the enemy's condition alone (`Effective`); only parsed
    // lines and skill data read it.
    ("conditionEnemyHaveEnergyShield", "Enemy:HaveEnergyShield"),
    // P6-11dk: an ignited enemy is burning (`implyCond`).
    ("conditionEnemyIgnited", ENEMY_BURNING),
    // Close-out M1: and ignited.
    ("conditionEnemyIgnited", ENEMY_IGNITED),
    // Full coverage F3: PoB's check sets the enemy's condition alone (`Effective`); only parsed
    // lines and skill data read it.
    ("conditionEnemyInChillingArea", "Enemy:InChillingArea"),
    // Full coverage F3: PoB's check sets the enemy's condition alone (`Effective`); only parsed
    // lines and skill data read it.
    (
        "conditionEnemyLifeHigherThanPlayer",
        "Enemy:HigherLifePercentThanPlayer",
    ),
    ("conditionEnemyLowLife", ENEMY_LOW_LIFE),
    ("conditionEnemyMaimed", ENEMY_MAIMED),
    // Close-out M1: the enemy on consecrated ground, poisoned, shocked,
    // taunted.
    (
        "conditionEnemyOnConsecratedGround",
        ENEMY_ON_CONSECRATED_GROUND,
    ),
    // Full coverage F3: PoB's check sets the enemy's condition alone (`Effective`); only parsed
    // lines and skill data read it.
    ("conditionEnemyOnFungalGround", "Enemy:OnFungalGround"),
    // Full coverage F3: on shocked ground the enemy is shocked
    // (`implyCond`; its effect `super::damage_taken::shock`'s) and
    // `OnShockedGround`, which only parsed lines and Shock Ground's skills
    // read (`super::buffs::SKILL_CHECKS`).
    ("conditionEnemyOnShockedGround", "Enemy:OnShockedGround"),
    ("conditionEnemyOnShockedGround", ENEMY_SHOCKED),
    // Full coverage F3: PoB's check sets the enemy's condition alone (`Effective`); only parsed
    // lines and skill data read it.
    ("conditionEnemyPacified", "Enemy:Pacified"),
    ("conditionEnemyPoisoned", ENEMY_POISONED),
    ("conditionEnemyRareOrUnique", ENEMY_RARE_OR_UNIQUE),
    ("conditionEnemyShocked", ENEMY_SHOCKED),
    // Full coverage F3: PoB's check sets the enemy's condition alone (`Effective`); only parsed
    // lines and skill data read it.
    ("conditionEnemyStunned", "Enemy:Stunned"),
    ("conditionEnemyTaunted", ENEMY_TAUNTED),
    // Full coverage F3: PoB's check sets `Condition:EnergyShieldRechargePastTwoSec` alone; only parsed lines
    // and skill data read it.
    (
        "conditionEnergyShieldRechargePastTwoSec",
        "EnergyShieldRechargePastTwoSec",
    ),
    // Full coverage F3: PoB's check sets `Condition:EnergyShieldRechargeRecently` alone; only parsed lines
    // and skill data read it.
    (
        "conditionEnergyShieldRechargeRecently",
        "EnergyShieldRechargeRecently",
    ),
    // P6-11gk: focused.
    ("conditionFocused", FOCUSED),
    // Full coverage F3: PoB's check sets `Condition:FrozenEnemyRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionFrozenEnemyRecently", "FrozenEnemyRecently"),
    // Close-out M1: on full energy shield.
    ("conditionFullEnergyShield", FULL_ENERGY_SHIELD),
    ("conditionFullLife", FULL_LIFE),
    // Full coverage F3: PoB's check sets `Condition:FullMana` alone; only parsed lines
    // and skill data read it.
    ("conditionFullMana", "FullMana"),
    // Full coverage F3: PoB's check sets `Condition:GainedFrenzyChargeRecently` alone; only parsed lines
    // and skill data read it.
    (
        "conditionGainedFrenzyChargeRecently",
        "GainedFrenzyChargeRecently",
    ),
    // Full coverage F3: PoB's check sets `Condition:GainedPowerChargeRecently` alone; only parsed lines
    // and skill data read it.
    (
        "conditionGainedPowerChargeRecently",
        "GainedPowerChargeRecently",
    ),
    // Full coverage F3: PoB's check sets `Condition:SacrificeManaForLightning` alone; only parsed lines
    // and skill data read it.
    ("conditionHaveManaStorm", "SacrificeManaForLightning"),
    // Full coverage F3: its check, or the main skill (`settle`).
    ("conditionHaveTotem", HAVE_TOTEM),
    // Full coverage F3: PoB's check sets its condition and `BeenHitRecently`.
    ("conditionHitByColdDamageRecently", BEEN_HIT_RECENTLY),
    (
        "conditionHitByColdDamageRecently",
        "HitByColdDamageRecently",
    ),
    // Full coverage F3: PoB's check sets its condition and `BeenHitRecently`.
    ("conditionHitByFireDamageRecently", BEEN_HIT_RECENTLY),
    (
        "conditionHitByFireDamageRecently",
        "HitByFireDamageRecently",
    ),
    // Full coverage F3: PoB's check sets its condition and `BeenHitRecently`.
    ("conditionHitByLightningDamageRecently", BEEN_HIT_RECENTLY),
    (
        "conditionHitByLightningDamageRecently",
        "HitByLightningDamageRecently",
    ),
    // Full coverage F3: PoB's check sets its condition and `BeenHitRecently`.
    ("conditionHitBySpellDamageRecently", BEEN_HIT_RECENTLY),
    (
        "conditionHitBySpellDamageRecently",
        "HitBySpellDamageRecently",
    ),
    // Full coverage F3: PoB's check sets `Condition:HitRecentlyWithWeapon` alone; only parsed lines
    // and skill data read it.
    ("conditionHitRecentlyWithWeapon", "HitRecentlyWithWeapon"),
    // Close-out M1: hit with a spell recently; the main skill too
    // (`settle`).
    ("conditionHitSpellRecently", HIT_SPELL_RECENTLY),
    // Full coverage F3: ignited implies burning (`CalcSetup.lua` 88).
    ("conditionIgnited", "Burning"),
    // P6-11ei: being ignited.
    ("conditionIgnited", IGNITED),
    // Full coverage F3: PoB's check sets `Condition:IgnitedEnemyRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionIgnitedEnemyRecently", "IgnitedEnemyRecently"),
    // Full coverage F3: PoB's check sets `Condition:Insane` alone; only parsed lines
    // and skill data read it.
    ("conditionInsane", "Insane"),
    // Full coverage F3: PoB's check sets `Condition:KilledAffectedByDotRecently` alone; only parsed lines
    // and skill data read it.
    (
        "conditionKilledAffectedByDoT",
        "KilledAffectedByDotRecently",
    ),
    // Full coverage F3: PoB's check sets `Condition:KilledLast3Seconds` alone; only parsed lines
    // and skill data read it.
    ("conditionKilledLast3Seconds", "KilledLast3Seconds"),
    // Full coverage F3: PoB's check sets `Condition:KilledPoisonedLast2Seconds` alone; only parsed lines
    // and skill data read it.
    (
        "conditionKilledPoisonedLast2Seconds",
        "KilledPoisonedLast2Seconds",
    ),
    ("conditionKilledRecently", KILLED_RECENTLY),
    // Full coverage F3: PoB's check sets `Condition:KilledTauntedEnemyRecently` alone; only parsed lines
    // and skill data read it.
    (
        "conditionKilledTauntedEnemyRecently",
        "KilledTauntedEnemyRecently",
    ),
    // P6-11if: a rare or unique enemy killed.
    ("conditionKilledUniqueEnemy", KILLED_UNIQUE_ENEMY),
    // P6-11bv: each leeching check sets `Leeching` (PoB's `implyCond`).
    ("conditionLeeching", LEECHING),
    ("conditionLeechingEnergyShield", LEECHING),
    ("conditionLeechingEnergyShield", LEECHING_ENERGY_SHIELD),
    ("conditionLeechingLife", LEECHING),
    ("conditionLeechingLife", LEECHING_LIFE),
    ("conditionLeechingMana", LEECHING),
    ("conditionLeechingMana", "LeechingMana"),
    // Full coverage F3: PoB's check sets `Condition:LinkedRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionLinkedRecently", "LinkedRecently"),
    // Full coverage F3: PoB's check sets `Condition:LostEnduranceChargeInPast8Sec` alone; only parsed lines
    // and skill data read it.
    (
        "conditionLostEnduranceChargeInPast8Sec",
        "LostEnduranceChargeInPast8Sec",
    ),
    // P6-11ei: low life (Pain Attunement, movement speed).
    ("conditionLowLife", LOW_LIFE),
    // Full coverage F3: PoB's check sets `Condition:LowMana` alone; only parsed lines
    // and skill data read it.
    ("conditionLowMana", "LowMana"),
    // Full coverage F3: PoB's check sets `Condition:MinionsDiedRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionMinionsDiedRecently", "MinionsDiedRecently"),
    // Full coverage F3: PoB's check sets `Condition:MinionsKilledRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionMinionsKilledRecently", "MinionsKilledRecently"),
    ("conditionMoving", MOVING),
    // Full coverage F3: PoB's check sets the enemy's condition alone (`Effective`); only parsed
    // lines and skill data read it.
    ("conditionNearLinkedTarget", "Enemy:NearLinkedTarget"),
    // Full coverage F3: PoB's check sets `Condition:NonCritRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionNonCritRecently", "NonCritRecently"),
    ("conditionOnBurningGround", ON_BURNING_GROUND),
    // P6-11gp: on caustic ground.
    ("conditionOnCausticGround", ON_CAUSTIC_GROUND),
    // Full coverage F3: PoB's check sets `Condition:OnFungalGround` alone; only parsed lines
    // and skill data read it.
    ("conditionOnFungalGround", "OnFungalGround"),
    // Full coverage F3: PoB's check sets `Condition:OnProfaneGround` alone; only parsed lines
    // and skill data read it.
    ("conditionOnProfaneGround", "OnProfaneGround"),
    // Full coverage F3: PoB's check sets its condition alone (`ConfigOptions.lua` 1209 to 1250);
    // only parsed lines read it.
    ("conditionPoisoned", POISONED),
    // Full coverage F3: PoB's check sets `Condition:PoisonedEnemyRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionPoisonedEnemyRecently", "PoisonedEnemyRecently"),
    // Full coverage F3: PoB's check sets `Condition:RavenousCorpseConsumed` alone; only parsed lines
    // and skill data read it.
    ("conditionRavenousCorpseConsumed", "RavenousCorpseConsumed"),
    // Full coverage F3: PoB's check sets its condition alone (`ConfigOptions.lua` 1209 to 1250);
    // only parsed lines read it.
    ("conditionSapped", "Sapped"),
    // Full coverage F3: PoB's check sets its condition alone (`ConfigOptions.lua` 1209 to 1250);
    // only parsed lines read it.
    ("conditionScorched", "Scorched"),
    ("conditionShatteredEnemyRecently", SHATTERED_ENEMY_RECENTLY),
    ("conditionShockedEnemyRecently", SHOCKED_ENEMY_RECENTLY),
    // Full coverage F3: PoB's check sets `Condition:SkillCritRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionSkillCritRecently", "SkillCritRecently"),
    // Full coverage F3: PoB's check sets `Condition:SoulGainPrevention` alone; only parsed lines
    // and skill data read it.
    ("conditionSoulGainPrevention", "SoulGainPrevention"),
    (
        "conditionStoppedTakingDamageOverTimeRecently",
        STOPPED_TAKING_DOT_RECENTLY,
    ),
    // Full coverage F3: PoB's check sets `Condition:StunnedEnemyRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionStunnedEnemyRecently", "StunnedEnemyRecently"),
    // Full coverage F3: PoB's check sets `Condition:StunnedRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionStunnedRecently", "StunnedRecently"),
    // Full coverage F3: PoB's check sets `Condition:StunnedWhileCastingRecently` alone; only parsed lines
    // and skill data read it.
    (
        "conditionStunnedWhileCastingRecently",
        "StunnedWhileCastingRecently",
    ),
    // Full coverage F3: PoB's check sets `Condition:SummonedGolemInPast10Sec` alone; only parsed lines
    // and skill data read it.
    (
        "conditionSummonedGolemInPast10Sec",
        "SummonedGolemInPast10Sec",
    ),
    // Full coverage F3: PoB's check sets `Condition:SummonedGolemInPast8Sec` alone; only parsed lines
    // and skill data read it.
    (
        "conditionSummonedGolemInPast8Sec",
        "SummonedGolemInPast8Sec",
    ),
    // Full coverage F3: PoB's check sets `Condition:SummonedSpectreInPast8Sec` alone; only parsed lines
    // and skill data read it.
    (
        "conditionSummonedSpectreInPast8Sec",
        "SummonedSpectreInPast8Sec",
    ),
    // P6-11hu: summoned a totem recently; a totem main skill too (`settle`).
    ("conditionSummonedTotemRecently", SUMMONED_TOTEM_RECENTLY),
    // Full coverage F3: PoB's check sets `Condition:SummonedZombieInPast8Sec` alone; only parsed lines
    // and skill data read it.
    (
        "conditionSummonedZombieInPast8Sec",
        "SummonedZombieInPast8Sec",
    ),
    // Full coverage F3: PoB's check sets `Condition:SuppressedRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionSuppressedRecently", "SuppressedRecently"),
    // Full coverage F3: PoB's check sets its condition and `BeenHitRecently`.
    (
        "conditionTakenFireDamageFromEnemyHitRecently",
        BEEN_HIT_RECENTLY,
    ),
    (
        "conditionTakenFireDamageFromEnemyHitRecently",
        "TakenFireDamageFromEnemyHitRecently",
    ),
    // Full coverage F3: PoB's check sets `Condition:TauntedEnemyRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionTauntedEnemyRecently", "TauntedEnemyRecently"),
    // Full coverage F3: PoB's check sets `Condition:TrapOrMineThrownRecently` alone; only parsed lines
    // and skill data read it.
    (
        "conditionThrownTrapOrMineRecently",
        "TrapOrMineThrownRecently",
    ),
    // Full coverage F3: its check, or the main skill (`settle`).
    ("conditionTotemsHitRecently", TOTEMS_HIT_RECENTLY),
    // Close-out M1: your totems hit with a spell recently.
    ("conditionTotemsHitSpellRecently", TOTEMS_HIT_SPELL_RECENTLY),
    // Full coverage F3: PoB's check sets `Condition:TotemsKilledRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionTotemsKilledRecently", "TotemsKilledRecently"),
    // Full coverage F3: PoB's check sets `Condition:NoSummonedTotemsInPastTwoSeconds` alone; only parsed lines
    // and skill data read it.
    (
        "conditionTotemsNotSummonedInPastTwoSeconds",
        "NoSummonedTotemsInPastTwoSeconds",
    ),
    // Full coverage F3: the check; an active flask or tincture leaves it unsettled ([`settle`]).
    ("conditionUnbrokenWard", UNBROKEN_WARD),
    // Full coverage F3: PoB's check sets `Condition:UsedBrandRecently` alone; only parsed lines
    // and skill data read it.
    ("conditionUsedBrandRecently", "UsedBrandRecently"),
    // Full coverage F3: the skills used recently, each condition PoB's
    // `apply` adds (`ConfigOptions.lua` 1450, 1519, 1559 to 1589); the main
    // skill's movement and Vaal share is `settle`'s, the counts' too.
    ("conditionUsedColdSkillRecently", "UsedColdSkillRecently"),
    ("conditionUsedColdSkillRecently", USED_SKILL_RECENTLY),
    ("conditionUsedDashRecently", "CastDashRecently"),
    ("conditionUsedDashRecently", USED_MOVEMENT_SKILL_RECENTLY),
    ("conditionUsedDashRecently", USED_SKILL_RECENTLY),
    ("conditionUsedDashRecently", "UsedTravelSkillRecently"),
    ("conditionUsedFireSkillRecently", "UsedFireSkillRecently"),
    ("conditionUsedFireSkillRecently", USED_SKILL_RECENTLY),
    (USED_MINION_SKILL_INPUT, USED_MINION_SKILL_RECENTLY),
    (
        "conditionUsedMovementSkillRecently",
        USED_MOVEMENT_SKILL_RECENTLY,
    ),
    ("conditionUsedMovementSkillRecently", USED_SKILL_RECENTLY),
    (
        "conditionUsedRetaliationRecently",
        "UsedRetaliationRecently",
    ),
    ("conditionUsedRetaliationRecently", USED_SKILL_RECENTLY),
    ("conditionUsedSkillRecently", USED_SKILL_RECENTLY),
    (
        "conditionUsedTravelSkillRecently",
        USED_MOVEMENT_SKILL_RECENTLY,
    ),
    ("conditionUsedTravelSkillRecently", USED_SKILL_RECENTLY),
    (
        "conditionUsedTravelSkillRecently",
        "UsedTravelSkillRecently",
    ),
    ("conditionUsedVaalSkillRecently", USED_SKILL_RECENTLY),
    ("conditionUsedVaalSkillRecently", USED_VAAL_SKILL_RECENTLY),
    // P6-11hz: warcried in the past 8 seconds; implied too (`settle`).
    (
        "conditionUsedWarcryInPast8Seconds",
        USED_WARCRY_IN_PAST_8_SECONDS,
    ),
    // P6-11ev: used a warcry recently; a warcry count too (`settle`).
    ("conditionUsedWarcryRecently", USED_WARCRY_RECENTLY),
    ("conditionUsingFlask", USING_FLASK),
    // Full coverage F3: the check; an active flask or tincture leaves it unsettled ([`settle`]).
    ("conditionUsingTincture", USING_TINCTURE),
    // Full coverage F3: PoB's check sets `Condition:WardBrokenPast2Seconds` alone; only parsed lines
    // and skill data read it.
    ("conditionWardBrokenPast2Seconds", "WardBrokenPast2Seconds"),
    // Full coverage F3: PoB's check sets `Condition:EnemyHasDeathmark` alone; only parsed lines
    // and skill data read it.
    ("deathmarkDeathmarkActive", "EnemyHasDeathmark"),
    // Full coverage F3: PoB's check sets `Condition:AffectedByGloriousMadness` alone; only parsed lines
    // and skill data read it.
    ("embraceMadnessActive", "AffectedByGloriousMadness"),
    // Full coverage F3: PoB's check sets the enemy's condition alone (untagged); only parsed
    // lines and skill data read it.
    ("enemyHitMistyReflection", "Enemy:MistyReflection"),
    // Full coverage F3: PoB's check sets `Condition:InRFOrScorchingRay` alone; only parsed lines
    // and skill data read it.
    ("enemyInRFOrScorchingRay", "InRFOrScorchingRay"),
    // Full coverage F3: PoB's check sets `Condition:FreshMeatActive` alone; only parsed lines
    // and skill data read it.
    ("freshMeatBuffs", "FreshMeatActive"),
    // Full coverage F3: PoB's check sets `Condition:GreaterHarbingerOfTime` alone; only parsed lines
    // and skill data read it.
    ("greaterHarbingerOfTimeSlipstream", "GreaterHarbingerOfTime"),
    // Full coverage F3: PoB's check sets `Condition:HarbingerOfTime` alone; only parsed lines
    // and skill data read it.
    ("harbingerOfTimeSlipstream", "HarbingerOfTime"),
    // Full coverage F3: PoB's check sets `Condition:InnervationActive` alone; only parsed lines
    // and skill data read it.
    ("innervateInnervation", "InnervationActive"),
    // Full coverage F3: PoB's check sets `Condition:MinionsCreatedRecently` alone; only parsed lines
    // and skill data read it.
    ("minionsConditionCreatedRecently", "MinionsCreatedRecently"),
    // Full coverage F3: PoB's check sets `Condition:PhysicalAegisDepleted` alone; only parsed lines
    // and skill data read it.
    ("physicalAegisDepleted", "PhysicalAegisDepleted"),
    // Full coverage F3: PoB's check sets `Condition:StoneEqualCarrionGolem` alone; only parsed lines
    // and skill data read it.
    ("stoneGolemEqualsCarrionGolem", "StoneEqualCarrionGolem"),
    // Full coverage F3: PoB's check sets `Condition:HolyRelicBoonActive` alone; only parsed lines
    // and skill data read it.
    ("summonHolyRelicEnableHolyRelicBoon", "HolyRelicBoonActive"),
];

/// Whether the main skill makes the character have used a minion skill
/// recently (P6-11cm; PoB's `doActorMisc`, `CalcPerform.lua` 240 to 251):
/// a skill with PoB's `minion` flag and not `permanentMinion`, not
/// triggered, not a trap, mine, or totem. `None` when the main skill is not
/// certain; `Some(false)` without one (PoB's empty main skill).
#[must_use]
pub fn used_minion_skill(input: &CalcInput<'_>) -> Option<bool> {
    main_skill_recently(input).map(|r| r.minion)
}

/// What the main skill makes the character have done recently (PoB's
/// `doActorMisc`, `CalcPerform.lua` 240 to 251), for a skill not
/// triggered and not a trap, mine, or totem: attacked (PoB's `attack`
/// flag), else cast a spell (`spell`), and used a minion skill (`minion`,
/// not `permanentMinion`). `None` when the main skill is not certain; all
/// `false` without one (PoB's empty main skill).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MainSkillRecently {
    /// `AttackedRecently`.
    pub attacked: bool,
    /// `CastSpellRecently`.
    pub cast_spell: bool,
    /// `UsedMinionSkillRecently`.
    pub minion: bool,
    /// `HitSpellRecently` (close-out M1): a hit that is a spell, for a
    /// skill not placed (PoB does not exclude a triggered one here).
    pub hit_spell: bool,
    /// `UsedMovementSkillRecently` (F3): a `Movement` skill.
    pub movement: bool,
    /// `UsedVaalSkillRecently` (F3): a `Vaal` skill.
    pub vaal: bool,
    /// `Channelling` (F3): a `Channel` skill.
    pub channelling: bool,
    /// `HaveTotem` (F3): a totem, triggered or not.
    pub have_totem: bool,
    /// `TotemsHitRecently` (F3): a totem that hits.
    pub totems_hit: bool,
    /// `TriggeredTrapsRecently` (F3): a trap.
    pub triggered_traps: bool,
}

/// Whether the main skill is a totem (P6-11hu; PoB's `skillFlags.totem`,
/// the skill's types with its supports' added types holding
/// `SummonsTotem`), which sets `SummonedTotemRecently`
/// (`CalcPerform.lua` 265 to 267). `None` when the main skill is not
/// certain; `Some(false)` without one.
#[must_use]
pub fn summoned_totem(input: &CalcInput<'_>) -> Option<bool> {
    use super::skill::{self, SkillProblem};
    let levels = super::gem_levels::GemLevels::none();
    match skill::main_skill_of(input, &levels) {
        Ok(s) => Some(s.types.contains(skill::TOTEM_TYPE)),
        Err(SkillProblem::NoActiveSkill) => Some(false),
        Err(_) => None,
    }
}

/// [`SKILL_USED_BY_YOU`] for the build's main skill (P6-11hv): `false`
/// for the mirage's calculation, a totem, a mine, or a trap; `None` when
/// the main skill is not certain; `true` without one (PoB's tag passes
/// an empty skill type list).
#[must_use]
pub fn skill_used_by_you(input: &CalcInput<'_>) -> Option<bool> {
    use super::skill::{self, SkillProblem};
    if input.options.mirage.is_some() {
        return Some(false);
    }
    let levels = super::gem_levels::GemLevels::none();
    match skill::main_skill_of(input, &levels) {
        Ok(s) => Some(
            ![skill::TOTEM_TYPE, skill::MINE_TYPE, skill::TRAP_TYPE]
                .iter()
                .any(|t| s.types.contains(*t)),
        ),
        Err(SkillProblem::NoActiveSkill) => Some(true),
        Err(_) => None,
    }
}

/// [`MainSkillRecently`] for the build's main skill.
#[must_use]
pub fn main_skill_recently(input: &CalcInput<'_>) -> Option<MainSkillRecently> {
    use super::skill::{self, SkillProblem};
    // Gem levels do not decide the skill's types or supports.
    let levels = super::gem_levels::GemLevels::none();
    let skill = match skill::main_skill_of(input, &levels) {
        Ok(s) => s,
        Err(SkillProblem::NoActiveSkill) => return Some(MainSkillRecently::default()),
        Err(_) => return None,
    };
    let Some(pob) = super::pob_skill::skill(&skill.active_gem.effect.id) else {
        return Some(MainSkillRecently::default());
    };
    let placed = ["Trapped", "RemoteMined", "SummonsTotem"]
        .iter()
        .any(|t| skill.types.contains(*t));
    let triggered = !matches!(
        super::triggers::kind(&skill),
        super::triggers::Kind::NotTriggered
    );
    // PoB's `skillFlags.hit` (`CalcActiveSkill.lua` 104): the flag, or an
    // attack, damage, or projectile skill type.
    let hit = pob.flag("hit")
        || ["Attack", "Damage", "Projectile"]
            .iter()
            .any(|t| skill.types.contains(*t));
    // A totem or a trap, placed or triggered (`CalcPerform.lua` 385 to 400).
    let totem = skill.types.contains(skill::TOTEM_TYPE);
    let placed_by = MainSkillRecently {
        have_totem: totem,
        totems_hit: totem && hit,
        triggered_traps: skill.types.contains(skill::TRAP_TYPE),
        ..MainSkillRecently::default()
    };
    if placed {
        return Some(placed_by);
    }
    let hit_spell = hit && pob.flag("spell");
    if triggered {
        return Some(MainSkillRecently {
            hit_spell,
            ..placed_by
        });
    }
    let attacked = pob.flag("attack");
    Some(MainSkillRecently {
        attacked,
        cast_spell: !attacked && pob.flag("spell"),
        minion: pob.flag("minion") && !pob.flag("permanentMinion"),
        hit_spell,
        movement: skill.types.contains("Movement"),
        vaal: skill.types.contains("Vaal"),
        channelling: skill.types.contains("Channel"),
        ..placed_by
    })
}

/// A check's value: `Some(false)` when unset or off, `None` for a value
/// that is not a boolean.
#[must_use]
pub fn check(set: Option<&ConfigSet>, name: &str) -> Option<bool> {
    check_value(set.and_then(|s| last(s, name, ConfigInputKind::Input)))
}

/// [`check`] of an input's value (`None`: unset).
const fn check_value(value: Option<&ConfigValue>) -> Option<bool> {
    match value {
        None | Some(ConfigValue::Boolean(false)) => Some(false),
        Some(ConfigValue::Boolean(true)) => Some(true),
        Some(ConfigValue::Number(_) | ConfigValue::String(_)) => None,
    }
}

/// Each input's value in `set`, the last one of each name as
/// [`last`] reads it: [`settle`] reads its hundreds of checks here, not
/// with a scan of the set each (full coverage F16, step 2).
fn last_inputs(set: Option<&ConfigSet>) -> BTreeMap<&str, &ConfigValue> {
    set.into_iter()
        .flat_map(|s| s.inputs.typed())
        .filter(|i| i.kind == ConfigInputKind::Input)
        .map(|i| (i.name.as_str(), &i.value))
        .collect()
}

/// Whether this module settles `input` from `value` (a check as a
/// boolean).
#[must_use]
pub fn handles(input: &str, value: &ConfigValue) -> bool {
    (CHECKS.iter().any(|(name, _)| *name == input) && matches!(value, ConfigValue::Boolean(_)))
        || (LISTS.iter().any(|(name, _, _)| *name == input)
            && matches!(value, ConfigValue::String(_) | ConfigValue::Number(_)))
}

/// The conditions the config settles (module docs), into `out`.
pub fn settle(input: &CalcInput<'_>, out: &mut BTreeMap<ConditionKey, bool>) {
    let set = super::collect::active_config(input.build);
    // The stationary count (a number, [`super::buffs::STATIONARY_INPUT`]):
    // above 0 is `Stationary`; a value of another type leaves it unsettled.
    match set.and_then(|s| last(s, super::buffs::STATIONARY_INPUT, ConfigInputKind::Input)) {
        None => {
            out.insert(ConditionKey::new(STATIONARY), false);
        }
        Some(ConfigValue::Number(n)) => {
            out.insert(ConditionKey::new(STATIONARY), n.value().0 > 0.0);
        }
        Some(_) => {}
    }
    // The stance (the agent list, 2026-11-27): another value than a string
    // leaves both unsettled.
    match set.and_then(|s| last(s, super::gems::STANCE_INPUT, ConfigInputKind::Input)) {
        None => {
            out.insert(ConditionKey::new(BLOOD_STANCE), true);
            out.insert(ConditionKey::new(SAND_STANCE), false);
        }
        Some(ConfigValue::String(s)) => {
            let sand = s == "SAND";
            out.insert(ConditionKey::new(BLOOD_STANCE), !sand);
            out.insert(ConditionKey::new(SAND_STANCE), sand);
        }
        Some(_) => {}
    }
    let inputs = last_inputs(set);
    let mut seen: BTreeMap<&str, Option<bool>> = BTreeMap::new();
    for &(name, condition) in CHECKS {
        let mut value = check_value(inputs.get(name).copied());
        if condition == ENEMY_RARE_OR_UNIQUE
            && enemy::enemy(input.build, input.data).kind != BossKind::None
        {
            value = value.map(|_| true);
        }
        // An Arcane Surge Support's buff gives Arcane Surge too
        // (`poe1::gems::arcane_surge_support`; close-out).
        if condition == ARCANE_SURGE {
            // Gem levels do not decide which supports apply.
            let levels = super::gem_levels::GemLevels::none();
            if super::gems::arcane_surge_support(input, &levels) {
                value = Some(true);
            }
        }
        // Any of a condition's inputs on sets it; an unreadable input leaves
        // it unsettled unless another sets it (P6-11g).
        let key = ConditionKey::new(condition);
        let seen_before = seen.get(condition).copied().flatten().is_some();
        let merged = match (seen.get(condition).copied(), value) {
            (None, v) => v,
            (Some(Some(true)), _) | (_, Some(true)) => Some(true),
            (Some(None), _) | (_, None) => None,
            (Some(Some(false)), Some(false)) => Some(false),
        };
        seen.insert(condition, merged);
        match merged {
            Some(v) => {
                out.insert(key, v);
            }
            // Only an entry this loop set earlier (P6-7c review).
            None if seen_before => {
                out.remove(&key);
            }
            None => {}
        }
    }
    // An active Summon Skitterbots shocks the enemy whatever the check
    // (`CalcPerform.lua` 1365; open items): true with one, unsettled when
    // the skills are not certain.
    match super::gems::skitterbots_shock(input) {
        Some(true) => {
            out.insert(ConditionKey::new(ENEMY_SHOCKED), true);
        }
        Some(false) => {}
        None => {
            if out.get(&ConditionKey::new(ENEMY_SHOCKED)) == Some(&false) {
                out.remove(&ConditionKey::new(ENEMY_SHOCKED));
            }
        }
    }
    // Arcane Surge on kill (P6-11gs; `Condition:ArcaneSurge` with
    // `KilledRecently`): with the stat, killed recently sets Arcane Surge.
    if out.get(&ConditionKey::new(KILLED_RECENTLY)) == Some(&true)
        && super::states::build_has_stat(input, ARCANE_SURGE_ON_KILL_STAT)
    {
        out.insert(ConditionKey::new(ARCANE_SURGE), true);
    }
    // The count of corpses consumed recently also sets the condition
    // (P6-11gp; its `implyCond` and `Condition:ConsumedCorpseRecently` mod,
    // `ConfigOptions.lua` 1605 to 1608): a count above 0 settles it true,
    // a value of another type leaves it unsettled.
    match set.and_then(|s| last(s, CORPSES_CONSUMED_INPUT, ConfigInputKind::Input)) {
        Some(ConfigValue::Number(n)) if n.value().0 > 0.0 => {
            out.insert(ConditionKey::new(CONSUMED_CORPSE_RECENTLY), true);
        }
        None | Some(ConfigValue::Number(_)) => {}
        Some(_) => {
            out.remove(&ConditionKey::new(CONSUMED_CORPSE_RECENTLY));
        }
    }
    // The curses cast by you (P6-11gz): each of the gem table's curses,
    // true when cast by you, false otherwise; unsettled when the skills are
    // not certain.
    if let Some(cast) = super::gems::self_cast_curses(input) {
        for name in super::gems::curse_names() {
            out.insert(ConditionKey::new(self_cast(name)), cast.contains(name));
        }
    }
    // Not ignited, frozen, or shocked (P6-11gp): every check off settles it
    // true, any on false; a value of another type leaves it unsettled.
    let checks: Vec<Option<bool>> = IGNITED_FROZEN_SHOCKED_INPUTS
        .iter()
        .map(|name| check_value(inputs.get(name).copied()))
        .collect();
    if checks.contains(&Some(true)) {
        out.insert(ConditionKey::new(NOT_IGNITED_FROZEN_SHOCKED), false);
    } else if checks.iter().all(Option::is_some) {
        out.insert(ConditionKey::new(NOT_IGNITED_FROZEN_SHOCKED), true);
    }
    // A minion skill used recently (P6-11cm): the check or the main skill.
    // Attacked and cast a spell recently (P6-11em): the same.
    let recently = main_skill_recently(input);
    for (name, from_skill) in [
        (USED_MINION_SKILL_RECENTLY, recently.map(|r| r.minion)),
        (ATTACKED_RECENTLY, recently.map(|r| r.attacked)),
        (CAST_SPELL_RECENTLY, recently.map(|r| r.cast_spell)),
        // Close-out M1: hit with a spell recently.
        (HIT_SPELL_RECENTLY, recently.map(|r| r.hit_spell)),
        // Full coverage F3: the main skill's other conditions.
        (USED_MOVEMENT_SKILL_RECENTLY, recently.map(|r| r.movement)),
        (USED_VAAL_SKILL_RECENTLY, recently.map(|r| r.vaal)),
        (CHANNELLING, recently.map(|r| r.channelling)),
        (HAVE_TOTEM, recently.map(|r| r.have_totem)),
        (TOTEMS_HIT_RECENTLY, recently.map(|r| r.totems_hit)),
        (
            TRIGGERED_TRAPS_RECENTLY,
            recently.map(|r| r.triggered_traps),
        ),
    ] {
        let key = ConditionKey::new(name);
        if out.get(&key).copied() == Some(false) {
            match from_skill {
                Some(false) => {}
                Some(true) => {
                    out.insert(key, true);
                }
                None => {
                    out.remove(&key);
                }
            }
        }
    }
    // You or your totems hit with a spell recently (close-out M1): either.
    let you = out.get(&ConditionKey::new(HIT_SPELL_RECENTLY)).copied();
    let totems = out
        .get(&ConditionKey::new(TOTEMS_HIT_SPELL_RECENTLY))
        .copied();
    let either = match (you, totems) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    };
    if let Some(v) = either {
        out.insert(ConditionKey::new(HIT_SPELL_BY_YOU_OR_TOTEMS), v);
    }
    // The enemy poisoned (close-out M1): its check, or a poison count of at
    // least 1 (`CalcSetup.lua` 73, the enemy's `PoisonStack`); a count of
    // another type leaves it unsettled.
    let key = ConditionKey::new(ENEMY_POISONED);
    if out.get(&key).copied() == Some(false) {
        match set.and_then(|s| last(s, POISON_ON_ENEMY_INPUT, ConfigInputKind::Input)) {
            None => {}
            Some(ConfigValue::Number(n)) => {
                if n.value().0 >= 1.0 {
                    out.insert(key, true);
                }
            }
            Some(_) => {
                out.remove(&key);
            }
        }
    }
    // The enemy bleeding (full coverage F3): its check, or a bleed count
    // that applies (any but 0, `ConfigOptions.lua` 1689); a count of
    // another type leaves it unsettled.
    let key = ConditionKey::new(ENEMY_BLEEDING);
    if out.get(&key).copied() == Some(false) {
        match super::stacks::count(set, BLEEDS_ON_ENEMY_INPUT, false) {
            Ok(None) => {}
            Ok(Some(_)) => {
                out.insert(key, true);
            }
            Err(()) => {
                out.remove(&key);
            }
        }
    }
    // A totem summoned recently (P6-11hu): the check, or a totem main skill.
    let key = ConditionKey::new(SUMMONED_TOTEM_RECENTLY);
    if out.get(&key).copied() == Some(false) {
        match summoned_totem(input) {
            Some(false) => {}
            Some(true) => {
                out.insert(key, true);
            }
            None => {
                out.remove(&key);
            }
        }
    }
    // The main skill used by you (P6-11hv): no config check sets it.
    if let Some(v) = skill_used_by_you(input) {
        out.insert(ConditionKey::new(SKILL_USED_BY_YOU), v);
    }
    // The enemy cursed (P6-11cu): the check, or a curse applied.
    let key = ConditionKey::new(ENEMY_CURSED);
    if out.get(&key).copied() == Some(false)
        && super::gems::curses_enemy(input, &super::gem_levels::GemLevels::none())
    {
        out.insert(key, true);
    }
    // The enemy marked (P6-11de): only where the skill list settles it.
    if let Some(v) = super::gems::marks_enemy(input, &super::gem_levels::GemLevels::none()) {
        out.insert(ConditionKey::new(ENEMY_MARKED), v);
    }
    // Affected by a herald (P6-11ct): PoB's herald count above 0.
    let (heralds, _) = super::gems::herald_and_aura_counts(input);
    out.insert(ConditionKey::new(AFFECTED_BY_HERALD), heralds > 0);
    // Leeching at full life or energy shield (the agent list;
    // `CalcPerform.lua` 873 to 880): PoB's `CanLeechLifeOnFullLife`
    // (unless `GhostReaver`, "Leech Energy Shield instead of Life") and
    // `CanLeechEnergyShieldOnFullEnergyShield` set the leeching conditions.
    let has = |stat: &str| super::states::build_has_stat(input, stat);
    if LEECH_AT_FULL_LIFE_STATS.iter().any(|s| has(s)) && !has(GHOST_REAVER_STAT) {
        out.insert(ConditionKey::new(LEECHING), true);
        out.insert(ConditionKey::new(LEECHING_LIFE), true);
    }
    if LEECH_AT_FULL_ES_STATS.iter().any(|s| has(s)) {
        out.insert(ConditionKey::new(LEECHING), true);
        out.insert(ConditionKey::new(LEECHING_ENERGY_SHIELD), true);
    }
    // Using a life flask (P6-11cq): the active flasks; no config check
    // sets it.
    // A flask instant on low life (the agent list) reads the settled low
    // life.
    let low_life = out.get(&ConditionKey::new(LOW_LIFE)).copied();
    if let Some(v) = super::flasks::using_life_flask(input, low_life) {
        out.insert(ConditionKey::new(USING_LIFE_FLASK), v);
    }
    // Using any flask (P6-11dz): its check, or an active flask; unsettled
    // when an active flask's instant recovery depends on an unsettled low
    // life.
    let key = ConditionKey::new(USING_FLASK);
    if out.get(&key).copied() == Some(false) {
        match super::flasks::using_flask(input, low_life) {
            Some(true) => {
                out.insert(key, true);
            }
            Some(false) => {}
            None => {
                out.remove(&key);
            }
        }
    }
    // Unbroken Ward and a tincture (full coverage F3): PoB also sets them
    // from active flasks and tinctures the engine does not model, so an
    // active one leaves an unchecked condition unsettled.
    if super::flasks::any_active(input) {
        for name in [UNBROKEN_WARD, USING_TINCTURE] {
            let key = ConditionKey::new(name);
            if out.get(&key).copied() == Some(false) {
                out.remove(&key);
            }
        }
    }
    // A rare or unique enemy nearby (P6-10b): either condition; a count of
    // another type leaves it unsettled unless the enemy is rare or unique.
    let rare = seen.get(ENEMY_RARE_OR_UNIQUE).copied().flatten();
    let nearby =
        match set.and_then(|s| last(s, NEARBY_RARE_OR_UNIQUE_INPUT, ConfigInputKind::Input)) {
            None => Some(false),
            Some(ConfigValue::Number(n)) => Some(n.value().0 >= 1.0),
            Some(_) => None,
        };
    let either = match (rare, nearby) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    };
    if let Some(v) = either {
        out.insert(ConditionKey::new(ENEMY_RARE_OR_UNIQUE_NEARBY), v);
    }
    // At most one, at least two (P6-11ik): the count's alone; a value of
    // another type leaves them unsettled.
    let count = match set.and_then(|s| last(s, NEARBY_RARE_OR_UNIQUE_INPUT, ConfigInputKind::Input))
    {
        None => Some(None),
        Some(ConfigValue::Number(n)) => Some(Some(n.value().0)),
        Some(_) => None,
    };
    if let Some(count) = count {
        out.insert(
            ConditionKey::new(AT_MOST_ONE_RARE_OR_UNIQUE_NEARBY),
            count.is_some_and(|n| n <= 1.0),
        );
        out.insert(
            ConditionKey::new(AT_LEAST_TWO_RARE_OR_UNIQUE_NEARBY),
            count.is_some_and(|n| n >= 2.0),
        );
    }
    // The auras affecting the character (P6-11o).
    let levels = super::gem_levels::GemLevels::none();
    let auras = super::gems::affected_by(input, &levels);
    for (name, condition) in AFFECTED_BY {
        out.insert(ConditionKey::new(condition), auras.contains(name));
    }
    // Channelling, and a skill used recently (F3): a count above 0 sets
    // them too.
    or_count(
        set,
        out,
        CHANNELLING,
        super::hit::CHANNELLING_INPUT,
        f64::MIN_POSITIVE,
    );
    or_count(
        set,
        out,
        USED_SKILL_RECENTLY,
        SKILLS_USED_RECENTLY_INPUT,
        f64::MIN_POSITIVE,
    );
    or_count(
        set,
        out,
        USED_SKILL_RECENTLY,
        WARCRY_RECENTLY_COUNT_INPUT,
        f64::MIN_POSITIVE,
    );
    // The counts that set a condition (F3 batch 7).
    for &(input, condition, least) in COUNTS_SETTING {
        or_count(set, out, condition, input, least);
    }
    // Siphoning Trap's count sets its condition (F3 batch 7): any value but
    // 0 (a count of 0 is not applied); another type leaves it unsettled.
    match set.and_then(|s| last(s, SIPHONING_TRAP_INPUT, ConfigInputKind::Input)) {
        None => {
            out.insert(ConditionKey::new("SiphoningTrapSiphoning"), false);
        }
        Some(ConfigValue::Number(n)) => {
            out.insert(
                ConditionKey::new("SiphoningTrapSiphoning"),
                n.value().0 != 0.0,
            );
        }
        Some(_) => {}
    }
    // The list options (F3 batch 7): each condition true when the value is
    // one that sets it; a value of another type leaves them unsettled.
    for &(input, default, values) in LISTS {
        let chosen = match set.and_then(|s| last(s, input, ConfigInputKind::Input)) {
            None => Some(default.to_owned()),
            Some(ConfigValue::String(v)) => Some(v.clone()),
            Some(ConfigValue::Number(n)) if n.value().0 == 0.0 => Some("0".to_owned()),
            Some(_) => None,
        };
        let Some(chosen) = chosen else {
            continue;
        };
        for &(_, condition) in values {
            let on = values.iter().any(|(v, c)| *c == condition && *v == chosen);
            out.insert(ConditionKey::new(condition), on);
        }
    }
    // Killed recently: a kill count above 0 sets it too (PoB's
    // `multiplierKilledRecently`, `ConfigOptions.lua`; P6-11p).
    let key = ConditionKey::new(KILLED_RECENTLY);
    let count = match set.and_then(|s| last(s, KILLED_RECENTLY_COUNT_INPUT, ConfigInputKind::Input))
    {
        None => Some(false),
        Some(ConfigValue::Number(n)) => Some(n.value().0 > 0.0),
        Some(_) => None,
    };
    match (out.get(&key).copied(), count) {
        (Some(true), _) | (_, Some(true)) => {
            out.insert(key, true);
        }
        (Some(false), Some(false)) => {}
        _ => {
            out.remove(&key);
        }
    }
    // Used a warcry recently (P6-11ev): a warcry count above 0 sets it too.
    let key = ConditionKey::new(USED_WARCRY_RECENTLY);
    let count = match set.and_then(|s| last(s, WARCRY_RECENTLY_COUNT_INPUT, ConfigInputKind::Input))
    {
        None => Some(false),
        Some(ConfigValue::Number(n)) => Some(n.value().0 > 0.0),
        Some(_) => None,
    };
    match (out.get(&key).copied(), count) {
        (Some(true), _) | (_, Some(true)) => {
            out.insert(key, true);
        }
        (Some(false), Some(false)) => {}
        _ => {
            out.remove(&key);
        }
    }
    // Warcried in the past 8 seconds (P6-11hz): its check, or used a warcry
    // recently (with its count), which imply it.
    let recent = out.get(&ConditionKey::new(USED_WARCRY_RECENTLY)).copied();
    let key8 = ConditionKey::new(USED_WARCRY_IN_PAST_8_SECONDS);
    match (out.get(&key8).copied(), recent) {
        (Some(true), _) | (_, Some(true)) => {
            out.insert(key8, true);
        }
        (Some(false), Some(false)) => {}
        _ => {
            out.remove(&key8);
        }
    }
    // Hit recently: a count above 0 sets it too; "not hit recently" is its
    // negation, unsettled when it is (P6-10b part 13).
    let key = ConditionKey::new(BEEN_HIT_RECENTLY);
    let count = match set.and_then(|s| last(s, HIT_RECENTLY_COUNT_INPUT, ConfigInputKind::Input)) {
        None => Some(false),
        Some(ConfigValue::Number(n)) => Some(n.value().0 > 0.0),
        Some(_) => None,
    };
    let hit = match (out.get(&key).copied(), count) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    };
    match hit {
        Some(v) => {
            out.insert(key, v);
            out.insert(ConditionKey::new(NOT_HIT_RECENTLY), !v);
        }
        None => {
            out.remove(&key);
        }
    }
    // Taunted by your warcries (close-out M5): the enemy taunted and a
    // warcry used recently.
    let taunted = out.get(&ConditionKey::new(ENEMY_TAUNTED)).copied();
    let warcried = out.get(&ConditionKey::new(USED_WARCRY_RECENTLY)).copied();
    let both = match (taunted, warcried) {
        (Some(true), Some(true)) => Some(true),
        (Some(false), _) | (_, Some(false)) => Some(false),
        _ => None,
    };
    if let Some(v) = both {
        out.insert(ConditionKey::new(ENEMY_TAUNTED_BY_WARCRY), v);
    }
    // Not blocked recently (P6-11eg): the negation of the three blocked
    // checks, settled when they are.
    if let Some(v) = out.get(&ConditionKey::new(BLOCKED_RECENTLY)).copied() {
        out.insert(ConditionKey::new(NOT_BLOCKED_RECENTLY), !v);
    }
    // Not crit and not killed recently (P6-11fb): the same.
    for (key, not) in [
        (CRIT_RECENTLY, NOT_CRIT_RECENTLY),
        (KILLED_RECENTLY, NOT_KILLED_RECENTLY),
        // P6-11hy: Emperor's Vigilance's bypass.
        (EV_BYPASS, NOT_EV_BYPASS),
        // P6-11ik: the enemy not on low life.
        (ENEMY_LOW_LIFE, ENEMY_NOT_LOW_LIFE),
        // Open items S2: not on low life.
        (LOW_LIFE, NOT_LOW_LIFE),
    ] {
        if let Some(v) = out.get(&ConditionKey::new(key)).copied() {
            out.insert(ConditionKey::new(not), !v);
        }
    }
}

/// A count of at least `least` sets `condition` too: a value of another
/// type leaves it unsettled unless it already holds.
fn or_count(
    set: Option<&ConfigSet>,
    out: &mut BTreeMap<ConditionKey, bool>,
    condition: &str,
    input: &str,
    least: f64,
) {
    let key = ConditionKey::new(condition);
    let count = match set.and_then(|s| last(s, input, ConfigInputKind::Input)) {
        None => Some(false),
        Some(ConfigValue::Number(n)) => Some(n.value().0 >= least),
        Some(_) => None,
    };
    match (out.get(&key).copied(), count) {
        (Some(true), _) | (_, Some(true)) => {
            out.insert(key, true);
        }
        (Some(false), Some(false)) => {}
        _ => {
            out.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_and_counts_should_be_sorted_and_set_checked_conditions() {
        assert!(LISTS.windows(2).all(|w| w[0].0 < w[1].0));
        for (input, _, values) in LISTS {
            assert!(!super::super::config::named_only(input), "{input}");
            assert!(values.windows(2).all(|w| w[0] < w[1]), "{input}");
        }
        for (input, condition, _) in COUNTS_SETTING {
            assert!(CHECKS.iter().any(|(_, c)| c == condition), "{input}");
            assert!(super::super::stacks::is_input(input), "{input}");
        }
    }

    #[test]
    fn the_checks_should_be_sorted_and_apart_from_the_named_only_inputs() {
        assert!(CHECKS.windows(2).all(|w| w[0] < w[1]));
        for (input, _) in CHECKS {
            assert!(!super::super::config::named_only(input), "{input}");
        }
    }

    #[test]
    fn only_a_checks_boolean_should_be_handled() {
        assert!(handles(
            "conditionAtCloseRange",
            &ConfigValue::Boolean(false)
        ));
        assert!(!handles(
            "conditionAtCloseRange",
            &ConfigValue::String("x".into())
        ));
        assert!(handles("conditionFullLife", &ConfigValue::Boolean(true)));
        assert!(!handles("conditionStationary", &ConfigValue::Boolean(true)));
    }
}
