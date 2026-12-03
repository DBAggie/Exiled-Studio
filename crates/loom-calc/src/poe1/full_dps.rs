//! The build's full damage per second (Phase 6 P6-12, part 2): PoB
//! v2.67.2's `FullDPS` (`Modules/Calcs.lua` 176 to 386, `calcFullDPS`).
//!
//! What PoB does: for each active skill of a group marked "Include in Full
//! DPS" (`includeInFullDPS`), the skill is computed as the main skill and
//! its count read (`getActiveSkillCount`, 150 to 174: the group's
//! `groupCount`, else the gem's `count`, 1 by default; a Vaal gem's first
//! and second effects only when its `enableGlobal1` and `enableGlobal2`
//! are on, [`super::skill::vaal_full_dps_enabled`]). Then:
//! - `TotalDPS` (the hit's DPS) times the count, when above 0; for a skill
//!   with a minion, the minion's `TotalDPS` times the count too;
//! - the largest ignite, burning ground (P6-11ga), and bleeding of all
//!   the skills;
//! - poison (`TotalPoisonDPS`) and impale, each times the count, summed;
//! - damage over time (`TotalDot`) summed, times the count only for a skill
//!   whose damage over time stacks (`DotCanStack`);
//! - `TotalDotDPS = min(bleed + ignite + burning ground + poison (itself
//!   at most the cap) + damage over time, DotDpsCap)`; `FullDPS = hits + impale + TotalDotDPS`,
//!   times the largest cull multiplier.
//!
//! The engine computes each such skill with [`crate::calculate`] on a copy
//! of the build with that skill as the main one
//! ([`super::skill::with_main_skill`]), marked
//! [`crate::input::CalcOptions::nested`] so it computes no full DPS of its
//! own. Each field it reads carries its reasons; a skill's hit not computed
//! is a reason (`full-dps-skill`), counted as nothing. Not modelled, each a
//! reason: a skill's mirage (PoB adds the mirage's own output), damage over
//! time of a skill with a count above 1 (`DotCanStack` is not known), a
//! skill's stacking damage over time (its DoT field's `stacking-dot`,
//! carried; the agent list, 2026-11-27),
//! a skill's own burning ground and caustic ground, corrupting blood, and
//! decay.
//!
//! The skills PoB counts once by a config check (full coverage F3, batch
//! 19; `Calcs.lua` 213 to 219, [`COUNTED_ONCE`]): for Absolution,
//! Dominating Blow, and Holy Strike with their check on, PoB adds the
//! minion's parts times the count and then sets the count to 1, so the
//! skill's own hit, impale, poison, and damage over time count once.

use super::Poe1Field;
use super::combined::DOT_DPS_CAP;
use super::phases;
use crate::engine::Calc;
use crate::error::CalcError;
use crate::graph::Term;
use crate::result::{Field, MinionField};
use crate::source::Source;
use crate::state::{Reasons, UnsupportedReason};

/// The config checks that count a skill's own damage once in the full DPS
/// (`ConfigOptions.lua` 776 to 784), with the skills PoB matches by name
/// (`grantedEffect.name:match`) that have a minion (PoB checks inside its
/// minion block; Vaal Absolution has none).
pub const COUNTED_ONCE: &[(&str, &[&str])] = &[
    (
        "absolutionSkillDamageCountedOnce",
        &["Absolution", "AbsolutionAltX"],
    ),
    (
        "dominatingBlowSkillDamageCountedOnce",
        &["DominatingBlow", "DominatingBlowAltX"],
    ),
    ("holyStrikeSkillDamageCountedOnce", &["HolyStrike"]),
];

/// Whether `input` is one of [`COUNTED_ONCE`]'s checks.
#[must_use]
pub fn is_counted_once_input(input: &str) -> bool {
    COUNTED_ONCE.iter().any(|(i, _)| *i == input)
}

/// Whether the skill `id`'s own damage counts once ([`COUNTED_ONCE`]):
/// `Err` with the input when its check has another type than a boolean.
fn counted_once(input: &crate::input::CalcInput<'_>, id: &str) -> Result<bool, &'static str> {
    let Some(&(check, _)) = COUNTED_ONCE.iter().find(|(_, ids)| ids.contains(&id)) else {
        return Ok(false);
    };
    let set = super::collect::active_config(input.build);
    match set.and_then(|s| super::config::last_input(s, check, loom_domain::ConfigInputKind::Input))
    {
        None | Some(loom_domain::ConfigValue::Boolean(false)) => Ok(false),
        Some(loom_domain::ConfigValue::Boolean(true)) => Ok(true),
        Some(_) => Err(check),
    }
}

/// One included skill's parts.
#[derive(Default)]
struct Parts {
    hits: f64,
    impale: f64,
    poison: f64,
    dot: f64,
    ignite: f64,
    ground: f64,
    bleed: f64,
    cull: f64,
}

/// The phase (module docs).
///
/// # Errors
/// A graph error.
pub fn phase(calc: &mut Calc<'_>) -> Result<(), CalcError> {
    let input = *calc.input();
    if input.options.nested {
        return Ok(());
    }
    let levels = super::gem_levels::GemLevels::from_effects(calc.store().effects());
    let Ok(groups) = super::skill::active_groups(input.build) else {
        return Ok(());
    };
    let mut reasons = Reasons::new();
    let mut parts = Parts {
        cull: 1.0,
        ..Parts::default()
    };
    for (g, a, skill) in super::skill::active_skills(input.build, input.data, &levels) {
        let Some(group) = groups.get(g - 1) else {
            continue;
        };
        if super::skill::attribute(&group.attributes, "includeInFullDPS") != Some("true") {
            continue;
        }
        let source = Source::Gem {
            group: g - 1,
            gem: skill.active_gem.gem,
        };
        let unmodelled = |what| UnsupportedReason::UnmodelledSkill {
            source: source.clone(),
            what,
        };
        // A Vaal gem's two effects: PoB counts each by the gem's
        // `enableGlobal1` and `enableGlobal2` (`getActiveSkillCount`, 159
        // to 164; open items, S1). A Vaal skill whose gem the engine cannot
        // read that way keeps the reason.
        //
        // A Vaal skill that summons minions counts its own minion, the
        // build's choice, as the main calculation does (agent list). PoB's
        // two effects of one gem share its saved instance, and each writes
        // the minion it picked there (`CalcActiveSkill.lua` 689 to 691): the
        // second effect's (Summon Skeletons of Mages' caster) is the first's
        // in every later environment when its list has it, so PoB's full DPS
        // of Vaal Summon Skeletons of Mages counts the caster (417), its main
        // output the melee skeleton (115). A `pob-bug` (DIV-0783,
        // `minion-vaal-summon-skeletons-witch.xml`; instrumented run in
        // `docs/phase-6/minions.md`, "Vaal Summon Skeletons' full DPS").
        let gem = group.gems.typed().nth(skill.active_gem.gem);
        match gem.and_then(|gem| {
            super::skill::vaal_full_dps_enabled(gem, &skill.active_gem.effect.id, input.data)
        }) {
            Some(false) => continue,
            Some(true) => {}
            None if !skill.types.contains("Vaal") => {}
            _ => {
                reasons.partial.insert(unmodelled("full-dps-vaal"));
            }
        }
        let count = count(group, &skill);
        // The skill's own count ([`COUNTED_ONCE`]).
        let own = match counted_once(&input, &skill.active_gem.effect.id) {
            Ok(true) => 1.0,
            Ok(false) => count,
            Err(check) => {
                reasons.partial.insert(UnsupportedReason::UnmodelledConfig {
                    input: check.to_owned(),
                });
                count
            }
        };
        let b = super::skill::with_main_skill(input.build, g, a);
        let mut options = input.options.clone();
        options.nested = true;
        let sub = crate::input::CalcInput {
            build: &b,
            data: input.data,
            options: &options,
        };
        let Ok(result) = crate::calculate(&sub) else {
            reasons.partial.insert(unmodelled("full-dps-skill"));
            continue;
        };
        // A field's value with its reasons; 0 when absent or not computed.
        let read = |f: Field, reasons: &mut Reasons| -> f64 {
            match result.fields.get(&f) {
                Some(r) if super::triggers::carry(&r.state, reasons) => r.value.unwrap_or(0.0),
                _ => 0.0,
            }
        };
        let hit_field = result.fields.get(&Field::HitDps);
        let hit_computed = hit_field.is_some_and(|r| r.value.is_some());
        if !hit_computed
            && skill
                .types
                .iter()
                .any(|t| ["Damage", "Attack", "Projectile"].contains(&t.as_str()))
        {
            reasons.partial.insert(unmodelled("full-dps-skill"));
        }
        let hit = read(Field::HitDps, &mut reasons).max(0.0);
        let impale = read(Field::Poe1(Poe1Field::ImpaleDps), &mut reasons);
        let poison = read(Field::PoisonDps, &mut reasons);
        // A DoT the engine does not compute but PoB adds (a stacking DoT,
        // the agent list, 2026-11-27): its reasons, the DoT counted as 0.
        if let Some(crate::state::FieldState::Unsupported(r)) =
            result.fields.get(&Field::DotDps).map(|f| &f.state)
            && *r != UnsupportedReason::NotComputed
        {
            reasons.partial.insert(r.clone());
        }
        let dot = read(Field::DotDps, &mut reasons);
        let ignite = read(Field::IgniteDps, &mut reasons);
        let ground = read(Field::Poe1(Poe1Field::BurningGroundDps), &mut reasons);
        let bleed = read(Field::BleedDps, &mut reasons);
        let combined = read(Field::Poe1(Poe1Field::CombinedDps), &mut reasons);
        // The minion's (a skill with a minion).
        let m_hit = read(Field::Minion(MinionField::HitDps), &mut reasons);
        let m_impale = read(Field::Minion(MinionField::ImpaleDps), &mut reasons);
        let m_poison = read(Field::Minion(MinionField::PoisonDps), &mut reasons);
        let m_ignite = read(Field::Minion(MinionField::IgniteDps), &mut reasons);
        let m_bleed = read(Field::Minion(MinionField::BleedDps), &mut reasons);
        if dot > 0.0 && own > 1.0 {
            reasons.partial.insert(unmodelled("full-dps-dot-stack"));
        }
        parts.hits += hit * own + m_hit * count;
        parts.impale += impale * own + m_impale * count;
        parts.poison += poison * own + m_poison * count;
        parts.dot += dot;
        parts.ignite = parts.ignite.max(ignite).max(m_ignite);
        parts.ground = parts.ground.max(ground);
        parts.bleed = parts.bleed.max(bleed).max(m_bleed);
        // The skill's cull multiplier, from its combined DPS over its parts
        // (its Culling Strike: 10/9). A skill that shows its average damage
        // (PoB's `showAverage`: its combined DPS is the average damage, open
        // items S3) has no rate in its combined DPS to compare: PoB's full
        // DPS still takes its `TotalDPS`.
        let shows_average = result
            .fields
            .get(&Field::AverageDamage)
            .and_then(|r| r.value)
            .is_some_and(|avg| avg > 0.0 && (combined - avg).abs() <= avg * 1e-12)
            && (combined - hit).abs() > combined * 1e-12;
        let base = hit + impale + (dot + poison + ignite + ground + bleed).min(DOT_DPS_CAP);
        if !shows_average && base > 0.0 && combined > base * (1.0 + 1e-12) {
            parts.cull = parts.cull.max(combined / base);
        }
    }
    let total_dot =
        (parts.bleed + parts.ignite + parts.ground + parts.poison.min(DOT_DPS_CAP) + parts.dot)
            .min(DOT_DPS_CAP);
    let mut value = parts.hits + parts.impale + total_dot;
    if parts.cull > 1.0 {
        value *= parts.cull;
    }
    let node = phases::constant(calc, "full-dps", value)?;
    let result = phases::total(calc, &[node], Term::Result)?;
    calc.set(
        Field::Poe1(Poe1Field::FullDps),
        phases::query(result, reasons),
    );
    Ok(())
}

/// PoB's `getActiveSkillCount` (`Calcs.lua` 150 to 174): the group's
/// `groupCount`, else the active gem's `count`, else 1.
fn count(group: &loom_domain::SocketGroup, skill: &super::skill::MainSkill<'_>) -> f64 {
    let number = |v: Option<&str>| v.and_then(|s| s.parse::<f64>().ok());
    number(super::skill::attribute(&group.attributes, "groupCount"))
        .or_else(|| {
            group
                .gems
                .typed()
                .nth(skill.active_gem.gem)
                .and_then(|g| number(super::skill::attribute(&g.attributes, "count")))
        })
        .unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PoB checks the counted-once flags inside its minion block
    /// (`Calcs.lua` 213 to 219): each listed skill is PoB's, with a minion.
    #[test]
    fn the_counted_once_skills_should_have_a_minion() {
        assert!(COUNTED_ONCE.windows(2).all(|w| w[0].0 < w[1].0));
        for (input, ids) in COUNTED_ONCE {
            assert!(is_counted_once_input(input));
            for id in *ids {
                let skill = super::super::pob_skill::skill(id);
                assert!(skill.is_some_and(|s| !s.minions.is_empty()), "{id}");
            }
        }
        // Vaal Absolution has no minion, so PoB never counts it once.
        assert!(
            super::super::pob_skill::skill("VaalAbsolution").is_some_and(|s| s.minions.is_empty())
        );
    }
}
