//! Chill and Freeze on you from the config (full coverage F3).
//!
//! **PoB v2.69.0** (`Modules/CalcPerform.lua` 884 to 932, `doActorMisc`):
//! - `conditionChilled` and `conditionOnChilledGround` set
//!   `Condition:Chilled`, which `CalcSetup.lua` (91) makes the `Chill`
//!   flag. The chill's value is `max(SelfChillOverride, ChillVal
//!   override)`: the config's `conditionChilledEffect` (`ChillVal`
//!   OVERRIDE under `Chilled`) is its only source, and without it PoB
//!   applies nothing (checked against PoB: action speed 1 with the check
//!   alone, 0.8 with an effect of 20). The effect is `min(max(floor(value
//!   x SelfChillEffect), 0), 30)`, 0 when chill is avoided outright or
//!   immune, and gives `ActionSpeed` INC `-effect`.
//! - Shock on you is not here. `conditionShocked` and
//!   `conditionOnShockedGround` set `Condition:Shocked`, but no modifier
//!   makes it the `Shock` flag that the shock's damage taken reads (only
//!   Summon Skitterbots' "Auras affect you as well as Enemies" does,
//!   `CalcPerform.lua` 1443), so PoB applies no shock to you from the
//!   config, whatever `conditionPlayerShockEffect` says (checked against
//!   PoB). The game would; until that is evidenced in game, the inputs stay
//!   reasons (`mapping::NO_EFFECT_DEPENDS_ON_INPUTS` guards
//!   `unaffected_by_shock_if_cast_conductivity_in_past_10_seconds`).
//! - `conditionFrozen` sets `Condition:Frozen`, the `Freeze` flag: action
//!   speed INC `-floor(70 x SelfChillEffect)`, whatever avoidance or
//!   immunity.
//! - `conditionBleeding` (1242; full coverage F3, batch 18) sets
//!   `Condition:Bleeding` in combat, which no calc module reads; only the
//!   "while (you are) Bleeding" tag does (`ModParser.lua` 1782, 1784).
//!   Every such stat is unmapped (a reason of its own) but "You are Chilled
//!   while you are Bleeding" (`chilled_while_bleeding`, PoB's
//!   `Condition:Chilled` while `Bleeding`), a `NoEffect` row: with it in
//!   the build the check is a reason ([`BLEEDING_DEPENDS_ON`]), otherwise
//!   it changes nothing.
//!
//! **The engine.** Each applies at PoB's base (`SelfChillEffect` 1, no
//! avoidance or immunity, chill's cap 30).
//! The stats that would change one of them, as PoB parses their lines, are
//! `NoEffect` rows: while the build has one ([`Ingest::has_no_effect_stat`]),
//! that ailment's inputs are reasons instead ([`CHILL_DEPENDS_ON`],
//! [`FREEZE_DEPENDS_ON`]). The stats PoB reads there
//! that the mapping does not know are reasons of their own. A value of
//! another type than PoB's is a reason.

use loom_domain::{ConfigInputKind, ConfigSet, ConfigValue};

use super::Poe1Quantity;
use crate::ingest::Ingest;
use crate::quantity::{Op, Quantity};
use crate::source::Source;
use crate::state::UnsupportedReason;
use crate::store::{Conditions, Effect};

/// "Are you Chilled?" (`ConfigOptions.lua` 1221).
pub const CHILLED_INPUT: &str = "conditionChilled";
/// "Are you on Chilled Ground?" (1201), which sets `Chilled` too.
pub const CHILLED_GROUND_INPUT: &str = "conditionOnChilledGround";
/// "Effect of Chill" (1224).
pub const CHILL_EFFECT_INPUT: &str = "conditionChilledEffect";
/// "Are you Frozen?" (1227).
pub const FROZEN_INPUT: &str = "conditionFrozen";
/// "Are you Bleeding?" (1242).
pub const BLEEDING_INPUT: &str = "conditionBleeding";

/// The `NoEffect` stats that a bleed on you would change (module docs).
pub const BLEEDING_DEPENDS_ON: &[&str] = &["chilled_while_bleeding"];

/// Chill's most effect (`data.nonDamagingAilment.Chill.max`).
pub const CHILL_MAX: f64 = 30.0;
/// Freeze's less action speed (`CalcPerform.lua` 929).
pub const FREEZE_ACTION_SPEED: f64 = 70.0;

/// The `NoEffect` stats that change a chill on you as PoB reads them
/// (`SelfChillEffect`, `AvoidChill`, `AvoidAilments`,
/// `AvoidElementalAilments`, `ChillImmune`, `ElementalAilmentImmune`,
/// `ShockAvoidAppliesToElementalAilments`,
/// `SpellSuppressionAppliesToAilmentAvoidance`,
/// `SelfChillEffectIsReversed`, and `Condition:Chilled` from bleeding),
/// sorted (a test).
pub const CHILL_DEPENDS_ON: &[&str] = &[
    "avoid_ailments_%_from_crit",
    "avoid_all_elemental_status_%",
    "base_avoid_chill_%",
    "base_cannot_be_chilled",
    "chill_effect_is_reversed",
    "chill_effectiveness_on_self_+%",
    "chilled_while_bleeding",
    "has_avoid_shock_as_avoid_all_elemental_ailments",
    "immune_to_elemental_ailments_while_on_consecrated_ground_at_devotion_threshold",
    "local_self_chill_effect_+%_during_flask_effect",
    "spell_suppression_chance_modifiers_apply_to_avoid_all_elemental_ailments_at_%_value",
];

/// The `NoEffect` stats that change a freeze on you: `SelfChillEffect`
/// (PoB's freeze reads it), and the immunities PoB's freeze ignores, which
/// the game would not (a reason rather than a divergence), sorted.
pub const FREEZE_DEPENDS_ON: &[&str] = &[
    "base_cannot_be_frozen",
    "chill_effectiveness_on_self_+%",
    "immune_to_elemental_ailments_while_on_consecrated_ground_at_devotion_threshold",
    "local_self_chill_effect_+%_during_flask_effect",
];

/// The inputs this module reads.
const INPUTS: [&str; 5] = [
    CHILLED_INPUT,
    CHILLED_GROUND_INPUT,
    CHILL_EFFECT_INPUT,
    FROZEN_INPUT,
    BLEEDING_INPUT,
];

/// Whether this module handles the config input `name` with `value`: a
/// check as a boolean, an effect as a number.
#[must_use]
pub fn handles(name: &str, value: &ConfigValue) -> bool {
    match name {
        CHILL_EFFECT_INPUT => matches!(value, ConfigValue::Number(_)),
        _ => INPUTS.contains(&name) && matches!(value, ConfigValue::Boolean(_)),
    }
}

/// One ailment's rule.
struct Ailment {
    checks: &'static [&'static str],
    effect_input: Option<&'static str>,
    depends_on: &'static [&'static str],
}

/// Chill and Freeze on you (module docs), into `ingest`.
pub fn ailments_on_you(set: Option<&ConfigSet>, ingest: &mut Ingest<'_>) {
    let chill = Ailment {
        checks: &[CHILLED_INPUT, CHILLED_GROUND_INPUT],
        effect_input: Some(CHILL_EFFECT_INPUT),
        depends_on: CHILL_DEPENDS_ON,
    };
    if let Some((value, source)) = settle(set, ingest, &chill) {
        let effect = (value.unwrap_or(0.0).floor()).clamp(0.0, CHILL_MAX);
        add(
            ingest,
            Quantity::Poe1(Poe1Quantity::ActionSpeed),
            -effect,
            source,
        );
    }
    let freeze = Ailment {
        checks: &[FROZEN_INPUT],
        effect_input: None,
        depends_on: FREEZE_DEPENDS_ON,
    };
    if let Some((_, source)) = settle(set, ingest, &freeze) {
        add(
            ingest,
            Quantity::Poe1(Poe1Quantity::ActionSpeed),
            -FREEZE_ACTION_SPEED,
            source,
        );
    }
    // A bleed on you gives nothing of its own: only a reason while the
    // build has a line it would change.
    let bleeding = Ailment {
        checks: &[BLEEDING_INPUT],
        effect_input: None,
        depends_on: BLEEDING_DEPENDS_ON,
    };
    let _ = settle(set, ingest, &bleeding);
}

/// Whether the ailment applies, with its effect input's value (`None`
/// when unset) and the source: `None` when it does not apply, or when an
/// input or a stat makes it a reason (recorded).
fn settle(
    set: Option<&ConfigSet>,
    ingest: &mut Ingest<'_>,
    ailment: &Ailment,
) -> Option<(Option<f64>, Source)> {
    let mut on = None;
    for &input in ailment.checks {
        match set.and_then(|s| super::config::last_input(s, input, ConfigInputKind::Input)) {
            None | Some(ConfigValue::Boolean(false)) => {}
            Some(ConfigValue::Boolean(true)) => {
                on = on.or(Some(input));
            }
            Some(_) => {
                reason(ingest, input);
                return None;
            }
        }
    }
    let value = match ailment.effect_input.and_then(|input| {
        set.and_then(|s| super::config::last_input(s, input, ConfigInputKind::Input))
            .map(|v| (input, v))
    }) {
        None => None,
        Some((_, ConfigValue::Number(n))) => Some(n.value().0),
        Some((input, _)) => {
            reason(ingest, input);
            return None;
        }
    };
    let input = on?;
    // No effect to give (PoB's chill without its value).
    if ailment.effect_input.is_some() && value.unwrap_or(0.0) <= 0.0 {
        return None;
    }
    if ailment
        .depends_on
        .iter()
        .any(|stat| ingest.has_no_effect_stat(stat))
    {
        reason(ingest, input);
        return None;
    }
    Some((
        value,
        Source::Config {
            input: input.to_owned(),
        },
    ))
}

fn reason(ingest: &mut Ingest<'_>, input: &str) {
    ingest.reason(UnsupportedReason::UnmodelledConfig {
        input: input.to_owned(),
    });
}

fn add(ingest: &mut Ingest<'_>, quantity: Quantity, value: f64, source: Source) {
    if value == 0.0 {
        return;
    }
    ingest.effect(Effect {
        quantity,
        op: Op::Increased,
        value,
        conditions: Conditions::none(),
        source,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest::{StatMap, StatMapping};
    use loom_domain::StatId;

    #[test]
    fn the_lists_should_be_sorted_no_effect_rows() {
        // A flask's own lines go through its mapping (`poe1::flasks`).
        let flask = super::super::flasks::FlaskMapping { recovery: false };
        for list in [CHILL_DEPENDS_ON, FREEZE_DEPENDS_ON, BLEEDING_DEPENDS_ON] {
            assert!(list.windows(2).all(|w| w[0] < w[1]));
            for stat in list {
                let id = StatId::new(*stat);
                let map = if stat.starts_with("local_") {
                    flask.map(&id)
                } else {
                    super::super::mapping::Poe1Mapping.map(&id)
                };
                assert!(matches!(map, StatMap::NoEffect), "{stat}");
            }
        }
    }

    #[test]
    fn only_a_check_as_a_boolean_and_an_effect_as_a_number_should_be_handled() {
        assert!(handles(CHILLED_INPUT, &ConfigValue::Boolean(true)));
        assert!(!handles(CHILLED_INPUT, &ConfigValue::String("x".into())));
        assert!(!handles("conditionBlinded", &ConfigValue::Boolean(true)));
    }
}
