//! Lines the game writes from a mod's granted effect (the 1.0 data run,
//! D2e; maintainer decision 2026-11-30: build the templates).
//!
//! Until 3.29 the stat descriptions printed "Socketed Gems are Supported by
//! Level {0} Concentrated Effect" for a mod's display stat
//! (`local_display_socketed_gems_get_concentrated_area_level`), and the mod
//! row held the level. From 3.30 (Steam build 26856720) the game names the
//! support or skill and its level in `Mods.GrantedEffectsPerLevelKeys`, the
//! display stat stays on the row at 0, and no description file prints it:
//! the client writes the line from `ClientStrings`
//! `ModGrantsSupportEffectWithLevel` ("Socketed Gems are Supported by Level
//! {1} {0}", {0} the support's `GrantedEffects.SupportName`) or
//! `ModGrantsEffectWithLevel` ("Grants Level {1} {0}", {0} the skill's
//! `ActiveSkills.DisplayedName`).
//!
//! For each such stat this writes a description in the extractor's format
//! from those client strings, into its own file
//! ([`SOURCE`]), which the main `stat_descriptions` file of the bundle
//! includes last: a stat any game file describes is never described here.
//! The mod's level fills its display stat's `(0, 0)` range, so the stat
//! carries the level as it did before 3.30. A stat is taken when:
//! - it is a `local_display_*` stat of a mod with a granted effect;
//! - no description file of the extract describes it;
//! - it is the mod's only such stat (the first granted effect is the named
//!   one: a second is the support's triggered half at the same level).
//!
//! A stat whose mods name different effects is left out and counted.

use std::collections::{BTreeMap, BTreeSet};

use loom_data::bundle::ModEntry;
use loom_data::stat_desc::StatDescriptions;
use serde::Serialize;
use serde_json::{Value, json};

use crate::extract::{Read, Table};

/// The generated file's source path: not a game path.
pub const SOURCE: &str = "loom/granted_effect_stat_descriptions";

/// The client string for a support's line.
const SUPPORT_TEXT: &str = "ModGrantsSupportEffectWithLevel";
/// The client string for a skill's line.
const SKILL_TEXT: &str = "ModGrantsEffectWithLevel";

/// What the step did (`bundle`'s summary).
#[derive(Debug, Default, Clone, Serialize)]
pub struct GrantedSummary {
    /// Mods with a granted effect.
    pub mods_with_effects: usize,
    /// Stats given a description.
    pub described: usize,
    /// Mod stats whose `(0, 0)` range took the granted level.
    pub levels_filled: usize,
    /// Stats left out because their mods name different effects.
    pub conflicting_stats: Vec<String>,
    /// Mods with a granted effect and more than one undescribed display
    /// stat (left out).
    pub mods_with_several_stats: usize,
}

/// One granted effect: its line's name, whether it is a support, and the
/// level.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Effect {
    name: String,
    support: bool,
    level: i64,
}

/// Row `n` of `t`.
fn row(t: &Table, n: i64) -> Option<&[Value]> {
    usize::try_from(n)
        .ok()
        .and_then(|n| t.rows.get(n))
        .map(Vec::as_slice)
}

/// The tables the step reads, by row.
struct Tables {
    /// `Mods` row to its first granted effect.
    effects: Vec<Option<Effect>>,
    support_text: String,
    skill_text: String,
}

fn tables(read: Read<'_>) -> Result<Option<Tables>, String> {
    let Some(mods) = Table::read(read, "Mods")? else {
        return Ok(None);
    };
    let Ok(gepl_col) = mods.column("GrantedEffectsPerLevelKeys") else {
        return Ok(None);
    };
    let gepl = Table::require(read, "GrantedEffectsPerLevel")?;
    let (effect_col, level_col) = (gepl.column("GrantedEffect")?, gepl.column("Level")?);
    let ge = Table::require(read, "GrantedEffects")?;
    let (support_col, name_col, active_col) = (
        ge.column("IsSupport")?,
        ge.column("SupportName")?,
        ge.column("ActiveSkill")?,
    );
    let active = Table::require(read, "ActiveSkills")?;
    let shown_col = active.column("DisplayedName")?;
    let cs = Table::require(read, "ClientStrings")?;
    let (id_col, text_col) = (cs.column("Id")?, cs.column("Text")?);
    let client = |id: &str| -> Result<String, String> {
        cs.rows
            .iter()
            .find(|r| Table::text(r, id_col) == Some(id))
            .and_then(|r| Table::text(r, text_col))
            .map(str::to_owned)
            .ok_or_else(|| format!("ClientStrings: no {id}"))
    };
    let effect = |key: i64| -> Option<Effect> {
        let level_row = row(&gepl, key)?;
        let effect_row = row(&ge, Table::int(level_row, effect_col)?)?;
        let support = effect_row
            .get(support_col)
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let name = if support {
            Table::text(effect_row, name_col)?.to_owned()
        } else {
            let skill = row(&active, Table::int(effect_row, active_col)?)?;
            Table::text(skill, shown_col)?.to_owned()
        };
        let level = Table::int(level_row, level_col)?;
        (!name.trim().is_empty()).then(|| Effect {
            name: name.trim().to_owned(),
            support,
            level,
        })
    };
    let effects = mods
        .rows
        .iter()
        .map(|r| {
            let first = r.get(gepl_col)?.as_array()?.first()?.as_i64()?;
            effect(first)
        })
        .collect();
    Ok(Some(Tables {
        effects,
        support_text: client(SUPPORT_TEXT)?,
        skill_text: client(SKILL_TEXT)?,
    }))
}

/// The line for an effect: the client string with {0} the name and {1}
/// the level's placeholder (index 0).
fn text(effect: &Effect, t: &Tables) -> String {
    let wrapper = if effect.support {
        &t.support_text
    } else {
        &t.skill_text
    };
    wrapper
        .replace("{1}", "\u{0}")
        .replace("{0}", &effect.name)
        .replace('\u{0}', "{0}")
}

/// Every stat a description file of the extract describes.
fn described(set: &StatDescriptions) -> BTreeSet<&str> {
    set.files()
        .flat_map(|(_, f)| &f.descriptions)
        .flat_map(|d| d.stats.iter().chain(d.off_hand_stats.iter().flatten()))
        .map(String::as_str)
        .collect()
}

/// The generated file (extractor format) and the summary; fills the
/// granted levels into `mods` (same order as the `Mods` rows). `None` for
/// the file when the extract has no granted effects (before 3.30).
///
/// # Errors
/// A table that does not read, or a missing client string.
pub fn convert(
    read: Read<'_>,
    set: &StatDescriptions,
    mods: &mut [ModEntry],
) -> Result<(Option<Vec<u8>>, GrantedSummary), String> {
    let mut summary = GrantedSummary::default();
    let Some(t) = tables(read)? else {
        return Ok((None, summary));
    };
    let described = described(set);
    // Stat to the texts its mods give.
    let mut texts: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (entry, effect) in mods.iter_mut().zip(&t.effects) {
        let Some(effect) = effect else { continue };
        summary.mods_with_effects += 1;
        let shown: Vec<usize> = entry
            .stats
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.stat.starts_with("local_display_") && !described.contains(s.stat.as_str())
            })
            .map(|(i, _)| i)
            .collect();
        let [i] = shown.as_slice() else {
            if shown.len() > 1 {
                summary.mods_with_several_stats += 1;
            }
            continue;
        };
        let stat = &mut entry.stats[*i];
        if stat.min == 0 && stat.max == 0 {
            stat.min = effect.level;
            stat.max = effect.level;
            summary.levels_filled += 1;
        }
        texts
            .entry(stat.stat.clone())
            .or_default()
            .insert(text(effect, &t));
    }
    let mut descriptions = Vec::new();
    for (stat, set) in &texts {
        let [one] = set.iter().collect::<Vec<_>>()[..] else {
            summary.conflicting_stats.push(stat.clone());
            continue;
        };
        descriptions.push(json!({
            "handed": false, "line": 0, "name": null, "off_hand_stats": null,
            "stats": [stat],
            "variants": [{
                "conditions": [{"kind": "range", "max": null, "min": null}],
                "flags": [], "handlers": [], "line": 0,
                "placeholders": [{"format": "", "index": 0}],
                "text": one,
            }],
        }));
    }
    summary.described = descriptions.len();
    let file = json!({
        "descriptions": descriptions, "file_flags": [], "includes": [],
        "languages": {}, "no_description": [], "source": SOURCE,
    });
    let bytes = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
    Ok((Some(bytes), summary))
}

/// The main description file's bytes with [`SOURCE`] added to its
/// includes, last.
///
/// # Errors
/// The file does not parse as JSON with an `includes` list.
pub fn include_in(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let includes = v
        .get_mut("includes")
        .and_then(Value::as_array_mut)
        .ok_or("no includes list")?;
    includes.push(Value::String(SOURCE.to_owned()));
    serde_json::to_vec(&v).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn tables() -> Tables {
        Tables {
            effects: Vec::new(),
            support_text: "Socketed Gems are Supported by Level {1} {0}".to_owned(),
            skill_text: "Grants Level {1} {0}".to_owned(),
        }
    }

    #[test]
    fn text_should_put_the_name_in_and_keep_the_level_as_a_placeholder() {
        let support = Effect {
            name: "Concentrated Effect Support".to_owned(),
            support: true,
            level: 18,
        };
        let skill = Effect {
            name: "Herald of the Hive".to_owned(),
            support: false,
            level: 30,
        };
        assert_eq!(
            text(&support, &tables()),
            "Socketed Gems are Supported by Level {0} Concentrated Effect Support"
        );
        assert_eq!(
            text(&skill, &tables()),
            "Grants Level {0} Herald of the Hive"
        );
    }

    fn table(name: &str, columns: &[&str], rows: &Value) -> (String, Vec<u8>) {
        let columns: Vec<Value> = columns
            .iter()
            .map(|c| json!({"name": c, "references": null}))
            .collect();
        let body = json!({"table": name, "columns": columns, "rows": rows});
        (format!("tables/{name}.json"), body.to_string().into_bytes())
    }

    fn entry(id: &str, stats: &[&str]) -> ModEntry {
        serde_json::from_value(json!({
            "id": id, "domain": 1, "generation": 1,
            "stats": stats.iter().map(|s| json!({"stat": s, "min": 0, "max": 0})).collect::<Vec<_>>(),
            "spawn": [], "craft_classes": [], "essence_only": false,
            "implicit_tags": [], "name": "", "level": 1,
        }))
        .unwrap()
    }

    /// Mods 0 and 1 grant one support at levels 18 and 20 (one stat, one
    /// description, both levels filled); mod 2 a skill; mod 3 nothing;
    /// mods 4 and 5 the same stat with two skills (a conflict).
    #[test]
    fn convert_should_describe_each_granted_stat_once_and_fill_its_level() {
        let files: BTreeMap<String, Vec<u8>> = [
            table(
                "Mods",
                &["Id", "GrantedEffectsPerLevelKeys"],
                &json!([
                    ["a", [0]],
                    ["b", [1]],
                    ["c", [2]],
                    ["d", []],
                    ["e", [2]],
                    ["f", [3]]
                ]),
            ),
            table(
                "GrantedEffectsPerLevel",
                &["GrantedEffect", "Level"],
                &json!([[0, 18], [0, 20], [1, 30], [2, 5]]),
            ),
            table(
                "GrantedEffects",
                &["IsSupport", "SupportName", "ActiveSkill"],
                &json!([
                    [true, "Concentrated Effect Support", null],
                    [false, "", 0],
                    [false, "", 1]
                ]),
            ),
            table(
                "ActiveSkills",
                &["DisplayedName"],
                &json!([["Herald of the Hive"], ["Other"]]),
            ),
            table(
                "ClientStrings",
                &["Id", "Text"],
                &json!([
                    [SUPPORT_TEXT, "Socketed Gems are Supported by Level {1} {0}"],
                    [SKILL_TEXT, "Grants Level {1} {0}"]
                ]),
            ),
        ]
        .into_iter()
        .collect();
        let read = |p: &str| files.get(p).cloned().ok_or_else(|| p.to_owned());
        let mut mods = vec![
            entry("a", &["area_damage_+%", "local_display_support"]),
            entry("b", &["local_display_support"]),
            entry("c", &["local_display_grants"]),
            entry("d", &["local_display_none"]),
            entry("e", &["local_display_shared"]),
            entry("f", &["local_display_shared"]),
        ];
        let (file, summary) = convert(&read, &StatDescriptions::default(), &mut mods).unwrap();
        let file: Value = serde_json::from_slice(&file.unwrap()).unwrap();
        let texts: Vec<(&str, &str)> = file["descriptions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| {
                (
                    d["stats"][0].as_str().unwrap(),
                    d["variants"][0]["text"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            texts,
            [
                (
                    "local_display_grants",
                    "Grants Level {0} Herald of the Hive"
                ),
                (
                    "local_display_support",
                    "Socketed Gems are Supported by Level {0} Concentrated Effect Support"
                ),
            ]
        );
        assert_eq!(summary.conflicting_stats, ["local_display_shared"]);
        assert_eq!((summary.mods_with_effects, summary.levels_filled), (5, 5));
        let level = |m: &ModEntry, s: &str| m.stats.iter().find(|x| x.stat == s).map(|x| x.max);
        assert_eq!(level(&mods[0], "local_display_support"), Some(18));
        assert_eq!(level(&mods[0], "area_damage_+%"), Some(0));
        assert_eq!(level(&mods[1], "local_display_support"), Some(20));
        assert_eq!(level(&mods[3], "local_display_none"), Some(0));
    }

    #[test]
    fn include_in_should_add_the_generated_file_last() {
        let out = include_in(br#"{"includes": ["a"], "source": "s"}"#).unwrap();
        let v: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(v["includes"], json!(["a", SOURCE]));
    }
}
