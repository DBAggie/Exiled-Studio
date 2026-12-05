//! The enemy's damage taken and evasion from the config (Phase 3 plan,
//! step 12): shock, the Uber boss kind, and delirium (P3-12f);
//! Intimidate, Unnerve, and Blind (P3-12g); chill's damage taken (P3-8m).
//!
//! What PoB v2.67.2 does:
//! - **The hit** (`Modules/CalcOffence.lua` 3515 to 3620, in the effective
//!   mode, PoB's main view): each damage type's hit is multiplied by
//!   `effMult = (1 + takenInc / 100) x takenMore x (1 - effectiveResist /
//!   100)`, `takenInc` the enemy's `DamageTaken` and `<Type>DamageTaken`
//!   INC (plus `ElementalDamageTaken` for an elemental type, and
//!   projectile and trap or mine damage taken for such skills),
//!   `takenMore` their MORE product (`ModDB:More`, each name rounded to two
//!   decimals). For physical damage the resistance is the armour's
//!   reduction, computed on the hit before `effMult`.
//! - **Shock** (`Modules/ConfigOptions.lua` 1917 to 1924 in the pinned
//!   checkout): the `conditionEnemyShocked` check sets the enemy's
//!   `Condition:Shocked` and `Condition:ShockedConfig`; the
//!   `conditionShockEffect` count sets the enemy's `ShockVal` BASE, only
//!   while `ShockedConfig`. Then `calcs.perform` (`Modules/CalcPerform.lua`
//!   3499 to 3546): the shock is `floor(min(max(override, ShockVal),
//!   max))` (`ailmentData.Shock`: precision 0, `Modules/Data.lua` 427),
//!   `override` the strongest guaranteed shock (`ShockBase`,
//!   `ShockOverride`, `ShockMinimum`: modifiers), `max` the `ShockMax`
//!   override, else 50 plus each active skill's `ShockMax` BASE, the
//!   largest. A `ShockMinimum` (the Elementalist's Shaper of Storms:
//!   "Shocks from your Hits always increase Damage taken by at least 25%")
//!   is scaled by the character's `EnemyShockEffect` (`calcLib.mod`, no
//!   `cfg`) and the enemy's `SelfShockEffect`, and the minimums add up;
//!   unlike `ShockOverride` it does not shock the enemy on its own, so it
//!   counts only with the check on, or with the enemy on shocked ground
//!   ([`SHOCKED_GROUND_INPUT`], full coverage F3: `Shocked` without
//!   `ShockedConfig`, so the configured effect is not read). The enemy takes `DamageTaken` INC
//!   equal to the shock while shocked (with `ShockCanStack`, per stack: a
//!   modifier's flag). Nothing happens when the enemy is already shocked,
//!   immune, or avoids shock (enemy modifiers only). The guard `ShockVal >
//!   0 or modDB:Sum(...)` is always true in Lua (0 is true), so with no
//!   configured effect and no guaranteed shock the shock is 0.
//! - **Chill** (P3-8m; `Modules/ConfigOptions.lua` 1873 to 1884): the
//!   `conditionEnemyChilled` check sets the enemy's `Condition:Chilled`
//!   and `ChilledConfig`; the `conditionEnemyChilledEffect` count sets
//!   `ChillVal` BASE while `ChilledConfig`. An active skill typed
//!   `ChillingArea`, or `NonHitChill` without `CannotChill`, adds
//!   `ChillOverride` BASE `10 x calcLib.mod(skillModList, skillCfg,
//!   "EnemyChillEffect")` and chills the enemy (`CalcPerform.lua` 1393 to
//!   1399). The chill is then the shock's computation with Chill's data:
//!   `floor(min(max(override, ChillVal), max))`, `max` 30 plus each active
//!   skill's `ChillMax` (3499 to 3546). It slows the enemy, and only a
//!   modifier's flag turns it into damage taken while chilled (3438 to
//!   3445, in order): `ChillEffectIncDamageTaken` ("Enemies Chilled by
//!   your Hits have Damage taken increased by Chill Effect") gives
//!   `DamageTaken` INC equal to the chill; else
//!   `ChillEffectIncColdDamageTaken` (Bitter Frost, [`super::keystones`])
//!   `ColdDamageTaken` INC; else `ChillingAreaIncColdDamageTaken` in a
//!   chilling area (Bitter Frost too, so never reached here); else
//!   Bonechill's (a gem, a reason).
//! - **The boss kind** (`enemyIsBoss`, `Modules/ConfigOptions.lua` 2086 to
//!   2221): the Uber kind gives the enemy `DamageTaken` MORE -70. The
//!   kinds' other modifiers reach no slice field ([`super::enemy`] module
//!   docs: conditions and multipliers modifiers read, warcry power,
//!   the ailment threshold).
//! - **Delirium** (`deliriousPercentage`, 2222 to 2243): 20% to 100% give
//!   the enemy `DamageTaken` MORE -16 to -80 and `Damage` INC 6 to 30 (the
//!   enemy's damage: only PoB's damage-taken estimates read it, no slice
//!   field); `0` ("None") nothing.
//! - **Intimidate and Unnerve** (`conditionEnemyIntimidated`,
//!   `conditionEnemyUnnerved`, `Modules/ConfigOptions.lua` 1956, 1977):
//!   the enemy's `Condition:Intimidated` or `Condition:Unnerved`;
//!   `calcs.initModDB` (`Modules/CalcSetup.lua` 64 to 67) gives every
//!   actor, the enemy too, `DamageTaken` INC 10 with `ModFlag.Attack`
//!   while intimidated and with `ModFlag.Spell` while unnerved: an
//!   attack's or a spell's hit takes it (the party's variants need a party
//!   member's condition: not modelled, no party).
//! - **Blind** (`conditionEnemyBlinded`, 1834): the enemy's
//!   `Condition:Blinded`, which `calcs.initModDB` (74) turns into the
//!   `Blind` flag; `doActorMisc` (`Modules/CalcPerform.lua` 824 to 835,
//!   run for the enemy at 3559) then gives the enemy `Accuracy` and
//!   `Evasion` MORE `floor(-20 x effect)`, `effect` 1 plus the enemy's
//!   `BlindEffect` and `BuffEffectOnSelf` INC (`blind_effect_+%`, "#%
//!   increased Blind Effect", is an `EnemyModifier` of `BlindEffect`,
//!   `ModParser.lua` 2238: it must stay a reason, [`BLIND_DEPENDS_ON`]),
//!   unless the enemy cannot be blinded or is unaffected (enemy modifiers
//!   only). The enemy's evasion is an attack's chance to hit; its accuracy
//!   reaches no slice field.
//!
//! What the engine does: one quantity, [`Poe1Quantity::EnemyDamageTaken`]
//! (PoB's `DamageTaken` on the enemy, every damage type), whose effects
//! only this module adds; a hit multiplies each type's enemy effect by
//! `(1 + inc / 100) x more` of it ([`super::hit`]). The shock (P3-8k) is
//! PoB's from the configured effect and the guaranteed minimums of
//! [`SHOCK_STATS`] ([`Poe1Quantity::ShockMinimum`], scaled by
//! [`Poe1Quantity::ShockEffect`]), computed once every source is in; its
//! effect's source is the configured effect's input, or the first
//! minimum's when the minimum is stronger (the shock's other sources are
//! no graph node: a documented gap, as the charges' count). Damage taken
//! of one type, elemental, projectile, or trap and mine damage taken, and
//! everything else that sets a shock (another guaranteed shock, a
//! different maximum, stacks, immunity, the enemy's shock effect) comes
//! only from modifiers, so from stats: no mapping produces them (tests in
//! this module, [`SHOCK_DEPENDS_ON`]), so such a stat is a reason or
//! reaches no slice field.
//!
//! The chill (P3-8m, [`chill`]) is computed only when a flag of
//! [`Poe1Quantity::ChillDamageTaken`] is on: from the configured effect
//! and the skills' guaranteed chills ([`Poe1Quantity::SkillChill`], one
//! per chilling skill [`super::gems`] models, scaled by
//! [`Poe1Quantity::ChillEffect`]). Its effect is
//! [`Poe1Quantity::EnemyDamageTaken`] or, for cold,
//! [`Poe1Quantity::EnemyTypeDamageTaken`], which a hit adds only to its
//! cold damage ([`super::hit`]); its source is the configured effect's
//! input or the strongest guaranteed chill's gem (the flag's source and
//! the chill's other sources are no graph node, as the shock's).
//! Everything else that sets the chill is a stat that stays a reason
//! ([`CHILL_DEPENDS_ON`]) or a gem the engine does not model.

use loom_domain::{ConfigInputKind, ConfigSet, ConfigValue};

use super::Poe1Quantity;
use super::config::last_input as last;
use super::enemy::{self, BossKind};
use crate::condition::Flags;
use crate::ingest::Ingest;

use crate::quantity::{DamageType, Op, Quantity};
use crate::source::Source;
use crate::state::UnsupportedReason;
use crate::store::{Conditions, Effect};

/// The check that shocks the enemy.
pub const SHOCKED_INPUT: &str = "conditionEnemyShocked";
/// The count of the shock's effect.
pub const SHOCK_EFFECT_INPUT: &str = "conditionShockEffect";
/// "Is the enemy on Shocked Ground?" (`ConfigOptions.lua` 1984 to 1987;
/// full coverage F3): the enemy's `Shocked` and `OnShockedGround`, not
/// `ShockedConfig`, so the configured effect stays 0 and only a guaranteed
/// shock gives an effect ([`shock`]).
pub const SHOCKED_GROUND_INPUT: &str = "conditionEnemyOnShockedGround";
/// "Is the enemy Chilled by your Hits?" (`ConfigOptions.lua` 1941 to 1944;
/// full coverage F3): the enemy's `Chilled` and `ChilledByYourHits`, not
/// `ChilledConfig`, so only a guaranteed chill gives an effect ([`chill`]).
pub const CHILLED_BY_HITS_INPUT: &str = "conditionEnemyChilledByYourHits";

/// Whether a check is on: `Ok(false)` without it, `Err` with its name for
/// a value that is not a boolean (PoB reads any other value as on).
fn checked(set: Option<&ConfigSet>, input: &'static str) -> Result<bool, &'static str> {
    match set.and_then(|s| last(s, input, ConfigInputKind::Input)) {
        None | Some(ConfigValue::Boolean(false)) => Ok(false),
        Some(ConfigValue::Boolean(true)) => Ok(true),
        Some(ConfigValue::Number(_) | ConfigValue::String(_)) => Err(input),
    }
}
/// The delirium list.
pub const DELIRIUM_INPUT: &str = "deliriousPercentage";
/// The config checks that set the enemy's `Debilitated` and
/// `MalignantMadness` (`ConfigOptions.lua` 528, and Debilitate's), each
/// giving every actor `Damage` MORE -10 under it (`CalcSetup.lua` 68, 70,
/// `initModDB`): the enemy deals less damage, which its hit on you reads
/// (P6-10b part 12; P6-11fp). Their movement and action speed reach no
/// slice field.
pub const ENEMY_LESS_DAMAGE_INPUTS: [&str; 2] = [
    "conditionEnemyDebilitated",
    "conditionEnemyMalignantMadness",
];
/// Their `Damage` MORE.
const ENEMY_LESS_DAMAGE: f64 = -10.0;
/// The boss kind list.
pub const BOSS_INPUT: &str = "enemyIsBoss";
/// The check that intimidates the enemy.
pub const INTIMIDATED_INPUT: &str = "conditionEnemyIntimidated";
/// The check that unnerves the enemy.
pub const UNNERVED_INPUT: &str = "conditionEnemyUnnerved";
/// "Is the enemy covered in Ash?" (`ConfigOptions.lua` 1980; P6-11gy):
/// `CoveredInAshEffect` BASE 20.
pub const COVERED_IN_ASH_INPUT: &str = "conditionEnemyCoveredInAsh";
/// "Is the enemy covered in Frost?" (1983; P6-11gy): `CoveredInFrostEffect`
/// BASE 20.
pub const COVERED_IN_FROST_INPUT: &str = "conditionEnemyCoveredInFrost";
/// A covering's effect from the config or a ring (PoB's BASE 20), and its
/// cap (`CalcPerform.lua` 916 to 923: `m_min(effect, 20)`).
const COVERED_EFFECT: f64 = 20.0;
/// "Is the enemy Frozen?" (`ConfigOptions.lua` 1898): the enemy's `Frozen`
/// alone, which the covering in frost (P6-11gy) and the added cold damage
/// against chilled or frozen enemies (P6-11ii) read.
pub const FROZEN_INPUT: &str = "conditionEnemyFrozen";

/// Covered in Ash and Covered in Frost (P6-11gy; `CalcPerform.lua` 916 to
/// 923): the enemy's fire (cold) damage taken INC `min(effect, 20)`, the
/// effect the config's check's 20 plus each ring line's 20 that applies:
/// the ash line in the left ring (`Ring 1`, PoB's `SlotNumber` 1) while
/// the enemy is ignited, the frost line in the right ring (`Ring 2`)
/// while it is frozen, each condition its config check's alone (PoB's
/// enemy `Ignited` and `Frozen`, `ConfigOptions.lua` 1852 and 1898).
fn covered(input: &crate::input::CalcInput<'_>, set: &ConfigSet, ingest: &mut Ingest<'_>) {
    let places = super::collect::items_in_use(input.build);
    for (ash, check_input, ailment_input, ring, ty) in [
        (
            true,
            COVERED_IN_ASH_INPUT,
            IGNITED_INPUT,
            "Ring 1",
            DamageType::Fire,
        ),
        (
            false,
            COVERED_IN_FROST_INPUT,
            FROZEN_INPUT,
            "Ring 2",
            DamageType::Cold,
        ),
    ] {
        let mut effect = 0.0;
        let mut source = None;
        match check(set, check_input) {
            Ok(true) => {
                effect += COVERED_EFFECT;
                source = Some(Source::Config {
                    input: check_input.to_owned(),
                });
            }
            Ok(false) => {}
            Err(()) => ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: check_input.to_owned(),
            }),
        }
        let lines: Vec<Source> = ingest
            .effects()
            .iter()
            .filter(|e| e.quantity == Quantity::Poe1(Poe1Quantity::CoveredInRing(ash)))
            .map(|e| e.source.clone())
            .collect();
        if !lines.is_empty() {
            match check(set, ailment_input) {
                Ok(true) => {
                    for line in lines {
                        let Source::Item { item, .. } = line else {
                            continue;
                        };
                        let in_ring = places.iter().any(|(id, place)| {
                            *id == item
                                && matches!(place, super::collect::ItemPlace::Slot(s) if s == ring)
                        });
                        if in_ring {
                            effect += COVERED_EFFECT;
                            source.get_or_insert(line);
                        }
                    }
                }
                Ok(false) => {}
                Err(()) => ingest.reason(UnsupportedReason::UnmodelledConfig {
                    input: ailment_input.to_owned(),
                }),
            }
        }
        if let (true, Some(source)) = (effect > 0.0, source) {
            ingest.effect(Effect {
                quantity: Quantity::Poe1(Poe1Quantity::EnemyTypeDamageTaken(ty)),
                op: Op::Increased,
                value: effect.min(COVERED_EFFECT),
                conditions: Conditions::none(),
                source,
            });
        }
    }
}

/// The check that blinds the enemy.
pub const BLINDED_INPUT: &str = "conditionEnemyBlinded";
/// The count of the enemy's Withered stacks (P6-11aq).
pub const WITHERED_STACKS_INPUT: &str = "multiplierWitheredStackCount";
/// Withered's chaos damage taken per stack, before its effect, and the
/// stacks that count (`CalcPerform.lua` 812 to 815, 2704 to 2707).
const WITHERED_BASE: f64 = 6.0;
const WITHERED_STACK_LIMIT: f64 = 15.0;
/// Stats any skill's stat map reads as `Condition:CanWither`
/// (`SkillStatMap.lua` 2202 to 2210), sorted.
pub const CAN_WITHER_STATS: &[&str] = &[
    "withered_on_hit_chance_%",
    "withered_on_hit_for_2_seconds_%_chance",
];
/// Stats one skill's own stat map reads as `Condition:CanWither`, by its
/// granted effect, sorted: Summon Void Spawn (`other.lua` 4873), Toxic
/// Rain of Withering (`act_dex.lua` 15117), Wither (`act_int.lua` 21243),
/// Withering Step (`act_dex.lua` 17322).
pub const CAN_WITHER_SKILL_STATS: &[(&str, &str)] = &[
    ("SummonVoidSpawn", "void_spawn_withered_on_hit_chance_%"),
    ("ToxicRainAltY", "toxic_rain_spores_apply_withered"),
    ("Wither", "active_skill_withered_base_duration_ms"),
    ("WitheringStep", "slither_wither_stacks"),
];
/// The check that puts the enemy on consecrated ground (P3-8n).
pub const CONSECRATED_INPUT: &str = "conditionEnemyOnConsecratedGround";
/// The check that ignites the enemy (P3-8n).
pub const IGNITED_INPUT: &str = "conditionEnemyIgnited";
/// The seconds the enemy has been chilled by you (P3-8n).
pub const CHILLED_SECONDS_INPUT: &str = "multiplierChilledByYouSeconds";
/// "... up to a maximum of 10%" (the line's text, `ModParser.lua` 3812).
pub const CHILL_SECONDS_MAX: f64 = 10.0;

/// Intimidate's and Unnerve's increased damage taken (`CalcSetup.lua` 64,
/// 66).
pub const INTIMIDATE_UNNERVE_DAMAGE_TAKEN: f64 = 10.0;

/// Blind's less evasion without modifiers (`floor(-20 x 1)`).
pub const BLIND_LESS_EVASION: f64 = -20.0;

/// The stats through which a blinded enemy's evasion would differ from
/// [`BLIND_LESS_EVASION`]: they must stay reasons (a test checks each is
/// `Unmapped` through every mapping; the real-bundle test that they are
/// stats).
pub const BLIND_DEPENDS_ON: &[&str] = &[];

/// "#% increased Blind Effect" (P6-11gq): read by Blind's less evasion and
/// accuracy ([`conditions`]).
pub const BLIND_EFFECT_STAT: &str = "blind_effect_+%";

/// The largest shock without modifiers (`ailmentData.Shock.max`,
/// `Modules/Data.lua` 427).
pub const SHOCK_MAX: f64 = 50.0;

/// The default shock (`data.nonDamagingAilment.Shock.default`, `Modules/Data.lua`
/// 421): Summon Skitterbots' base (open items).
pub const SHOCK_DEFAULT: f64 = 15.0;

/// One stat: its quantity and op (scale 1).
type ShockRow = (&'static str, Poe1Quantity, Op);

/// The stats of the guaranteed shock (P3-8k, module docs), sorted by stat
/// ID. Each description is the game's, read by PoB's text:
/// - "#% increased Effect of Lightning Ailments" (`ModParser.lua` 776:
///   `EnemyShockEffect` and `EnemySapEffect`), "#% increased Effect of
///   Non-Damaging Ailments" (785: every non-damaging ailment's effect),
///   "#% increased Effect of Shock" (772): `EnemyShockEffect` INC. The
///   other ailments' effects reach no slice field: chill slows the enemy,
///   sap lessens its damage, and scorch, brittle, and a chill's damage
///   taken come only from config inputs that stay reasons or from
///   guaranteed sources that are stats PoB reads otherwise (reasons);
/// - "Shocks from your Hits always increase Damage taken by at least #%"
///   (2768): `ShockMinimum` BASE;
/// - "+#% to Maximum Effect of Shock" (3591) and "Maximum Effect of Shock
///   is #% increased Damage taken" (3028): `ShockMax` BASE and OVERRIDE
///   ([`shock_maximum`]; the agent list, 2026-11-28).
pub const SHOCK_STATS: [ShockRow; 6] = [
    (
        "lightning_ailment_effect_+%",
        Poe1Quantity::ShockEffect,
        Op::Increased,
    ),
    (
        "non_damaging_ailment_effect_+%",
        Poe1Quantity::ShockEffect,
        Op::Increased,
    ),
    (
        "raider_shock_maximum_effect_override_%",
        Poe1Quantity::ShockMaximum,
        Op::Override,
    ),
    ("shock_effect_+%", Poe1Quantity::ShockEffect, Op::Increased),
    (
        "shock_maximum_magnitude_+",
        Poe1Quantity::ShockMaximum,
        Op::Base,
    ),
    (
        "shock_minimum_damage_taken_increase_%",
        Poe1Quantity::ShockMinimum,
        Op::Base,
    ),
];

/// Stats PoB reads that would change the shock otherwise than [`shock`]
/// does, sorted: they must stay reasons (a test checks each is `Unmapped`
/// through every mapping; a maintainer-run test that each is a stat of
/// the real bundle, and that every other stat whose text names shock or
/// the effect of lightning or non-damaging ailments is a row, `Unmapped`,
/// or a listed `NoEffect` row):
/// - a more effect (Pure Elementalist's "30% more Effect of
///   non-Damaging Ailments" for elemental spells) and the Elementalist's
///   "more Effect of Lightning Ailments ... if the highest Damage Type is
///   Lightning", whose `ChecksHighestDamage` flag makes PoB read the main
///   skill's list instead (`CalcPerform.lua` 3517);
/// - effects with a condition: against chilled enemies, per Elder item,
///   per blue gem, with critical strikes, a flask's during its effect;
/// - the maximum: "+#% to Maximum Effect of Shock" (PoB reads it per
///   active skill, `CalcPerform.lua` 3532 to 3539) and its override;
/// - stacking shocks (`ShockCanStack`, also in
///   [`super::config::DEPENDS_ON`]).
pub const SHOCK_DEPENDS_ON: &[&str] = &[
    "keystone_pure_elementalist",
    "lightning_ailment_effect_+%_against_chilled_enemies",
    "lightning_ailments_effect_+%_final_if_hit_highest_lightning",
    "local_flask_non_damaging_ailment_effect_+%_during_flask_effect",
    "local_unique_vinktars_flask_shock_effect_+%_during_flask_effect",
    "non_damaging_ailment_effect_+%_per_blue_skill_gem",
    "non_damaging_ailment_effect_+%_per_equipped_elder_item",
    "non_damaging_ailment_effect_+%_with_critical_strikes",
    "non_damaging_ailment_effect_+%_with_critical_strikes_per_100_max_player_life",
    "raider_shocks_you_apply_can_stack_up_to_50_times",
];

/// The check that chills the enemy.
pub const CHILLED_INPUT: &str = "conditionEnemyChilled";
/// The count of the chill's effect.
pub const CHILL_EFFECT_INPUT: &str = "conditionEnemyChilledEffect";

/// The largest chill without modifiers (`ailmentData.Chill.max`,
/// `Modules/Data.lua` 419).
pub const CHILL_MAX: f64 = 30.0;

/// A skill's guaranteed chill before its effect modifiers
/// (`ailmentData.Chill.default`, `Modules/Data.lua` 419).
pub const CHILL_DEFAULT: f64 = 10.0;

/// The stats of the chill (P3-8m, module docs), sorted by stat ID. Each
/// description is the game's, read by PoB's text:
/// - "#% increased Effect of Chill" (`ModParser.lua` 777, 779), "#%
///   increased Effect of Cold Ailments" (782: chill and brittle), "#%
///   increased Effect of Non-Damaging Ailments" (785, with
///   [`SHOCK_STATS`]' row): `EnemyChillEffect` INC, which scales a
///   skill's guaranteed chill (`CalcPerform.lua` 1394); brittle, freeze,
///   scorch, and sap reach no slice field without a config input or a
///   guaranteed source that stays a reason (scorch's resistance
///   reduction is the one that would reach the hit);
/// - "Enemies Chilled by your Hits have Damage taken increased by Chill
///   Effect" (3822): `ChillEffectIncDamageTaken`, every damage type.
pub const CHILL_STATS: [ShockRow; 4] = [
    ("chill_effect_+%", Poe1Quantity::ChillEffect, Op::Increased),
    (
        "cold_ailment_effect_+%",
        Poe1Quantity::ChillEffect,
        Op::Increased,
    ),
    (
        "enemies_chilled_by_hits_take_damage_increased_by_chill_effect",
        Poe1Quantity::ChillDamageTaken(None),
        Op::Flag,
    ),
    (
        "non_damaging_ailment_effect_+%",
        Poe1Quantity::ChillEffect,
        Op::Increased,
    ),
];

/// Stats PoB reads that would change the chill otherwise than [`chill`]
/// does, sorted: they must stay reasons (a test checks each is `Unmapped`
/// through every mapping; a maintainer-run test that each is a stat of
/// the real bundle, and that every other stat whose text names chill or
/// the effect of cold or non-damaging ailments is a row, `Unmapped`, or a
/// listed `NoEffect` row):
/// - guaranteed chills (`ChillBase`: "Chills from your Hits always reduce
///   Action Speed by at least #%", `ModParser.lua` 2769; near corpses,
///   2933) and the maximum ("Your Chills can reduce Action Speed by up to
///   a maximum of #%", 2784: `ChillMax`);
/// - more effects (Pure Elementalist's, the Elementalist's "... for which
///   the highest Damage Type is Cold" with `ChecksHighestDamage`, the
///   hidden ascendancy's) and effects with a condition (while leeching
///   mana, with critical strikes, per Elder item, per blue gem, per
///   devotion, a flask's during its effect), and the map's effect on
///   monsters (the enemy's `SelfChillEffect`);
/// - Bonechill: its stats and the support a socketed item grants. PoB's
///   effect is the gem's skill data (`supportBonechill`,
///   `Data/Skills/sup_int.lua` 560; `CalcPerform.lua` 3444: cold damage
///   taken equal to the chill), and its stat map ignores the two stats, so
///   they are the only trace the engine sees (moved here from
///   [`super::config::DEPENDS_ON`] in P3-8m).
pub const CHILL_DEPENDS_ON: &[&str] = &[
    "chill_effect_+%_while_mana_leeching",
    "chill_effect_+%_with_critical_strikes",
    "chill_minimum_slow_%",
    "chill_minimum_slow_%_from_mastery",
    "cold_ailments_effect_+%_final_if_hit_highest_cold",
    "elementalist_chill_maximum_magnitude_override",
    "enemies_near_corpses_created_recently_are_shocked_and_chilled",
    "ice_nova_chill_minimum_slow_%",
    "keystone_pure_elementalist",
    "local_flask_non_damaging_ailment_effect_+%_during_flask_effect",
    "map_monster_non_damaging_ailment_effect_+%_on_self",
    "non_damaging_ailment_effect_+%_per_10_devotion",
    "non_damaging_ailment_effect_+%_per_blue_skill_gem",
    "non_damaging_ailment_effect_+%_per_equipped_elder_item",
    "non_damaging_ailment_effect_+%_with_critical_strikes",
    "non_damaging_ailment_effect_+%_with_critical_strikes_per_100_max_player_life",
    "ranger_hidden_ascendancy_non_damaging_elemental_ailment_effect_+%_final",
    "support_chilling_areas_also_grant_cold_damage_taken_+%_equal_to_slow_amount",
    "support_chills_also_grant_cold_damage_taken_+%_equal_to_slow_amount",
];

/// The effects of a stat of [`SHOCK_STATS`] and [`CHILL_STATS`]:
/// `(quantity, op, scale)`, the shock's first.
#[must_use]
pub fn ailment_effects(stat: &str) -> Option<Vec<(Quantity, Op, f64)>> {
    let out: Vec<(Quantity, Op, f64)> = SHOCK_STATS
        .iter()
        .chain(&CHILL_STATS)
        .filter(|(id, ..)| *id == stat)
        .map(|&(_, quantity, op)| (Quantity::Poe1(quantity), op, 1.0))
        .collect();
    (!out.is_empty()).then_some(out)
}

/// The Uber boss's less damage taken (`DamageTaken` MORE).
pub const UBER_DAMAGE_TAKEN: f64 = -70.0;

/// Delirium's values and their less damage taken (`DamageTaken` MORE).
pub const DELIRIUM: [(&str, f64); 5] = [
    ("20Percent", -16.0),
    ("40Percent", -32.0),
    ("60Percent", -48.0),
    ("80Percent", -64.0),
    ("100Percent", -80.0),
];

/// The check that the enemy is moving (open items, S8).
pub const MOVING_INPUT: &str = "conditionEnemyMoving";

/// Bleeding's more damage against a moving enemy: PoB's base modifier
/// `Damage` MORE 200 with `KeywordFlag.Bleed` while the enemy is `Moving`
/// (`CalcSetup.lua` 537), unless `NoExtraBleedDamageToMovingEnemy` (only
/// modifiers: Crimson Dance and "Your Bleeding does not deal extra Damage
/// while the Enemy is moving", unmapped stats, reasons).
pub const MOVING_BLEED_MORE: f64 = 200.0;

/// The moving enemy's bleed ([`MOVING_BLEED_MORE`]): the check
/// (`ConfigOptions.lua` 1771 to 1773) sets the enemy's `Condition:Moving`.
fn moving(set: &ConfigSet, ingest: &mut Ingest<'_>) {
    match last(set, MOVING_INPUT, ConfigInputKind::Input) {
        None | Some(ConfigValue::Boolean(false)) => {}
        Some(ConfigValue::Boolean(true)) => ingest.effect(Effect {
            quantity: Quantity::Damage,
            op: Op::More,
            value: MOVING_BLEED_MORE,
            conditions: Conditions::none().with_all(Flags::BLEED),
            source: Source::Config {
                input: MOVING_INPUT.to_owned(),
            },
        }),
        Some(ConfigValue::Number(_) | ConfigValue::String(_)) => {
            ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: MOVING_INPUT.to_owned(),
            });
        }
    }
}

/// The checks that scorch, sap, and crush the enemy, and the scorch's and
/// sap's effects (open items, S8).
pub const SCORCHED_INPUT: &str = "conditionEnemyScorched";
/// See [`SCORCHED_INPUT`].
pub const SCORCH_EFFECT_INPUT: &str = "conditionScorchedEffect";
/// See [`SCORCHED_INPUT`].
pub const SAPPED_INPUT: &str = "conditionEnemySapped";
/// See [`SCORCHED_INPUT`].
pub const SAP_EFFECT_INPUT: &str = "conditionSapEffect";
/// See [`SCORCHED_INPUT`].
pub const CRUSHED_INPUT: &str = "conditionEnemyCrushed";
/// The check that makes the enemy brittle (the agent list, 2026-11-27).
pub const BRITTLE_INPUT: &str = "conditionEnemyBrittle";
/// See [`BRITTLE_INPUT`].
pub const BRITTLE_EFFECT_INPUT: &str = "conditionBrittleEffect";
/// Brittle's maximum (`ailmentData`, `Modules/Data.lua` 423; precision 2).
const BRITTLE_MAX: f64 = 6.0;

/// PoB's `ailmentData` maxima (`Modules/Data.lua` 422, 424; precision 0).
const SCORCH_MAX: f64 = 30.0;
/// See [`SCORCH_MAX`].
const SAP_MAX: f64 = 20.0;
/// A crushed actor's `PhysicalDamageReduction` BASE (`CalcSetup.lua` 109).
const CRUSHED_REDUCTION: f64 = -15.0;

/// A non-damaging ailment of PoB's ailment table (`CalcPerform.lua` 3469 to
/// 3546) with a check and an effect input: the check sets the enemy's
/// `Condition:<ailment>` and `<ailment>Config`, the effect input its
/// `<ailment>Val` BASE while that holds (`ConfigOptions.lua` 1858 to 1865,
/// 1932 to 1939). The ailment is then `floor(min(max(override, Val),
/// max))`: `override` comes from `<ailment>Base`, `Override`, and
/// `Minimum` modifiers (unmapped stats, reasons), and `max` from `ailmentData`
/// plus skills' `<ailment>Max` (unmapped stats too). `None` when the check
/// is off or the effect is 0 (PoB then adds a 0 effect).
fn alt_ailment(
    set: &ConfigSet,
    check: &'static str,
    effect: &'static str,
    max: f64,
) -> Result<Option<(f64, Source)>, &'static str> {
    match last(set, check, ConfigInputKind::Input) {
        None | Some(ConfigValue::Boolean(false)) => return Ok(None),
        Some(ConfigValue::Boolean(true)) => {}
        Some(ConfigValue::Number(_) | ConfigValue::String(_)) => return Err(check),
    }
    let value = count(set, effect).map_err(|()| effect)?.unwrap_or(0.0);
    let value = crate::math::floor(crate::math::min(crate::math::max(0.0, value), max));
    Ok((value > 0.0).then(|| {
        (
            value,
            Source::Config {
                input: effect.to_owned(),
            },
        )
    }))
}

/// Scorch, sap, and crush (module docs): scorch lowers the enemy's
/// elemental resistances (`ElementalResist` BASE `-num`, 3472 to 3481), sap
/// its damage (`Damage` MORE `-num`, 3491 to 3495), and a crushed enemy has
/// 15% less physical damage reduction (`CalcSetup.lua` 109). The ground
/// checks (`conditionEnemyOn<ailment>Ground`) set only named conditions:
/// [`super::config::NAMED_ONLY`].
fn alt_ailments(set: &ConfigSet, ingest: &mut Ingest<'_>) {
    match alt_ailment(set, SCORCHED_INPUT, SCORCH_EFFECT_INPUT, SCORCH_MAX) {
        Ok(Some((scorch, source))) => {
            for t in [DamageType::Fire, DamageType::Cold, DamageType::Lightning] {
                ingest.effect(Effect {
                    quantity: Quantity::Poe1(Poe1Quantity::EnemyResistance(t)),
                    op: Op::Base,
                    value: -scorch,
                    conditions: Conditions::none(),
                    source: source.clone(),
                });
            }
        }
        Ok(None) => {}
        Err(input) => ingest.reason(UnsupportedReason::UnmodelledConfig {
            input: input.to_owned(),
        }),
    }
    match alt_ailment(set, SAPPED_INPUT, SAP_EFFECT_INPUT, SAP_MAX) {
        Ok(Some((sap, source))) => ingest.effect(Effect {
            quantity: Quantity::Poe1(Poe1Quantity::EnemyDamage),
            op: Op::More,
            value: -sap,
            conditions: Conditions::none(),
            source,
        }),
        Ok(None) => {}
        Err(input) => ingest.reason(UnsupportedReason::UnmodelledConfig {
            input: input.to_owned(),
        }),
    }
    // Brittle (the agent list, 2026-11-27; 3485 to 3489): the enemy's
    // `SelfCritChance` BASE `num`, which PoB adds to the hit's crit chance
    // (`CalcOffence.lua`), at precision 2 (`floor(x x 100) / 100`).
    match last(set, BRITTLE_INPUT, ConfigInputKind::Input) {
        None | Some(ConfigValue::Boolean(false)) => {}
        Some(ConfigValue::Boolean(true)) => match count(set, BRITTLE_EFFECT_INPUT) {
            Ok(v) => {
                let v = crate::math::min(crate::math::max(0.0, v.unwrap_or(0.0)), BRITTLE_MAX);
                let v = crate::math::floor(v * 100.0) / 100.0;
                if v > 0.0 {
                    ingest.effect(Effect {
                        quantity: Quantity::CritChance,
                        op: Op::Base,
                        value: v,
                        conditions: Conditions::none(),
                        source: Source::Config {
                            input: BRITTLE_EFFECT_INPUT.to_owned(),
                        },
                    });
                }
            }
            Err(()) => ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: BRITTLE_EFFECT_INPUT.to_owned(),
            }),
        },
        Some(ConfigValue::Number(_) | ConfigValue::String(_)) => {
            ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: BRITTLE_INPUT.to_owned(),
            });
        }
    }
    match last(set, CRUSHED_INPUT, ConfigInputKind::Input) {
        None | Some(ConfigValue::Boolean(false)) => {}
        Some(ConfigValue::Boolean(true)) => ingest.effect(Effect {
            quantity: Quantity::Poe1(Poe1Quantity::EnemyPhysicalDamageReduction),
            op: Op::Base,
            value: CRUSHED_REDUCTION,
            conditions: Conditions::none(),
            source: Source::Config {
                input: CRUSHED_INPUT.to_owned(),
            },
        }),
        Some(ConfigValue::Number(_) | ConfigValue::String(_)) => {
            ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: CRUSHED_INPUT.to_owned(),
            });
        }
    }
}

/// Whether this module handles `input` (the boss kind only as a string:
/// the enemy model reports another type, [`super::enemy`]).
#[must_use]
pub fn handles(input: &str, value: &ConfigValue) -> bool {
    match input {
        MOVING_INPUT
        | SCORCHED_INPUT
        | SCORCH_EFFECT_INPUT
        | SAPPED_INPUT
        | SAP_EFFECT_INPUT
        | CRUSHED_INPUT
        | BRITTLE_INPUT
        | BRITTLE_EFFECT_INPUT
        | SHOCKED_INPUT
        | SHOCK_EFFECT_INPUT
        | SHOCKED_GROUND_INPUT
        | CHILLED_INPUT
        | CHILLED_BY_HITS_INPUT
        | CHILL_EFFECT_INPUT
        | DELIRIUM_INPUT
        | INTIMIDATED_INPUT
        | UNNERVED_INPUT
        | BLINDED_INPUT
        | CONSECRATED_INPUT
        | IGNITED_INPUT
        | CHILLED_SECONDS_INPUT
        | WITHERED_STACKS_INPUT
        | COVERED_IN_ASH_INPUT
        | COVERED_IN_FROST_INPUT
        | FROZEN_INPUT => true,
        i if ENEMY_LESS_DAMAGE_INPUTS.contains(&i) => true,
        BOSS_INPUT => matches!(value, ConfigValue::String(_)),
        _ => false,
    }
}

/// A count option's value (`BuildModList`: the input when set and not 0,
/// else the placeholder when set and not 0): `Ok(None)` when neither is,
/// `Err(())` for a value that is not a finite number.
fn count(set: &ConfigSet, name: &str) -> Result<Option<f64>, ()> {
    let read = |kind| match last(set, name, kind) {
        None => Ok(None),
        Some(ConfigValue::Number(n)) if !n.value().0.is_finite() => Err(()),
        Some(ConfigValue::Number(n)) => Ok(Some(n.value().0).filter(|n| *n != 0.0)),
        Some(ConfigValue::Boolean(_) | ConfigValue::String(_)) => Err(()),
    };
    match read(ConfigInputKind::Input)? {
        Some(n) => Ok(Some(n)),
        None => read(ConfigInputKind::Placeholder),
    }
}

/// An effect on the enemy's damage taken from a config input.
fn taken(op: Op, value: f64, input: &str) -> Effect {
    Effect {
        quantity: Quantity::Poe1(Poe1Quantity::EnemyDamageTaken),
        op,
        value,
        conditions: Conditions::none(),
        source: Source::Config {
            input: input.to_owned(),
        },
    }
}

/// A check input's value: `Ok(false)` when unset or off, `Err(())` for a
/// value that is not a boolean (PoB reads any other value as on; not
/// modelled, a reason).
fn check(set: &ConfigSet, name: &str) -> Result<bool, ()> {
    match last(set, name, ConfigInputKind::Input) {
        None | Some(ConfigValue::Boolean(false)) => Ok(false),
        Some(ConfigValue::Boolean(true)) => Ok(true),
        Some(ConfigValue::Number(_) | ConfigValue::String(_)) => Err(()),
    }
}

/// Intimidate, Unnerve, and Blind (module docs).
fn conditions(
    set: &ConfigSet,
    settled: &std::collections::BTreeMap<crate::condition::ConditionKey, bool>,
    ingest: &mut Ingest<'_>,
) {
    let checks = [
        (INTIMIDATED_INPUT, Flags::ATTACK),
        (UNNERVED_INPUT, Flags::SPELL),
        (BLINDED_INPUT, Flags::NONE),
    ];
    // "Nearby Enemies are Intimidated while you have Rage" (P3-8n,
    // `poe1::stacks`): the same flag as the config's, so once.
    let rage = super::stacks::intimidates(Some(set), ingest);
    // "Nearby Enemies are Intimidated" (close-out M5): the same flag;
    // also under settled conditions that all hold (the agent list,
    // 2026-11-27: "Enemies Taunted by your Warcries are Intimidated", PoB's
    // `EnemyModifier` under `UsedWarcryRecently`).
    let rage = rage.or_else(|| {
        ingest
            .effects()
            .iter()
            .find(|e| {
                e.quantity == Quantity::Poe1(Poe1Quantity::EnemyIntimidated)
                    && e.op == Op::Flag
                    && e.value != 0.0
                    && e.conditions.all == Flags::NONE
                    && e.conditions.any == Flags::NONE
                    && e.conditions
                        .states
                        .iter()
                        .all(|(k, want)| settled.get(k) == Some(want))
            })
            .map(|e| e.source.clone())
    });
    for (input, flag) in checks {
        match check(set, input) {
            Ok(false) if input == INTIMIDATED_INPUT && rage.is_some() => {
                ingest.effect(Effect {
                    conditions: Conditions::none().with_all(flag),
                    source: rage.clone().unwrap_or(Source::Rule("rage")),
                    ..taken(Op::Increased, INTIMIDATE_UNNERVE_DAMAGE_TAKEN, input)
                });
            }
            Ok(false) => {}
            Err(()) => ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: input.to_owned(),
            }),
            Ok(true) if input == BLINDED_INPUT => {
                // Blind's effect (P6-11gq): `1 + inc / 100`, `inc` the
                // `BlindEffect` INC (`CalcPerform.lua` 826); one that is
                // not unconditional is a reason.
                let mut inc = 0.0;
                let mut unread = false;
                for e in ingest
                    .effects()
                    .iter()
                    .filter(|e| e.quantity == Quantity::Poe1(Poe1Quantity::EnemyBlindEffect))
                {
                    if e.op == Op::Increased && e.conditions == Conditions::none() {
                        inc += e.value;
                    } else {
                        unread = true;
                    }
                }
                if unread {
                    ingest.reason(UnsupportedReason::UnmodelledConfig {
                        input: input.to_owned(),
                    });
                }
                let less = (BLIND_LESS_EVASION * (1.0 + inc / 100.0)).floor();
                // Blind's less evasion and, since P6-10b part 11, its less
                // accuracy (`CalcPerform.lua` 831 and 832): the same value.
                for quantity in [Poe1Quantity::EnemyEvasion, Poe1Quantity::EnemyAccuracy] {
                    ingest.effect(Effect {
                        quantity: Quantity::Poe1(quantity),
                        op: Op::More,
                        value: less,
                        conditions: Conditions::none(),
                        source: Source::Config {
                            input: input.to_owned(),
                        },
                    });
                }
            }
            Ok(true) => ingest.effect(Effect {
                conditions: Conditions::none().with_all(flag),
                ..taken(Op::Increased, INTIMIDATE_UNNERVE_DAMAGE_TAKEN, input)
            }),
        }
    }
}

/// The unconditional effects on `quantity` with `op` ingested so far, in
/// order. Every row of [`SHOCK_STATS`] is unconditional (a test), so a
/// condition can only come from a later row, which must bring its
/// handling here.
/// The shock's maximum (the agent list, 2026-11-28; `CalcPerform.lua` 3532
/// to 3538): the `ShockMax` override (PoB's first), else [`SHOCK_MAX`] plus
/// the character's `ShockMax` BASE (in every active skill's list; a skill's
/// own `ShockMax` is a stat its mapping leaves a reason).
fn shock_maximum(ingest: &Ingest<'_>) -> f64 {
    if let Some(e) = unconditional(ingest, Poe1Quantity::ShockMaximum, Op::Override).next() {
        return e.value;
    }
    SHOCK_MAX
        + unconditional(ingest, Poe1Quantity::ShockMaximum, Op::Base)
            .map(|e| e.value)
            .sum::<f64>()
}

fn unconditional<'a>(
    ingest: &'a Ingest<'_>,
    quantity: Poe1Quantity,
    op: Op,
) -> impl Iterator<Item = &'a Effect> {
    ingest.effects().iter().filter(move |e| {
        e.quantity == Quantity::Poe1(quantity) && e.op == op && e.conditions == Conditions::none()
    })
}

/// The shock the config gives the enemy (module docs) and its source: the
/// configured effect's input, or the first guaranteed shock's source when
/// the guaranteed shock is stronger. `None` when the enemy is not shocked
/// or the shock is 0, `Err` with the input whose value PoB would read
/// otherwise than the engine.
///
/// # Errors
/// The input's name, for a check that is not a boolean or a count that
/// is not a finite number.
pub fn shock(set: &ConfigSet, ingest: &Ingest<'_>) -> Result<Option<(f64, Source)>, &'static str> {
    // A skill's shock override (Summon Skitterbots, open items) shocks the
    // enemy on its own (`CalcPerform.lua` 3518 to 3520), unscaled.
    let skill_override = unconditional(ingest, Poe1Quantity::SkillShockOverride, Op::Base)
        .map(|e| (e.value, e.source.clone()))
        .fold(None, |best: Option<(f64, Source)>, (v, s)| match best {
            Some((b, _)) if b >= v => best,
            _ => Some((v, s)),
        });
    // PoB reads a check's other value as on, and a string effect as a
    // string: not modelled, a reason.
    let configured_check = checked(Some(set), SHOCKED_INPUT)?;
    // The enemy on shocked ground is shocked too (full coverage F3), with
    // no `ShockedConfig`: no configured effect.
    if !configured_check && !checked(Some(set), SHOCKED_GROUND_INPUT)? {
        return Ok(skill_override.and_then(|(v, source)| {
            let shock = crate::math::floor(crate::math::min(v, shock_maximum(ingest)));
            (shock > 0.0).then_some((shock, source))
        }));
    }
    // `ShockVal` BASE: the configured effect, 0 without one or without the
    // check's `ShockedConfig`.
    let configured = if configured_check {
        count(set, SHOCK_EFFECT_INPUT)
            .map_err(|()| SHOCK_EFFECT_INPUT)?
            .unwrap_or(0.0)
    } else {
        0.0
    };
    // The guaranteed shocks (`CalcPerform.lua` 3503 to 3530): each
    // `ShockMinimum` times `calcLib.mod(modDB, nil, "EnemyShockEffect")`,
    // `(1 + inc / 100) x round(more, 2)` (no row is `More`: 1), times the
    // enemy's `SelfShockEffect` (1: no enemy modifier); `minimum` sums
    // them and `override` keeps the largest of either.
    let inc: f64 = unconditional(ingest, Poe1Quantity::ShockEffect, Op::Increased)
        .map(|e| e.value)
        .sum();
    let scale = 1.0 + inc / 100.0;
    let mut guaranteed = 0.0_f64;
    let mut minimum = 0.0_f64;
    let mut first = None;
    for e in unconditional(ingest, Poe1Quantity::ShockMinimum, Op::Base) {
        let effect = e.value * scale;
        minimum += effect;
        guaranteed = crate::math::max(crate::math::max(guaranteed, effect), minimum);
        first.get_or_insert_with(|| e.source.clone());
    }
    // `floor(min(max(override, ShockVal), max))`, the maximum 50 without
    // modifiers (precision 0).
    if let Some((v, s)) = &skill_override
        && *v > guaranteed
    {
        guaranteed = *v;
        first = Some(s.clone());
    }
    let shock = crate::math::floor(crate::math::min(
        crate::math::max(guaranteed, configured),
        shock_maximum(ingest),
    ));
    if shock <= 0.0 {
        return Ok(None);
    }
    let source = match first {
        Some(source) if guaranteed > configured => source,
        _ => Source::Config {
            input: SHOCK_EFFECT_INPUT.to_owned(),
        },
    };
    Ok(Some((shock, source)))
}

/// The chill the enemy has (module docs) and its source: the configured
/// effect's input, or the strongest guaranteed chill's source when that
/// is stronger. `None` when the enemy is not chilled or the chill is 0.
///
/// # Errors
/// The input's name, for a check that is not a boolean or a count that
/// is not a finite number.
pub fn chill(
    set: Option<&ConfigSet>,
    ingest: &Ingest<'_>,
) -> Result<Option<(f64, Source)>, &'static str> {
    // The check: the enemy's `Condition:Chilled` and `ChilledConfig`, and
    // with them `ChillVal` BASE, the configured effect (0 without one).
    let mut chilled = false;
    let mut configured = 0.0;
    if let Some(set) = set {
        match last(set, CHILLED_INPUT, ConfigInputKind::Input) {
            None | Some(ConfigValue::Boolean(false)) => {}
            Some(ConfigValue::Boolean(true)) => {
                chilled = true;
                configured = count(set, CHILL_EFFECT_INPUT)
                    .map_err(|()| CHILL_EFFECT_INPUT)?
                    .unwrap_or(0.0);
            }
            // PoB reads any other value as on: not modelled, a reason.
            Some(ConfigValue::Number(_) | ConfigValue::String(_)) => return Err(CHILLED_INPUT),
        }
    }
    // Chilled by your hits (full coverage F3): chilled, no `ChillVal`.
    chilled |= checked(set, CHILLED_BY_HITS_INPUT)?;
    // The skills' guaranteed chills (`CalcPerform.lua` 1393 to 1396): each
    // `ChillOverride` is the default chill times `calcLib.mod(skillModList,
    // skillCfg, "EnemyChillEffect")`, `(1 + inc / 100) x round(more, 2)`
    // (no row is `More`: 1; the skill's own gems carry none, the
    // `data-parity` table `gem_effects`), and chills the enemy; the
    // enemy's `SelfChillEffect` is 1 (no enemy modifier); `override`
    // keeps the largest (3505 to 3529).
    let inc: f64 = unconditional(ingest, Poe1Quantity::ChillEffect, Op::Increased)
        .map(|e| e.value)
        .sum();
    let scale = 1.0 + inc / 100.0;
    let mut guaranteed = 0.0_f64;
    let mut strongest = None;
    for e in unconditional(ingest, Poe1Quantity::SkillChill, Op::Base) {
        chilled = true;
        // The skill's own chill effect (the agent list, 2026-11-27): its
        // increases join the character's, its more multiplies, rounded to
        // 2 decimals as `calcLib.mod`'s `More`.
        let own = |op: Op| {
            unconditional(ingest, Poe1Quantity::SkillChillEffect, op)
                .filter(|o| o.source == e.source)
                .map(|o| o.value)
        };
        let own_inc: f64 = own(Op::Increased).sum();
        let own_more: f64 = own(Op::More).map(|v| 1.0 + v / 100.0).product();
        let own_more = crate::math::round_half_up(own_more * 100.0) / 100.0;
        let scale = if own_inc == 0.0 && own_more == 1.0 {
            scale
        } else {
            (1.0 + (inc + own_inc) / 100.0) * own_more
        };
        let effect = e.value * scale;
        if strongest.is_none() || effect > guaranteed {
            guaranteed = crate::math::max(guaranteed, effect);
            strongest = Some(e.source.clone());
        }
    }
    // A skill's chill override (Summon Skitterbots, open items): unscaled
    // by the character's chill effect, and it chills the enemy.
    for e in unconditional(ingest, Poe1Quantity::SkillChillOverride, Op::Base) {
        chilled = true;
        if strongest.is_none() || e.value > guaranteed {
            guaranteed = crate::math::max(guaranteed, e.value);
            strongest = Some(e.source.clone());
        }
    }
    if !chilled {
        return Ok(None);
    }
    // `floor(min(max(override, ChillVal), max))`, the maximum 30 without
    // modifiers (precision 0).
    let chill = crate::math::floor(crate::math::min(
        crate::math::max(guaranteed, configured),
        CHILL_MAX,
    ));
    if chill <= 0.0 {
        return Ok(None);
    }
    let source = match strongest {
        Some(source) if guaranteed > configured => source,
        _ => Source::Config {
            input: CHILL_EFFECT_INPUT.to_owned(),
        },
    };
    Ok(Some((chill, source)))
}

/// Whether the enemy is chilled (PoB's `Condition:Chilled` on the enemy):
/// the config's check (`ConfigOptions.lua` 1873) or chilled by your hits
/// (1941, full coverage F3), or a skill's guaranteed chill
/// (`CalcPerform.lua` 1396), whatever its effect. `Err` with the check's
/// name for a value that is not a boolean.
pub fn chilled(set: Option<&ConfigSet>, ingest: &Ingest<'_>) -> Result<bool, &'static str> {
    let configured = checked(set, CHILLED_INPUT)?;
    let by_hits = checked(set, CHILLED_BY_HITS_INPUT)?;
    Ok(configured
        || by_hits
        || unconditional(ingest, Poe1Quantity::SkillChillOverride, Op::Base)
            .next()
            .is_some()
        || unconditional(ingest, Poe1Quantity::SkillChill, Op::Base)
            .next()
            .is_some())
}

/// The enemy's states that modifiers turn into damage taken or
/// resistance (P3-8n):
/// - consecrated ground (`CalcPerform.lua` 3591 to 3594): with the
///   enemy on it (the config's check), `DamageTaken` INC
///   `floor(DamageTakenConsecratedGround x (1 + ConsecratedGroundEffect /
///   100))`, the source the first damage taken modifier's;
/// - "Enemies Ignited or Chilled by you have #% to Elemental Resistances"
///   (`ModParser.lua` 4054): with the enemy ignited (the config's check;
///   PoB sets no other ignite) or chilled ([`chilled`]), each modifier as
///   the enemy's fire, cold, and lightning resistance;
/// - "Enemies permanently take #% increased Damage for each second
///   they've ever been Chilled by you, up to a maximum of 10%" (3812):
///   with the config's seconds (a count, which also sets
///   `ChilledByYou`, `ConfigOptions.lua` 1877), `DamageTaken` INC `num x
///   min(floor(seconds + 0.0001), 10 / num)` (`ModStore`'s multiplier
///   with its limit).
fn enemy_states(set: Option<&ConfigSet>, ingest: &mut Ingest<'_>) {
    let reason = |input: &str| UnsupportedReason::UnmodelledConfig {
        input: input.to_owned(),
    };
    let taken: Vec<Effect> = unconditional(
        ingest,
        Poe1Quantity::ConsecratedGroundDamageTaken,
        Op::Increased,
    )
    .cloned()
    .collect();
    if let Some(first) = taken.first() {
        match set.map_or(Ok(false), |s| check(s, CONSECRATED_INPUT)) {
            Err(()) => ingest.reason(reason(CONSECRATED_INPUT)),
            Ok(false) => {}
            Ok(true) => {
                let inc: f64 =
                    unconditional(ingest, Poe1Quantity::ConsecratedGroundEffect, Op::Increased)
                        .map(|e| e.value)
                        .sum();
                let sum: f64 = taken.iter().map(|e| e.value).sum();
                let value = crate::math::floor(sum * (1.0 + inc / 100.0));
                if value != 0.0 {
                    ingest.effect(Effect {
                        source: first.source.clone(),
                        ..taken_effect(Op::Increased, value)
                    });
                }
            }
        }
    }
    let resistance: Vec<Effect> =
        unconditional(ingest, Poe1Quantity::AilmentElementalResistance, Op::Base)
            .cloned()
            .collect();
    if !resistance.is_empty() {
        let ignited = set.map_or(Ok(false), |s| check(s, IGNITED_INPUT));
        match (ignited, chilled(set, ingest)) {
            (Err(()), _) => ingest.reason(reason(IGNITED_INPUT)),
            (_, Err(input)) => ingest.reason(reason(input)),
            (Ok(i), Ok(c)) if i || c => {
                for e in &resistance {
                    for t in [DamageType::Fire, DamageType::Cold, DamageType::Lightning] {
                        ingest.effect(Effect {
                            quantity: Quantity::Poe1(Poe1Quantity::EnemyResistance(t)),
                            op: Op::Base,
                            value: e.value,
                            conditions: Conditions::none(),
                            source: e.source.clone(),
                        });
                    }
                }
            }
            (Ok(_), Ok(_)) => {}
        }
    }
    // P6-11bz: a flask's damage taken while the enemy is ignited or on
    // consecrated ground, each under the config's check.
    for (quantity, input) in [
        (Poe1Quantity::IgnitedEnemyDamageTaken, IGNITED_INPUT),
        (Poe1Quantity::ConsecratedEnemyDamageTaken, CONSECRATED_INPUT),
    ] {
        let lines: Vec<Effect> = unconditional(ingest, quantity, Op::Increased)
            .cloned()
            .collect();
        if lines.is_empty() {
            continue;
        }
        match set.map_or(Ok(false), |s| check(s, input)) {
            Err(()) => ingest.reason(reason(input)),
            Ok(false) => {}
            Ok(true) => {
                for e in &lines {
                    ingest.effect(Effect {
                        source: e.source.clone(),
                        ..taken_effect(Op::Increased, e.value)
                    });
                }
            }
        }
    }
    // P6-11ca: a flask's crit chance against an enemy on consecrated ground.
    let crit: Vec<Effect> = unconditional(ingest, Poe1Quantity::ConsecratedCritChance, Op::Base)
        .cloned()
        .collect();
    if !crit.is_empty() {
        match set.map_or(Ok(false), |s| check(s, CONSECRATED_INPUT)) {
            Err(()) => ingest.reason(reason(CONSECRATED_INPUT)),
            Ok(false) => {}
            Ok(true) => {
                for e in &crit {
                    ingest.effect(Effect {
                        quantity: Quantity::CritChance,
                        op: Op::Base,
                        value: e.value,
                        conditions: Conditions::none(),
                        source: e.source.clone(),
                    });
                }
            }
        }
    }
    // P6-11bf: damage with hits against a chilled enemy ([`chilled`]): the
    // increase with `KeywordFlag.Hit`; P6-11hq: Hypothermia's more damage
    // (the only MORE, a gem stat of the main skill) with `KeywordFlag.Hit`
    // or `Ailment`.
    let vs_chilled: Vec<Effect> = [Op::Increased, Op::More]
        .into_iter()
        .flat_map(|op| unconditional(ingest, Poe1Quantity::DamageVsChilled, op).cloned())
        .collect();
    if !vs_chilled.is_empty() {
        match chilled(set, ingest) {
            Err(input) => ingest.reason(reason(input)),
            Ok(true) => {
                for e in &vs_chilled {
                    let conditions = if e.op == Op::More {
                        Conditions::none().with_any(Flags::HIT.union(Flags::AILMENT))
                    } else {
                        Conditions::none().with_all(Flags::HIT)
                    };
                    ingest.effect(Effect {
                        quantity: Quantity::Damage,
                        op: e.op,
                        value: e.value,
                        conditions,
                        source: e.source.clone(),
                    });
                }
            }
            Ok(false) => {}
        }
    }
    // Close-out M2: cold damage gained as fire per 1% of the enemy's chill
    // (PoB's `Multiplier:ChillEffect` on the enemy, `div` 1: floored).
    let per_chill: Vec<Effect> = unconditional(ingest, Poe1Quantity::ColdAsFirePerChill, Op::Base)
        .cloned()
        .collect();
    if !per_chill.is_empty() {
        match chill(set, ingest) {
            Err(input) => ingest.reason(reason(input)),
            Ok(None) => {}
            Ok(Some((effect, _))) => {
                let steps = (effect + 0.0001).floor();
                for e in &per_chill {
                    ingest.effect(Effect {
                        quantity: Quantity::Poe1(Poe1Quantity::GainAs(
                            crate::quantity::DamageType::Cold,
                            crate::quantity::DamageType::Fire,
                        )),
                        op: Op::Base,
                        value: e.value * steps,
                        conditions: Conditions::none(),
                        source: e.source.clone(),
                    });
                }
            }
        }
    }
    // P6-11ii: critical strike chance against a chilled enemy (`CritChance`
    // INC), and added cold damage against a chilled or frozen one (the
    // frozen enemy the config's check alone, [`FROZEN_INPUT`]).
    let crit_vs_chilled: Vec<Effect> =
        unconditional(ingest, Poe1Quantity::CritVsChilled, Op::Increased)
            .cloned()
            .collect();
    let added_vs: Vec<(crate::quantity::Bound, Effect)> =
        [crate::quantity::Bound::Min, crate::quantity::Bound::Max]
            .into_iter()
            .flat_map(|b| {
                unconditional(
                    ingest,
                    Poe1Quantity::AddedColdVsChilledOrFrozen(b),
                    Op::Base,
                )
                .map(move |e| (b, e.clone()))
            })
            .collect();
    if !crit_vs_chilled.is_empty() || !added_vs.is_empty() {
        match chilled(set, ingest) {
            Err(input) => ingest.reason(reason(input)),
            Ok(is_chilled) => {
                if is_chilled {
                    for e in &crit_vs_chilled {
                        ingest.effect(Effect {
                            quantity: Quantity::CritChance,
                            op: Op::Increased,
                            value: e.value,
                            conditions: Conditions::none(),
                            source: e.source.clone(),
                        });
                    }
                }
                if !added_vs.is_empty() {
                    let frozen = match set.map_or(Ok(false), |s| check(s, FROZEN_INPUT)) {
                        Err(()) => {
                            ingest.reason(reason(FROZEN_INPUT));
                            None
                        }
                        Ok(frozen) => Some(frozen),
                    };
                    if is_chilled || frozen == Some(true) {
                        for (b, e) in &added_vs {
                            ingest.effect(Effect {
                                quantity: Quantity::AddedDamage(DamageType::Cold, *b),
                                op: Op::Base,
                                value: e.value,
                                conditions: Conditions::none(),
                                source: e.source.clone(),
                            });
                        }
                    }
                }
            }
        }
    }
    let per: Vec<Effect> = unconditional(ingest, Poe1Quantity::ChillSecondsDamageTaken, Op::Base)
        .cloned()
        .collect();
    if !per.is_empty() {
        match set.map_or(Ok(None), |s| count(s, CHILLED_SECONDS_INPUT)) {
            Err(()) => ingest.reason(reason(CHILLED_SECONDS_INPUT)),
            Ok(None) => {}
            Ok(Some(seconds)) => {
                for e in &per {
                    if e.value == 0.0 {
                        continue;
                    }
                    let mult = crate::math::min(
                        crate::math::floor(seconds + 0.0001),
                        CHILL_SECONDS_MAX / e.value,
                    );
                    let value = e.value * mult;
                    if value != 0.0 {
                        ingest.effect(Effect {
                            source: e.source.clone(),
                            ..taken_effect(Op::Increased, value)
                        });
                    }
                }
            }
        }
    }
}

/// An effect on the enemy's damage taken, its source to be set.
fn taken_effect(op: Op, value: f64) -> Effect {
    Effect {
        quantity: Quantity::Poe1(Poe1Quantity::EnemyDamageTaken),
        op,
        value,
        conditions: Conditions::none(),
        source: Source::Rule("enemy-damage-taken"),
    }
}

/// The chill's damage taken (P3-8m, module docs): with a flag that turns
/// the chill into damage taken, the enemy takes the chill as increased
/// damage taken while chilled; PoB reads the flags in order
/// (`CalcPerform.lua` 3438 to 3445): every type's first, then cold's.
/// Without such a flag the chill only slows the enemy (no slice field).
fn chill_damage_taken(set: Option<&ConfigSet>, ingest: &mut Ingest<'_>) {
    let flagged = |ingest: &Ingest<'_>, t| {
        unconditional(ingest, Poe1Quantity::ChillDamageTaken(t), Op::Flag)
            .next()
            .is_some()
    };
    // Bonechill (P6-11fv, `CalcPerform.lua` 3444): last in the order, and
    // only when a chilling area with it guarantees the chill or the
    // config sets the chill's effect (`ChillVal` above 0).
    let bonechill = |ingest: &Ingest<'_>, guaranteed: bool| {
        unconditional(ingest, Poe1Quantity::Bonechill(guaranteed), Op::Flag)
            .next()
            .is_some()
    };
    let configured_chill = || {
        set.is_some_and(|set| {
            matches!(
                last(set, CHILLED_INPUT, ConfigInputKind::Input),
                Some(ConfigValue::Boolean(true))
            ) && count(set, CHILL_EFFECT_INPUT).is_ok_and(|v| v.is_some_and(|v| v > 0.0))
        })
    };
    let quantity = if flagged(ingest, None) {
        Poe1Quantity::EnemyDamageTaken
    } else if flagged(ingest, Some(DamageType::Cold))
        || bonechill(ingest, true)
        || (bonechill(ingest, false) && configured_chill())
    {
        Poe1Quantity::EnemyTypeDamageTaken(DamageType::Cold)
    } else {
        return;
    };
    match chill(set, ingest) {
        Ok(Some((chill, source))) => ingest.effect(Effect {
            quantity: Quantity::Poe1(quantity),
            op: Op::Increased,
            value: chill,
            conditions: Conditions::none(),
            source,
        }),
        Ok(None) => {}
        Err(input) => ingest.reason(UnsupportedReason::UnmodelledConfig {
            input: input.to_owned(),
        }),
    }
}

/// The enemy's Withered stacks (P6-11aq; `CalcPerform.lua` 812 to 815,
/// 2704 to 2707; `ConfigOptions.lua` 1813): when an active skill can
/// wither, the configured stacks, at most 15, each give the enemy `effect`
/// increased chaos damage taken, `effect` the largest of the skills':
/// `floor(6 x (1 + WitherEffect / 100))`, a minion skill's
/// `floor(6 x (1 + MinionWitherEffect / 100))` (no mapping gives the
/// latter, so 6). A skill can wither when the character's stats say so
/// ([`Poe1Quantity::CanWither`]) or its gems' stats at their levels hold
/// [`CAN_WITHER_STATS`] or its own of [`CAN_WITHER_SKILL_STATS`].
fn withered(input: &crate::input::CalcInput<'_>, set: Option<&ConfigSet>, ingest: &mut Ingest<'_>) {
    let Some(set) = set else { return };
    let stacks = match count(set, WITHERED_STACKS_INPUT) {
        Ok(None) => return,
        other => other,
    };
    // The character's own flag; a gem's stat is the skill's own, read by
    // the scan below.
    let everyone = unconditional(ingest, Poe1Quantity::CanWither, Op::Flag)
        .any(|e| !matches!(e.source, Source::Gem { .. }));
    let Some((player, minion)) = super::gems::can_wither(input, everyone) else {
        return;
    };
    // A value that is not a finite number, read only when a skill can
    // wither.
    let Ok(Some(stacks)) = stacks else {
        ingest.reason(UnsupportedReason::UnmodelledConfig {
            input: WITHERED_STACKS_INPUT.to_owned(),
        });
        return;
    };
    let stacks = stacks.min(WITHERED_STACK_LIMIT);
    let q = Quantity::Poe1(Poe1Quantity::WitherEffect);
    let conditional: Vec<Source> = ingest
        .effects()
        .iter()
        .filter(|e| e.quantity == q && e.conditions != Conditions::none())
        .map(|e| e.source.clone())
        .collect();
    for source in conditional {
        ingest.reason(UnsupportedReason::UnmodelledCondition {
            condition: crate::condition::ConditionKey::new("wither-effect"),
            quantity: q,
            source,
        });
    }
    let inc: f64 = unconditional(ingest, Poe1Quantity::WitherEffect, Op::Increased)
        .map(|e| e.value)
        .sum();
    let player = player.then(|| crate::math::floor(WITHERED_BASE * (1.0 + inc / 100.0)));
    let minion = minion.then_some(WITHERED_BASE);
    let effect = player
        .into_iter()
        .chain(minion)
        .fold(f64::NEG_INFINITY, f64::max);
    ingest.effect(Effect {
        quantity: Quantity::Poe1(Poe1Quantity::EnemyTypeDamageTaken(DamageType::Chaos)),
        op: Op::Increased,
        value: effect * stacks,
        conditions: Conditions::none(),
        source: Source::Config {
            input: WITHERED_STACKS_INPUT.to_owned(),
        },
    });
}

/// Adds the enemy's damage taken from the active config set and the
/// skills' guaranteed chills (module docs). A value the engine does not
/// read as PoB does is a reason under its input.
pub fn damage_taken(
    input: &crate::input::CalcInput<'_>,
    set: Option<&ConfigSet>,
    ingest: &mut Ingest<'_>,
) {
    let (build, data) = (input.build, input.data);
    withered(input, set, ingest);
    chill_damage_taken(set, ingest);
    enemy_states(set, ingest);
    let Some(set) = set else { return };
    let settled = ingest
        .states()
        .cloned()
        .unwrap_or_else(|| super::states::states(input));
    conditions(set, &settled, ingest);
    covered(input, set, ingest);
    moving(set, ingest);
    alt_ailments(set, ingest);
    match shock(set, ingest) {
        Ok(Some((shock, source))) => ingest.effect(Effect {
            source,
            ..taken(Op::Increased, shock, SHOCK_EFFECT_INPUT)
        }),
        Ok(None) => {}
        Err(input) => ingest.reason(UnsupportedReason::UnmodelledConfig {
            input: input.to_owned(),
        }),
    }
    // The enemy model reads the kind; an unknown one or another type is
    // its problem (a reason on the fields that read the enemy), read as
    // the default kind, never as Uber.
    if enemy::enemy(build, data).kind == BossKind::Uber {
        ingest.effect(taken(Op::More, UBER_DAMAGE_TAKEN, BOSS_INPUT));
    }
    match last(set, DELIRIUM_INPUT, ConfigInputKind::Input) {
        // The list's "None" (`val = 0`), or absent: nothing.
        None => {}
        Some(ConfigValue::Number(n)) if n.value().0 == 0.0 => {}
        Some(ConfigValue::String(s)) => match DELIRIUM.iter().find(|(v, _)| v == s) {
            Some(&(_, more)) => {
                ingest.effect(taken(Op::More, more, DELIRIUM_INPUT));
                // Its increased damage of the enemy (`Damage` INC 6, 12,
                // 18, 24, 30: 6/16 of the less damage taken,
                // `ConfigOptions.lua` 2222 to 2243), which only the enemy's
                // hit reads (P6-10b part 12).
                ingest.effect(Effect {
                    quantity: Quantity::Poe1(Poe1Quantity::EnemyDamage),
                    op: Op::Increased,
                    value: -more * 6.0 / 16.0,
                    conditions: Conditions::none(),
                    source: Source::Config {
                        input: DELIRIUM_INPUT.to_owned(),
                    },
                });
            }
            None => ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: DELIRIUM_INPUT.to_owned(),
            }),
        },
        Some(_) => ingest.reason(UnsupportedReason::UnmodelledConfig {
            input: DELIRIUM_INPUT.to_owned(),
        }),
    }
    for input in ENEMY_LESS_DAMAGE_INPUTS {
        match last(set, input, ConfigInputKind::Input) {
            None | Some(ConfigValue::Boolean(false)) => {}
            Some(ConfigValue::Boolean(true)) => ingest.effect(Effect {
                quantity: Quantity::Poe1(Poe1Quantity::EnemyDamage),
                op: Op::More,
                value: ENEMY_LESS_DAMAGE,
                conditions: Conditions::none(),
                source: Source::Config {
                    input: input.to_owned(),
                },
            }),
            Some(_) => ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: input.to_owned(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poe1::mapping::{HIT_ROWS, LOCAL_ROWS, NO_EFFECT, ROWS, WEAPON_ROWS};

    /// A word of the stat ID is one of `words`.
    fn names(id: &str, words: &[&str]) -> bool {
        id.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| words.contains(&w))
    }

    /// `NoEffect` rows that name shock or damage taken, each checked: none
    /// sets the enemy's shock or damage taken.
    const NO_EFFECT_ROWS: &[&str] = &[
        // Close-out N: an unparsed line, no slice field.
        "shocked_enemies_explode_for_%_life_as_lightning_damage",
        // Close-out N: an unparsed line, no slice field.
        "shock_nova_ring_chance_to_shock_+%",
        // Close-out N: an unparsed line, no slice field.
        "refresh_duration_of_shock_chill_ignite_on_enemy_when_cursing_enemy",
        // Close-out N: an unparsed line, no slice field.
        "permanenet_mercenary_damage_taken_recouped_as_life_%_if_life_lower_than_parents_life",
        // Close-out M3: elemental damage can shock, as all damage.
        "elemental_damage_can_shock",
        // Close-out M1: a shock on you, guarded by the config's checks.
        "unaffected_by_shock_if_cast_conductivity_in_past_10_seconds",
        // A chance to shock: PoB shocks the enemy only from its config or
        // a guaranteed source (P3-10, P3-8c; "All Damage can Shock" and
        // "Hits always Shock", P3-8k).
        "all_damage_can_shock",
        "always_shock",
        // P6-8a: Cast when Damage Taken's chance and threshold (the
        // trigger's, `poe1::triggers`), not the enemy's damage taken.
        "cast_on_damage_taken_%",
        "cast_on_damage_taken_threshold",
        "base_chance_to_shock_%",
        "base_chance_to_shock_%_from_skill",
        // P6-11em: the chance to be frozen, shocked, and ignited: yours.
        "chance_to_be_frozen_shocked_ignited_%",
        // Shock on you: not the enemy's.
        "base_avoid_shock_%",
        "has_avoid_shock_as_avoid_all_elemental_ailments",
        "cannot_be_shocked_while_at_maximum_power_charges",
        // The pantheon's souls (P3-12g): damage taken by you, its
        // reduction, and shock on you, not the enemy's.
        "shocked_effect_on_self_+%",
        // P6-11id: your damage taken from other enemies near your marked
        // enemy, which PoB does not apply (text left over).
        "damage_taken_+%_final_from_enemies_near_marked_enemy",
    ];

    /// The module's argument: no mapped stat reads or sets the enemy's
    /// shock or damage taken, so every stat that does is a reason or
    /// reaches no slice field.
    #[test]
    fn no_mapped_stat_should_set_the_enemys_shock_or_damage_taken() {
        let words = ["shock", "shocked", "shocks", "taken"];
        let ids = HIT_ROWS
            .iter()
            .map(|r| r.0)
            .chain(ROWS.iter().map(|r| r.0))
            .chain(LOCAL_ROWS.iter().map(|r| r.0))
            .chain(WEAPON_ROWS.iter().map(|r| r.0))
            .chain(crate::poe1::mapping_w2::ROWS.iter().map(|r| r.0));
        // The rows this module reads (P3-8n): consecrated ground's damage
        // taken, applied with the enemy on it (`enemy_states`).
        // P6-2b: "#% chance to Freeze, Shock and Ignite" sets only the
        // ignite's chance (`poe1::ailment`), never the enemy's shock.
        let read_here = [
            "consecrated_ground_enemy_damage_taken_+%",
            // P6-11bz: a flask's, read here under the config's checks.
            "local_flask_during_effect_enemy_damage_taken_+%_on_consecrated_ground",
            "local_flask_enemies_ignited_during_flask_effect_damage_taken_+%",
            "chance_to_freeze_shock_ignite_%",
            // P6-11hp: Bear Trap's debuff as the main skill, the enemy's
            // damage taken from traps and mines that a trap's or a mine's
            // hit reads (`hit`, as another group's Bear Trap in `poe1::gems`).
            "bear_trap_damage_taken_+%_from_traps_and_mines",
            // Full coverage F4: attack speed if you have taken a savage hit
            // recently, the config's check (`BeenSavageHitRecently`); "taken"
            // names the hit you took, not the enemy's damage taken.
            "gain_attack_speed_+%_for_4_seconds_if_taken_savage_hit",
            // P6-11as: damage you take recouped as mana (`poe1::enemy_hit`).
            "damage_taken_goes_to_mana_%",
            // P6-10a: and as life, the same way.
            "damage_taken_goes_to_life_over_4_seconds_%",
            // P6-8a: Cast when Damage Taken's own less damage on the spell it
            // triggers; "damage taken" names the trigger, not the enemy.
            "cast_on_damage_taken_damage_+%_final",
            // P6-10b part 10: damage the character takes (`poe1::taken`),
            // not the enemy's.
            "base_damage_taken_+%",
            "base_physical_damage_over_time_taken_+%",
            "chaos_damage_taken_+%",
            "chaos_damage_taken_over_time_+%",
            "cold_damage_taken_+%",
            "elemental_damage_taken_+%",
            "fire_damage_taken_+%",
            "lightning_damage_taken_+%",
            "marauder_hidden_ascendancy_damage_taken_+%_final",
            "passive_mastery_damage_taken_over_time_+%_final",
            // P6-10b part 15: damage taken from mana before life (the
            // character's pools, `poe1::enemy_hit`).
            "lightning_damage_%_taken_from_mana_before_life",
            "physical_damage_%_taken_from_mana_before_life",
            "physical_damage_taken_+%",
            // P6-10b part 12: the character's damage taken as another
            // type and flat damage taken (`poe1::enemy_hit`).
            "base_fire_hit_damage_taken_%_as_physical",
            "chaos_damage_taken_+",
            "chaos_hit_and_dot_damage_%_taken_as_fire",
            "chaos_hit_and_dot_damage_%_taken_as_lightning",
            "cold_damage_taken_%_as_fire",
            "cold_damage_taken_%_as_lightning",
            "cold_damage_taken_+",
            "cold_hit_and_dot_damage_%_taken_as_fire",
            "cold_hit_and_dot_damage_%_taken_as_lightning",
            "elemental_damage_taken_%_as_chaos",
            "elemental_hit_damage_taken_%_as_physical",
            "fire_damage_taken_%_as_cold",
            "fire_damage_taken_%_as_lightning",
            "fire_damage_taken_+",
            "fire_hit_and_dot_damage_%_taken_as_lightning",
            "lightning_damage_taken_%_as_cold",
            "lightning_damage_taken_%_as_fire",
            "lightning_hit_and_dot_damage_%_taken_as_fire",
            "physical_attack_damage_taken_+",
            "physical_damage_taken_%_as_chaos",
            "physical_damage_taken_%_as_cold",
            "physical_damage_taken_%_as_fire",
            "physical_damage_taken_%_as_lightning",
            "physical_damage_taken_+",
            "physical_hit_and_dot_damage_%_taken_as_fire",
            "physical_ranged_attack_damage_taken_+",
            // Full coverage F4 batch 7: the character's damage taken on a
            // state (`SelfDamageTaken`, `poe1::taken`), not the enemy's.
            "damage_taken_+%_if_not_hit_recently_final",
            "damage_taken_+%_on_full_life",
            "damage_taken_+%_while_es_full",
            "damage_taken_+%_while_phasing",
            "elemental_damage_taken_+%_while_stationary",
            "passive_mastery_physical_damage_taken_+%_final_while_on_full_energy_shield",
            "physical_and_chaos_damage_taken_+%_final_while_not_unhinged",
        ];
        for id in ids {
            assert!(
                !names(id, &words) || read_here.contains(&id),
                "{id}: revisit poe1::damage_taken"
            );
        }
        for (id, _) in NO_EFFECT {
            assert!(
                !names(id, &words) || NO_EFFECT_ROWS.contains(id),
                "{id}: a NoEffect row naming shock or damage taken; check it and list it"
            );
        }
        for id in NO_EFFECT_ROWS {
            assert!(NO_EFFECT.iter().any(|(r, _)| r == id), "{id}: not a row");
        }
    }

    /// No mapped row, and no `NoEffect` row but the listed one, names
    /// Intimidate, Unnerve, or Blind (P3-12g): such a stat (intimidating or
    /// blinding on hit, a stronger Blind) is a reason, so the configured
    /// conditions are the only ones the engine applies, as in a build
    /// without those stats in PoB.
    #[test]
    fn no_mapped_stat_should_name_intimidate_unnerve_or_blind() {
        use crate::ingest::{StatMap, StatMapping};
        use crate::poe1::ArmourSlot;
        use crate::poe1::mapping::{PieceMapping, Poe1Mapping, SkillMapping, WeaponMapping};
        use loom_domain::StatId;

        let words = [
            "intimidate",
            "intimidated",
            "intimidates",
            "unnerve",
            "unnerved",
            "unnerves",
            "blind",
            "blinded",
            "blinds",
        ];
        // Blind on you, not the enemy's (the pantheon's Garukhan).
        // P6-11at: a chance to unnerve on hit, from which PoB reads no
        // modifier (the enemy's Unnerve is the config's).
        // P6-11ba: chances to blind on hit (yours and your minions'), which
        // PoB does not parse (the enemy's Blind is the config's).
        // P6-11hu: a chance to intimidate on hit, which no PoB stat map
        // reads (the enemy's Intimidate is the config's).
        let listed = [
            // Close-out M3: attacks' chance to intimidate, the same.
            "attacks_intimidate_on_hit_%",
            "attacks_chance_to_blind_on_hit_%",
            "cannot_be_blinded",
            "chance_to_intimidate_on_hit_%",
            "chance_to_unnerve_on_hit_%",
            "global_chance_to_blind_on_hit_%",
            // P6-11id: a weapon's local chance, the same.
            "local_chance_to_blind_on_hit_%",
            "minion_attacks_chance_to_blind_on_hit_%",
        ];
        let ids = HIT_ROWS
            .iter()
            .map(|r| r.0)
            .chain(ROWS.iter().map(|r| r.0))
            .chain(LOCAL_ROWS.iter().map(|r| r.0))
            .chain(WEAPON_ROWS.iter().map(|r| r.0))
            .chain(crate::poe1::mapping_w2::ROWS.iter().map(|r| r.0));
        for id in ids {
            // P6-11gq: Blind's effect, which this module reads.
            // Close-out M5: "Nearby Enemies are Intimidated", read here.
            assert!(
                !names(id, &words)
                    || id == BLIND_EFFECT_STAT
                    || id == "local_display_nearby_enemies_are_intimidated",
                "{id}: revisit poe1::damage_taken"
            );
        }
        for (id, _) in NO_EFFECT {
            assert!(
                !names(id, &words) || listed.contains(id),
                "{id}: a NoEffect row naming Intimidate, Unnerve, or Blind"
            );
        }
        let piece = PieceMapping {
            slot: ArmourSlot::Helmet,
        };
        let mappings: [&dyn StatMapping; 4] = [&Poe1Mapping, &SkillMapping, &piece, &WeaponMapping];
        for stat in BLIND_DEPENDS_ON {
            for m in mappings {
                assert_eq!(m.map(&StatId::new(*stat)), StatMap::Unmapped, "{stat}");
            }
        }
    }

    /// The shock's rows (P3-8k) and the chill's (P3-8m): sorted, read
    /// unconditionally by the character mapping (a stat of both tables
    /// gives both effects, the shock's first), reasons through the gem
    /// mapping (PoB scales a guaranteed shock or chill by the character's
    /// effect, not the skill's); the stats left stay reasons through every
    /// mapping.
    #[test]
    fn the_ailment_rows_should_be_read_as_pob_does() {
        use crate::ingest::{StatMap, StatMapping};
        use crate::poe1::ArmourSlot;
        use crate::poe1::mapping::{PieceMapping, Poe1Mapping, SkillMapping, WeaponMapping};
        use loom_domain::StatId;

        assert!(SHOCK_STATS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(CHILL_STATS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(SHOCK_DEPENDS_ON.windows(2).all(|w| w[0] < w[1]));
        assert!(CHILL_DEPENDS_ON.windows(2).all(|w| w[0] < w[1]));
        for (stat, ..) in SHOCK_STATS.iter().chain(&CHILL_STATS) {
            let StatMap::Effects(effects) = Poe1Mapping.map(&StatId::new(*stat)) else {
                panic!("{stat} is not mapped");
            };
            let want: Vec<(Quantity, Op)> = SHOCK_STATS
                .iter()
                .chain(&CHILL_STATS)
                .filter(|(id, ..)| id == stat)
                .map(|&(_, q, op)| (Quantity::Poe1(q), op))
                .collect();
            let got: Vec<(Quantity, Op)> = effects.iter().map(|e| (e.quantity, e.op)).collect();
            assert_eq!(got, want, "{stat}");
            for e in &effects {
                assert_eq!(e.conditions, Conditions::none(), "{stat}");
                assert_eq!(e.scale, 1.0, "{stat}");
            }
            assert_eq!(
                SkillMapping.map(&StatId::new(*stat)),
                StatMap::Unmapped,
                "{stat}"
            );
            assert!(!SHOCK_DEPENDS_ON.contains(stat), "{stat}");
            assert!(!CHILL_DEPENDS_ON.contains(stat), "{stat}");
        }
        let piece = PieceMapping {
            slot: ArmourSlot::Helmet,
        };
        let mappings: [&dyn StatMapping; 4] = [&Poe1Mapping, &SkillMapping, &piece, &WeaponMapping];
        for &stat in SHOCK_DEPENDS_ON.iter().chain(CHILL_DEPENDS_ON) {
            for m in mappings {
                assert_eq!(m.map(&StatId::new(stat)), StatMap::Unmapped, "{stat}");
            }
        }
    }

    /// PoB's arithmetic (`CalcPerform.lua` 3503 to 3546): the minimums
    /// scaled and summed, the larger of them and the configured effect,
    /// at most 50, floored; the source the stronger one's.
    #[test]
    fn the_shock_should_follow_pobs_arithmetic() {
        use crate::poe1::Poe1Mapping;
        use loom_domain::{ConfigInput, ConfigSetId, Number, Ordered, Sourced};

        let set = |inputs: &[(&str, ConfigValue)]| {
            let mut s = ConfigSet {
                id: ConfigSetId(1),
                title: None,
                inputs: Ordered::new(),
                custom_modifiers: Vec::new(),
                attributes: Vec::new(),
            };
            for (name, value) in inputs {
                s.inputs.push(ConfigInput {
                    name: (*name).to_owned(),
                    value: value.clone(),
                    kind: ConfigInputKind::Input,
                    lines: Vec::new(),
                    attributes: Vec::new(),
                });
            }
            s
        };
        let passive = |node| Source::Passive {
            node: loom_domain::NodeId(node),
        };
        let effect = |quantity, op, value, source| Effect {
            quantity: Quantity::Poe1(quantity),
            op,
            value,
            conditions: Conditions::none(),
            source,
        };
        let shocked = |configured: f64| {
            set(&[
                (SHOCKED_INPUT, ConfigValue::Boolean(true)),
                (
                    SHOCK_EFFECT_INPUT,
                    ConfigValue::Number(Sourced::new(Number(configured))),
                ),
            ])
        };
        let config = Source::Config {
            input: SHOCK_EFFECT_INPUT.to_owned(),
        };
        for (effects, configured, want) in [
            (vec![], 20.0, Some((20.0, config.clone()))),
            (
                vec![effect(
                    Poe1Quantity::ShockMinimum,
                    Op::Base,
                    25.0,
                    passive(1),
                )],
                20.0,
                Some((25.0, passive(1))),
            ),
            // 25 x 1.1 = 27.500000000000004, floored.
            (
                vec![
                    effect(Poe1Quantity::ShockEffect, Op::Increased, 10.0, passive(2)),
                    effect(Poe1Quantity::ShockMinimum, Op::Base, 25.0, passive(1)),
                ],
                20.0,
                Some((27.0, passive(1))),
            ),
            // A tie keeps the configured effect's source.
            (
                vec![effect(
                    Poe1Quantity::ShockMinimum,
                    Op::Base,
                    20.0,
                    passive(1),
                )],
                20.0,
                Some((20.0, config.clone())),
            ),
            // Summed minimums, the first one's source.
            (
                vec![
                    effect(Poe1Quantity::ShockMinimum, Op::Base, 10.0, passive(3)),
                    effect(Poe1Quantity::ShockMinimum, Op::Base, 25.0, passive(1)),
                ],
                0.0,
                Some((35.0, passive(3))),
            ),
            // A conditional effect is not read (no row gives one).
            (
                vec![Effect {
                    conditions: Conditions::none().with_all(crate::condition::Flags::SPELL),
                    ..effect(Poe1Quantity::ShockMinimum, Op::Base, 25.0, passive(1))
                }],
                0.0,
                None,
            ),
        ] {
            let mut ingest = Ingest::new(&Poe1Mapping);
            for e in effects.clone() {
                ingest.effect(e);
            }
            assert_eq!(
                shock(&shocked(configured), &ingest),
                Ok(want),
                "{effects:?}"
            );
        }
        // Without the check, a minimum shocks nothing.
        let mut ingest = Ingest::new(&Poe1Mapping);
        ingest.effect(effect(
            Poe1Quantity::ShockMinimum,
            Op::Base,
            25.0,
            passive(1),
        ));
        assert_eq!(shock(&set(&[]), &ingest), Ok(None));
    }

    #[test]
    fn the_inputs_should_not_be_named_only() {
        for input in [
            SHOCKED_INPUT,
            SHOCK_EFFECT_INPUT,
            DELIRIUM_INPUT,
            BOSS_INPUT,
            INTIMIDATED_INPUT,
            UNNERVED_INPUT,
            BLINDED_INPUT,
            ENEMY_LESS_DAMAGE_INPUTS[0],
            ENEMY_LESS_DAMAGE_INPUTS[1],
        ] {
            assert!(!super::super::config::named_only(input), "{input}");
            assert!(!super::super::config::enemy_damage(input), "{input}");
            assert!(!super::super::charges::is_charge_input(input), "{input}");
        }
    }
}
