//! Timeless jewels' conqueror lines on 3.30 (the 1.0 data run, D5b;
//! maintainer decision 2026-11-30: a table from 3.29).
//!
//! Until 3.29 a timeless jewel's description
//! (`local_unique_jewel_alternate_tree_version`, `_seed`, `_keystone`,
//! `_internal_revision`) had one variant per conqueror, the names written
//! in ("…sacrificed in the name of Ahuana\nPassives in radius are
//! Conquered by the Vaal"). From 3.30 (Steam build 26856720) one variant per
//! jewel writes them by two handlers: `alternate_tree_version_name` on the
//! version (`AlternateTreeVersions.Name` by row) and
//! `alternate_tree_version_keystone`, written `alternate_tree_version_keystone
//! 3 1 4` (the keystone, the version, the revision; the extractor reads it
//! as the handler on stat 3 and a handler named `1` on stat 4). No extracted
//! table names the conquerors, so [`TABLE`] is build 26530219's own text.
//!
//! Each such variant is written again as one variant per table row in its
//! version range: the version, keystone, and revision as conditions, both
//! names written in, the two handlers and the `1` dropped with the
//! placeholders they fill. The result reads and renders as 3.29's did.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The reviewed table, compiled in.
pub const TABLE: &str = include_str!("../../../timeless/keystones.json");

/// The keystone handler.
const KEYSTONE: &str = "alternate_tree_version_keystone";
/// The version handler.
const VERSION: &str = "alternate_tree_version_name";

/// The table's file.
#[derive(Debug, Deserialize)]
struct Table {
    format: u32,
    keystones: Vec<Row>,
}

/// One conqueror.
#[derive(Debug, Clone, Deserialize)]
struct Row {
    version: i64,
    keystone: i64,
    revision: Option<Range>,
    name: String,
    /// Build 26530219's first line.
    line: String,
}

/// A condition's range; `None` is unbounded.
#[derive(Debug, Clone, Copy, Deserialize)]
struct Range {
    min: Option<i64>,
    max: Option<i64>,
}

/// What the step did (`bundle`'s summary).
#[derive(Debug, Default, Clone, Serialize)]
pub struct TimelessSummary {
    /// Variants written again.
    pub variants_expanded: usize,
    /// Variants written.
    pub variants_written: usize,
    /// Versions a variant covers that the table has no row for.
    pub versions_without_rows: Vec<i64>,
    /// Written first lines that differ from build 26530219's, with it.
    pub lines_changed: Vec<(String, String)>,
}

fn table() -> Result<Table, String> {
    let t: Table =
        serde_json::from_str(TABLE).map_err(|e| format!("tools/timeless/keystones.json: {e}"))?;
    if t.format != 1 {
        return Err(format!(
            "tools/timeless/keystones.json: format {}",
            t.format
        ));
    }
    Ok(t)
}

fn bound(c: &Value, key: &str) -> Option<i64> {
    c.get(key).and_then(Value::as_i64)
}

fn range(min: Option<i64>, max: Option<i64>) -> Value {
    json!({"kind": "range", "max": max, "min": min})
}

/// Whether `v` uses the keystone handler.
fn uses_keystone(v: &Value) -> bool {
    v["handlers"]
        .as_array()
        .is_some_and(|h| h.iter().any(|h| h["name"] == KEYSTONE))
}

/// The variants for `v`, one per table row in its version range; `None`
/// when `v` does not use the keystone handler.
fn expand(
    v: &Value,
    rows: &[Row],
    names: &[String],
    summary: &mut TimelessSummary,
) -> Option<Vec<Value>> {
    if !uses_keystone(v) {
        return None;
    }
    let version = &v["conditions"][0];
    let (lo, hi) = (bound(version, "min"), bound(version, "max"));
    let in_range = |n: i64| lo.is_none_or(|lo| n >= lo) && hi.is_none_or(|hi| n <= hi);
    // The handlers kept: the two lookups go, and the `1` read after the
    // keystone's (the rest of its arguments).
    let mut handlers = Vec::new();
    let mut after_keystone = false;
    for h in v["handlers"].as_array().into_iter().flatten() {
        let name = h["name"].as_str().unwrap_or("");
        if name == KEYSTONE {
            after_keystone = true;
            continue;
        }
        if name == VERSION || (after_keystone && name == "1") {
            after_keystone = false;
            continue;
        }
        after_keystone = false;
        handlers.push(h.clone());
    }
    let placeholders: Vec<Value> = v["placeholders"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| !matches!(p["index"].as_i64(), Some(0 | 2)))
        .cloned()
        .collect();
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for r in rows.iter().filter(|r| in_range(r.version)) {
        seen.insert(r.version);
        let conqueror = usize::try_from(r.version)
            .ok()
            .and_then(|n| names.get(n))
            .map_or("", String::as_str);
        let text = v["text"]
            .as_str()
            .unwrap_or("")
            .replace("{0}", conqueror)
            .replace("{2}", &r.name);
        let first = text.split("\\n").next().unwrap_or("");
        if first != r.line {
            summary
                .lines_changed
                .push((first.to_owned(), r.line.clone()));
        }
        let mut conditions = v["conditions"].as_array().cloned().unwrap_or_default();
        if conditions.len() == 4 {
            conditions[0] = range(Some(r.version), Some(r.version));
            conditions[2] = range(Some(r.keystone), Some(r.keystone));
            if let Some(rev) = r.revision {
                conditions[3] = range(rev.min, rev.max);
            }
        }
        let mut variant = v.clone();
        variant["conditions"] = Value::Array(conditions);
        variant["handlers"] = Value::Array(handlers.clone());
        variant["placeholders"] = Value::Array(placeholders.clone());
        variant["text"] = Value::String(text);
        out.push(variant);
    }
    summary.variants_expanded += 1;
    summary.variants_written += out.len();
    // A version the variant covers that no row names (the table checks the
    // game's AlternateTreeVersions rows with a name).
    for (n, name) in names.iter().enumerate() {
        let Ok(n) = i64::try_from(n) else { continue };
        if !name.is_empty()
            && in_range(n)
            && !seen.contains(&n)
            && !summary.versions_without_rows.contains(&n)
        {
            summary.versions_without_rows.push(n);
        }
    }
    Some(out)
}

/// A description file's bytes with its timeless variants written again;
/// `None` when it has none.
///
/// # Errors
/// The table or the file does not parse.
pub fn convert(
    bytes: &[u8],
    names: &[String],
    summary: &mut TimelessSummary,
) -> Result<Option<Vec<u8>>, String> {
    if !bytes
        .windows(KEYSTONE.len())
        .any(|w| w == KEYSTONE.as_bytes())
    {
        return Ok(None);
    }
    let rows = table()?.keystones;
    let mut file: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let mut changed = false;
    for d in file["descriptions"].as_array_mut().into_iter().flatten() {
        let Some(variants) = d["variants"].as_array() else {
            continue;
        };
        let mut out = Vec::new();
        let mut any = false;
        for v in variants {
            match expand(v, &rows, names, summary) {
                Some(more) => {
                    any = true;
                    out.extend(more);
                }
                None => out.push(v.clone()),
            }
        }
        if any {
            d["variants"] = Value::Array(out);
            changed = true;
        }
    }
    if !changed {
        return Ok(None);
    }
    serde_json::to_vec(&file)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// The committed table's rows by version, for its test.
#[cfg(test)]
fn by_version() -> std::collections::BTreeMap<i64, Vec<String>> {
    let mut m: std::collections::BTreeMap<i64, Vec<String>> = std::collections::BTreeMap::new();
    for r in table().unwrap().keystones {
        m.entry(r.version).or_default().push(r.name);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_table_should_name_every_conqueror_once_per_keystone() {
        let m = by_version();
        assert_eq!(m.len(), 11, "versions 1 to 11");
        assert_eq!(m[&1], ["Xibaqua", "Zerphi", "Ahuana", "Doryani"]);
        assert_eq!(m[&11], ["Zorath"]);
    }

    /// 3.30's Glorious Vanity variant, as the extractor reads it.
    fn vaal() -> Value {
        json!({
            "conditions": [range(Some(1), Some(1)), range(None, None), range(None, None), range(None, None)],
            "flags": [],
            "handlers": [
                {"name": VERSION, "stat": 1},
                {"name": KEYSTONE, "stat": 3},
                {"name": "1", "stat": 4},
                {"name": "reminderstring", "reminder": "ReminderTextConqueredPassives"}
            ],
            "line": 1,
            "placeholders": [{"format": "", "index": 0}, {"format": "", "index": 1}, {"format": "", "index": 2}],
            "text": "Bathed in the blood of {1} sacrificed in the name of {2}\\nPassives in radius are Conquered by the {0}"
        })
    }

    #[test]
    fn expand_should_write_one_variant_per_conqueror_as_3_29_did() {
        let names = vec![String::new(), "Vaal".to_owned()];
        let mut summary = TimelessSummary::default();
        let out = expand(&vaal(), &table().unwrap().keystones, &names, &mut summary).unwrap();
        let texts: Vec<&str> = out.iter().map(|v| v["text"].as_str().unwrap()).collect();
        assert_eq!(
            texts[2],
            "Bathed in the blood of {1} sacrificed in the name of Ahuana\\nPassives in radius are Conquered by the Vaal"
        );
        assert_eq!(out.len(), 4);
        // Ahuana: keystone 2, revision 1 and up; only the reminder handler
        // and the seed's placeholder are left.
        assert_eq!(out[2]["conditions"][2], range(Some(2), Some(2)));
        assert_eq!(out[2]["conditions"][3], range(Some(1), None));
        assert_eq!(out[2]["handlers"].as_array().unwrap().len(), 1);
        assert_eq!(out[2]["placeholders"], json!([{"format": "", "index": 1}]));
        assert!(
            summary.lines_changed.is_empty(),
            "{:?}",
            summary.lines_changed
        );
        assert!(summary.versions_without_rows.is_empty());
    }
}
