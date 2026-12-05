//! Buffs the config turns on (Phase 3 plan, step 12; P3-12f): Onslaught;
//! since P3-8n, Arcane Surge and Convergence.
//!
//! What PoB v2.67.2 does:
//! - `buffOnslaught` (`Modules/ConfigOptions.lua` 1010 to 1012), a check,
//!   sets `Condition:Onslaught` in combat; `calcs.initModDB`
//!   (`Modules/CalcSetup.lua` 97) turns it into the `Onslaught` flag;
//! - `calcs.perform` (`Modules/CalcPerform.lua` 682 to 711): with the
//!   flag, the effect is `floor(20 x (1 + inc / 100))`, `inc` the
//!   `OnslaughtEffect` and `BuffEffectOnSelf` INC sums (and a Silver
//!   Flask's effect when one is active), given as increased attack speed,
//!   increased cast speed, and increased movement speed (not a slice
//!   field).
//!
//! - a modifier "Onslaught" (`base_should_have_onslaught_from_stat`; PoB
//!   `ModParser.lua` 3973, in a custom block or on an item) sets the same
//!   condition without the combat tag.
//!
//! What the engine does: with the check on, or any unconditional `Flag`
//! effect on [`Poe1Quantity::Onslaught`] (the stat's mapping row, P3-12j),
//! `Speed` INC 20 for attacks and for casts, once: PoB's flag counts once
//! whatever the number of sources. Its source is the config input, else
//! the first flag's. Everything else that changes it is a modifier, so a
//! stat ([`DEPENDS_ON`], which must stay reasons: a test), or an active
//! flask, which is a reason on its own (`collect`). Other sources of
//! Onslaught (on kill, from a flask, a skill) are modifiers or other gems,
//! reasons too.
//!
//! **Arcane Surge** (P3-8n). `buffArcaneSurge` (`ConfigOptions.lua` 1002)
//! sets `Condition:ArcaneSurge`; `CalcPerform.lua` (686 to 705) then sets
//! `AffectedByArcaneSurge` (read by Arcane Surge Support's more spell
//! damage, a mapping row with [`super::conditions::ARCANE_SURGE`]) and
//! gives cast `Speed` INC `(Max(ArcaneSurgeCastSpeed) or 20) x effect`,
//! the effect `1 + (ArcaneSurgeEffect + BuffEffectOnSelf) / 100` (and a
//! flask's share): no effect stat is mapped ([`ARCANE_SURGE_DEPENDS_ON`]),
//! so 1; and its mana regeneration, `ManaRegen` INC `(Max(ArcaneSurgeManaRegen)
//! or 30) x effect` (P6-10b). `ArcaneSurgeDamage` (unmapped) is not
//! here. Its source is the input.
//!
//! **Convergence** (P3-8n). `conditionConvergence` (1430) sets
//! `Condition:Convergence` only with `Condition:CanGainConvergence` ("Gain
//! Convergence when you Hit a Unique Enemy", [`Poe1Quantity::CanGainConvergence`]);
//! `CalcSetup.lua` (108) makes it the `Convergence` flag and
//! `CalcPerform.lua` (755 to 758) gives `ElementalDamage` MORE `floor(30 x
//! (1 + BuffEffectOnSelf / 100))`, here 30 (`BuffEffectOnSelf` unmapped).
//!
//! **Tailwind and Adrenaline** (P6-4a). `buffTailwind` (`ConfigOptions.lua`
//! 1034) and `buffAdrenaline` (1037) set `Condition:Tailwind` and
//! `Condition:Adrenaline` in combat; `CalcSetup.lua` (84, 85) makes each
//! its flag, and `CalcPerform.lua` gives:
//! - Tailwind (733 to 736): `ActionSpeed` INC `floor(8 x (1 +
//!   (TailwindEffectOnSelf + BuffEffectOnSelf) / 100))`;
//! - Adrenaline (740 to 746): `Damage` INC `floor(100 x effect)`, `Speed`
//!   INC `floor(25 x effect)` for attacks and for casts, the effect `1 +
//!   BuffEffectOnSelf / 100`; its movement speed (P6-10b) and its
//!   `PhysicalDamageReduction` BASE `floor(10 x effect)` (P6-10b part 5).
//!
//! **Unholy Might** (open items, S8). `buffUnholyMight`
//! (`ConfigOptions.lua` 1008 to 1011) sets `Condition:UnholyMight` and
//! `Condition:CanWither` in combat; `CalcSetup.lua` (82) makes the first
//! the `UnholyMight` flag, and `CalcPerform.lua` (720 to 724) gives
//! `PhysicalDamageConvertToChaos` BASE `floor(100 x (1 + BuffEffectOnSelf
//! / 100))` (here 100) and `CanWither`, which enables Withered's chaos
//! damage taken (2704 to 2707, 811 to 814; [`super::damage_taken`]). Other
//! sources of Unholy Might ("Unholy Might during Flask effect", on block)
//! are unmapped stats, reasons.
//!
//! **Chaotic Might** (full coverage F3). `buffChaoticMight`
//! (`ConfigOptions.lua` 1050) sets `Condition:ChaoticMight` in combat;
//! `CalcSetup.lua` (99) makes it the `ChaoticMight` flag, and
//! `CalcPerform.lua` (779 to 782) gives `PhysicalDamageGainAsChaos` BASE
//! `floor(30 x (1 + BuffEffectOnSelf / 100))`, here 30.
//!
//! "Gain Adrenaline for # seconds on Kill" grants Adrenaline while killed
//! recently is settled true (P6-11ih).
//!
//! `buff_effect_on_self_+%` is unmapped ([`DEPENDS_ON`]), so a reason;
//! Tailwind's own effect is read (P6-11ia, [`TAILWIND_EFFECT_STATS`]: "#%
//! increased Effect of Tailwind on you", and per Gale Force through
//! `super::stacks`), the others are the constants. Gathering Winds' stat
//! also grants Tailwind (P6-11ia, as PoB's node text); other sources of
//! either buff are unmapped stats, so reasons; the conditions themselves are read
//! only by modifiers, which leave an unsettled condition a reason.

use loom_domain::{ConfigInputKind, ConfigSet, ConfigValue};

use super::Poe1Quantity;
use super::charges::{ChargeKind, ChargeValue};
use super::{TakenOf, TakenWhen};
use crate::condition::Flags;
use crate::ingest::Ingest;
use crate::quantity::DamageType;
use crate::quantity::{Op, Quantity};
use crate::source::Source;
use crate::state::UnsupportedReason;
use crate::store::{Conditions, Effect};

/// The check that grants Onslaught.
pub const ONSLAUGHT_INPUT: &str = "buffOnslaught";

/// Onslaught's increased attack and cast speed without modifiers (PoB's
/// constant, `CalcPerform.lua` 704).
pub const ONSLAUGHT_SPEED: f64 = 20.0;

/// The stats that change Onslaught's effect (PoB's `OnslaughtEffect` and
/// `BuffEffectOnSelf`, `ModParser.lua` 478, 682, 683), sorted: they must
/// stay reasons while the engine adds the constant effect.
pub const DEPENDS_ON: &[&str] = &[
    "buff_effect_on_self_+%",
    "map_monster_and_player_onslaught_effect_+%",
    "onslaught_effect_+%",
];

/// The check that grants Arcane Surge (its condition is
/// [`super::conditions`]' too).
pub const ARCANE_SURGE_INPUT: &str = "buffArcaneSurge";

/// Arcane Surge's increased cast speed without a support (PoB's `or 20`).
pub const ARCANE_SURGE_SPEED: f64 = 20.0;

/// The stats that change Arcane Surge's effect (PoB's `ArcaneSurgeEffect`,
/// `BuffEffectOnSelf`, and the flask's share), sorted: they must stay
/// reasons while the engine gives the effect 1.
pub const ARCANE_SURGE_DEPENDS_ON: &[&str] = &[
    "additive_flask_effect_modifiers_apply_to_arcane_surge",
    "additive_flask_effect_modifiers_apply_to_arcane_surge_at_%_value",
    "arcane_surge_cast_speed_+%",
    "buff_effect_on_self_+%",
];

/// The check that gives Convergence.
pub const CONVERGENCE_INPUT: &str = "conditionConvergence";

/// Convergence's more elemental damage (`CalcPerform.lua` 756).
pub const CONVERGENCE_MORE: f64 = 30.0;

/// The check that grants Chaotic Might (`ConfigOptions.lua` 1050; full
/// coverage F3).
pub const CHAOTIC_MIGHT_INPUT: &str = "buffChaoticMight";

/// Chaotic Might's physical damage gained as extra chaos damage
/// (`CalcPerform.lua` 779 to 782: `floor(30 x (1 + BuffEffectOnSelf /
/// 100))`, here 30, its effect stat in [`DEPENDS_ON`]).
pub const CHAOTIC_MIGHT_GAIN: f64 = 30.0;

/// The check that grants Tailwind.
pub const TAILWIND_INPUT: &str = "buffTailwind";

/// "You have Tailwind if you have dealt a Critical Strike Recently" (the
/// agent list), mapped to [`Poe1Quantity::TailwindOnCrit`].
pub const TAILWIND_ON_CRIT_STAT: &str = "tailwind_if_have_crit_recently";

/// "You and Allies within 6 metres have Tailwind", mapped to
/// [`Poe1Quantity::HasTailwind`] (the 1.0 data run).
pub const TAILWIND_AURA_STAT: &str = "display_monster_has_tailwind_aura";

/// Tailwind's increased action speed (`CalcPerform.lua` 734).
pub const TAILWIND_ACTION_SPEED: f64 = 8.0;

/// The stats that change Tailwind's effect (PoB's `TailwindEffectOnSelf`,
/// `ModParser.lua` 683; P6-11ia), mapped: [`buffs`] reads them.
pub const TAILWIND_EFFECT_STATS: &[&str] = &[
    "tailwind_effect_on_self_+%",
    "tailwind_effect_on_self_+%_per_gale_force",
];

/// The check that grants Adrenaline.
pub const ADRENALINE_INPUT: &str = "buffAdrenaline";

/// "Gain Adrenaline for # seconds on Kill" (P6-11ih), mapped to
/// [`Poe1Quantity::AdrenalineOnKill`].
pub const ADRENALINE_ON_KILL_STAT: &str = "gain_adrenaline_for_X_seconds_on_kill";

/// Adrenaline's increased damage (`CalcPerform.lua` 742).
pub const ADRENALINE_DAMAGE: f64 = 100.0;

/// Adrenaline's increased attack and cast speed (743, 744).
pub const ADRENALINE_SPEED: f64 = 25.0;

/// Adrenaline's additional physical damage reduction (746; P6-10b part 5).
pub const ADRENALINE_REDUCTION: f64 = 10.0;

/// The check that grants Unholy Might (open items, S8).
pub const UNHOLY_MIGHT_INPUT: &str = "buffUnholyMight";

/// Unholy Might's physical damage converted to chaos, before its effect
/// (`CalcPerform.lua` 720 to 724).
pub const UNHOLY_MIGHT_CONVERSION: f64 = 100.0;

/// The check that makes you Elusive (`ConfigOptions.lua` 1049 to 1052;
/// the agent list).
pub const ELUSIVE_INPUT: &str = "buffElusive";

/// The override of Elusive's effect (`ConfigOptions.lua` 1053 to 1055:
/// `ElusiveEffect` OVERRIDE).
pub const ELUSIVE_OVERRIDE_INPUT: &str = "overrideBuffElusive";

/// Elusive's chance to avoid all damage from hits and its increased
/// movement speed at full effect (`CalcPerform.lua` 808, 809).
pub const ELUSIVE_AVOID: f64 = 15.0;
/// See [`ELUSIVE_AVOID`].
pub const ELUSIVE_MOVEMENT: f64 = 30.0;

/// Skills whose own data lets you gain Elusive (PoB's tagged base mod
/// `Condition:CanBeElusive`) and changes its effect: Withering Step and
/// Nightblade. With the check on, either is a reason (`elusive-skill`).
pub const ELUSIVE_SKILLS: [&str; 2] = ["SupportNightblade", "WitheringStep"];

/// Elusive (the agent list; `CalcPerform.lua` 779 to 810): with the
/// `buffElusive` check and a source that lets you gain Elusive (PoB's
/// `Condition:CanBeElusive`, [`Poe1Quantity::CanBeElusive`]), its effect
/// is `(1 + inc / 100) x 100`, `inc` the `ElusiveEffect` INC sum, averaged
/// over its decay to 0, `/ 2` (PoB's `(elusiveEffectMod +
/// elusiveEffectMinThreshold) / 2`; the threshold, the slower loss, the
/// increase at first, `BuffEffectOnSelf`, and Nightblade's are unmapped
/// stats, reasons), or the override input at most the full effect; then
/// `AvoidAllDamageFromHitsChance` BASE `floor(15 x effect)` and
/// `MovementSpeed` INC `floor(30 x effect)`.
pub fn elusive(
    input: &crate::input::CalcInput<'_>,
    settled: &std::collections::BTreeMap<crate::condition::ConditionKey, bool>,
    ingest: &mut Ingest<'_>,
) {
    let set = super::collect::active_config(input.build);
    match check(set, ELUSIVE_INPUT) {
        Ok(false) => return,
        Err(()) => {
            ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: ELUSIVE_INPUT.to_owned(),
            });
            return;
        }
        Ok(true) => {}
    }
    let source = Source::Config {
        input: ELUSIVE_INPUT.to_owned(),
    };
    // A skill whose data the engine does not read for Elusive.
    let skills = super::skill::active_groups(input.build)
        .unwrap_or_default()
        .into_iter()
        .filter(|g| g.enabled)
        .flat_map(|g| g.gems.typed())
        .any(|gem| {
            gem.enabled
                && gem
                    .skill
                    .as_ref()
                    .is_some_and(|s| ELUSIVE_SKILLS.contains(&s.as_str()))
        });
    if skills {
        ingest.reason(UnsupportedReason::UnmodelledSkill {
            source: source.clone(),
            what: "elusive-skill",
        });
    }
    let mut can = false;
    let mut conditional = None;
    let mut inc = 0.0;
    for e in ingest.effects() {
        let unconditional = e.conditions == Conditions::none();
        match e.quantity {
            Quantity::Poe1(Poe1Quantity::CanBeElusive) if e.op == Op::Flag && e.value != 0.0 => {
                // Under settled states too (F4, batch 9).
                if holds(settled, &e.conditions) {
                    can = true;
                } else {
                    conditional = Some(e.source.clone());
                }
            }
            Quantity::Poe1(Poe1Quantity::ElusiveEffect) if e.op == Op::Increased => {
                if unconditional {
                    inc += e.value;
                } else {
                    conditional = Some(e.source.clone());
                }
            }
            _ => {}
        }
    }
    if let Some(s) = conditional {
        ingest.reason(UnsupportedReason::UnmodelledSkill {
            source: s,
            what: "elusive-condition",
        });
    }
    if !can {
        return;
    }
    let full = (1.0 + inc / 100.0) * 100.0;
    let mut effect = full / 2.0;
    match set
        .and_then(|s| super::config::last_input(s, ELUSIVE_OVERRIDE_INPUT, ConfigInputKind::Input))
    {
        None => {}
        Some(ConfigValue::Number(n)) => effect = crate::math::min(n.value().0, full),
        Some(_) => ingest.reason(UnsupportedReason::UnmodelledConfig {
            input: ELUSIVE_OVERRIDE_INPUT.to_owned(),
        }),
    }
    let effect = effect / 100.0;
    ingest.effect(Effect {
        quantity: Quantity::Poe1(Poe1Quantity::AvoidAllDamageFromHits),
        op: Op::Base,
        value: crate::math::floor(ELUSIVE_AVOID * effect),
        conditions: Conditions::none(),
        source: source.clone(),
    });
    ingest.effect(Effect {
        quantity: Quantity::Poe1(Poe1Quantity::MovementSpeed),
        op: Op::Increased,
        value: crate::math::floor(ELUSIVE_MOVEMENT * effect),
        conditions: Conditions::none(),
        source,
    });
}

/// A buff's modifier: quantity, op, value, and the flags it needs.
pub type BuffRow = (Quantity, Op, f64, Flags);

/// The map shrines the config turns on (full coverage F3; `CalcPerform.lua`
/// 138 to 260, `doActorShrineBuffs`): each check's modifiers, each value
/// `floor(base x effect)`, the effect `1 + (BuffEffectOnSelf +
/// ShrineBuffEffect) / 100`, here 1: the effect stats are reasons
/// ([`SHRINE_DEPENDS_ON`]). What reaches no slice field is left out (area,
/// stun duration, knockback). A lesser shrine applies only without its
/// greater one ([`LESSER_SHRINES`]). Blood Shrine of Toads (its exploding
/// toads' trigger chance) is a [`SKILL_CHECKS`] row; Blood Shrine of Bats
/// (an extra Enfeeble curse and slot) is [`super::gems`]' (batch 17).
pub const SHRINES: &[(&str, &[BuffRow])] = &[
    (
        "buffAccelerationShrine",
        &[
            (
                Quantity::Poe1(Poe1Quantity::ActionSpeed),
                Op::Increased,
                50.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::ProjectileSpeed),
                Op::Increased,
                80.0,
                Flags::NONE,
            ),
        ],
    ),
    (
        "buffBloodShrineOfCrows",
        &[
            (
                Quantity::Resistance(DamageType::Chaos),
                Op::Base,
                50.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::DamageTakenAs(
                    TakenOf::Elemental,
                    DamageType::Chaos,
                    true,
                )),
                Op::Base,
                10.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::DamageTakenAs(
                    TakenOf::Type(DamageType::Physical),
                    DamageType::Chaos,
                    true,
                )),
                Op::Base,
                10.0,
                Flags::NONE,
            ),
        ],
    ),
    (
        "buffBloodShrineOfLocusts",
        &[(Quantity::DotMultiplier, Op::Base, 30.0, Flags::NONE)],
    ),
    (
        "buffBloodShrineOfRats",
        &[
            (
                Quantity::Poe1(Poe1Quantity::GainAs(DamageType::Fire, DamageType::Chaos)),
                Op::Base,
                30.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::GainAs(DamageType::Cold, DamageType::Chaos)),
                Op::Base,
                30.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::GainAs(
                    DamageType::Lightning,
                    DamageType::Chaos,
                )),
                Op::Base,
                30.0,
                Flags::NONE,
            ),
        ],
    ),
    (
        "buffBrutalShrine",
        &[(Quantity::Damage, Op::Increased, 50.0, Flags::NONE)],
    ),
    (
        "buffDiamondShrine",
        &[(Quantity::CritChance, Op::Override, 100.0, Flags::NONE)],
    ),
    (
        "buffDivineShrine",
        &[(
            Quantity::Poe1(Poe1Quantity::SelfDamageTaken(
                TakenWhen::Always,
                TakenOf::All,
            )),
            Op::More,
            -100.0,
            Flags::NONE,
        )],
    ),
    (
        "buffEchoingShrine",
        &[
            (Quantity::Speed, Op::More, 100.0, Flags::ATTACK),
            (Quantity::Speed, Op::More, 100.0, Flags::CAST),
            (
                Quantity::Poe1(Poe1Quantity::RepeatCount),
                Op::Base,
                1.0,
                Flags::NONE,
            ),
        ],
    ),
    (
        "buffGloomShrine",
        &[
            (
                Quantity::Poe1(Poe1Quantity::GainAs(
                    DamageType::Physical,
                    DamageType::Chaos,
                )),
                Op::Base,
                10.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::GainAs(DamageType::Fire, DamageType::Chaos)),
                Op::Base,
                10.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::GainAs(DamageType::Cold, DamageType::Chaos)),
                Op::Base,
                10.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::GainAs(
                    DamageType::Lightning,
                    DamageType::Chaos,
                )),
                Op::Base,
                10.0,
                Flags::NONE,
            ),
        ],
    ),
    (
        "buffGreaterFreezingShrine",
        &[(
            Quantity::Poe1(Poe1Quantity::GainAs(DamageType::Physical, DamageType::Cold)),
            Op::Base,
            30.0,
            Flags::NONE,
        )],
    ),
    (
        "buffGreaterShockingShrine",
        &[(
            Quantity::Poe1(Poe1Quantity::GainAs(
                DamageType::Physical,
                DamageType::Lightning,
            )),
            Op::Base,
            30.0,
            Flags::NONE,
        )],
    ),
    (
        "buffGreaterSkeletalShrine",
        &[(
            Quantity::Poe1(Poe1Quantity::GainAs(
                DamageType::Physical,
                DamageType::Chaos,
            )),
            Op::Base,
            30.0,
            Flags::NONE,
        )],
    ),
    (
        "buffImpenetrableShrine",
        &[
            (Quantity::Armour, Op::Increased, 100.0, Flags::NONE),
            (Quantity::Evasion, Op::Increased, 100.0, Flags::NONE),
            (Quantity::EnergyShield, Op::Increased, 100.0, Flags::NONE),
        ],
    ),
    (
        "buffLesserAccelerationShrine",
        &[
            (
                Quantity::Poe1(Poe1Quantity::ActionSpeed),
                Op::Increased,
                10.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::ProjectileSpeed),
                Op::Increased,
                30.0,
                Flags::NONE,
            ),
        ],
    ),
    (
        "buffLesserBrutalShrine",
        &[(Quantity::Damage, Op::Increased, 20.0, Flags::NONE)],
    ),
    (
        "buffLesserImpenetrableShrine",
        &[
            (Quantity::Armour, Op::Increased, 50.0, Flags::NONE),
            (Quantity::Evasion, Op::Increased, 50.0, Flags::NONE),
            (Quantity::EnergyShield, Op::Increased, 50.0, Flags::NONE),
        ],
    ),
    (
        "buffLesserMassiveShrine",
        &[(Quantity::Life, Op::Increased, 20.0, Flags::NONE)],
    ),
    (
        "buffLesserReplenishingShrine",
        &[
            (
                Quantity::Poe1(Poe1Quantity::Regen(super::Pool::Mana)),
                Op::Increased,
                100.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::RegenPercent(super::Pool::Life)),
                Op::Base,
                3.3,
                Flags::NONE,
            ),
        ],
    ),
    (
        "buffLesserResistanceShrine",
        &[
            (
                Quantity::Resistance(DamageType::Fire),
                Op::Base,
                25.0,
                Flags::NONE,
            ),
            (
                Quantity::Resistance(DamageType::Cold),
                Op::Base,
                25.0,
                Flags::NONE,
            ),
            (
                Quantity::Resistance(DamageType::Lightning),
                Op::Base,
                25.0,
                Flags::NONE,
            ),
            (
                Quantity::MaximumResistance(DamageType::Fire),
                Op::Base,
                2.0,
                Flags::NONE,
            ),
            (
                Quantity::MaximumResistance(DamageType::Cold),
                Op::Base,
                2.0,
                Flags::NONE,
            ),
            (
                Quantity::MaximumResistance(DamageType::Lightning),
                Op::Base,
                2.0,
                Flags::NONE,
            ),
            (
                Quantity::MaximumResistance(DamageType::Chaos),
                Op::Base,
                2.0,
                Flags::NONE,
            ),
        ],
    ),
    (
        "buffMassiveShrine",
        &[(Quantity::Life, Op::Increased, 40.0, Flags::NONE)],
    ),
    (
        "buffReplenishingShrine",
        &[
            (
                Quantity::Poe1(Poe1Quantity::Regen(super::Pool::Mana)),
                Op::Increased,
                200.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::RegenPercent(super::Pool::Life)),
                Op::Base,
                6.7,
                Flags::NONE,
            ),
        ],
    ),
    (
        "buffResistanceShrine",
        &[
            (
                Quantity::Resistance(DamageType::Fire),
                Op::Base,
                50.0,
                Flags::NONE,
            ),
            (
                Quantity::Resistance(DamageType::Cold),
                Op::Base,
                50.0,
                Flags::NONE,
            ),
            (
                Quantity::Resistance(DamageType::Lightning),
                Op::Base,
                50.0,
                Flags::NONE,
            ),
            (
                Quantity::MaximumResistance(DamageType::Fire),
                Op::Base,
                10.0,
                Flags::NONE,
            ),
            (
                Quantity::MaximumResistance(DamageType::Cold),
                Op::Base,
                10.0,
                Flags::NONE,
            ),
            (
                Quantity::MaximumResistance(DamageType::Lightning),
                Op::Base,
                10.0,
                Flags::NONE,
            ),
            (
                Quantity::MaximumResistance(DamageType::Chaos),
                Op::Base,
                10.0,
                Flags::NONE,
            ),
        ],
    ),
    (
        "buffResonatingShrine",
        &[
            (
                Quantity::Poe1(Poe1Quantity::Charge(
                    ChargeKind::Power,
                    ChargeValue::Maximum,
                )),
                Op::Base,
                1.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::Charge(
                    ChargeKind::Frenzy,
                    ChargeValue::Maximum,
                )),
                Op::Base,
                1.0,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::Charge(
                    ChargeKind::Endurance,
                    ChargeValue::Maximum,
                )),
                Op::Base,
                1.0,
                Flags::NONE,
            ),
        ],
    ),
];

/// The stats that change a shrine's effect (PoB's `ShrineBuffEffect` and
/// `BuffEffectOnSelf`), sorted: they must stay reasons while the shrines
/// apply at effect 1 (a test).
pub const SHRINE_DEPENDS_ON: &[&str] = &[
    "buff_effect_on_self_+%",
    "shrine_buff_effect_on_self_+%",
    "virtual_shrine_buff_effect_on_self_+%",
];

/// Each lesser shrine and the shrine that replaces it: a lesser shrine
/// applies only without the other (`CalcSetup.lua` 116 to 121, its flag
/// conditioned on the other's condition, negated).
const LESSER_SHRINES: &[(&str, &str)] = &[
    ("buffLesserAccelerationShrine", "buffAccelerationShrine"),
    ("buffLesserBrutalShrine", "buffBrutalShrine"),
    ("buffLesserImpenetrableShrine", "buffImpenetrableShrine"),
    ("buffLesserMassiveShrine", "buffMassiveShrine"),
    ("buffLesserReplenishingShrine", "buffReplenishingShrine"),
    ("buffLesserResistanceShrine", "buffResistanceShrine"),
];

/// Whether this module handles `input` (Arcane Surge's check is
/// [`super::conditions`]').
#[must_use]
pub fn is_buff_input(input: &str) -> bool {
    [
        ONSLAUGHT_INPUT,
        CONVERGENCE_INPUT,
        TAILWIND_INPUT,
        ADRENALINE_INPUT,
        CHAOTIC_MIGHT_INPUT,
        CONSECRATED_INPUT,
        STATIONARY_INPUT,
        UNHOLY_MIGHT_INPUT,
        FEEDING_FRENZY_INPUT,
        ELUSIVE_INPUT,
        ELUSIVE_OVERRIDE_INPUT,
    ]
    .contains(&input)
        || SHRINES.iter().any(|(i, _)| *i == input)
}

/// The check that Feeding Frenzy is active (`ConfigOptions.lua` 436 to
/// 441): `MinionModifier`s of `Damage` MORE 10, `MovementSpeed` INC 10, and
/// `Speed` INC 10 (attack and cast), whatever the build's gems (PoB's
/// `ifSkill` only shows or hides the option). RV-12.
pub const FEEDING_FRENZY_INPUT: &str = "feedingFrenzyFeedingFrenzyActive";

/// Feeding Frenzy's more minion damage, and its increased minion attack,
/// cast, and movement speed.
pub const FEEDING_FRENZY: f64 = 10.0;

/// The check that puts you on consecrated ground (`ConfigOptions.lua`
/// 1137).
pub const CONSECRATED_INPUT: &str = "conditionOnConsecratedGround";

/// The count of seconds you have been stationary (`ConfigOptions.lua`:
/// `Multiplier:StationarySeconds`, and `Condition:Stationary` above 0).
pub const STATIONARY_INPUT: &str = "conditionStationary";

/// Consecrated ground's life regeneration, percent of life per second
/// (`CalcPerform.lua` 772: `5 x effect`).
pub const CONSECRATED_LIFE_REGEN: f64 = 5.0;

/// Consecrated ground under you (P6-10b; `CalcPerform.lua` 770 to 775):
/// on with the config's check, or with "Consecrated Ground around you while
/// stationary" and a stationary count above 0. Its life regeneration,
/// `LifeRegenPercent` 5 times its effect (`1 + ConsecratedGroundEffect INC /
/// 100`, the effect you create); its less curse effect on you
/// reaches no slice field, and its accuracy comes from a stat that stays a
/// reason.
fn consecrated_ground(set: Option<&ConfigSet>, ingest: &mut Ingest<'_>) {
    let line = ingest
        .effects()
        .iter()
        .find(|e| e.quantity == Quantity::Poe1(Poe1Quantity::ConsecratedWhileStationary))
        .map(|e| e.source.clone());
    let on = match check(set, CONSECRATED_INPUT) {
        Err(()) => {
            ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: CONSECRATED_INPUT.to_owned(),
            });
            return;
        }
        Ok(true) => Some(Source::Config {
            input: CONSECRATED_INPUT.to_owned(),
        }),
        Ok(false) => match line {
            None => None,
            Some(source) => {
                match set.and_then(|s| {
                    super::config::last_input(s, STATIONARY_INPUT, ConfigInputKind::Input)
                }) {
                    None => None,
                    Some(ConfigValue::Number(n)) => (n.value().0 > 0.0).then_some(source),
                    Some(_) => {
                        ingest.reason(UnsupportedReason::UnmodelledConfig {
                            input: STATIONARY_INPUT.to_owned(),
                        });
                        return;
                    }
                }
            }
        },
    };
    if let Some(source) = on {
        // Its effect: `1 + ConsecratedGroundEffect INC / 100`, the
        // unconditional increases; a conditional one is a reason.
        let mut inc = 0.0;
        let mut conditional = None;
        for e in ingest.effects() {
            if e.quantity == Quantity::Poe1(Poe1Quantity::ConsecratedGroundEffect)
                && e.op == Op::Increased
            {
                if e.conditions == Conditions::none() {
                    inc += e.value;
                } else {
                    conditional = Some(e.source.clone());
                }
            }
        }
        if let Some(s) = conditional {
            ingest.reason(UnsupportedReason::UnmodelledSkill {
                source: s,
                what: "consecrated-ground-effect",
            });
        }
        ingest.effect(Effect {
            quantity: Quantity::Poe1(Poe1Quantity::RegenPercent(super::Pool::Life)),
            op: Op::Base,
            value: CONSECRATED_LIFE_REGEN * (1.0 + inc / 100.0),
            conditions: Conditions::none(),
            source,
        });
    }
}

/// A check buff's constant effects (Adrenaline; module docs), with the
/// check on, else from `other` (a modifier that grants it, its source); a
/// value that is not a boolean is a reason.
fn constant_buff(
    set: Option<&ConfigSet>,
    ingest: &mut Ingest<'_>,
    input: &str,
    other: Option<Source>,
    effects: &[(Quantity, Op, f64, Flags)],
) {
    let source = match check(set, input) {
        Ok(false) => other,
        Err(()) => {
            ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: input.to_owned(),
            });
            None
        }
        Ok(true) => Some(Source::Config {
            input: input.to_owned(),
        }),
    };
    let Some(source) = source else {
        return;
    };
    for &(quantity, op, value, flags) in effects {
        ingest.effect(Effect {
            quantity,
            op,
            value,
            conditions: Conditions::none().with_all(flags),
            source: source.clone(),
        });
    }
}

/// "Gain Adrenaline for # seconds on Kill" (P6-11ih): the stat's flag
/// while killed recently is settled true, its source; PoB's
/// `Condition:Adrenaline` with `KilledRecently`.
fn adrenaline_on_kill(
    settled: &std::collections::BTreeMap<crate::condition::ConditionKey, bool>,
    ingest: &Ingest<'_>,
) -> Option<Source> {
    if settled.get(&crate::condition::ConditionKey::new(
        super::conditions::KILLED_RECENTLY,
    )) != Some(&true)
    {
        return None;
    }
    ingest
        .effects()
        .iter()
        .find(|e| {
            e.quantity == Quantity::Poe1(Poe1Quantity::AdrenalineOnKill)
                && e.op == Op::Flag
                && e.value != 0.0
                && e.conditions == Conditions::none()
        })
        .map(|e| e.source.clone())
}

/// Tailwind (module docs; P6-11ia): with the check on, or from Gathering
/// Winds' stat (PoB reads its node's "You and nearby Allies have Tailwind",
/// `ModParser.lua` 2639, an `ExtraAura` of `Condition:Tailwind`; the game's
/// data gives the node only the Gale Force stat), `ActionSpeed` INC
/// `floor(8 x (1 + TailwindEffectOnSelf / 100))`, the increases summed so
/// far (Gale Force's from `super::stacks`, which runs first). Also (the
/// agent list) from "You have Tailwind if you have dealt a Critical Strike
/// Recently" while crit recently is settled true.
fn tailwind(
    set: Option<&ConfigSet>,
    settled: &std::collections::BTreeMap<crate::condition::ConditionKey, bool>,
    ingest: &mut Ingest<'_>,
) {
    let source = match check(set, TAILWIND_INPUT) {
        Err(()) => {
            ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: TAILWIND_INPUT.to_owned(),
            });
            return;
        }
        Ok(true) => Source::Config {
            input: TAILWIND_INPUT.to_owned(),
        },
        Ok(false) => match super::stacks::grants_tailwind(ingest)
            .or_else(|| flag_holds(settled, ingest, Poe1Quantity::HasTailwind))
            .or_else(|| tailwind_on_crit(settled, ingest))
        {
            Some(source) => source,
            None => return,
        },
    };
    let effect: f64 = ingest
        .effects()
        .iter()
        .filter(|e| {
            e.quantity == Quantity::Poe1(Poe1Quantity::TailwindEffect)
                && e.op == Op::Increased
                && e.conditions == Conditions::none()
        })
        .map(|e| e.value)
        .sum();
    ingest.effect(Effect {
        quantity: Quantity::Poe1(Poe1Quantity::ActionSpeed),
        op: Op::Increased,
        value: (TAILWIND_ACTION_SPEED * (1.0 + effect / 100.0)).floor(),
        conditions: Conditions::none(),
        source,
    });
}

/// The source of a `quantity` flag that is on, with no skill flags and
/// every state it needs settled as it needs it (PoB's `modDB:Flag(nil,
/// ...)`: no skill, so a flag that needs one never holds).
fn flag_holds(
    settled: &std::collections::BTreeMap<crate::condition::ConditionKey, bool>,
    ingest: &Ingest<'_>,
    quantity: Poe1Quantity,
) -> Option<Source> {
    ingest
        .effects()
        .iter()
        .find(|e| {
            e.quantity == Quantity::Poe1(quantity)
                && e.op == Op::Flag
                && e.value != 0.0
                && holds(settled, &e.conditions)
        })
        .map(|e| e.source.clone())
}

/// Conditions with no skill flags whose states are all settled as they
/// need them.
fn holds(
    settled: &std::collections::BTreeMap<crate::condition::ConditionKey, bool>,
    conditions: &Conditions,
) -> bool {
    conditions.all == Flags::NONE
        && conditions.any == Flags::NONE
        && conditions
            .states
            .iter()
            .all(|(k, want)| settled.get(k) == Some(want))
}

/// "You have Tailwind if you have dealt a Critical Strike Recently" (the
/// agent list): the stat's flag while crit recently is settled true, its
/// source; PoB's `Condition:Tailwind` with `CritRecently`.
fn tailwind_on_crit(
    settled: &std::collections::BTreeMap<crate::condition::ConditionKey, bool>,
    ingest: &Ingest<'_>,
) -> Option<Source> {
    if settled.get(&crate::condition::ConditionKey::new(
        super::conditions::CRIT_RECENTLY,
    )) != Some(&true)
    {
        return None;
    }
    ingest
        .effects()
        .iter()
        .find(|e| {
            e.quantity == Quantity::Poe1(Poe1Quantity::TailwindOnCrit)
                && e.op == Op::Flag
                && e.value != 0.0
                && e.conditions == Conditions::none()
        })
        .map(|e| e.source.clone())
}

/// A check's value: `Ok(false)` when unset or off, `Err(())` for a value
/// that is not a boolean.
fn check(set: Option<&ConfigSet>, input: &str) -> Result<bool, ()> {
    match set.and_then(|set| super::config::last_input(set, input, ConfigInputKind::Input)) {
        None | Some(ConfigValue::Boolean(false)) => Ok(false),
        Some(ConfigValue::Boolean(true)) => Ok(true),
        Some(ConfigValue::Number(_) | ConfigValue::String(_)) => Err(()),
    }
}

/// Arcane Surge's cast speed (module docs), with the check on.
fn arcane_surge(
    set: Option<&ConfigSet>,
    settled: &std::collections::BTreeMap<crate::condition::ConditionKey, bool>,
    ingest: &mut Ingest<'_>,
) {
    // An Arcane Surge Support's buff (`poe1::gems`, close-out): its cast
    // speed is a gem's effect; its source is that gem.
    let support = ingest
        .effects()
        .iter()
        .find(|e| {
            e.quantity == Quantity::Poe1(Poe1Quantity::ArcaneSurgeCastSpeed)
                && matches!(e.source, Source::Gem { .. })
        })
        .map(|e| e.source.clone());
    // A value of another type: `conditions::handles` leaves it a reason.
    let checked = check(set, ARCANE_SURGE_INPUT) == Ok(true);
    // On kill (P6-11gs): the stat's flag while killed recently.
    let on_kill = if settled.get(&crate::condition::ConditionKey::new(
        super::conditions::KILLED_RECENTLY,
    )) == Some(&true)
    {
        ingest
            .effects()
            .iter()
            .find(|e| {
                e.quantity == Quantity::Poe1(Poe1Quantity::ArcaneSurgeOnKill)
                    && e.op == Op::Flag
                    && e.value != 0.0
            })
            .map(|e| e.source.clone())
    } else {
        None
    };
    // Under a condition (close-out M1): the stat's flag while its condition
    // is settled true.
    let on_kill = on_kill.or_else(|| {
        ingest
            .effects()
            .iter()
            .find(|e| {
                matches!(
                    e.quantity,
                    Quantity::Poe1(Poe1Quantity::ArcaneSurgeWhen(c))
                        if settled.get(&crate::condition::ConditionKey::new(c)) == Some(&true)
                ) && e.op == Op::Flag
                    && e.value != 0.0
            })
            .map(|e| e.source.clone())
    });
    if !checked && support.is_none() && on_kill.is_none() {
        return;
    }
    let support = support.or(on_kill);
    let speed = ingest
        .effects()
        .iter()
        .filter(|e| {
            e.quantity == Quantity::Poe1(Poe1Quantity::ArcaneSurgeCastSpeed)
                && e.op == Op::Base
                && e.conditions == Conditions::none()
        })
        .map(|e| e.value)
        .fold(None, |m: Option<f64>, v| {
            Some(m.map_or(v, |m| crate::math::max(m, v)))
        })
        .unwrap_or(ARCANE_SURGE_SPEED);
    let source = if checked {
        Source::Config {
            input: ARCANE_SURGE_INPUT.to_owned(),
        }
    } else {
        support.unwrap_or(Source::Rule("arcane-surge"))
    };
    // Its effect (P6-11ch; `CalcPerform.lua` 688): `1 + ArcaneSurgeEffect /
    // 100` (the buff effect on self and the flask's share stay reasons).
    let increased: f64 = ingest
        .effects()
        .iter()
        .filter(|e| {
            e.quantity == Quantity::Poe1(Poe1Quantity::ArcaneSurgeEffect)
                && e.op == Op::Increased
                && e.conditions == Conditions::none()
        })
        .map(|e| e.value)
        .sum();
    let effect = 1.0 + increased / 100.0;
    // Its more spell damage (696 to 699): the largest `ArcaneSurgeDamage`
    // times the effect, when not 0.
    let damage = ingest
        .effects()
        .iter()
        .filter(|e| {
            e.quantity == Quantity::Poe1(Poe1Quantity::ArcaneSurgeDamage)
                && e.op == Op::Base
                && e.conditions == Conditions::none()
        })
        .map(|e| e.value)
        .fold(None, |m: Option<f64>, v| {
            Some(m.map_or(v, |m| crate::math::max(m, v)))
        })
        .unwrap_or(0.0);
    if damage != 0.0 {
        ingest.effect(Effect {
            quantity: Quantity::Damage,
            op: Op::More,
            value: damage * effect,
            conditions: Conditions::none().with_all(Flags::SPELL),
            source: source.clone(),
        });
    }
    // Its mana regeneration (P6-10b; `CalcPerform.lua` 690): `ManaRegen`
    // INC, the largest `ArcaneSurgeManaRegen` or 30, times its effect.
    let regen = ingest
        .effects()
        .iter()
        .filter(|e| {
            e.quantity == Quantity::Poe1(Poe1Quantity::ArcaneSurgeManaRegen)
                && e.op == Op::Base
                && e.conditions == Conditions::none()
        })
        .map(|e| e.value)
        .fold(None, |m: Option<f64>, v| {
            Some(m.map_or(v, |m| crate::math::max(m, v)))
        })
        .unwrap_or(ARCANE_SURGE_MANA_REGEN);
    ingest.effect(Effect {
        quantity: Quantity::Poe1(Poe1Quantity::Regen(super::Pool::Mana)),
        op: Op::Increased,
        value: regen * effect,
        conditions: Conditions::none(),
        source: source.clone(),
    });
    ingest.effect(Effect {
        quantity: Quantity::Speed,
        op: Op::Increased,
        value: speed * effect,
        conditions: Conditions::none().with_all(Flags::CAST),
        source,
    });
}

/// Arcane Surge's increased mana regeneration without a source of its own
/// (`CalcPerform.lua` 690).
const ARCANE_SURGE_MANA_REGEN: f64 = 30.0;

/// Convergence's more elemental damage (module docs).
fn convergence(set: Option<&ConfigSet>, ingest: &mut Ingest<'_>) {
    match check(set, CONVERGENCE_INPUT) {
        Ok(false) => {}
        Err(()) => ingest.reason(UnsupportedReason::UnmodelledConfig {
            input: CONVERGENCE_INPUT.to_owned(),
        }),
        Ok(true) => {
            // The line's presence is PoB's flag: its description shows it
            // for any value (an unbounded range), so the import assumes the
            // hidden value 0.
            let can_gain = ingest.effects().iter().any(|e| {
                e.quantity == Quantity::Poe1(Poe1Quantity::CanGainConvergence)
                    && e.op == Op::Flag
                    && e.conditions == Conditions::none()
            });
            if can_gain {
                ingest.effect(Effect {
                    quantity: Quantity::Damage,
                    op: Op::More,
                    value: CONVERGENCE_MORE,
                    conditions: Conditions::none().with_any(Flags::ELEMENTAL),
                    source: Source::Config {
                        input: CONVERGENCE_INPUT.to_owned(),
                    },
                });
            }
        }
    }
}

/// The stat that grants Onslaught (module docs).
pub const ONSLAUGHT_STAT: &str = "base_should_have_onslaught_from_stat";

/// Adds the buffs the active config set or a modifier turns on (module
/// docs). A check value that is not a boolean is a reason under its input
/// (PoB reads any value other than `false` as on). Runs after every other
/// source has been ingested. `settled` holds the calculation's settled
/// conditions (`super::states::states`), which a conditional Onslaught
/// flag reads (P6-11p).
pub fn buffs(
    set: Option<&ConfigSet>,
    settled: &std::collections::BTreeMap<crate::condition::ConditionKey, bool>,
    ingest: &mut Ingest<'_>,
) {
    arcane_surge(set, settled, ingest);
    convergence(set, ingest);
    // Full coverage F3: Chaotic Might; a stat's flag under settled states
    // too (F4, batch 9).
    let chaotic = flag_holds(settled, ingest, Poe1Quantity::ChaoticMight);
    constant_buff(
        set,
        ingest,
        CHAOTIC_MIGHT_INPUT,
        chaotic,
        &[(
            Quantity::Poe1(Poe1Quantity::GainAs(
                DamageType::Physical,
                DamageType::Chaos,
            )),
            Op::Base,
            CHAOTIC_MIGHT_GAIN,
            Flags::NONE,
        )],
    );
    // Full coverage F3: the map shrines.
    for &(input, effects) in SHRINES {
        let replaced = LESSER_SHRINES
            .iter()
            .any(|(lesser, other)| *lesser == input && check(set, other) == Ok(true));
        if replaced {
            continue;
        }
        constant_buff(set, ingest, input, None, effects);
    }
    consecrated_ground(set, ingest);
    tailwind(set, settled, ingest);
    let on_kill = adrenaline_on_kill(settled, ingest);
    constant_buff(
        set,
        ingest,
        ADRENALINE_INPUT,
        on_kill,
        &[
            (
                Quantity::Damage,
                Op::Increased,
                ADRENALINE_DAMAGE,
                Flags::NONE,
            ),
            (
                Quantity::Speed,
                Op::Increased,
                ADRENALINE_SPEED,
                Flags::ATTACK,
            ),
            (
                Quantity::Speed,
                Op::Increased,
                ADRENALINE_SPEED,
                Flags::CAST,
            ),
            // Its movement speed (`CalcPerform.lua` 745; P6-10b).
            (
                Quantity::Poe1(Poe1Quantity::MovementSpeed),
                Op::Increased,
                ADRENALINE_SPEED,
                Flags::NONE,
            ),
            // Its physical damage reduction (746; P6-10b part 5).
            (
                Quantity::Poe1(Poe1Quantity::DamageReduction(
                    crate::quantity::DamageType::Physical,
                )),
                Op::Base,
                ADRENALINE_REDUCTION,
                Flags::NONE,
            ),
        ],
    );
    // Feeding Frenzy (RV-12): the minions' modifiers, which the minion
    // takes from the character's store as any "Minions have ..." line.
    {
        use super::minions::MinionValue;
        let minion = |v| Quantity::Poe1(Poe1Quantity::Minion(v));
        constant_buff(
            set,
            ingest,
            FEEDING_FRENZY_INPUT,
            None,
            &[
                (
                    minion(MinionValue::Damage),
                    Op::More,
                    FEEDING_FRENZY,
                    Flags::NONE,
                ),
                (
                    minion(MinionValue::AttackSpeed),
                    Op::Increased,
                    FEEDING_FRENZY,
                    Flags::NONE,
                ),
                (
                    minion(MinionValue::CastSpeed),
                    Op::Increased,
                    FEEDING_FRENZY,
                    Flags::NONE,
                ),
                (
                    minion(MinionValue::MovementSpeed),
                    Op::Increased,
                    FEEDING_FRENZY,
                    Flags::NONE,
                ),
            ],
        );
    }
    // Unholy Might (module docs): the conversion and `CanWither`, which
    // `super::damage_taken`'s Withered (run after the buffs) reads; a
    // stat's flag under settled states too (F4, batch 9).
    let unholy = flag_holds(settled, ingest, Poe1Quantity::UnholyMight);
    constant_buff(
        set,
        ingest,
        UNHOLY_MIGHT_INPUT,
        unholy,
        &[
            (
                Quantity::Poe1(Poe1Quantity::Conversion(
                    crate::quantity::DamageType::Physical,
                    crate::quantity::DamageType::Chaos,
                )),
                Op::Base,
                UNHOLY_MIGHT_CONVERSION,
                Flags::NONE,
            ),
            (
                Quantity::Poe1(Poe1Quantity::CanWither),
                Op::Flag,
                1.0,
                Flags::NONE,
            ),
        ],
    );
    // The last input counts; a check's placeholder is not applied.
    let mut source = match set
        .and_then(|set| super::config::last_input(set, ONSLAUGHT_INPUT, ConfigInputKind::Input))
    {
        None | Some(ConfigValue::Boolean(false)) => None,
        Some(ConfigValue::Boolean(true)) => Some(Source::Config {
            input: ONSLAUGHT_INPUT.to_owned(),
        }),
        Some(ConfigValue::Number(_) | ConfigValue::String(_)) => {
            ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: ONSLAUGHT_INPUT.to_owned(),
            });
            None
        }
    };
    // An Onslaught flag that holds: unconditional (the modifier
    // "Onslaught"), or under settled conditions that all hold (P6-11p: on
    // kill, with `KilledRecently`).
    if source.is_none() {
        source = flag_holds(settled, ingest, Poe1Quantity::Onslaught);
    }
    let Some(source) = source else { return };
    for flags in [Flags::ATTACK, Flags::CAST] {
        ingest.effect(Effect {
            quantity: Quantity::Speed,
            op: Op::Increased,
            value: ONSLAUGHT_SPEED,
            conditions: Conditions::none().with_all(flags),
            source: source.clone(),
        });
    }
    // Its movement speed (`CalcPerform.lua` 684; P6-10b).
    ingest.effect(Effect {
        quantity: Quantity::Poe1(Poe1Quantity::MovementSpeed),
        op: Op::Increased,
        value: ONSLAUGHT_SPEED,
        conditions: Conditions::none(),
        source,
    });
}

/// PoB's warcry calculation mode (`ConfigOptions.lua` 240; full coverage
/// F3): "Average" (unsaved, the engine's way) or "Max Hit", which sets
/// `Condition:WarcryMaxHit`. Max Hit gives every warcry full uptime
/// (`CalcPerform.lua` 2486, `CalcOffence.lua` 1230), exerted attacks their
/// whole effect (2862 to 2900), Intimidating Cry's double damage (3329),
/// and shows average hits (2864); the engine models none of it.
pub const WARCRY_MODE_INPUT: &str = "warcryMode";

/// The warcry mode's value that is the engine's way.
const WARCRY_MODE_AVERAGE: &str = "AVERAGE";

/// The warcry mode (full coverage F3, [`WARCRY_MODE_INPUT`]): any value but
/// "Average" is a reason while an active skill is a warcry, and changes
/// nothing otherwise (only warcries read `WarcryMaxHit`; Fist of War, which
/// also does, is an `unmodelled-gem`).
pub fn warcry_mode(input: &crate::input::CalcInput<'_>, ingest: &mut Ingest<'_>) {
    let set = super::collect::active_config(input.build);
    let average = match set
        .and_then(|s| super::config::last_input(s, WARCRY_MODE_INPUT, ConfigInputKind::Input))
    {
        None => true,
        Some(ConfigValue::String(v)) => v == WARCRY_MODE_AVERAGE,
        Some(_) => false,
    };
    if !average && super::gems::any_skill_of_type(input, "Warcry") {
        ingest.reason(UnsupportedReason::UnmodelledConfig {
            input: WARCRY_MODE_INPUT.to_owned(),
        });
    }
}

/// Config checks and counts PoB gives only named skills (a `SkillName`
/// tag), or that only named skills' and supports' own stats read, with
/// those granted effects' IDs, sorted by input (full coverage F3, batch
/// 14). PoB v2.69.0 (`ConfigOptions.lua`):
/// - `barkskinStacks` (310 to 313): `Multiplier:BarkskinStacks` and
///   `Multiplier:MissingBarkskinStacks`, read by Barkskin's buff
///   (`other.lua` 174, 177; an item-granted skill the engine does not
///   model) and by the "per Bark" lines ([`SKILL_CHECK_DEPENDS_ON`]);
/// - `bladestormInBloodstorm` (319 to 321): `Condition:BladestormInBloodstorm`
///   for Bladestorm and its transfigured gem, read only by their more
///   attack speed in a Bloodstorm (`act_str.lua` 1034, 1142);
/// - `bloodsoakedBannerStages` (326 to 330) and
///   `conditionCorruptingCryStages` (381 to 385): the stages after the
///   first, read only by those supports' more physical damage over time
///   (`sup_str.lua` 585, 1462);
/// - `iceNovaCastOnFrostbolt` (511 to 513) and `vortexCastOnFrostbolt` (752
///   to 754): `Condition:CastOnFrostbolt` for Ice Nova of Frostbolts and
///   Vortex of Projection, read by their own stats (`act_int.lua` 9649,
///   20717; `SkillStatMap.lua` 582, 900) and, negated, by Spell Echo's
///   repeats (`sup_int.lua` 6333, 6336, 6390), which the engine maps.
///
/// Added in batch 16, each read only by its item-granted or secondary
/// skill's own buff or debuff:
/// - `configSpectralWolfCount` (662 to 665): the wolves' count, read only
///   by Summon Spectral Wolf's added attack damage (`other.lua` 5227, 5230);
/// - `fleshrendStacks` (575 to 577): `Multiplier:FleshrendCount`, read only
///   by Fleshrend's damage taken over time (`other.lua` 3388), the secondary
///   skill of Pact of Ghorr (`Gems.lua` 16379);
/// - `goreblossomBlooms` (479 to 481): `Multiplier:GoreblossomBloom`, read
///   only by Goreblossom's physical damage over time multiplier
///   (`other.lua` 6542).
///
/// Added in batch 17: `buffBloodShrineOfToads` (1799 to 1801), read only by
/// the item-granted exploding toad's trigger chance (`CalcPerform.lua`
/// 236 to 238, `CalcTriggers.lua` 1576).
///
/// With the input on and one of its effects among the active skills or
/// their supports ([`super::gems::any_effect`]) it is a reason; otherwise it
/// changes nothing.
pub const SKILL_CHECKS: &[(&str, &[&str])] = &[
    ("barkskinStacks", &["Barkskin"]),
    ("bladestormInBloodstorm", &["Bladestorm", "BladestormAltX"]),
    ("bloodsoakedBannerStages", &["SupportBloodsoakedBanner"]),
    (
        "buffBloodShrineOfToads",
        &["BloodShrineUniqueTriggeredExplodingToad"],
    ),
    ("conditionCorruptingCryStages", &["SupportCorruptingCry"]),
    // Full coverage F3: on shocked ground, Vaal Lightning Trap's and Shock
    // Ground's `ShockOverride` (`CalcPerform.lua` 1428 to 1432), not
    // modelled.
    (
        "conditionEnemyOnShockedGround",
        &["TriggeredShockedGround", "VaalLightningTrap"],
    ),
    ("configSpectralWolfCount", &["SummonSpectralWolf"]),
    ("fleshrendStacks", &["PactOfGhorr", "TriggeredBloodrend"]),
    ("goreblossomBlooms", &["BloodFlower"]),
    ("iceNovaCastOnFrostbolt", &["IceNovaAltX"]),
    ("vortexCastOnFrostbolt", &["VortexAltX"]),
];

/// The stats that read Barkskin's multipliers outside its skill ("per
/// Bark", "per Bark below maximum": `ModParser.lua` 1470, 1471, 3083),
/// found by "bark" in the bundle's stat IDs, sorted: they must stay
/// reasons while [`SKILL_CHECKS`] gives `barkskinStacks` no effect without
/// Barkskin.
pub const SKILL_CHECK_DEPENDS_ON: &[&str] = &[
    "armour_+%_per_barkskin_stack",
    "avoid_non_damaging_ailments_%_per_missing_barkskin_stack",
    "chance_to_evade_attacks_+%_final_per_missing_barkskin_stack",
    "physical_attack_damage_taken_+_per_barkskin_stack",
    "self_damaging_ailment_duration_+%_per_barkskin_stack",
    "spell_damage_%_suppressed_per_bark_below_max",
    "spell_damage_taken_+_per_barkskin_stack",
];

/// Whether `input` is one of [`SKILL_CHECKS`].
#[must_use]
pub fn is_skill_check(input: &str) -> bool {
    SKILL_CHECKS
        .binary_search_by(|(name, _)| (*name).cmp(input))
        .is_ok()
}

/// The skill checks ([`SKILL_CHECKS`]): a reason for each input that is
/// set (any value but `false`) while one of its skills or supports is
/// active.
pub fn skill_checks(input: &crate::input::CalcInput<'_>, ingest: &mut Ingest<'_>) {
    let Some(set) = super::collect::active_config(input.build) else {
        return;
    };
    for &(name, ids) in SKILL_CHECKS {
        let on = !matches!(
            super::config::last_input(set, name, ConfigInputKind::Input),
            None | Some(ConfigValue::Boolean(false))
        );
        if on && super::gems::any_effect(input, ids) {
            ingest.reason(UnsupportedReason::UnmodelledConfig {
                input: name.to_owned(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest::{StatMap, StatMapping};
    use crate::poe1::ArmourSlot;
    use crate::poe1::mapping::{
        HIT_ROWS, LOCAL_ROWS, NO_EFFECT, PieceMapping, Poe1Mapping, ROWS, SkillMapping,
        WEAPON_ROWS, WeaponMapping,
    };
    use loom_domain::StatId;

    /// No mapped or `NoEffect` stat but [`ONSLAUGHT_STAT`] (a flag) names
    /// Onslaught, and the stats that change its effect stay `Unmapped`
    /// through every mapping.
    #[test]
    fn no_mapped_stat_should_grant_or_change_onslaught() {
        assert!(DEPENDS_ON.windows(2).all(|w| w[0] < w[1]));
        let names = |id: &str| {
            (id.contains("onslaught")
                && id != ONSLAUGHT_STAT
                // Silver Flask's buff flag: its flask effect is
                // `poe1::flasks`' (P6-4b).
                && id != crate::poe1::flasks::SILVER_STAT)
                || (id.contains("tailwind")
                    && !TAILWIND_EFFECT_STATS.contains(&id)
                    // Tailwind on a crit recently is read here (the agent
                    // list), and the Tailwind aura (the 1.0 data run).
                    && id != TAILWIND_ON_CRIT_STAT
                    && id != TAILWIND_AURA_STAT)
                // Adrenaline on kill is read here (P6-11ih); Adrenaline when
                // leech is removed is `NoEffect` (PoB applies no mod of its
                // line; open items S8).
                || (id.contains("adrenaline")
                    && id != ADRENALINE_ON_KILL_STAT
                    && id
                        != "chance_to_gain_adrenaline_for_2_seconds_on_leech_removed_by_filling_unreserved_life_%")
        };
        let ids = HIT_ROWS
            .iter()
            .map(|r| r.0)
            .chain(ROWS.iter().map(|r| r.0))
            .chain(LOCAL_ROWS.iter().map(|r| r.0))
            .chain(WEAPON_ROWS.iter().map(|r| r.0))
            // The generated rows of the flags read here (F4, batch 9).
            .chain(
                crate::poe1::mapping_w2::ROWS
                    .iter()
                    .filter(|r| {
                        !r.1.iter().all(|e| {
                            e.1 == Op::Flag
                                && matches!(
                                    e.0,
                                    Quantity::Poe1(
                                        Poe1Quantity::Onslaught | Poe1Quantity::HasTailwind
                                    )
                                )
                        })
                    })
                    .map(|r| r.0),
            )
            .chain(NO_EFFECT.iter().map(|r| r.0));
        for id in ids {
            assert!(!names(id), "{id}: revisit poe1::buffs");
        }
        let piece = PieceMapping {
            slot: ArmourSlot::Helmet,
        };
        let mappings: [&dyn StatMapping; 4] = [&Poe1Mapping, &SkillMapping, &piece, &WeaponMapping];
        for stat in DEPENDS_ON
            .iter()
            .chain(ARCANE_SURGE_DEPENDS_ON)
            .chain(SHRINE_DEPENDS_ON)
            .chain(SKILL_CHECK_DEPENDS_ON)
        {
            for m in mappings {
                assert_eq!(m.map(&StatId::new(*stat)), StatMap::Unmapped, "{stat}");
            }
        }
    }

    #[test]
    fn the_inputs_should_be_apart_from_the_other_tables() {
        assert!(ARCANE_SURGE_DEPENDS_ON.windows(2).all(|w| w[0] < w[1]));
        // Full coverage F3: the shrines' table and their effect stats.
        assert!(SHRINES.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(SHRINE_DEPENDS_ON.windows(2).all(|w| w[0] < w[1]));
        for (input, _) in SHRINES {
            assert!(is_buff_input(input), "{input}");
            assert!(!super::super::config::named_only(input), "{input}");
        }
        assert!(!super::super::config::named_only(CONVERGENCE_INPUT));
        assert!(!super::super::config::named_only(ARCANE_SURGE_INPUT));
        assert!(!super::super::config::named_only(ONSLAUGHT_INPUT));
        assert!(!super::super::config::named_only(TAILWIND_INPUT));
        assert!(!super::super::config::named_only(ADRENALINE_INPUT));
        assert!(!super::super::config::named_only(UNHOLY_MIGHT_INPUT));
        assert!(is_buff_input(UNHOLY_MIGHT_INPUT));
        assert!(!super::super::charges::is_charge_input(ONSLAUGHT_INPUT));
        // Full coverage F3, batch 14: the skill checks, each skill in PoB's
        // data.
        assert!(SKILL_CHECKS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(SKILL_CHECK_DEPENDS_ON.windows(2).all(|w| w[0] < w[1]));
        for (input, ids) in SKILL_CHECKS {
            assert!(is_skill_check(input), "{input}");
            assert!(!is_buff_input(input), "{input}");
            assert!(!super::super::config::named_only(input), "{input}");
            assert!(!super::super::config::skill_data_only(input), "{input}");
            assert!(!super::super::gems::is_input(input), "{input}");
            for id in *ids {
                assert!(super::super::pob_skill::skill(id).is_some(), "{id}");
            }
        }
    }

    fn set(inputs: &[(&str, ConfigValue)]) -> ConfigSet {
        use loom_domain::{ConfigInput, ConfigSetId, Ordered};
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
    }

    /// Convergence (P3-8n): the "Gain Convergence" line's presence is the
    /// flag, whatever its (hidden, assumed 0) value; the check alone gives
    /// nothing.
    #[test]
    fn convergence_should_need_the_line_and_the_check() {
        let flag = Effect {
            quantity: Quantity::Poe1(Poe1Quantity::CanGainConvergence),
            op: Op::Flag,
            value: 0.0,
            conditions: Conditions::none(),
            source: Source::Character,
        };
        let more = |ingest: &Ingest<'_>| {
            ingest
                .effects()
                .iter()
                .filter(|e| e.quantity == Quantity::Damage && e.op == Op::More)
                .map(|e| e.value)
                .collect::<Vec<_>>()
        };
        let on = set(&[(CONVERGENCE_INPUT, ConfigValue::Boolean(true))]);
        let mut with_line = Ingest::new(&Poe1Mapping);
        with_line.effect(flag);
        buffs(
            Some(&on),
            &std::collections::BTreeMap::new(),
            &mut with_line,
        );
        assert_eq!(more(&with_line), [CONVERGENCE_MORE]);
        let mut without = Ingest::new(&Poe1Mapping);
        buffs(Some(&on), &std::collections::BTreeMap::new(), &mut without);
        assert!(more(&without).is_empty());
    }

    /// Tailwind and Adrenaline (P6-4a): the constants with the check on,
    /// nothing with it off, a reason for a value that is not a boolean.
    #[test]
    fn tailwind_and_adrenaline_should_give_their_constants() {
        let values = |ingest: &Ingest<'_>, q: Quantity| {
            ingest
                .effects()
                .iter()
                .filter(|e| e.quantity == q && e.op == Op::Increased)
                .map(|e| e.value)
                .collect::<Vec<_>>()
        };
        let on = set(&[
            (TAILWIND_INPUT, ConfigValue::Boolean(true)),
            (ADRENALINE_INPUT, ConfigValue::Boolean(true)),
        ]);
        let mut ingest = Ingest::new(&Poe1Mapping);
        buffs(Some(&on), &std::collections::BTreeMap::new(), &mut ingest);
        assert_eq!(
            values(&ingest, Quantity::Poe1(Poe1Quantity::ActionSpeed)),
            [TAILWIND_ACTION_SPEED]
        );
        assert_eq!(values(&ingest, Quantity::Damage), [ADRENALINE_DAMAGE]);
        assert_eq!(
            values(&ingest, Quantity::Speed),
            [ADRENALINE_SPEED, ADRENALINE_SPEED]
        );
        let off = set(&[(TAILWIND_INPUT, ConfigValue::Boolean(false))]);
        let mut none = Ingest::new(&Poe1Mapping);
        buffs(Some(&off), &std::collections::BTreeMap::new(), &mut none);
        assert!(none.effects().is_empty());
        assert!(is_buff_input(TAILWIND_INPUT) && is_buff_input(ADRENALINE_INPUT));
    }

    /// Unholy Might (open items, S8): the conversion and `CanWither` with
    /// the check on, nothing with it off.
    #[test]
    fn unholy_might_should_convert_and_wither() {
        let conversion = Quantity::Poe1(Poe1Quantity::Conversion(
            crate::quantity::DamageType::Physical,
            crate::quantity::DamageType::Chaos,
        ));
        let on = set(&[(UNHOLY_MIGHT_INPUT, ConfigValue::Boolean(true))]);
        let mut ingest = Ingest::new(&Poe1Mapping);
        buffs(Some(&on), &std::collections::BTreeMap::new(), &mut ingest);
        let of = |q: Quantity, op: Op| {
            ingest
                .effects()
                .iter()
                .filter(|e| e.quantity == q && e.op == op)
                .map(|e| e.value)
                .collect::<Vec<_>>()
        };
        assert_eq!(of(conversion, Op::Base), [UNHOLY_MIGHT_CONVERSION]);
        assert_eq!(of(Quantity::Poe1(Poe1Quantity::CanWither), Op::Flag), [1.0]);
        let off = set(&[(UNHOLY_MIGHT_INPUT, ConfigValue::Boolean(false))]);
        let mut none = Ingest::new(&Poe1Mapping);
        buffs(Some(&off), &std::collections::BTreeMap::new(), &mut none);
        assert!(none.effects().is_empty());
    }

    /// RV-12: Feeding Frenzy's check gives the minions 10% more damage and
    /// 10% increased attack, cast, and movement speed; off, nothing.
    #[test]
    fn feeding_frenzy_should_give_the_minions_damage_and_speed() {
        use crate::poe1::minions::MinionValue;
        let minion = |v| Quantity::Poe1(Poe1Quantity::Minion(v));
        let on = set(&[(FEEDING_FRENZY_INPUT, ConfigValue::Boolean(true))]);
        let mut ingest = Ingest::new(&Poe1Mapping);
        buffs(Some(&on), &std::collections::BTreeMap::new(), &mut ingest);
        let of = |q: Quantity, op: Op| {
            ingest
                .effects()
                .iter()
                .filter(|e| e.quantity == q && e.op == op)
                .map(|e| e.value)
                .collect::<Vec<_>>()
        };
        assert_eq!(of(minion(MinionValue::Damage), Op::More), [10.0]);
        assert_eq!(of(minion(MinionValue::AttackSpeed), Op::Increased), [10.0]);
        assert_eq!(of(minion(MinionValue::CastSpeed), Op::Increased), [10.0]);
        assert_eq!(
            of(minion(MinionValue::MovementSpeed), Op::Increased),
            [10.0]
        );
        assert!(is_buff_input(FEEDING_FRENZY_INPUT));
        let off = set(&[(FEEDING_FRENZY_INPUT, ConfigValue::Boolean(false))]);
        let mut none = Ingest::new(&Poe1Mapping);
        buffs(Some(&off), &std::collections::BTreeMap::new(), &mut none);
        assert!(none.effects().is_empty());
    }

    /// The stat's one row: an unconditional flag (`buffs` reads only
    /// those).
    #[test]
    fn the_onslaught_stat_should_be_a_flag() {
        let StatMap::Effects(t) =
            crate::poe1::mapping::Poe1Mapping.map(&StatId::new(ONSLAUGHT_STAT))
        else {
            panic!("{ONSLAUGHT_STAT}");
        };
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].quantity, Quantity::Poe1(Poe1Quantity::Onslaught));
        assert_eq!(t[0].op, Op::Flag);
        assert_eq!(t[0].conditions, Conditions::none());
    }
}
