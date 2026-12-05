//! The enemy's hit on the character (Phase 6 P6-10b, part 12): PoB
//! v2.67.2's `<Type>TakenHitMult` and `<Type>DamageReduction`
//! (`Modules/CalcDefence.lua` 1635 to 2105, `calcs.buildDefenceEstimations`),
//! for the config's damage category: `Average` (the default), or since
//! open items S7 `Melee`, `Projectile`, `Spell`, or `SpellProjectile`
//! ([`Category`]).
//!
//! What PoB does:
//! - **The enemy's crit:** `EnemyCritChance = clamp(crit x (1 +
//!   EnemyCritChance INC / 100 + the enemy's CritChance INC / 100) x (1 -
//!   ConfiguredEvadeChance / 100), 0, 100)`, `crit` the config's
//!   `enemyCritChance` or its placeholder (5), `ConfiguredEvadeChance` the
//!   `Average` one, `(MeleeEvadeChance + ProjectileEvadeChance) / 4`
//!   (1658, PoB's own sum over four); `EnemyCritEffect = 1 + chance / 100 x
//!   damage / 100 x (1 - CritExtraDamageReduction / 100)`, `damage` the
//!   config's `enemyCritDamage` or the monster constant
//!   `base_critical_strike_multiplier` - 100, plus the enemy's
//!   `CritMultiplier` BASE.
//! - **The enemy's damage of each type:** the config's `enemy<Type>Damage`
//!   or its placeholder (`ConfigOptions.lua`, `enemyIsBoss`: `round(table
//!   x 1.5 x mult)` of the monster damage table at the boss kind's level,
//!   `mult` 1, `stdBossDPSMult` 4/4.4, `pinnacleBossDPSMult` 8/4.4,
//!   `uberBossDPSMult` 10/4.25; physical alone for a non-boss; chaos the
//!   rounded fifth over 2.5, or over 4 for the Uber boss), times the
//!   enemy's damage modifier and the crit effect. The enemy's physical
//!   damage converted to other types (`PhysicalDamageConvertTo<Type>`,
//!   "Enemies Ignited by you have #% of Physical Damage they deal
//!   converted to Fire" and kin; the agent list, 2026-11-27) leaves
//!   physical and joins each type the same way, the total at most 100
//!   (1720 to 1777). The penetration is the
//!   config's `enemy<Type>Pen` or the placeholder (`pinnacleBossPen` 3,
//!   `uberBossPen` 8 for the elements), 0 for a type whose resistance
//!   cannot be penetrated (`EnemyCannotPen<Type>Resistance`, 2035; full
//!   coverage F4, batch 15).
//! - **Taken as:** each type's share moved to another
//!   (`<Type>DamageTakenAs<Other>`, `<Type>DamageFromHitsTakenAs<Other>`,
//!   and the elemental forms), the rest `max(100 - moved, 0)`.
//! - **The hit:** for each type, `resMult = 1 - (resist - pen) / 100`; the
//!   armour's reduction `round(armour x applies / 100 / (armour x applies
//!   / 100 + damage x resMult x 5) x 100)` (`calcs.armourReduction`;
//!   physical's applies 100, `CalcDefence.lua` 1497), at most the maximum
//!   reduction, plus the base reduction (part 5), at most the maximum;
//!   `reductMult = 1 - max(min(max, total - overwhelm), 0) / 100`;
//!   `<Type>DamageReduction = 100 - reductMult x 100`.
//! - `takenMult`, for `Average`, is the mean of the type's spell and
//!   attack taken multipliers (`(1 + inc / 100) x more` of the type's
//!   damage taken when hit, part 10's names, with `SpellDamageTaken` or
//!   `AttackDamageTaken`); `TakenHit = max(damage x resMult x reductMult +
//!   takenFlat, 0) x takenMult x spellSuppressMult`, `takenFlat` the flat
//!   damage taken (attacks' and spells' halved, projectile ones' quartered);
//!   `<Type>TakenHitMult = TakenHit / damage`, 0 without damage.
//! - **Fortification** (`CalcPerform.lua` 632 to 653): while Fortified (the
//!   config's `buffFortification`), `stacks = min(overrideFortification or
//!   max, max)`, `max` the character constant `base_max_fortification`
//!   plus `MaximumFortification` BASE; `DamageTakenWhenHit` MORE `-stacks`,
//!   in the hit's more product.
//! - `spellSuppressMult` is `1 - SpellSuppressionEffect / 100 / 2` at an
//!   effective suppression chance of 100, else 1 (`SuppressionEffect` 40
//!   plus `SpellSuppressionEffect` BASE).
//!
//! Not modelled, so reasons on these fields: the `Untyped` and
//! `DamageOverTime` damage categories, an unlucky estimate, a boss skill preset, the enemy's impale, armour based
//! on ward, ignored resistances or reductions, and the enemy's modifiers
//! the engine does not carry (curses that lower its damage are a marker,
//! [`super::gems::BuffStat::Defence`]).

use loom_domain::{ConfigInputKind, ConfigValue};

use super::enemy::{self, BossKind};
use super::phases::{self, Valued};
use super::{BlockGain, Poe1Field, Poe1Quantity, TakenOf, TakenWhen};
use crate::condition::{Flags, QueryContext};
use crate::engine::Calc;
use crate::error::CalcError;
use crate::graph::Term;
use crate::quantity::{DamageType, Op, Quantity};
use crate::result::Field;
use crate::state::{IndeterminateReason, Reasons, UnsupportedReason};

/// The damage types in PoB's order (`dmgTypeList`).
const TYPES: [DamageType; 5] = [
    DamageType::Physical,
    DamageType::Lightning,
    DamageType::Cold,
    DamageType::Fire,
    DamageType::Chaos,
];

/// PoB's `data.misc.stdBossDPSMult`.
const STD_BOSS_DPS_MULT: f64 = 4.0 / 4.40;
/// PoB's `data.misc.pinnacleBossDPSMult`.
const PINNACLE_BOSS_DPS_MULT: f64 = 8.0 / 4.40;
/// PoB's `data.misc.pinnacleBossPen`.
const PINNACLE_BOSS_PEN: f64 = 15.0 / 5.0;
/// PoB's `data.misc.uberBossDPSMult`.
const UBER_BOSS_DPS_MULT: f64 = 10.0 / 4.25;
/// PoB's `data.misc.uberBossPen`.
const UBER_BOSS_PEN: f64 = 40.0 / 5.0;
/// PoB's enemy crit chance placeholder (`ConfigOptions.lua` 2063).
const ENEMY_CRIT_CHANCE: f64 = 5.0;
/// PoB's `data.misc.SuppressionEffect`.
const SUPPRESSION_EFFECT: f64 = 40.0;
/// The character constant of the largest damage reduction.
const MAX_STAT: &str = "maximum_physical_damage_reduction_%";

/// The config inputs that change the estimate in a way not modelled: an
/// unlucky estimate, a boss skill preset (their default values aside). The
/// damage category is [`CATEGORY_INPUT`].
const UNMODELLED: [(&str, &str); 2] = [("EHPUnluckyWorstOf", "1"), ("presetBossSkills", "None")];

/// The config's damage category of the enemy's hit (`enemyDamageType`,
/// `CalcDefence.lua` 1643: `Average` when unset).
pub const CATEGORY_INPUT: &str = "enemyDamageType";

/// The enemy's damage category (PoB's `damageCategoryConfig`; open items
/// S7): `Average`, the four hit categories, and `Untyped` (part 9: a hit
/// neither attack nor spell, which no evasion, suppression, or spell block
/// meets). `DamageOverTime` has no hit estimate and stays a reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Category {
    Average,
    Melee,
    Projectile,
    Spell,
    SpellProjectile,
    Untyped,
}

impl Category {
    /// The category of the config's value; `None` for one not modelled.
    fn of(value: Option<&ConfigValue>) -> Option<Self> {
        match value {
            None => Some(Self::Average),
            Some(ConfigValue::String(s)) => match s.as_str() {
                "Average" => Some(Self::Average),
                "Melee" => Some(Self::Melee),
                "Projectile" => Some(Self::Projectile),
                "Spell" => Some(Self::Spell),
                "SpellProjectile" => Some(Self::SpellProjectile),
                "Untyped" => Some(Self::Untyped),
                _ => None,
            },
            Some(_) => None,
        }
    }

    /// A category spell suppression meets (`CalcDefence.lua` 2026 to 2030,
    /// 2771): the spells' and `Average`.
    const fn suppressed(self) -> bool {
        matches!(self, Self::Spell | Self::SpellProjectile | Self::Average)
    }

    /// A spell category.
    pub(super) const fn spell(self) -> bool {
        matches!(self, Self::Spell | Self::SpellProjectile)
    }
}

/// Summon Stone Golem of Safeguarding (P6-11ar): its granted effect, the
/// config input that overrides its life (`ConfigOptions.lua` 809), and the
/// share of its redirect by damage category (`CalcDefence.lua` 2463: melee
/// only, all of it for `Melee`, a quarter for `Average`, none otherwise).
const STONE_GOLEM: &str = "SummonStoneGolemAltY";
/// The config input that overrides the golem's life.
pub const STONE_GOLEM_LIFE_INPUT: &str = "TotalStoneGolemLife";
const STONE_GOLEM_AVERAGE_SHARE: f64 = 0.25;

/// The golem's share of its redirect for `category` (`CalcDefence.lua`
/// 2463).
const fn stone_golem_share(category: Category) -> f64 {
    match category {
        Category::Melee => 1.0,
        Category::Average => STONE_GOLEM_AVERAGE_SHARE,
        _ => 0.0,
    }
}

/// The life of Summon Stone Golem of Safeguarding, the pool its redirect
/// drains (P6-11ar; `CalcPerform.lua` 3597 to 3677): the config override
/// when set, else the golem's `Life` computed with the build's first
/// active Summon Stone Golem of Safeguarding as the main skill (PoB's
/// `initMinionModDB`, the skill's and the buffs' minion modifiers, then
/// `doActorAttribsConditions`, which the engine's minion actor follows),
/// its reasons carried. `None`, with a reason, inside a nested calculation
/// (which computes no other skill) or when the golem's life is not
/// computed; `Some(0)` without such a skill.
fn stone_golem_life(
    calc: &Calc<'_>,
    set: Option<&loom_domain::ConfigSet>,
    reasons: &mut Reasons,
) -> Option<f64> {
    let input = *calc.input();
    if let Some(ConfigValue::Number(n)) = set
        .and_then(|s| super::config::last_input(s, STONE_GOLEM_LIFE_INPUT, ConfigInputKind::Input))
    {
        return Some(n.value().0);
    }
    let levels = super::gem_levels::GemLevels::from_effects(calc.store().effects());
    let Some((g, a, skill)) = super::skill::active_skills(&input, &levels)
        .into_iter()
        .find(|(_, _, s)| s.active_gem.effect.id == STONE_GOLEM)
    else {
        return Some(0.0);
    };
    let unmodelled = UnsupportedReason::UnmodelledSkill {
        source: crate::source::Source::Gem {
            group: g - 1,
            gem: skill.active_gem.gem,
        },
        what: "ally-life",
    };
    if input.options.nested {
        reasons.partial.insert(unmodelled);
        return None;
    }
    let options = super::skill::nested_options(input.options, g, a);
    let sub = input.with_options(&options);
    let life = crate::calculate(&sub).ok().and_then(|r| {
        let f = r
            .fields
            .get(&Field::Minion(crate::result::MinionField::Life))?;
        super::triggers::carry(&f.state, reasons)
            .then_some(f.value)
            .flatten()
    });
    if life.is_none() {
        reasons.partial.insert(unmodelled);
    }
    life
}

/// The fields of each type.
const fn fields(ty: DamageType) -> [Field; 2] {
    [
        Field::Poe1(Poe1Field::TakenHitMult(ty)),
        Field::Poe1(Poe1Field::DamageReduction(ty)),
    ]
}

/// The phase (module docs).
///
/// # Errors
/// A graph error.
#[expect(
    clippy::too_many_lines,
    reason = "PoB's one estimate, step by step with its citations"
)]
pub fn phase(calc: &mut Calc<'_>) -> Result<(), CalcError> {
    let input = *calc.input();
    let set = super::collect::active_config(input.build);
    // The config inputs not modelled.
    for (name, default) in UNMODELLED {
        let value = set.and_then(|s| super::config::last_input(s, name, ConfigInputKind::Input));
        let is_default = match value {
            None => true,
            Some(ConfigValue::String(s)) => s.as_str() == default,
            Some(ConfigValue::Number(n)) => n.value().0.to_string() == default,
            Some(ConfigValue::Boolean(_)) => false,
        };
        if !is_default {
            for ty in TYPES {
                for f in fields(ty) {
                    calc.set_unsupported(
                        f,
                        UnsupportedReason::UnmodelledConfig {
                            input: name.to_owned(),
                        },
                    );
                }
            }
            return Ok(());
        }
    }
    let Some(category) = Category::of(
        set.and_then(|s| super::config::last_input(s, CATEGORY_INPUT, ConfigInputKind::Input)),
    ) else {
        for ty in TYPES {
            for f in fields(ty) {
                calc.set_unsupported(
                    f,
                    UnsupportedReason::UnmodelledConfig {
                        input: CATEGORY_INPUT.to_owned(),
                    },
                );
            }
        }
        return Ok(());
    };
    let read = |calc: &Calc<'_>, f: Field| {
        calc.field(f).and_then(|r| {
            Some(Valued {
                node: r.node?,
                value: r.value?,
            })
        })
    };
    let (Some(melee), Some(projectile), Some(armour)) = (
        read(calc, Field::Poe1(Poe1Field::MeleeEvadeChance)),
        read(calc, Field::Poe1(Poe1Field::ProjectileEvadeChance)),
        read(calc, Field::Armour),
    ) else {
        return Ok(());
    };
    let mut reasons = phases::marker_reasons(
        calc,
        |q| match q {
            Quantity::Poe1(Poe1Quantity::EnemyHitReason(stat)) => Some(stat),
            _ => None,
        },
        is_read,
    );
    let foe = enemy::enemy(input.build, input.data);
    let number = |name: &str| match set
        .and_then(|s| super::config::last_input(s, name, ConfigInputKind::Input))
    {
        Some(ConfigValue::Number(n)) => Some(n.value().0),
        _ => None,
    };
    // The monster damage at the boss kind's level.
    let level = match foe.kind {
        BossKind::Pinnacle => foe.level.max(84),
        BossKind::Uber => foe.level.max(85),
        BossKind::None | BossKind::Boss => foe.level,
    };
    let Some(table) = input.data.monster_damage(level) else {
        reasons
            .indeterminate
            .insert(IndeterminateReason::MissingData {
                table: "monster_levels",
                key: level.to_string(),
            });
        return Ok(());
    };
    let (mult, pen) = match foe.kind {
        BossKind::None => (1.0, 0.0),
        BossKind::Boss => (STD_BOSS_DPS_MULT, 0.0),
        BossKind::Pinnacle => (PINNACLE_BOSS_DPS_MULT, PINNACLE_BOSS_PEN),
        BossKind::Uber => (UBER_BOSS_DPS_MULT, UBER_BOSS_PEN),
    };
    let base_damage = crate::math::round_half_up(table * 1.5 * mult);
    let placeholder = |ty: DamageType| match (foe.kind, ty) {
        (_, DamageType::Physical) => base_damage,
        (BossKind::None, _) => 0.0,
        (BossKind::Uber, DamageType::Chaos) => crate::math::round_half_up(base_damage / 4.0),
        (_, DamageType::Chaos) => crate::math::round_half_up(base_damage / 2.5),
        _ => base_damage,
    };
    let pen_placeholder = |ty: DamageType| match ty {
        DamageType::Fire | DamageType::Cold | DamageType::Lightning => pen,
        _ => 0.0,
    };
    let cx = calc.context(Flags::NONE);
    // The enemy's crit (module docs).
    let crit = number("enemyCritChance").unwrap_or(ENEMY_CRIT_CHANCE);
    let crit_inc = sum(
        calc,
        Poe1Quantity::EnemyCritChance,
        Op::Increased,
        &cx,
        &mut reasons,
    )?;
    // `ConfiguredEvadeChance` (1656): the category's, `Average` PoB's sum of
    // the two over four; a spell's and an untyped hit's none.
    let evade = match category {
        Category::Average => (melee.value + projectile.value) / 4.0,
        Category::Melee => melee.value,
        Category::Projectile => projectile.value,
        Category::Spell | Category::SpellProjectile | Category::Untyped => 0.0,
    };
    // The enemy's `NeverCrit` (Hexpass, P6-11fl): 0 (`CalcDefence.lua`
    // 1694).
    let never = {
        let (store, graph) = calc.parts();
        store
            .flag(graph, Quantity::Poe1(Poe1Quantity::EnemyNeverCrit), &cx)?
            .value
            > 0.0
    };
    let crit_chance = if never {
        0.0
    } else {
        (crit * (1.0 + crit_inc / 100.0) * (1.0 - evade / 100.0)).clamp(0.0, 100.0)
    };
    let crit_damage = match number("enemyCritDamage") {
        Some(v) => v,
        None => {
            if let Some(m) = input
                .data
                .monster_constant("base_critical_strike_multiplier")
            {
                #[expect(clippy::cast_precision_loss, reason = "a small integer")]
                let m = m as f64;
                m - 100.0
            } else {
                reasons
                    .indeterminate
                    .insert(IndeterminateReason::MissingData {
                        table: "monster_constants",
                        key: "base_critical_strike_multiplier".to_owned(),
                    });
                0.0
            }
        }
    };
    let crit_damage = crit_damage.max(0.0);
    let crit_reduction = sum(
        calc,
        Poe1Quantity::CritExtraDamageReduction,
        Op::Base,
        &cx,
        &mut reasons,
    )?
    .min(100.0);
    let crit_effect =
        1.0 + crit_chance / 100.0 * (crit_damage / 100.0) * (1.0 - crit_reduction / 100.0);
    // The enemy's damage modifier (`calcLib.mod(enemyDB, "Damage", ...)`):
    // the delirium's increase.
    let (inc, more) = {
        let q = Quantity::Poe1(Poe1Quantity::EnemyDamage);
        let (store, graph) = calc.parts();
        let inc = store.increased(graph, q, &cx)?;
        let more = store.more_rounded(graph, q, &cx)?;
        reasons.extend(&inc.reasons);
        reasons.extend(&more.reasons);
        (inc.value, more.value)
    };
    let damage_mult = inc * more;
    // The enemy's physical damage converted (1720 to 1761; the agent list,
    // 2026-11-27): each type's `PhysicalDamageConvertTo<Type>`, scaled to a
    // total of 100 when above; the skill conversions and gains are not
    // mapped.
    let mut convert = [0.0; 5];
    for (j, to) in TYPES.into_iter().enumerate() {
        let q = Poe1Quantity::EnemyPhysicalConvert(to);
        if j > 0 && phases::has(calc, Quantity::Poe1(q)) {
            convert[j] = sum(calc, q, Op::Base, &cx, &mut reasons)?;
        }
    }
    let mut convert_total: f64 = convert.iter().sum();
    if convert_total > 100.0 {
        let scale = 100.0 / convert_total;
        convert_total *= scale;
        for c in &mut convert {
            *c *= scale;
        }
    }
    // Each type's damage from the enemy, with what physical converts to it
    // (1769 to 1777: the remainder, then each converted part times the
    // damage modifier and the crit effect).
    let mut enemy_damage = [0.0; 5];
    let mut damage_in = 0.0;
    let mut physical = 0.0;
    for (i, ty) in TYPES.into_iter().enumerate() {
        let name = format!("enemy{}Damage", pob_type(ty));
        let damage = number(&name).unwrap_or_else(|| placeholder(ty));
        damage_in += damage;
        if i == 0 {
            physical = damage;
            enemy_damage[i] = if convert_total > 0.0 {
                damage * (1.0 - convert_total / 100.0) * damage_mult * crit_effect
            } else {
                damage * damage_mult * crit_effect
            };
        } else {
            enemy_damage[i] = damage * damage_mult * crit_effect;
            if convert[i] > 0.0 {
                enemy_damage[i] += physical * (convert[i] / 100.0) * damage_mult * crit_effect;
            }
        }
    }
    // Taken as (1802 to 1879): each type's shift table, the same type's
    // share first, then each type's moved shares in PoB's order.
    let mut shares = [[0.0; 5]; 5];
    for (i, from) in TYPES.into_iter().enumerate() {
        let mut moved = 0.0;
        for (j, to) in TYPES.into_iter().enumerate() {
            if i == j {
                continue;
            }
            let mut share = 0.0;
            for hits in [false, true] {
                for of in taken_as_sources(from) {
                    share += sum(
                        calc,
                        Poe1Quantity::DamageTakenAs(of, to, hits),
                        Op::Base,
                        &cx,
                        &mut reasons,
                    )?;
                }
            }
            shares[i][j] = share;
            moved += share;
        }
        shares[i][i] = (100.0 - moved).max(0.0);
    }
    let mut taken = [0.0; 5];
    for i in 0..5 {
        taken[i] = enemy_damage[i] * shares[i][i] / 100.0;
    }
    for i in 0..5 {
        for j in 0..5 {
            if i != j {
                taken[j] += enemy_damage[i] * shares[i][j] / 100.0;
            }
        }
    }
    let max = match input.data.character_constant(MAX_STAT) {
        #[expect(clippy::cast_precision_loss, reason = "a small integer")]
        Some(v) => v as f64,
        None => 90.0,
    };
    // Fortification's less damage taken from hits.
    let fortify_more = match fortification_stacks(calc, &cx, &mut reasons)? {
        Some(stacks) => 1.0 - stacks / 100.0,
        None => 1.0,
    };
    // Spell suppression, its effective chance (P6-11al).
    let suppression =
        read(calc, Field::Poe1(Poe1Field::SpellSuppressionChance)).map_or(0.0, |v| v.value);
    let suppression = effective_suppression(calc, suppression, &cx, &mut reasons)?;
    // At a 100% chance (2026 to 2030): all of the effect against a spell,
    // half for `Average`, none against an attack or an untyped hit.
    let suppress_mult = if suppression >= 100.0 && category.suppressed() {
        let effect = (SUPPRESSION_EFFECT
            + sum(
                calc,
                Poe1Quantity::SpellSuppressionEffect,
                Op::Base,
                &cx,
                &mut reasons,
            )?)
        .max(0.0);
        if category.spell() {
            1.0 - effect / 100.0
        } else {
            1.0 - effect / 100.0 / 2.0
        }
    } else {
        1.0
    };
    let mut parts: [Option<TypeHit>; 5] = [None, None, None, None, None];
    for (i, ty) in TYPES.into_iter().enumerate() {
        let mut type_reasons = reasons.clone();
        let resist = if ty == DamageType::Physical {
            0.0
        } else {
            read(calc, Field::Resistance(ty)).map_or(0.0, |v| v.value)
        };
        let Some(reduction) = read(calc, Field::Poe1(Poe1Field::BaseDamageReduction(ty))) else {
            continue;
        };
        // "<Type> Resistance cannot be Penetrated" (`CalcDefence.lua` 2035;
        // full coverage F4, batch 15): no penetration; queried only when
        // the store has it.
        let cannot_pen = Quantity::Poe1(Poe1Quantity::EnemyCannotPen(ty));
        let cannot_pen = if phases::has(calc, cannot_pen) {
            let (store, graph) = calc.parts();
            let q = store.flag(graph, cannot_pen, &cx)?;
            type_reasons.extend(&q.reasons);
            q.value != 0.0
        } else {
            false
        };
        let pen = if cannot_pen {
            0.0
        } else {
            number(&format!("enemy{}Pen", pob_type(ty))).unwrap_or_else(|| pen_placeholder(ty))
        };
        let overwhelm = if ty == DamageType::Physical {
            number("enemyPhysicalOverwhelm").unwrap_or(0.0)
        } else {
            0.0
        };
        let damage = taken[i];
        let res_mult = 1.0 - (resist - pen) / 100.0;
        let applies = if ty == DamageType::Physical {
            100.0
        } else {
            0.0
        } + sum(
            calc,
            Poe1Quantity::ArmourAppliesTo(ty),
            Op::Base,
            &cx,
            &mut type_reasons,
        )?;
        let applies = applies.min(100.0);
        let effective_armour = armour.value * applies / 100.0;
        let armour_reduct = if applies > 0.0 {
            armour_reduction(effective_armour, damage * res_mult).min(max)
        } else {
            0.0
        };
        let total_reduct = (armour_reduct + reduction.value).min(max);
        let reduct_mult = 1.0 - (max.min(total_reduct - overwhelm)).max(0.0) / 100.0;
        let damage_reduction = 100.0 - reduct_mult * 100.0;
        // The taken multipliers: the type's when hit, with the spell's and
        // the attack's, averaged.
        let mut of = vec![TakenOf::All, TakenOf::Type(ty)];
        if matches!(
            ty,
            DamageType::Fire | DamageType::Cold | DamageType::Lightning
        ) {
            of.push(TakenOf::Elemental);
        }
        let (hit_inc, hit_more) = taken_modifiers(
            calc,
            &of,
            &[TakenWhen::Always, TakenWhen::Hit],
            fortify_more,
            &cx,
            &mut type_reasons,
        )?;
        let (spell_inc, spell_more) = taken_modifiers(
            calc,
            &[TakenOf::All],
            &[TakenWhen::Spell],
            1.0,
            &cx,
            &mut type_reasons,
        )?;
        let (attack_inc, attack_more) = taken_modifiers(
            calc,
            &[TakenOf::All],
            &[TakenWhen::Attack],
            1.0,
            &cx,
            &mut type_reasons,
        )?;
        let spell = ((1.0 + (hit_inc + spell_inc) / 100.0) * (hit_more * spell_more)).max(0.0);
        let attack = ((1.0 + (hit_inc + attack_inc) / 100.0) * (hit_more * attack_more)).max(0.0);
        // The category's multiplier (2024 to 2030): the attack's, the
        // spell's, or their mean; an untyped hit's the type's own when hit
        // (`<Type>TakenHitMult`, 1896).
        let taken_mult = match category {
            Category::Average => (spell + attack) / 2.0,
            Category::Melee | Category::Projectile => attack,
            Category::Spell | Category::SpellProjectile => spell,
            Category::Untyped => ((1.0 + hit_inc / 100.0) * hit_more).max(0.0),
        };
        // The flat damage taken (1976 to 1982), by category: each source
        // with its share and whether PoB sums the type's alone.
        let flat_sources: &[(TakenWhen, f64, bool)] = match category {
            Category::Average => &[
                (TakenWhen::Always, 1.0, false),
                (TakenWhen::Hit, 1.0, false),
                (TakenWhen::Attack, 0.5, false),
                (TakenWhen::ProjectileAttack, 0.25, true),
                (TakenWhen::Spell, 0.5, false),
                (TakenWhen::SpellProjectile, 0.25, false),
            ],
            // A melee attack's own flat damage taken (the type's
            // `DamageTakenFromMeleeAttacks`) has no modelled source.
            Category::Melee => &[
                (TakenWhen::Always, 1.0, false),
                (TakenWhen::Hit, 1.0, false),
                (TakenWhen::Attack, 1.0, false),
            ],
            Category::Projectile => &[
                (TakenWhen::Always, 1.0, false),
                (TakenWhen::Hit, 1.0, false),
                (TakenWhen::Attack, 1.0, false),
                (TakenWhen::ProjectileAttack, 1.0, true),
            ],
            // Both spell categories: the spells', and the type's spell
            // projectiles' (PoB's sum for either).
            Category::Spell | Category::SpellProjectile => &[
                (TakenWhen::Always, 1.0, false),
                (TakenWhen::Hit, 1.0, false),
                (TakenWhen::Spell, 1.0, false),
                (TakenWhen::SpellProjectile, 1.0, true),
            ],
            // An untyped hit: the type's always and when hit alone (1976).
            Category::Untyped => &[
                (TakenWhen::Always, 1.0, false),
                (TakenWhen::Hit, 1.0, false),
            ],
        };
        let mut flat = 0.0;
        for &(when, share, type_only) in flat_sources {
            let mut part = 0.0;
            let names: &[TakenOf] = if type_only {
                &[TakenOf::Type(ty)]
            } else {
                &[TakenOf::All, TakenOf::Type(ty)]
            };
            for &o in names {
                part += sum(
                    calc,
                    Poe1Quantity::SelfDamageTaken(when, o),
                    Op::Base,
                    &cx,
                    &mut type_reasons,
                )?;
            }
            flat += part * share;
        }
        let base_mult = res_mult * reduct_mult;
        let taken_hit = (damage * base_mult + flat).max(0.0) * taken_mult * suppress_mult;
        let taken_hit_mult = if damage > 0.0 {
            taken_hit / damage
        } else {
            0.0
        };
        let deps = [
            Field::Armour,
            Field::Poe1(Poe1Field::BaseDamageReduction(ty)),
            Field::Poe1(Poe1Field::MeleeEvadeChance),
            Field::Poe1(Poe1Field::ProjectileEvadeChance),
        ];
        for (field, value) in [
            (Field::Poe1(Poe1Field::TakenHitMult(ty)), taken_hit_mult),
            (
                Field::Poe1(Poe1Field::DamageReduction(ty)),
                damage_reduction,
            ),
        ] {
            let node = phases::constant(calc, "enemy-hit", value)?;
            let result = phases::total(calc, &[node], Term::Result)?;
            calc.set_derived(field, phases::query(result, type_reasons.clone()), &deps);
        }
        parts[i] = Some(TypeHit {
            res_mult,
            flat_dr: reduction.value / 100.0,
            overwhelm,
            flat,
            after: taken_mult * suppress_mult,
            effective_armour,
            damage_reduction,
            taken_hit,
            reasons: type_reasons,
        });
    }
    maximum_hit(
        calc,
        set,
        &parts,
        &shares,
        max,
        damage_mult,
        damage_in,
        category,
    )
}

/// One type's values of the hit that maximum hit reads (PoB's
/// `<Type>ResistTakenHitMulti`, the base reduction, overwhelm,
/// `<Type>takenFlat`, `<Type>AfterReductionTakenHitMulti`,
/// `<Type>EffectiveAppliedArmour`, `<Type>DamageReduction`).
struct TypeHit {
    res_mult: f64,
    flat_dr: f64,
    overwhelm: f64,
    flat: f64,
    after: f64,
    effective_armour: f64,
    damage_reduction: f64,
    taken_hit: f64,
    reasons: Reasons,
}

/// The config checks that lower the pools (P6-11ad; `CalcDefence.lua`
/// 1061 and 2215 to 2220): low life caps `LifeRecoverable` at `Life x
/// LowLifePercentage` (the threshold, else `LowPoolThreshold`), low
/// energy shield caps `EnergyShieldRecoveryCap` at `EnergyShield x
/// LowPoolThreshold`. A value that is not a boolean is a reason.
const POOL_INPUTS: [&str; 2] = [LOW_LIFE_INPUT, LOW_ES_INPUT];
/// The config check of low life.
const LOW_LIFE_INPUT: &str = "conditionLowLife";
/// The config check of low energy shield.
const LOW_ES_INPUT: &str = "conditionLowEnergyShield";
/// PoB's `data.misc.LowPoolThreshold` (`Data.lua` 233).
const LOW_POOL_THRESHOLD: f64 = 0.5;

/// Frost Shield's share of each hit, percent, and its life (P6-11ho;
/// `CalcDefence.lua` 2444, 2445, `buildAllyLifePools`): `(0, 0)` unless
/// both are above 0, the share at most 100.
fn frost_shield(
    calc: &mut Calc<'_>,
    cx: &crate::condition::QueryContext,
    reasons: &mut Reasons,
) -> Result<(f64, f64), CalcError> {
    let life = sum(calc, Poe1Quantity::FrostShieldLife, Op::Base, cx, reasons)?;
    let share = sum(calc, Poe1Quantity::FrostShieldShare, Op::Base, cx, reasons)?;
    Ok(if life > 0.0 && share > 0.0 {
        (share.min(100.0), life)
    } else {
        (0.0, 0.0)
    })
}

/// The maximum hit of each type (P6-10b part 13): PoB's
/// `<Type>MaximumHitTaken` and `SecondMinimalMaximumHitTaken`
/// (`CalcDefence.lua` 2214 to 2556, 3120 to 3325).
///
/// What PoB does, without the pools the engine does not model (each such
/// stat an unmapped one or a marker, so a reason):
/// - `LifeRecoverable = max(LifeUnreserved, 1)`; its hit pool, with no
///   life loss prevented, `max(life - half, 0) + min(life, half)`, `half`
///   half of maximum life;
/// - each type's total hit pool: the life pool, plus the energy shield
///   (`EnergyShieldRecoveryCap`, the maximum) unless the type bypasses it
///   (chaos does, 100%, and every type with Emperor's Vigilance's
///   `UnblockedDamageDoesBypassES`, P6-11hy), plus ward (P6-11hn), the shared elemental aegis for
///   an elemental type (P6-11hl), and guard;
/// - for each type the hit converts to (the type itself without taken as):
///   with no armour applied, `max(pool / share / (resMult x (1 -
///   DamageReduction / 100)) - flat, 0) / takenMult`; with armour, PoB's
///   quadratic in the raw hit, `floor(max(min(RAW, maxDR), noDR))`;
/// - `<Type>MaximumHitTaken = round(min / enemy damage multiplier)`; for a
///   hit partly taken as another type with armour applied, PoB's smoothing
///   passes first ([`smoothed`]; open items S7);
/// - `SecondMinimalMaximumHitTaken` the second smallest of the five.
#[expect(
    clippy::too_many_arguments,
    reason = "the estimate's values the phase computed, in PoB's order"
)]
fn maximum_hit(
    calc: &mut Calc<'_>,
    set: Option<&loom_domain::ConfigSet>,
    parts: &[Option<TypeHit>; 5],
    shares: &[[f64; 5]; 5],
    max: f64,
    enemy_damage_mult: f64,
    damage_in: f64,
    category: Category,
) -> Result<(), CalcError> {
    let fields = TYPES.map(|t| Field::Poe1(Poe1Field::MaximumHitTaken(t)));
    let second = Field::Poe1(Poe1Field::SecondMinimalMaximumHitTaken);
    let total_fields = TYPES.map(|t| Field::Poe1(Poe1Field::TotalPool(t)));
    let dot_fields = TYPES.map(|t| Field::Poe1(Poe1Field::DotEhp(t)));
    for name in POOL_INPUTS {
        if super::conditions::check(set, name).is_none() {
            for f in fields
                .into_iter()
                .chain([second])
                .chain(total_fields)
                .chain(dot_fields)
            {
                calc.set_unsupported(
                    f,
                    UnsupportedReason::UnmodelledConfig {
                        input: name.to_owned(),
                    },
                );
            }
            return Ok(());
        }
    }
    let mut pool_reasons = phases::marker_reasons(
        calc,
        |q| match q {
            Quantity::Poe1(Poe1Quantity::PoolReason(stat)) => Some(stat),
            _ => None,
        },
        |q| matches!(q, Quantity::Poe1(Poe1Quantity::ManaBeforeLife(_))),
    );
    let value = |calc: &Calc<'_>, f: Field| calc.field(f).and_then(|r| r.value);
    let (Some(life), Some(unreserved), Some(es)) = (
        value(calc, Field::Life),
        value(calc, Field::LifeUnreserved),
        value(calc, Field::EnergyShield),
    ) else {
        return Ok(());
    };
    let cx = calc.context(Flags::NONE);
    let recoverable = if super::conditions::check(set, LOW_LIFE_INPUT) == Some(true) {
        let threshold = sum(
            calc,
            Poe1Quantity::LowLifePercentage,
            Op::Base,
            &cx,
            &mut pool_reasons,
        )?;
        let threshold = if threshold > 0.0 {
            threshold
        } else {
            LOW_POOL_THRESHOLD
        };
        // PoB's order: `Life x LowLifePercentage / 100`, the percentage
        // `100 x` the threshold (`CalcPerform.lua` 75).
        (life * (100.0 * threshold) / 100.0).min(unreserved)
    } else {
        unreserved
    }
    .max(1.0);
    // `EnergyShieldRecoveryCap` (`CalcDefence.lua` 1055 to 1063): capped
    // at armour with Divine Shield's flag (P6-11am) when armour is lower,
    // then at half with the low energy shield check.
    let armour_cap = {
        let (store, graph) = calc.parts();
        let q = store.flag(
            graph,
            Quantity::Poe1(Poe1Quantity::ArmourEsRecoveryCap),
            &cx,
        )?;
        pool_reasons.extend(&q.reasons);
        q.value != 0.0
    };
    // Eldritch Battery (P6-11ap): energy shield protects mana instead of
    // life. Checked with `has` first, so a build without it gains no node.
    let eb = phases::has(calc, Quantity::Poe1(Poe1Quantity::EsProtectsMana)) && {
        let (store, graph) = calc.parts();
        let q = store.flag(graph, Quantity::Poe1(Poe1Quantity::EsProtectsMana), &cx)?;
        pool_reasons.extend(&q.reasons);
        q.value != 0.0
    };
    // "Damage taken from Unblocked hits always bypasses Energy Shield"
    // (P6-11hy; `CalcDefence.lua` 2282 to 2285): every type bypasses it.
    // Its blocked line (`BlockedDamageDoesntBypassES`, 2806) needs a bypass
    // below 100, so with this flag it never applies, as in PoB.
    let all_bypass = phases::has(
        calc,
        Quantity::Poe1(Poe1Quantity::UnblockedDamageBypassesEs),
    ) && {
        let (store, graph) = calc.parts();
        let q = store.flag(
            graph,
            Quantity::Poe1(Poe1Quantity::UnblockedDamageBypassesEs),
            &cx,
        )?;
        pool_reasons.extend(&q.reasons);
        q.value != 0.0
    };
    // "Chaos Damage taken does not bypass Energy Shield" (the agent list;
    // `CalcDefence.lua` 2290 to 2295).
    let chaos_not_bypass = phases::has(calc, Quantity::Poe1(Poe1Quantity::ChaosNotBypassEs)) && {
        let (store, graph) = calc.parts();
        let q = store.flag(graph, Quantity::Poe1(Poe1Quantity::ChaosNotBypassEs), &cx)?;
        pool_reasons.extend(&q.reasons);
        q.value != 0.0
    };
    let armour_value = value(calc, Field::Armour).unwrap_or(0.0);
    let low_es = super::conditions::check(set, LOW_ES_INPUT) == Some(true);
    let capping = (armour_cap && armour_value < es) || low_es;
    let es = if capping {
        let cap = if armour_cap { armour_value } else { es };
        if low_es {
            (es * LOW_POOL_THRESHOLD).min(cap)
        } else {
            cap
        }
    } else {
        es
    };
    // The total pools' reasons (open items S7): what they read, not the hit
    // pools' guard, allies, recoup, or loss prevented.
    let mut total_reasons = pool_reasons.clone();
    // Any recoup (PoB's `anyRecoup`, `CalcDefence.lua` 1385 to 1465):
    // Divine Shield's pseudo recoup, and mana (P6-11as) and life (P6-10a)
    // recoup times their recovery rates (read only when present).
    let pseudo = sum(
        calc,
        Poe1Quantity::PseudoRecoup,
        Op::Base,
        &cx,
        &mut pool_reasons,
    )?;
    let mana_recoup = if phases::has(calc, Quantity::Poe1(Poe1Quantity::ManaRecoup)) {
        let base = sum(
            calc,
            Poe1Quantity::ManaRecoup,
            Op::Base,
            &cx,
            &mut pool_reasons,
        )?;
        base * super::regen::recovery_rate(calc, super::Pool::Mana, &mut pool_reasons)?.value
    } else {
        0.0
    };
    let life_recoup = if phases::has(calc, Quantity::Poe1(Poe1Quantity::LifeRecoup)) {
        let base = sum(
            calc,
            Poe1Quantity::LifeRecoup,
            Op::Base,
            &cx,
            &mut pool_reasons,
        )?;
        base * super::regen::recovery_rate(calc, super::Pool::Life, &mut pool_reasons)?.value
    } else {
        0.0
    };
    let recoup = pseudo + mana_recoup + life_recoup > 0.0;
    // The shared guard (P6-11ae; `CalcDefence.lua` 2379 to 2395): its
    // rate, and its limit, `GuardAbsorbLimit` BASE with Molten Shell's
    // share of armour (`PerStat` `Armour`, at most `GuardAbsorbMax` in
    // total). A type's own guard has no modelled source.
    let guard_rate = sum(
        calc,
        Poe1Quantity::GuardAbsorbRate,
        Op::Base,
        &cx,
        &mut pool_reasons,
    )?
    .min(100.0);
    let guard = if guard_rate > 0.0 {
        let flat = sum(
            calc,
            Poe1Quantity::GuardAbsorbLimit,
            Op::Base,
            &cx,
            &mut pool_reasons,
        )?;
        let per = sum(
            calc,
            Poe1Quantity::GuardAbsorbPerArmour,
            Op::Base,
            &cx,
            &mut pool_reasons,
        )?;
        let of_armour = if per == 0.0 {
            0.0
        } else {
            let cap = sum(
                calc,
                Poe1Quantity::GuardAbsorbMax,
                Op::Base,
                &cx,
                &mut pool_reasons,
            )?;
            let armour = value(calc, Field::Armour).unwrap_or(0.0);
            (per * crate::math::floor(armour + 0.0001)).min(cap)
        };
        flat + of_armour
    } else {
        0.0
    };
    // Summon Stone Golem of Safeguarding's life before yours (P6-11ar;
    // `CalcDefence.lua` 2459 to 2473): a quarter of the redirect under the
    // `Average` category, its life the pool (`buildAllyLifePools`: both
    // above 0, the share at most 100%).
    let golem_rate = sum(
        calc,
        Poe1Quantity::TakenFromStoneGolem,
        Op::Base,
        &cx,
        &mut pool_reasons,
    )? * stone_golem_share(category);
    let (golem_rate, golem) = if golem_rate > 0.0 {
        match stone_golem_life(calc, set, &mut pool_reasons) {
            Some(l) if l > 0.0 => (golem_rate.min(100.0), l),
            _ => (0.0, 0.0),
        }
    } else {
        (0.0, 0.0)
    };
    // Life loss prevented (P6-11ce): PoB's `LifeHitPool` with
    // `calcLifeHitPoolWithLossPrevention` (`CalcDefence.lua` 2233 to 2245).
    let prevented = sum(
        calc,
        Poe1Quantity::LifeLossPrevented,
        Op::Base,
        &cx,
        &mut pool_reasons,
    )?
    .min(100.0);
    // The loss below half life prevented (open items S2: Petrified Blood;
    // PoB's `LifeLossBelowHalfPrevented` BASE, uncapped).
    let below_half = sum(
        calc,
        Poe1Quantity::LifeLossBelowHalfPrevented,
        Op::Base,
        &cx,
        &mut pool_reasons,
    )?;
    let life_pool = super::ehp::life_hit_pool(recoverable, life, prevented, below_half);
    // The shared elemental aegis (P6-11hl; `CalcDefence.lua` 2419: the
    // largest `ElementalAegisValue`).
    let elemental_aegis = calc
        .store()
        .effects()
        .iter()
        .filter(|e| {
            e.quantity == Quantity::Poe1(Poe1Quantity::ElementalAegis)
                && e.op == Op::Base
                && e.conditions == crate::store::Conditions::none()
        })
        .map(|e| e.value)
        .fold(0.0_f64, f64::max);
    let ward = phases::ward(calc, &mut pool_reasons)?;
    let (frost_rate, frost) = frost_shield(calc, &cx, &mut pool_reasons)?;
    let mana = value(calc, Field::ManaUnreserved).unwrap_or(0.0).max(0.0);
    // Mind over matter (P6-10b part 15; `CalcDefence.lua` 2303 to 2377):
    // the shared share, and each type's own on top of it.
    let mut mom_reasons = Reasons::new();
    let shared = sum(
        calc,
        Poe1Quantity::ManaBeforeLife(TakenOf::All),
        Op::Base,
        &cx,
        &mut mom_reasons,
    )?
    .min(100.0);
    let mut mom = [0.0; 5];
    for (i, ty) in TYPES.into_iter().enumerate() {
        let own = sum(
            calc,
            Poe1Quantity::ManaBeforeLife(TakenOf::Type(ty)),
            Op::Base,
            &cx,
            &mut mom_reasons,
        )?
        .min(100.0 - shared);
        mom[i] = (shared + own) / 100.0;
    }
    pool_reasons.extend(&mom_reasons);
    total_reasons.extend(&mom_reasons);
    total_pools(
        calc,
        TotalPools {
            recoverable,
            mana,
            es,
            mom,
            eb,
            all_bypass,
            chaos_not_bypass,
        },
        &total_reasons,
    )?;
    let mut pools = [0.0; 5];
    for (i, ty) in TYPES.into_iter().enumerate() {
        // Chaos bypasses energy shield (`CalcDefence.lua` 2282 to 2291)
        // unless "does not bypass" (the agent list), and every type with
        // Emperor's Vigilance (P6-11hy).
        let bypass = if super::ehp::bypasses(ty, all_bypass, chaos_not_bypass) {
            100.0
        } else {
            0.0
        };
        let with_mana = mom_hit_pool(
            life_pool,
            mom[i],
            mana,
            (eb && bypass < 100.0).then_some(es),
        );
        // With Eldritch Battery the shield is in the mind over matter pool
        // alone (`CalcDefence.lua` 2536 to 2552).
        pools[i] = if bypass < 100.0 && !eb {
            with_mana + es
        } else {
            with_mana
        };
        // An elemental type's aegis (`CalcDefence.lua` 3135: the type's own
        // and the shared one have no modelled source, so the shared
        // elemental one).
        if ty != DamageType::Physical && ty != DamageType::Chaos {
            pools[i] += elemental_aegis;
        }
        // Ward, with no bypass (`CalcDefence.lua` 3124 to 3133; P6-11hn).
        pools[i] += ward;
        // The guard (`CalcDefence.lua` 3136 to 3146).
        if guard_rate >= 100.0 {
            pools[i] += guard;
        } else if guard_rate > 0.0 {
            let share = guard_rate / 100.0;
            let protected = guard / share * (1.0 - share);
            pools[i] = (pools[i] - protected).max(0.0) + pools[i].min(protected) / (1.0 - share);
        }
        // The ally pools undone after the guard, in reverse order (3147 to
        // 3160): Frost Shield (P6-11ho), then the golem.
        if frost > 0.0 {
            if frost_rate >= 100.0 {
                pools[i] += frost;
            } else {
                let share = frost_rate / 100.0;
                let protected = frost / share * (1.0 - share);
                pools[i] =
                    (pools[i] - protected).max(0.0) + pools[i].min(protected) / (1.0 - share);
            }
        }
        if golem > 0.0 {
            if golem_rate >= 100.0 {
                pools[i] += golem;
            } else {
                let share = golem_rate / 100.0;
                let protected = golem / share * (1.0 - share);
                pools[i] =
                    (pools[i] - protected).max(0.0) + pools[i].min(protected) / (1.0 - share);
            }
        }
    }
    // The full pools the smoothing passes take a hit from (PoB's
    // `reducePoolsByDamage(nil, ...)`: the outputs' pools).
    let full = super::ehp::Character {
        life: recoverable,
        max_life: life,
        energy_shield: es,
        mana,
        mom,
        guard_rate,
        guard,
        recoup,
        eb,
        all_bypass,
        chaos_not_bypass,
        golem_rate,
        golem,
        prevented,
        below_half,
        elemental_aegis,
        missing_life: 0.0,
        ward,
        frost_rate,
        frost,
    };
    let mut results = [None; 5];
    for (i, ty) in TYPES.into_iter().enumerate() {
        let Some(part) = &parts[i] else { continue };
        let mut reasons = part.reasons.clone();
        reasons.extend(&pool_reasons);
        let mut part_min = f64::INFINITY;
        let mut smoothing = false;
        for (c, converted) in parts.iter().enumerate() {
            let Some(conv) = converted else { continue };
            let percent = shares[i][c];
            if !(percent > 0.0 || conv.flat != 0.0) {
                continue;
            }
            reasons.extend(&conv.reasons);
            let multi = percent / 100.0;
            let pool = pools[c];
            let taken_multi = conv.after;
            let hit = if multi <= 0.0 {
                if conv.flat.max(0.0) * taken_multi >= pool {
                    0.0
                } else {
                    f64::INFINITY
                }
            } else if conv.effective_armour == 0.0 && percent == 100.0 {
                let dr_multi = conv.res_mult * (1.0 - conv.damage_reduction / 100.0);
                (pool / multi / dr_multi - conv.flat).max(0.0) / taken_multi
            } else {
                let rx = conv.res_mult * multi;
                let ow = conv.overwhelm / 100.0;
                let armour = conv.effective_armour;
                let a = 5.0 * (1.0 - conv.flat_dr + ow) * taken_multi * rx * rx;
                let b = ((ow - conv.flat_dr) * armour * taken_multi
                    - 5.0 * (pool - conv.flat * taken_multi))
                    * rx;
                let cc = -armour * (pool - conv.flat * taken_multi);
                let raw = if a == 0.0 {
                    f64::INFINITY
                } else {
                    (crate::math::sqrt((b * b - 4.0 * a * cc).max(0.0)) - b) / (2.0 * a)
                };
                let no_dr = pool / multi / conv.res_mult / taken_multi
                    * (1.0 - conv.flat * taken_multi / pool);
                let max_dr = no_dr / (1.0 - (max - conv.overwhelm) / 100.0);
                smoothing |= percent != 100.0;
                crate::math::floor(raw.min(max_dr).max(no_dr))
            };
            part_min = part_min.min(hit);
        }
        if !part_min.is_finite() {
            continue;
        }
        let incoming = if smoothing {
            smoothed(part_min, i, parts, shares, max, &pools, &full)
        } else {
            part_min
        };
        let max_hit = crate::math::round_half_up(incoming / enemy_damage_mult);
        results[i] = Some(max_hit);
        let node = phases::constant(calc, "maximum-hit", max_hit)?;
        let result = phases::total(calc, &[node], Term::Result)?;
        calc.set_derived(
            fields[i],
            phases::query(result, reasons),
            &[
                Field::Life,
                Field::LifeUnreserved,
                Field::EnergyShield,
                Field::Poe1(Poe1Field::TakenHitMult(ty)),
            ],
        );
    }
    // The second smallest, in PoB's order.
    if results.iter().all(Option::is_some) {
        let mut minimum = f64::INFINITY;
        let mut second_min = f64::INFINITY;
        for v in results.into_iter().flatten() {
            if v < minimum {
                second_min = minimum;
                minimum = v;
            } else if v < second_min {
                second_min = v;
            }
        }
        let mut reasons = Reasons::new();
        for f in fields {
            if let Some(r) = calc.field(f)
                && let crate::state::FieldState::Partial(p) = &r.state
            {
                reasons.partial.extend(p.iter().cloned());
            }
        }
        let node = phases::constant(calc, "second-minimal-maximum-hit", second_min)?;
        let result = phases::total(calc, &[node], Term::Result)?;
        calc.set_derived(second, phases::query(result, reasons), &fields);
    }
    // The effective health pool (P6-10b part 14).
    if parts.iter().all(Option::is_some) {
        let mut reasons = pool_reasons.clone();
        reasons.extend(&phases::marker_reasons(
            calc,
            |q| match q {
                Quantity::Poe1(Poe1Quantity::EhpReason(stat)) => Some(stat),
                _ => None,
            },
            |q| {
                matches!(
                    q,
                    Quantity::Poe1(Poe1Quantity::AvoidProjectiles | Poe1Quantity::AvoidDamage(_))
                )
            },
        ));
        let mut taken_hit = [0.0; 5];
        for (i, p) in parts.iter().enumerate() {
            if let Some(p) = p {
                reasons.extend(&p.reasons);
                taken_hit[i] = p.taken_hit;
            }
        }
        let field = |calc: &Calc<'_>, f: Field| calc.field(f).and_then(|r| r.value).unwrap_or(0.0);
        let cx = calc.context(Flags::NONE);
        let suppression_effect = sum(
            calc,
            Poe1Quantity::SpellSuppressionEffect,
            Op::Base,
            &cx,
            &mut reasons,
        )?;
        let avoid_projectiles = sum(
            calc,
            Poe1Quantity::AvoidProjectiles,
            Op::Base,
            &cx,
            &mut reasons,
        )?
        .min(AVOID_CHANCE_CAP);
        // Each type's own avoidance (`CalcDefence.lua` 1604 to 1610; full
        // coverage F4, batch 14), queried only when the store has it.
        let mut avoid_types = [0.0; 5];
        for (i, ty) in TYPES.into_iter().enumerate() {
            let q = Poe1Quantity::AvoidDamage(ty);
            if phases::has(calc, Quantity::Poe1(q)) {
                avoid_types[i] = sum(calc, q, Op::Base, &cx, &mut reasons)?.min(AVOID_CHANCE_CAP);
            }
        }
        // `BlockEffect = 100 - BlockEffect BASE` (`CalcDefence.lua` 768).
        let block_effect =
            100.0 - sum(calc, Poe1Quantity::BlockEffect, Op::Base, &cx, &mut reasons)?;
        // The gains on block (P6-11ak; `CalcDefence.lua` 1525 to 1532): a
        // flat sum, and each percent mod `ceil(stat x percent / 100)`
        // (PoB's `PercentStat`).
        let armour = value(calc, Field::Armour).unwrap_or(0.0);
        let gain = |calc: &mut Calc<'_>, g: BlockGain, of: f64, reasons: &mut Reasons| {
            let q = Quantity::Poe1(Poe1Quantity::BlockGain(g));
            let mut total = 0.0;
            for e in calc.store().effects() {
                if e.quantity != q || e.op != Op::Base {
                    continue;
                }
                match e.conditions.applies(&cx) {
                    crate::condition::Applies::Yes => {
                        total += if of > 0.0 {
                            crate::math::ceil(e.value * of / 100.0)
                        } else {
                            e.value
                        };
                    }
                    crate::condition::Applies::No => {}
                    crate::condition::Applies::Unknown(keys) => {
                        for condition in keys {
                            reasons
                                .partial
                                .insert(UnsupportedReason::UnmodelledCondition {
                                    condition,
                                    quantity: q,
                                    source: e.source.clone(),
                                });
                        }
                    }
                }
            }
            total
        };
        let life_on_block = gain(calc, BlockGain::Life, 0.0, &mut reasons)
            + gain(calc, BlockGain::LifePercent, life, &mut reasons);
        let energy_shield_on_block = gain(
            calc,
            BlockGain::EnergyShieldPercentOfArmour,
            armour,
            &mut reasons,
        );
        let energy_shield = value(calc, Field::EnergyShield).unwrap_or(0.0);
        let energy_shield_on_spell_block =
            gain(calc, BlockGain::EnergyShieldSpell, 0.0, &mut reasons)
                + gain(
                    calc,
                    BlockGain::EnergyShieldSpellPercent,
                    energy_shield,
                    &mut reasons,
                );
        let spell_dodge = spell_dodge(calc, &cx, &mut reasons)?;
        let mitigation = super::ehp::Mitigation {
            category,
            life_on_block,
            energy_shield_on_block,
            energy_shield_on_spell_block,
            // Lucky block (P6-11gt): each chance rolled twice.
            block: {
                let chance = field(calc, Field::BlockChance);
                lucky(calc, chance, Poe1Quantity::BlockLucky, &cx, &mut reasons)?
            },
            spell_block: {
                let chance = field(calc, Field::Poe1(Poe1Field::SpellBlockChance));
                lucky(calc, chance, Poe1Quantity::BlockLucky, &cx, &mut reasons)?
            },
            block_effect,
            suppression: {
                let chance = field(calc, Field::Poe1(Poe1Field::SpellSuppressionChance));
                effective_suppression(calc, chance, &cx, &mut reasons)?
            },
            suppression_effect,
            melee_evade: field(calc, Field::Poe1(Poe1Field::MeleeEvadeChance)),
            projectile_evade: field(calc, Field::Poe1(Poe1Field::ProjectileEvadeChance)),
            avoid_projectiles,
            avoid_types,
            avoid_cap: AVOID_CHANCE_CAP,
            attack_dodge: 0.0,
            spell_dodge,
            // Elusive's chance (the agent list; `CalcDefence.lua` 1546).
            avoid_all: sum(
                calc,
                Poe1Quantity::AvoidAllDamageFromHits,
                Op::Base,
                &cx,
                &mut reasons,
            )?
            .min(AVOID_CHANCE_CAP),
        };
        let character = super::ehp::Character {
            life: recoverable,
            max_life: life,
            energy_shield: es,
            mana,
            mom,
            guard_rate,
            guard,
            recoup,
            eb,
            all_bypass,
            chaos_not_bypass,
            golem_rate,
            golem,
            prevented,
            below_half,
            elemental_aegis,
            ward: phases::ward(calc, &mut reasons)?,
            frost_rate: frost_shield(calc, &cx, &mut reasons)?.0,
            frost: frost_shield(calc, &cx, &mut reasons)?.1,
            missing_life: sum(
                calc,
                Poe1Quantity::MissingLifeBeforeHit,
                Op::Base,
                &cx,
                &mut reasons,
            )?,
        };
        super::ehp::estimate(
            calc,
            &taken_hit,
            damage_in,
            &character,
            &mitigation,
            &reasons,
        )?;
    }
    Ok(())
}

/// PoB's `data.misc.maxHitSmoothingPasses` (`Data.lua` 289).
const SMOOTHING_PASSES: u32 = 8;

/// PoB's `calcs.takenHitFromDamage(raw, type, actor)` (`CalcDefence.lua`
/// 149 to 175; open items S7): the damage each type takes of a raw hit of
/// type `from`, after its conversion share, resistance, armour (PoB's
/// unrounded `armourReductionF`), the base reduction, overwhelm, the flat
/// damage taken, and the multiplier after reduction:
/// `round(max(converted x mitigation + flat, 0) x after)`. A type is in the
/// result when its share or its flat damage is not 0, and then when its
/// damage is above 0 or its share is. Vaal Arctic Armour's mitigation is
/// not modelled here, as in the rest of maximum hit.
fn taken_hit_from_damage(
    raw: f64,
    from: usize,
    parts: &[Option<TypeHit>; 5],
    shares: &[[f64; 5]; 5],
    max: f64,
) -> [Option<f64>; 5] {
    let mut damages = [None; 5];
    for (c, part) in parts.iter().enumerate() {
        let Some(conv) = part else { continue };
        let percent = shares[from][c];
        if !(percent > 0.0 || conv.flat != 0.0) {
            continue;
        }
        let converted = raw * percent / 100.0;
        let armour_dr = {
            let after_res = converted * conv.res_mult;
            if conv.effective_armour == 0.0 && after_res == 0.0 {
                0.0
            } else {
                conv.effective_armour / (conv.effective_armour + after_res * 5.0) * 100.0
            }
        };
        let total_dr = max.min(armour_dr + conv.flat_dr * 100.0);
        let dr_multi = 1.0 - (max.min(total_dr - conv.overwhelm)).max(0.0) / 100.0;
        let reduced = crate::math::round_half_up(
            (converted * conv.res_mult * dr_multi + conv.flat).max(0.0) * conv.after,
        );
        if reduced > 0.0 || percent > 0.0 {
            damages[c] = Some(reduced);
        }
    }
    damages
}

/// PoB's smoothing passes for a hit that is partly taken as another type
/// (`CalcDefence.lua` 3229 to 3258; open items S7): from the smallest of
/// the parts' maximum hits, up to 8 passes each take the hit from full
/// pools ([`taken_hit_from_damage`], [`super::ehp::overkill_from_full`])
/// and move the incoming damage by the overkill left over the pool left,
/// until it is within 1. Returns the incoming damage before the enemy's
/// damage multiplier.
fn smoothed(
    start: f64,
    from: usize,
    parts: &[Option<TypeHit>; 5],
    shares: &[[f64; 5]; 5],
    max: f64,
    pools: &[f64; 5],
    full: &super::ehp::Character,
) -> f64 {
    let mut incoming = start;
    let mut previous: Option<f64> = None;
    for n in 1..=SMOOTHING_PASSES {
        let damages = taken_hit_from_damage(incoming, from, parts, shares, max);
        let (overkill, remaining) = super::ehp::overkill_from_full(&damages, full);
        let pass_overkill = overkill - remaining;
        // PoB iterates the damage table after `reducePoolsByDamage` has
        // dropped its parts of 0 or less.
        let mut ratio = 0.0_f64;
        for (c, d) in damages.iter().enumerate() {
            if d.is_some_and(|v| v > 0.0) && pools[c] > 0.0 {
                ratio = ratio.max((pass_overkill + pools[c]) / pools[c]);
            }
        }
        if ratio <= 0.0 {
            ratio = 1.0;
        }
        let step_size = match previous {
            Some(p) if n > 1 && p != 0.0 && !p.is_nan() => ((pass_overkill - p) / p).abs().min(2.0),
            _ => 1.0,
        };
        let step_adjust = if step_size > 1.0 {
            -pass_overkill / step_size
        } else if n > 1 {
            -pass_overkill * step_size
        } else {
            0.0
        };
        previous = Some(pass_overkill);
        incoming = (incoming + step_adjust) / crate::math::sqrt(ratio);
        if pass_overkill < 1.0 && pass_overkill > -1.0 {
            break;
        }
    }
    incoming
}

/// The fortification stacks (`CalcPerform.lua` 632 to 653), `None` when
/// not fortified: while `Fortified` is settled true (the config's
/// `buffFortification` or a stat that sets it), `min(the
/// config's overrideFortification or the maximum, the maximum)`, the
/// maximum `base_max_fortification` (20 without it) plus
/// `MaximumFortification` BASE. Read by the enemy's hit and, per stack,
/// by regeneration (P6-11bu).
///
/// # Errors
/// A graph error.
pub(super) fn fortification_stacks(
    calc: &mut Calc<'_>,
    cx: &QueryContext,
    reasons: &mut Reasons,
) -> Result<Option<f64>, CalcError> {
    let set = super::collect::active_config(calc.input().build);
    // The settled `Fortified`: the config's check or a stat that sets it
    // (full coverage F4, batch 11).
    if cx.states.get(&crate::condition::ConditionKey::new(
        super::conditions::FORTIFIED,
    )) != Some(&true)
    {
        return Ok(None);
    }
    #[expect(clippy::cast_precision_loss, reason = "a small integer")]
    let base = calc
        .input()
        .data
        .character_constant("base_max_fortification")
        .map_or(20.0, |v| v as f64);
    let max = base
        + sum(
            calc,
            Poe1Quantity::MaximumFortification,
            Op::Base,
            cx,
            reasons,
        )?;
    let over = match set
        .and_then(|s| super::config::last_input(s, "overrideFortification", ConfigInputKind::Input))
    {
        Some(ConfigValue::Number(n)) => Some(n.value().0),
        _ => None,
    };
    Ok(Some(over.unwrap_or(max).min(max)))
}

/// PoB's `calcMoMEBPool` (`CalcDefence.lua` 2309 to 2321): the life pool
/// with the mana mind over matter can take (`floor(min(mana, life / (1 -
/// share) - life))`), and with Eldritch Battery (`es`, the shield of a type
/// that does not bypass it; P6-11ap) the shield that protects that mana
/// first, `floor(min(es, max, (life + mana) / (1 - share) - (life +
/// mana)))`, the mana used then what the shield leaves of the maximum.
fn mom_hit_pool(life_pool: f64, share: f64, mana: f64, es: Option<f64>) -> f64 {
    let max_pool = if share < 1.0 {
        life_pool / (1.0 - share) - life_pool
    } else {
        f64::INFINITY
    };
    let usable = crate::math::floor(mana.min(max_pool));
    let shield = es.map_or(0.0, |es| {
        let with_mana = life_pool + usable;
        crate::math::floor(es.min(max_pool).min(with_mana / (1.0 - share) - with_mana))
    });
    let used = crate::math::floor((max_pool - shield).min(usable));
    life_pool + used + shield
}

/// What a type's total pool reads ([`total_pools`]).
struct TotalPools {
    /// `LifeRecoverable`.
    recoverable: f64,
    /// `ManaUnreserved`, at least 0.
    mana: f64,
    /// `EnergyShieldRecoveryCap`.
    es: f64,
    /// Each type's mind over matter share, a fraction.
    mom: [f64; 5],
    /// Eldritch Battery (`EnergyShieldProtectsMana`).
    eb: bool,
    /// Every type bypasses energy shield (`UnblockedDamageDoesBypassES`).
    all_bypass: bool,
    /// Chaos does not bypass energy shield (`ChaosNotBypassEnergyShield`).
    chaos_not_bypass: bool,
}

/// Each type's total pool and its effective health pool against damage
/// over time (open items S7): PoB's `<Type>TotalPool` (`CalcDefence.lua`
/// 2307 to 2377, 2535 to 2553) and `<Type>DotEHP` (3327 to 3337).
///
/// - `<Type>ManaEffectiveLife`: `calcMoMEBPool` on `LifeRecoverable` with
///   the type's mind over matter share and bypass (the same as the hit
///   pool's [`mom_hit_pool`], on recoverable life);
/// - `<Type>TotalPool`: that, plus `EnergyShieldRecoveryCap` unless the type
///   bypasses energy shield (chaos, or every type with Emperor's
///   Vigilance) or Eldritch Battery puts the shield in the mind over matter
///   pool; a bypass between 0 and 100 has no modelled source;
/// - `<Type>DotEHP = <Type>TotalPool / <Type>TakenDotMult`.
fn total_pools(calc: &mut Calc<'_>, p: TotalPools, reasons: &Reasons) -> Result<(), CalcError> {
    for (i, ty) in TYPES.into_iter().enumerate() {
        let bypasses = super::ehp::bypasses(ty, p.all_bypass, p.chaos_not_bypass);
        let with_mana = mom_hit_pool(
            p.recoverable,
            p.mom[i],
            p.mana,
            (p.eb && !bypasses).then_some(p.es),
        );
        let total = if !bypasses && !p.eb {
            with_mana + p.es
        } else {
            with_mana
        };
        let field = Field::Poe1(Poe1Field::TotalPool(ty));
        let node = phases::constant(calc, "total-pool", total)?;
        let result = phases::total(calc, &[node], Term::Result)?;
        calc.set_derived(
            field,
            phases::query(result, reasons.clone()),
            &[
                Field::LifeUnreserved,
                Field::ManaUnreserved,
                Field::EnergyShield,
            ],
        );
        let dot_mult = Field::Poe1(Poe1Field::TakenDotMult(ty));
        let Some(mult) = calc.field(dot_mult).and_then(|r| r.value) else {
            continue;
        };
        if mult == 0.0 {
            continue;
        }
        let node = phases::constant(calc, "dot-ehp", total / mult)?;
        let result = phases::total(calc, &[node], Term::Result)?;
        calc.set_derived(
            Field::Poe1(Poe1Field::DotEhp(ty)),
            phases::query(result, reasons.clone()),
            &[field, dot_mult],
        );
    }
    Ok(())
}

/// PoB's `data.misc.AvoidChanceCap`.
const AVOID_CHANCE_CAP: f64 = 75.0;

/// PoB's name of a damage type (`dmgTypeList`).
const fn pob_type(ty: DamageType) -> &'static str {
    match ty {
        DamageType::Physical => "Physical",
        DamageType::Fire => "Fire",
        DamageType::Cold => "Cold",
        DamageType::Lightning => "Lightning",
        DamageType::Chaos => "Chaos",
    }
}

/// The names a type's damage taken as reads: the type's, and the
/// elemental types' for fire, cold, and lightning.
pub(super) fn taken_as_sources(from: DamageType) -> Vec<TakenOf> {
    let mut of = vec![TakenOf::Type(from)];
    if matches!(
        from,
        DamageType::Fire | DamageType::Cold | DamageType::Lightning
    ) {
        of.push(TakenOf::Elemental);
    }
    of
}

/// PoB's `calcs.armourReduction(armour, raw)`: `round(armour / (armour +
/// raw x 5) x 100)`, 0 for both 0.
fn armour_reduction(armour: f64, raw: f64) -> f64 {
    if armour == 0.0 && raw == 0.0 {
        return 0.0;
    }
    crate::math::round_half_up(armour / (armour + raw * 5.0) * 100.0)
}

/// Whether the estimate reads `quantity` (its unsettled values).
const fn is_read(quantity: Quantity) -> bool {
    matches!(
        quantity,
        Quantity::Poe1(
            Poe1Quantity::EnemyCritChance
                | Poe1Quantity::EnemyNeverCrit
                | Poe1Quantity::CritExtraDamageReduction
                | Poe1Quantity::EnemyDamage
                | Poe1Quantity::DamageTakenAs(..)
                | Poe1Quantity::ArmourAppliesTo(_)
                | Poe1Quantity::SpellSuppressionEffect
                | Poe1Quantity::SelfDamageTaken(..)
                | Poe1Quantity::EnemyHitReason(_)
                | Poe1Quantity::MaximumFortification
                | Poe1Quantity::LowLifePercentage
                | Poe1Quantity::GuardAbsorbRate
                | Poe1Quantity::GuardAbsorbLimit
                | Poe1Quantity::GuardAbsorbPerArmour
                | Poe1Quantity::GuardAbsorbMax
                | Poe1Quantity::BlockGain(_)
                | Poe1Quantity::SuppressionLucky
                | Poe1Quantity::BlockLucky
                | Poe1Quantity::ArmourEsRecoveryCap
                | Poe1Quantity::EsProtectsMana
                | Poe1Quantity::SuppressionToSpellDodge
                | Poe1Quantity::TakenFromStoneGolem
                | Poe1Quantity::PseudoRecoup
                | Poe1Quantity::ManaRecoup
                | Poe1Quantity::LifeRecoup
        )
    )
}

/// The `op` sum of `quantity` in `cx`, its reasons into `reasons`.
fn sum(
    calc: &mut Calc<'_>,
    quantity: Poe1Quantity,
    op: Op,
    cx: &crate::condition::QueryContext,
    reasons: &mut Reasons,
) -> Result<f64, CalcError> {
    let (store, graph) = calc.parts();
    let q = store.sum(
        graph,
        Quantity::Poe1(quantity),
        op,
        cx,
        Term::Step("estimate-sum"),
    )?;
    reasons.extend(&q.reasons);
    Ok(q.value)
}

/// PoB's `EffectiveSpellSuppressionChance` (`CalcDefence.lua` 1131 to
/// 1157; P6-11al): lucky, `(1 - (1 - chance)^2) x 100`. Unlucky, extreme
/// luck, and Unexciting are unmapped stats, so reasons.
/// Acrobatics' maximum chance to dodge spell hits (PoB's
/// `SpellDodgeChanceMax` OVERRIDE 75 from the keystone, `ModCache.lua`
/// 9946).
const ACROBATICS_SPELL_DODGE_MAX: f64 = 75.0;

/// PoB's `EffectiveSpellDodgeChance` (P6-11el; `CalcDefence.lua` 1124,
/// 1164 to 1172): with Acrobatics, half the spell suppression chance's
/// `BASE` sum (before the keystone's override), at most 75%; 0 without
/// it. The only other source of spell dodge in the game is gone, and
/// PoB's enemy `CannotBeDodged` comes from a boss skill preset, already a
/// reason of the estimate ([`UNMODELLED`]).
fn spell_dodge(
    calc: &mut Calc<'_>,
    cx: &crate::condition::QueryContext,
    reasons: &mut Reasons,
) -> Result<f64, CalcError> {
    let q = Quantity::Poe1(Poe1Quantity::SuppressionToSpellDodge);
    if !phases::has(calc, q) {
        return Ok(0.0);
    }
    let (store, graph) = calc.parts();
    let flag = store.flag(graph, q, cx)?;
    reasons.extend(&flag.reasons);
    if flag.value == 0.0 {
        return Ok(0.0);
    }
    let suppression = store.sum(
        graph,
        Quantity::Poe1(Poe1Quantity::SpellSuppressionChance),
        Op::Base,
        cx,
        Term::Step("suppression-base"),
    )?;
    reasons.extend(&suppression.reasons);
    Ok((suppression.value / 2.0).clamp(0.0, ACROBATICS_SPELL_DODGE_MAX))
}

fn effective_suppression(
    calc: &mut Calc<'_>,
    chance: f64,
    cx: &crate::condition::QueryContext,
    reasons: &mut Reasons,
) -> Result<f64, CalcError> {
    lucky(calc, chance, Poe1Quantity::SuppressionLucky, cx, reasons)
}

/// `chance` (a percent) rolled twice when the `flag` is on (PoB's
/// `IsLucky`: `1 - (1 - p)^2`), else as it is.
fn lucky(
    calc: &mut Calc<'_>,
    chance: f64,
    flag: Poe1Quantity,
    cx: &crate::condition::QueryContext,
    reasons: &mut Reasons,
) -> Result<f64, CalcError> {
    let (store, graph) = calc.parts();
    let lucky = store.flag(graph, Quantity::Poe1(flag), cx)?;
    reasons.extend(&lucky.reasons);
    if lucky.value == 0.0 {
        return Ok(chance);
    }
    let p = chance / 100.0;
    Ok((1.0 - (1.0 - p).powi(2)) * 100.0)
}

/// The `INC` sum and more product of the damage taken names. Each name's
/// more product is rounded to two decimals (PoB's `MoreInternal`);
/// `hit_all` multiplies `DamageTakenWhenHit`'s before its rounding:
/// fortification's MORE is a mod of that name (`CalcPerform.lua` 648),
/// rounded with the others (P6-11x: 20 stacks and Sand Stance's -14 are
/// `round(0.8 x 0.86, 2) = 0.69`).
fn taken_modifiers(
    calc: &mut Calc<'_>,
    of: &[TakenOf],
    when: &[TakenWhen],
    hit_all: f64,
    cx: &crate::condition::QueryContext,
    reasons: &mut Reasons,
) -> Result<(f64, f64), CalcError> {
    let mut inc = 0.0;
    let mut more = 1.0;
    for w in when {
        for o in of {
            let q = Quantity::Poe1(Poe1Quantity::SelfDamageTaken(*w, *o));
            let (store, graph) = calc.parts();
            let i = store.sum(graph, q, Op::Increased, cx, Term::Step("taken-increased"))?;
            reasons.extend(&i.reasons);
            inc += i.value;
            if (*w, *o) == (TakenWhen::Hit, TakenOf::All) && hit_all != 1.0 {
                let m = store.more(graph, q, cx)?;
                reasons.extend(&m.reasons);
                more *= crate::math::round_half_up(m.value * hit_all * 100.0) / 100.0;
            } else {
                let m = store.more_rounded(graph, q, cx)?;
                reasons.extend(&m.reasons);
                more *= m.value;
            }
        }
    }
    Ok((inc, more))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PoB's `calcs.armourReduction`: 1,000 armour against a 200 hit is
    /// 1000 / (1000 + 1000) = 50%.
    #[test]
    fn the_armour_reduction_should_be_pobs() {
        assert_eq!(armour_reduction(1000.0, 200.0), 50.0);
        assert_eq!(armour_reduction(0.0, 0.0), 0.0);
        assert_eq!(armour_reduction(0.0, 100.0), 0.0);
    }
}
