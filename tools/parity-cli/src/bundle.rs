//! `bundle` (Phase 2 plan, step 3b; Phase 3 plan, step 1): converts a
//! `loom-extractor extract` output into a data bundle of format 2
//! (`loom_data::bundle`): format 1's files plus the calc tables.
//!
//! The extract holds the game's tables in the community dat schema's shape;
//! the bundle holds our own canonical types (plan decision 8). The mapping
//! lives here, with the readers the corpus harness already uses, so the two
//! read the tables one way:
//! - `Stats` to stats (`IsLocal`, `IsWeaponLocal`);
//! - `Mods` to mod rows by ID (stats with their ranges, `(0, 0)` kept; spawn
//!   weights by tag; influence, `NONE` dropped; crafting classes and
//!   essence classes by `ItemClasses.Id`, the essence-column map of
//!   `mod_filter`; mod type by `ModType.Name`);
//! - `BaseItemTypes` (named rows) to base items, with the tags `item_tags`
//!   derives and the implicits by mod ID;
//! - `ItemClasses` to class IDs; the `ClientStrings` rows the game's item
//!   rules name; the lookup tables `lookup` builds; the stat-description
//!   files, copied as the extractor wrote them;
//! - PoE1: `poe1/quality_types.json` (`properties::quality_types`),
//!   `poe1/grafts.json` (`grafts::rows`), and `poe1/pantheons.json`
//!   (`pantheons::rows`, P3-12g), and `poe1/jewel_radii.json`
//!   (`jewel_radii::rows`, passive tree plan T-f), `poe1/cluster_jewels.json`
//!   (`cluster_jewels::rows`, T-i), and
//!   `poe1/unique_flavour.json` (`flavour::rows` with
//!   `poe1::FLAVOUR_PAIRS`, B-2's item card), and `poe1/flasks.json`
//!   (`flasks::rows`, Phase 6 P6-4b);
//! - the game's item rules: `poe1::item_rules` or `poe2::item_rules`;
//! - format 2, both games: the skill tables ([`skills`]) and the character
//!   and passive tables ([`passives`]; the extract's manifest format 5), and
//!   the item property and monster tables ([`base_properties`]).
//!
//! JSON is written with sorted keys and two-space indentation, rows in
//! table order, so two runs on one extract give the same bytes.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use loom_data::bundle::passives as bundle_passives;
use loom_data::bundle::poe1::{self as bundle_poe1, Grafts as BundleGrafts};
use loom_data::bundle::properties as bundle_properties;
use loom_data::bundle::skills as bundle_skills;
use loom_data::bundle::{
    self, AttributeRequirements, BaseItem, ClientText, FileEntry, LookupTable, Manifest, ModEntry,
    ModStat, Provenance, SpawnWeight, Stat, TagName,
};
use loom_data::stat_desc::{Lookup, LookupHandler, StatDescManifest};
use loom_parser::import::ItemRules;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::extract::{Extract, Read, Table};
use crate::item_tags::{self, ItemTags};
use crate::lookup::{LookupReport, TableLookup};
use crate::{
    cluster_jewels, flasks, flavour, grafts, jewel_radii, minions, mod_filter, pantheons, poe1,
    poe2, properties, tree_flavour,
};

mod base_properties;
mod granted;
mod passives;
mod skills;
mod timeless;

/// The bundle's files by path (the manifest included).
pub type Files = BTreeMap<String, Vec<u8>>;

/// One file of the summary.
#[derive(Debug, Serialize)]
pub struct FileSummary {
    /// Rows (top-level array length), when the file is an array.
    pub rows: Option<usize>,
    /// SHA-256.
    pub sha256: String,
    /// Bytes.
    pub size: u64,
}

/// What `bundle` wrote (no game text; scrubbed by construction).
#[derive(Debug, Serialize)]
pub struct Summary {
    /// `poe1` or `poe2`.
    pub game: String,
    /// The extract's Steam build.
    pub steam_build: Option<u64>,
    /// SHA-256 of `bundle.json`.
    pub manifest_sha256: String,
    /// Every other file.
    pub files: BTreeMap<String, FileSummary>,
    /// `Mods` rows read without spawn weights (tag and weight lists of
    /// different lengths).
    pub mods_bad_spawn_rows: usize,
    /// Named base rows whose tags are unknown.
    pub bases_tags_unknown: usize,
    /// Row references (an index into another table) that point past the
    /// table's end, dropped: craft and essence classes, implicits, spawn
    /// and base tags, item classes, mod types, stats.
    pub dangling_references: usize,
    /// `BaseItemTypes` rows without a name (not base items; skipped).
    pub nameless_bases_skipped: usize,
    /// Stat slots with a stat and no value range (dropped, as the corpus
    /// reader drops them).
    pub stat_slots_without_range: usize,
    /// Client text IDs the rules name that `ClientStrings` lacks.
    pub client_texts_missing: Vec<String>,
    /// `ModType.Name` values shared by more than one row (their mods'
    /// types merge in the bundle).
    pub mod_type_duplicate_names: usize,
    /// The lookup tables as `lookup` built them.
    pub lookup: LookupReport,
    /// The skill tables (format 2).
    pub skills: skills::SkillSummary,
    /// The character and passive tables (format 2).
    pub passives: passives::PassiveSummary,
    /// The item property and monster tables (format 2).
    pub properties: base_properties::PropertySummary,
    /// The pantheon (PoE1, P3-12g); `None` without its table.
    pub pantheons: Option<pantheons::PantheonSummary>,
    /// Lines the game writes from a mod's granted effect (3.30, D2e).
    pub granted_effects: granted::GrantedSummary,
    /// Timeless jewels' conqueror lines written again (3.30, D5b).
    pub timeless_lines: timeless::TimelessSummary,
}

/// The bundle file of the descriptions [`granted`] writes.
pub const GRANTED_FILE: &str = "granted_effect_stat_descriptions.json";

/// Counters the readers fill (see [`Summary`]).
#[derive(Default)]
struct Counts {
    dangling: Cell<usize>,
    stat_slots_without_range: Cell<usize>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn to_json<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let v = serde_json::to_value(value).map_err(|e| e.to_string())?;
    let mut out = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
    out.push(b'\n');
    Ok(out)
}

fn text_column(read: Read<'_>, table: &str, column: &str) -> Result<Vec<String>, String> {
    let t = Table::require(read, table)?;
    let c = t.column(column)?;
    Ok(t.rows
        .iter()
        .map(|r| Table::text(r, c).unwrap_or("").to_owned())
        .collect())
}

/// The first of `names` the table has (the PoE1 and PoE2 schemas name some
/// columns differently: `ModTypeKey` / `ModType`, `ItemClassesKey` /
/// `ItemClass`, ...).
fn column(t: &Table, names: &[&str]) -> Result<usize, String> {
    names
        .iter()
        .find_map(|n| t.column(n).ok())
        .ok_or_else(|| format!("{}: none of the columns {names:?}", t.table))
}

/// Where a mod row keeps one stat: its key and either two range columns
/// (PoE1 `StatNMin`, `StatNMax`) or one `[min, max]` column (PoE2
/// `StatNValue`).
enum StatSlot {
    Split(usize, usize, usize),
    Pair(usize, usize),
}

impl StatSlot {
    fn find(t: &Table, n: usize) -> Result<Self, String> {
        let key = column(t, &[&format!("StatsKey{n}"), &format!("Stat{n}")])?;
        if let (Ok(lo), Ok(hi)) = (
            t.column(&format!("Stat{n}Min")),
            t.column(&format!("Stat{n}Max")),
        ) {
            return Ok(Self::Split(key, lo, hi));
        }
        Ok(Self::Pair(key, t.column(&format!("Stat{n}Value"))?))
    }

    fn read(&self, row: &[Value]) -> (Option<i64>, Option<(i64, i64)>) {
        match *self {
            Self::Split(k, lo, hi) => (
                Table::int(row, k),
                Table::int(row, lo).zip(Table::int(row, hi)),
            ),
            Self::Pair(k, v) => {
                let pair = row
                    .get(v)
                    .and_then(Value::as_array)
                    .and_then(|a| Some((a.first()?.as_i64()?, a.get(1)?.as_i64()?)));
                (Table::int(row, k), pair)
            }
        }
    }
}

/// Row `n` of `list`; a reference past the end is counted as dangling.
fn at(list: &[String], n: Option<i64>, counts: &Counts) -> Option<String> {
    let n = n?;
    let found = usize::try_from(n).ok().and_then(|n| list.get(n)).cloned();
    if found.is_none() {
        counts.dangling.set(counts.dangling.get() + 1);
    }
    found
}

/// Fails on an ID that two rows share.
fn unique_ids<'a>(table: &str, ids: impl Iterator<Item = &'a str>) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(format!("{table}: the ID {id:?} is on two rows"));
        }
    }
    Ok(())
}

fn stats(read: Read<'_>) -> Result<Vec<Stat>, String> {
    let t = Table::require(read, "Stats")?;
    let (id, local, weapon, scalable) = (
        t.column("Id")?,
        t.column("IsLocal")?,
        t.column("IsWeaponLocal")?,
        t.column("IsScalable")?,
    );
    let flag = |r: &[Value], c: usize| r.get(c).and_then(Value::as_bool).unwrap_or(false);
    Ok(t.rows
        .iter()
        .filter_map(|r| {
            Some(Stat {
                id: Table::text(r, id)?.to_owned(),
                local: flag(r, local),
                weapon_local: flag(r, weapon),
                scalable: Some(flag(r, scalable)),
            })
        })
        .collect())
}

/// Mod rows by ID, and the count of rows read without spawn weights.
fn mods(
    read: Read<'_>,
    classes: &[String],
    counts: &Counts,
) -> Result<(Vec<ModEntry>, usize, usize), String> {
    let stat_ids = text_column(read, "Stats", "Id")?;
    let tags = mod_filter::tag_ids(read)?;
    let mod_types = text_column(read, "ModType", "Name")?;
    let t = Table::require(read, "Mods")?;
    let col = |n: &str| t.column(n);
    let (id, dom, gen_) = (col("Id")?, col("Domain")?, col("GenerationType")?);
    let mod_type = column(&t, &["ModTypeKey", "ModType"])?;
    let spawn_tags = column(&t, &["SpawnWeight_TagsKeys", "SpawnWeight_Tags"])?;
    let spawn_values = col("SpawnWeight_Values")?;
    let (influence, craft, essence) = (
        column(&t, &["InfluenceTypes", "InfluenceType"])?,
        col("CraftingItemClassRestrictions")?,
        col("IsEssenceOnlyModifier")?,
    );
    let implicit = column(&t, &["ImplicitTagsKeys", "ImplicitTags"])?;
    let (name, level) = (col("Name")?, col("Level")?);
    let mut slots = Vec::new();
    for n in 1..=8 {
        slots.push(StatSlot::find(&t, n)?);
    }
    let essence_of = mod_filter::essence_classes(read)?.unwrap_or_default();
    let class_ids = |rows: &BTreeSet<i64>| -> Vec<String> {
        rows.iter()
            .filter_map(|n| at(classes, Some(*n), counts))
            .collect()
    };
    let mut out = Vec::with_capacity(t.rows.len());
    let mut bad_spawn = 0;
    for (n, r) in t.rows.iter().enumerate() {
        let mut row_stats = Vec::new();
        for slot in &slots {
            let (key, range) = slot.read(r);
            let Some(stat) = at(&stat_ids, key, counts) else {
                continue;
            };
            if let Some((a, b)) = range {
                row_stats.push(ModStat {
                    stat,
                    min: a.min(b),
                    max: a.max(b),
                });
            } else {
                counts
                    .stat_slots_without_range
                    .set(counts.stat_slots_without_range.get() + 1);
            }
        }
        let spawn = mod_filter::spawn_pairs(r, spawn_tags, spawn_values, &tags)
            .unwrap_or_else(|| {
                bad_spawn += 1;
                Vec::new()
            })
            .into_iter()
            .map(|(tag, weight)| SpawnWeight { tag, weight })
            .collect();
        let craft_rows: BTreeSet<i64> = mod_filter::ints(r, craft).into_iter().collect();
        out.push(ModEntry {
            id: Table::text(r, id).unwrap_or("").to_owned(),
            domain: Table::int(r, dom).unwrap_or(0),
            generation: Table::int(r, gen_).unwrap_or(0),
            mod_type: at(&mod_types, Table::int(r, mod_type), counts),
            stats: row_stats,
            spawn,
            influence: Table::int(r, influence).filter(|v| *v != poe1::NO_INFLUENCE),
            craft_classes: class_ids(&craft_rows),
            essence_only: r.get(essence).and_then(Value::as_bool).unwrap_or(false),
            essence_classes: essence_of.get(&n).map(class_ids),
            implicit_tags: mod_filter::ints(r, implicit)
                .into_iter()
                .filter_map(|i| at(&tags, Some(i), counts))
                .collect(),
            name: Table::text(r, name).unwrap_or("").trim().to_owned(),
            level: Table::int(r, level),
        });
    }
    let names: BTreeSet<&str> = mod_types.iter().map(String::as_str).collect();
    let duplicate_types = mod_types.len() - names.len();
    Ok((out, bad_spawn, duplicate_types))
}

/// Named base items, the count whose tags are unknown, the count without
/// a name, and each base's socket caps (B-2 item evidence, E9: the item
/// type chain's `socket_info`; bases whose chain sets none are left out).
fn base_items(
    read: Read<'_>,
    classes: &[String],
    mods: &[ModEntry],
    counts: &Counts,
) -> Result<BaseItemRows, String> {
    let tag_ids = mod_filter::tag_ids(read)?;
    let t = Table::require(read, "BaseItemTypes")?;
    let col = |n: &str| t.column(n);
    let (id, name, domain, class) = (
        col("Id")?,
        col("Name")?,
        col("ModDomain")?,
        column(&t, &["ItemClassesKey", "ItemClass"])?,
    );
    let (inherits, tags, implicits) = (
        col("InheritsFrom")?,
        column(&t, &["TagsKeys", "Tags"])?,
        column(&t, &["Implicit_ModsKeys", "Implicit_Mods"])?,
    );
    let drop_level = col("DropLevel")?;
    let base_ids: Vec<Option<&str>> = t.rows.iter().map(|r| Table::text(r, id)).collect();
    let requirements = attribute_requirements(read, &base_ids)?;
    let mut item_tags = ItemTags::default();
    let (mut unknown, mut nameless) = (0, 0);
    let mut out = Vec::new();
    let mut caps = Vec::new();
    for r in &t.rows {
        let (Some(i), Some(n)) = (Table::text(r, id), Table::text(r, name)) else {
            continue;
        };
        if n.is_empty() {
            nameless += 1;
            continue;
        }
        let row_tags = Table::text(r, inherits)
            .and_then(|path| item_tags.tags(read, path))
            .map(|mut t| {
                t.extend(
                    mod_filter::ints(r, tags)
                        .into_iter()
                        .filter_map(|k| at(&tag_ids, Some(k), counts)),
                );
                t
            });
        if row_tags.is_none() {
            unknown += 1;
        }
        if let Some(levels) = Table::text(r, inherits)
            .and_then(|path| item_tags.socket_info(read, path))
            .and_then(|info| item_tags::socket_levels(&info))
            .filter(|l| !l.is_empty())
        {
            caps.push(bundle_poe1::SocketCaps {
                base: i.to_owned(),
                levels,
            });
        }
        out.push(BaseItem {
            id: i.to_owned(),
            name: n.to_owned(),
            domain: Table::int(r, domain).unwrap_or(0),
            item_class: at(classes, Table::int(r, class), counts),
            tags: row_tags,
            implicits: mod_filter::ints(r, implicits)
                .into_iter()
                .filter_map(|k| {
                    let found = usize::try_from(k)
                        .ok()
                        .and_then(|n| mods.get(n))
                        .map(|m| m.id.clone());
                    if found.is_none() {
                        counts.dangling.set(counts.dangling.get() + 1);
                    }
                    found
                })
                .collect(),
            drop_level: Table::int(r, drop_level),
            requirements: requirements.get(i).copied(),
        });
    }
    Ok((out, unknown, nameless, caps))
}

/// [`base_items`]' result.
type BaseItemRows = (Vec<BaseItem>, usize, usize, Vec<bundle_poe1::SocketCaps>);

/// Base item IDs to their attribute requirements, from
/// `ComponentAttributeRequirements` (a PoE1 extraction root; empty when the
/// extract has no such table). The game keys the table by the base's ID
/// (a string column); a row number into `BaseItemTypes` is read too, through
/// `base_ids` (each row's ID). Rows with no requirement are left out.
fn attribute_requirements(
    read: Read<'_>,
    base_ids: &[Option<&str>],
) -> Result<BTreeMap<String, AttributeRequirements>, String> {
    let mut out = BTreeMap::new();
    let Some(t) = Table::read(read, "ComponentAttributeRequirements")? else {
        return Ok(out);
    };
    let base = column(&t, &["BaseItemTypesKey", "BaseItemTypes"])?;
    let (s, d, i) = (
        t.column("ReqStr")?,
        t.column("ReqDex")?,
        t.column("ReqInt")?,
    );
    for r in &t.rows {
        let id = Table::text(r, base).map(str::to_owned).or_else(|| {
            Table::int(r, base)
                .and_then(|n| usize::try_from(n).ok())
                .and_then(|n| base_ids.get(n).copied().flatten())
                .map(str::to_owned)
        });
        let Some(row) = id else {
            continue;
        };
        let req = AttributeRequirements {
            strength: Table::int(r, s).unwrap_or(0),
            dexterity: Table::int(r, d).unwrap_or(0),
            intelligence: Table::int(r, i).unwrap_or(0),
        };
        if req != AttributeRequirements::default() {
            out.insert(row, req);
        }
    }
    Ok(out)
}

/// Each tag's display name, sorted by ID; tags with none left out.
///
/// The name is `Tags.Name` where the schema has that column (PoE1): the
/// names the Alt view prints after a mod's header (`Life`, `Defences`,
/// `Armour`), empty for the tags it hides (`resource`, `physical_damage`;
/// Q-B2-2, `docs/ui/b2-data/card-data.md`). Without it (PoE2's schema
/// leaves the fourth column unnamed), `Tags.DisplayString`, which holds
/// monster labels, not mod tag names.
fn tag_names(read: Read<'_>) -> Result<Vec<TagName>, String> {
    let t = Table::require(read, "Tags")?;
    let id = t.column("Id")?;
    let display = t.column("Name").or_else(|_| t.column("DisplayString"))?;
    let mut out: Vec<TagName> = t
        .rows
        .iter()
        .filter_map(|r| {
            let id = Table::text(r, id)?;
            let display = Table::text(r, display)?.trim();
            (!id.is_empty() && !display.is_empty()).then(|| TagName {
                id: id.to_owned(),
                display: display.to_owned(),
            })
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup_by(|a, b| a.id == b.id);
    Ok(out)
}

/// The `ClientStrings` rows the rules name, sorted by ID.
/// Also the named IDs `ClientStrings` lacks.
fn client_texts(
    read: Read<'_>,
    rules: &ItemRules,
) -> Result<(Vec<ClientText>, Vec<String>), String> {
    let t = &rules.text;
    let named: BTreeSet<&str> = t
        .compositions
        .iter()
        .map(|(id, _)| id.as_str())
        .chain(t.property_ids.iter().map(String::as_str))
        .chain(t.label_ids.iter().map(String::as_str))
        .chain(t.granted_skill_wrapper.as_deref())
        .collect();
    let mut out = Vec::new();
    if let Some(cs) = Table::read(read, "ClientStrings")? {
        let (id, text) = (cs.column("Id")?, cs.column("Text")?);
        for r in &cs.rows {
            if let (Some(i), Some(x)) = (Table::text(r, id), Table::text(r, text))
                && named.contains(i)
            {
                out.push(ClientText {
                    id: i.to_owned(),
                    text: x.to_owned(),
                });
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup_by(|a, b| a.id == b.id);
    let missing = named
        .iter()
        .filter(|id| out.iter().all(|c| c.id != **id))
        .map(|id| (*id).to_owned())
        .collect();
    Ok((out, missing))
}

fn lookups(read: Read<'_>, extract: &Extract) -> Result<(Vec<LookupTable>, LookupReport), String> {
    let (lookup, report) = TableLookup::load(read, extract)?;
    let tables = LookupHandler::ALL
        .iter()
        .filter_map(|h| {
            let entries = lookup.entries(*h);
            (!entries.is_empty()).then(|| LookupTable {
                handler: h.name().to_owned(),
                entries,
            })
        })
        .collect();
    Ok((tables, report))
}

/// `bundle.json`'s provenance from the extract's `manifest.json`.
fn provenance(manifest: &Value) -> Provenance {
    let text = |path: &[&str]| -> String {
        let mut v = manifest;
        for p in path {
            v = &v[*p];
        }
        v.as_str().unwrap_or("").to_owned()
    };
    Provenance {
        steam_build: text(&["steam_build_id"]).parse().ok(),
        index_sha256: text(&["index", "sha256"]),
        extractor_commit: text(&["extractor", "commit"]),
        decoder: format!(
            "{} {}",
            text(&["decoder", "program"]),
            text(&["decoder", "version"])
        )
        .trim()
        .to_owned(),
        dat_schema: format!(
            "{}@{}",
            text(&["schema", "source"]),
            text(&["schema", "commit"])
        ),
    }
}

fn put(
    files: &mut Files,
    rows: &mut BTreeMap<String, usize>,
    path: &str,
    bytes: Vec<u8>,
    n: Option<usize>,
) {
    if let Some(n) = n {
        rows.insert(path.to_owned(), n);
    }
    files.insert(path.to_owned(), bytes);
}

/// Converts an extract (module docs); returns the files and the summary.
///
/// # Errors
/// A message when a table, column, or file is missing or malformed, or the
/// game is not `poe1` or `poe2`.
pub fn convert(read: Read<'_>, extract: &Extract) -> Result<(Files, Summary), String> {
    let manifest_bytes = read("manifest.json")?;
    let raw: Value = serde_json::from_slice(&manifest_bytes).map_err(|e| e.to_string())?;
    let game = extract.inputs.game.clone();
    let rules = match game.as_str() {
        "poe1" => poe1::item_rules(),
        "poe2" => poe2::item_rules(),
        other => return Err(format!("unknown game {other:?}")),
    };
    rules
        .mods
        .validate()
        .map_err(|e| format!("item rules: {}", e.code()))?;
    let counts = Counts::default();
    let classes = text_column(read, "ItemClasses", "Id")?;
    unique_ids("ItemClasses", classes.iter().map(String::as_str))?;
    let (mut mod_rows, bad_spawn, duplicate_types) = mods(read, &classes, &counts)?;
    unique_ids("Mods", mod_rows.iter().map(|m| m.id.as_str()))?;
    let (granted_file, granted_summary) = granted::convert(read, &extract.set, &mut mod_rows)?;
    let (bases, tags_unknown, nameless, socket_caps) =
        base_items(read, &classes, &mod_rows, &counts)?;
    let (skill_tables, skill_summary) = skills::convert(read, &classes, &counts)?;
    let (passive_tables, passive_summary) = passives::convert(read, &raw, &counts)?;
    let (property_tables, property_summary) = base_properties::convert(read, &counts)?;

    let mut files: Files = BTreeMap::new();
    let mut rows: BTreeMap<String, usize> = BTreeMap::new();
    let st = stats(read)?;
    unique_ids("Stats", st.iter().map(|x| x.id.as_str()))?;
    put(
        &mut files,
        &mut rows,
        bundle::STATS,
        to_json(&st)?,
        Some(st.len()),
    );
    put(
        &mut files,
        &mut rows,
        bundle::MODS,
        to_json(&mod_rows)?,
        Some(mod_rows.len()),
    );
    put(
        &mut files,
        &mut rows,
        bundle::BASE_ITEMS,
        to_json(&bases)?,
        Some(bases.len()),
    );
    put(
        &mut files,
        &mut rows,
        bundle::ITEM_CLASSES,
        to_json(&classes)?,
        Some(classes.len()),
    );
    let (ct, client_missing) = client_texts(read, &rules)?;
    put(
        &mut files,
        &mut rows,
        bundle::CLIENT_TEXTS,
        to_json(&ct)?,
        Some(ct.len()),
    );
    let (lk, lookup_report) = lookups(read, extract)?;
    put(
        &mut files,
        &mut rows,
        bundle::LOOKUPS,
        to_json(&lk)?,
        Some(lk.len()),
    );
    put(
        &mut files,
        &mut rows,
        bundle::ITEM_RULES,
        to_json(&rules)?,
        None,
    );
    let tags = tag_names(read)?;
    put(
        &mut files,
        &mut rows,
        bundle::TAGS,
        to_json(&tags)?,
        Some(tags.len()),
    );

    let sk = &skill_tables;
    // Every file of `bundle_skills::FILES`; the load-back below refuses a
    // bundle that lacks one.
    let skill_files: [(&str, Vec<u8>, usize); 8] = [
        (
            bundle_skills::COST_TYPES,
            to_json(&sk.cost_types)?,
            sk.cost_types.len(),
        ),
        (
            bundle_skills::SKILL_TYPES,
            to_json(&sk.skill_types)?,
            sk.skill_types.len(),
        ),
        (
            bundle_skills::ACTIVE_SKILLS,
            to_json(&sk.active_skills)?,
            sk.active_skills.len(),
        ),
        (
            bundle_skills::GRANTED_EFFECTS,
            to_json(&sk.granted_effects)?,
            sk.granted_effects.len(),
        ),
        (
            bundle_skills::STAT_SETS,
            to_json(&sk.stat_sets)?,
            sk.stat_sets.len(),
        ),
        (bundle_skills::GEMS, to_json(&sk.gems)?, sk.gems.len()),
        (
            bundle_skills::GEM_EFFECTS,
            to_json(&sk.gem_effects)?,
            sk.gem_effects.len(),
        ),
        (
            bundle_skills::GEM_TAGS,
            to_json(&sk.gem_tags)?,
            sk.gem_tags.len(),
        ),
    ];
    for (path, bytes, n) in skill_files {
        put(&mut files, &mut rows, path, bytes, Some(n));
    }
    let pt = &passive_tables;
    // Every file of `bundle_passives::FILES`; the load-back refuses a
    // bundle that lacks one. The tree's rows are its groups.
    let passive_files: [(&str, Vec<u8>, usize); 7] = [
        (
            bundle_passives::CHARACTERS,
            to_json(&pt.characters)?,
            pt.characters.len(),
        ),
        (
            bundle_passives::ASCENDANCIES,
            to_json(&pt.ascendancies)?,
            pt.ascendancies.len(),
        ),
        (
            bundle_passives::OBJECT_TEMPLATES,
            to_json(&pt.object_templates)?,
            pt.object_templates.len(),
        ),
        (
            bundle_passives::PASSIVES,
            to_json(&pt.passives)?,
            pt.passives.len(),
        ),
        (
            bundle_passives::MASTERY_GROUPS,
            to_json(&pt.mastery_groups)?,
            pt.mastery_groups.len(),
        ),
        (
            bundle_passives::MASTERY_EFFECTS,
            to_json(&pt.mastery_effects)?,
            pt.mastery_effects.len(),
        ),
        (
            bundle_passives::PASSIVE_TREE,
            to_json(&pt.tree)?,
            pt.tree.groups.len(),
        ),
    ];
    for (path, bytes, n) in passive_files {
        put(&mut files, &mut rows, path, bytes, Some(n));
    }
    let pr = &property_tables;
    // Every file of `bundle_properties::FILES`; the load-back refuses a
    // bundle that lacks one.
    let property_files: [(&str, Vec<u8>, usize); 6] = [
        (
            bundle_properties::WEAPON_TYPES,
            to_json(&pr.weapon_types)?,
            pr.weapon_types.len(),
        ),
        (
            bundle_properties::ARMOUR_TYPES,
            to_json(&pr.armour_types)?,
            pr.armour_types.len(),
        ),
        (
            bundle_properties::SHIELD_TYPES,
            to_json(&pr.shield_types)?,
            pr.shield_types.len(),
        ),
        (
            bundle_properties::MONSTER_LEVELS,
            to_json(&pr.monster_levels)?,
            pr.monster_levels.len(),
        ),
        (
            bundle_properties::GAME_CONSTANTS,
            to_json(&pr.game_constants)?,
            pr.game_constants.len(),
        ),
        (
            bundle_properties::MONSTER_TYPES,
            to_json(&pr.monster_types)?,
            pr.monster_types.len(),
        ),
    ];
    for (path, bytes, n) in property_files {
        put(&mut files, &mut rows, path, bytes, Some(n));
    }

    let statdesc = StatDescManifest::from_json(&manifest_bytes).map_err(|e| e.to_string())?;
    // `AlternateTreeVersions.Name` by row, for the timeless jewels' lines.
    let tree_versions = match Table::read(read, "AlternateTreeVersions")? {
        Some(_) => text_column(read, "AlternateTreeVersions", "Name")?,
        None => Vec::new(),
    };
    let mut timeless_summary = timeless::TimelessSummary::default();
    for path in &extract.files {
        let output = statdesc
            .files
            .get(path)
            .and_then(|f| f.output.clone())
            .ok_or_else(|| format!("{path}: no output in the manifest"))?;
        // The extract's own path below its stat-description folder: PoE2
        // has files of one name in several folders.
        let name = output
            .strip_prefix(bundle::STAT_DESCRIPTIONS_DIR)
            .unwrap_or(&output);
        let target = format!("{}{name}", bundle::STAT_DESCRIPTIONS_DIR);
        if files.contains_key(&target) {
            return Err(format!(
                "{target}: two stat-description files share the name"
            ));
        }
        let mut bytes = read(&output)?;
        if let Some(expanded) = timeless::convert(&bytes, &tree_versions, &mut timeless_summary)? {
            bytes = expanded;
        }
        if granted_file.is_some() && crate::lookup::has_stem(path, "stat_descriptions") {
            bytes = granted::include_in(&bytes)?;
        }
        put(&mut files, &mut rows, &target, bytes, None);
    }
    if let Some(bytes) = granted_file {
        put(
            &mut files,
            &mut rows,
            &format!("{}{}", bundle::STAT_DESCRIPTIONS_DIR, GRANTED_FILE),
            bytes,
            None,
        );
    }

    let mut pantheon_summary = None;
    if game == "poe1" {
        if let Some(q) = properties::quality_types(read)? {
            let q: Vec<bundle_poe1::QualityType> = q
                .into_iter()
                .map(|q| bundle_poe1::QualityType {
                    id: q.id,
                    description: q.description,
                    stats: q.stats,
                })
                .collect();
            put(
                &mut files,
                &mut rows,
                bundle_poe1::QUALITY_TYPES,
                to_json(&q)?,
                Some(q.len()),
            );
        }
        if let Some(g) = grafts::rows(read)? {
            let n = g.bases.len();
            let g = BundleGrafts {
                bases: g.bases,
                levels: g.levels,
            };
            put(
                &mut files,
                &mut rows,
                bundle_poe1::GRAFTS,
                to_json(&g)?,
                Some(n),
            );
        }
        if let Some(texts) = flavour::rows(read, &poe1::FLAVOUR_PAIRS)? {
            put(
                &mut files,
                &mut rows,
                bundle_poe1::UNIQUE_FLAVOUR,
                to_json(&texts)?,
                Some(texts.len()),
            );
        }
        if let Some(texts) = tree_flavour::rows(read)? {
            let n = texts.passives.len() + texts.ascendancies.len();
            put(
                &mut files,
                &mut rows,
                bundle_poe1::TREE_FLAVOUR,
                to_json(&texts)?,
                Some(n),
            );
        }
        if !socket_caps.is_empty() {
            put(
                &mut files,
                &mut rows,
                bundle_poe1::SOCKET_CAPS,
                to_json(&socket_caps)?,
                Some(socket_caps.len()),
            );
        }
        if let Some(radii) = jewel_radii::rows(read)? {
            put(
                &mut files,
                &mut rows,
                bundle_poe1::JEWEL_RADII,
                to_json(&radii)?,
                Some(radii.len()),
            );
        }
        // Timeless jewels' extracted tables (P6-10a); PoB's results are
        // added by `timeless-pack`.
        if let Some(t) = crate::timeless::rows(read)? {
            let n = t.passives.len() + t.additions.len() + t.tree_versions.len();
            put(
                &mut files,
                &mut rows,
                loom_data::bundle::timeless::TIMELESS,
                to_json(&t)?,
                Some(n),
            );
        }
        // Tattoos and the other passive skill overrides (P6-11av).
        if let Some(t) = crate::tattoos::rows(read)? {
            let n = t.overrides.len();
            put(
                &mut files,
                &mut rows,
                loom_data::bundle::tattoos::TATTOOS,
                to_json(&t)?,
                Some(n),
            );
        }
        if let Some(c) = cluster_jewels::rows(read, extract.set.files().map(|(_, f)| f))? {
            let n = c.jewels.len() + c.skills.len() + c.specials.len() + c.slots.len();
            put(
                &mut files,
                &mut rows,
                bundle_poe1::CLUSTER_JEWELS,
                to_json(&c)?,
                Some(n),
            );
        }
        if let Some((gods, summary)) = pantheons::rows(read)? {
            put(
                &mut files,
                &mut rows,
                bundle_poe1::PANTHEONS,
                to_json(&gods)?,
                Some(gods.len()),
            );
            pantheon_summary = Some(summary);
        }
        if let Some(m) = minions::rows(read, &raw)? {
            let n = m.varieties.len();
            put(
                &mut files,
                &mut rows,
                bundle_poe1::MINIONS,
                to_json(&m)?,
                Some(n),
            );
        }
        if let Some(flasks) = flasks::rows(read)? {
            put(
                &mut files,
                &mut rows,
                bundle_poe1::FLASKS,
                to_json(&flasks)?,
                Some(flasks.len()),
            );
        }
    }

    let entries: Vec<FileEntry> = files
        .iter()
        .map(|(path, bytes)| FileEntry {
            path: path.clone(),
            sha256: hex(&Sha256::digest(bytes)),
            size: bytes.len() as u64,
        })
        .collect();
    let manifest = Manifest {
        format: bundle::CALC_FORMAT,
        // 3 since P3-8n: mods carry their implicit tags. 4 since B-2: mods
        // their affix name and level, bases their drop level and attribute
        // requirements, and `data/tags.json` (`bundle::AFFIX_SCHEMA`). 5:
        // gem levels' requirements (`GEM_LEVEL_SCHEMA`). 6: passives'
        // buffs (`PASSIVE_BUFF_SCHEMA`).
        data_schema: bundle::PASSIVE_BUFF_SCHEMA,
        game: game.clone(),
        source: provenance(&raw),
        files: entries,
        signatures: Vec::new(),
    };
    let manifest_json = to_json(&manifest)?;
    let summary = Summary {
        game,
        steam_build: manifest.source.steam_build,
        manifest_sha256: hex(&Sha256::digest(&manifest_json)),
        files: manifest
            .files
            .iter()
            .map(|f| {
                (
                    f.path.clone(),
                    FileSummary {
                        rows: rows.get(&f.path).copied(),
                        sha256: f.sha256.clone(),
                        size: f.size,
                    },
                )
            })
            .collect(),
        mods_bad_spawn_rows: bad_spawn,
        bases_tags_unknown: tags_unknown,
        dangling_references: counts.dangling.get(),
        nameless_bases_skipped: nameless,
        stat_slots_without_range: counts.stat_slots_without_range.get(),
        client_texts_missing: client_missing,
        mod_type_duplicate_names: duplicate_types,
        lookup: lookup_report,
        skills: skill_summary,
        passives: passive_summary,
        properties: property_summary,
        pantheons: pantheon_summary,
        granted_effects: granted_summary,
        timeless_lines: timeless_summary,
    };
    files.insert(bundle::MANIFEST.to_owned(), manifest_json);
    Ok((files, summary))
}

/// The tables `convert` reads for PoE1 only (the `poe1/` section and the
/// essence classes), for gate 3d.
#[cfg(test)]
const POE1_ONLY_TABLES: [&str; 6] = [
    "AlternateQualityTypes",
    "BrequelGrafts",
    "BrequelGraftGrantedSkillLevels",
    "ComponentAttributeRequirements",
    "Essences",
    "PassiveJewelRadii",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Phase 2 gate 3d: the game-specific tables the bundle reads are the
    /// ones the extractor extracts for PoE1 only (`tools/extractor/src/
    /// extract.rs`, the `*_POE1` lists; the tools cannot depend on each
    /// other, so the list is read as text).
    #[test]
    fn poe1_only_tables_should_be_in_the_extractor_poe1_lists() {
        let source = include_str!("../../extractor/src/extract.rs");
        // Each `pub const NAME: [&str; n] = [...];`, cut at its `];`.
        let lists: Vec<(&str, &str)> = source
            .split("pub const ")
            .skip(1)
            .filter_map(|c| {
                let (name, rest) = c.split_once(':')?;
                Some((name.trim(), rest.split_once("];")?.0))
            })
            .collect();
        let poe1_lists: Vec<&str> = lists
            .iter()
            .filter(|(n, _)| n.ends_with("_POE1"))
            .map(|(_, body)| *body)
            .collect();
        // No PoE1-only table is in a list extracted for both games.
        for (name, body) in lists.iter().filter(|(n, _)| {
            [
                "SPIKE_TABLES",
                "LOOKUP_TABLES",
                "SKILL_TABLES",
                "PASSIVE_TABLES",
                "ITEM_PROPERTY_TABLES",
            ]
            .contains(n)
        }) {
            for t in POE1_ONLY_TABLES {
                assert!(
                    !body.contains(&format!("\"{t}\"")),
                    "{t} is in the shared {name}"
                );
            }
        }
        let missing: Vec<&str> = POE1_ONLY_TABLES
            .into_iter()
            .filter(|t| !poe1_lists.iter().any(|l| l.contains(&format!("\"{t}\""))))
            .collect();
        assert_eq!(missing, [] as [&str; 0]);
    }

    fn table(columns: &[&str]) -> Table {
        Table {
            table: "Mods".to_owned(),
            columns: columns
                .iter()
                .map(|c| crate::extract::Column {
                    name: Some((*c).to_owned()),
                    references: None,
                })
                .collect(),
            rows: Vec::new(),
        }
    }

    #[test]
    fn stat_slot_should_read_poe1_split_ranges() {
        let t = table(&["StatsKey1", "Stat1Min", "Stat1Max"]);
        let row = serde_json::json!([4, 9, 3]);
        let slot = StatSlot::find(&t, 1).unwrap();
        assert_eq!(slot.read(row.as_array().unwrap()), (Some(4), Some((9, 3))));
    }

    #[test]
    fn stat_slot_should_read_poe2_value_pairs() {
        let t = table(&["Stat1", "Stat1Value"]);
        let row = serde_json::json!([4, [5, 8]]);
        let slot = StatSlot::find(&t, 1).unwrap();
        assert_eq!(slot.read(row.as_array().unwrap()), (Some(4), Some((5, 8))));
    }

    /// A reader of the given `tables/<name>.json` texts.
    fn reader(tables: &[(&str, &str)]) -> impl Fn(&str) -> Result<Vec<u8>, String> {
        let tables: Vec<(String, String)> = tables
            .iter()
            .map(|(n, j)| (format!("tables/{n}.json"), (*j).to_owned()))
            .collect();
        move |path: &str| {
            tables
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, j)| j.clone().into_bytes())
                .ok_or_else(|| format!("{path}: missing"))
        }
    }

    #[test]
    fn attribute_requirements_should_map_base_rows_and_skip_none() {
        let read = reader(&[(
            "ComponentAttributeRequirements",
            r#"{"table": "ComponentAttributeRequirements", "columns": [
                {"name": "BaseItemTypesKey", "references": "BaseItemTypes"},
                {"name": "ReqStr", "references": null},
                {"name": "ReqDex", "references": null},
                {"name": "ReqInt", "references": null}],
              "rows": [[4, 85, 62, 0], [5, 0, 0, 0], [null, 1, 1, 1], [9, 1, 1, 1]]}"#,
        )]);
        let ids = [None, None, None, None, Some("Base/Four"), Some("Base/Five")];
        let req = attribute_requirements(&read, &ids).unwrap();
        // Row 9 is past the table: no base, left out.
        assert_eq!(
            req.into_iter().collect::<Vec<_>>(),
            [(
                "Base/Four".to_owned(),
                AttributeRequirements {
                    strength: 85,
                    dexterity: 62,
                    intelligence: 0
                }
            )]
        );
        // The game's layout: the key is the base's ID as a string.
        let read = reader(&[(
            "ComponentAttributeRequirements",
            r#"{"table": "ComponentAttributeRequirements", "columns": [
                {"name": "BaseItemTypesKey", "references": "BaseItemTypes", "type": "string"},
                {"name": "ReqStr", "references": null},
                {"name": "ReqDex", "references": null},
                {"name": "ReqInt", "references": null}],
              "rows": [["Metadata/Items/Armours/Shields/ShieldStr1", 11, 0, 0]]}"#,
        )]);
        let req = attribute_requirements(&read, &[]).unwrap();
        assert_eq!(
            req.get("Metadata/Items/Armours/Shields/ShieldStr1")
                .map(|r| r.strength),
            Some(11)
        );
        // An extract without the table (PoE2 until checked): none.
        assert!(
            attribute_requirements(&reader(&[]), &[])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn tag_names_should_keep_tags_with_a_display_string_sorted() {
        let read = reader(&[(
            "Tags",
            r#"{"table": "Tags", "columns": [
                {"name": "Id", "references": null},
                {"name": "HASH32", "references": null},
                {"name": "DisplayString", "references": null}],
              "rows": [["life", 1, "Life"], ["default", 2, ""],
                       ["defences", 3, "Defences "], ["life", 4, "Again"]]}"#,
        )]);
        assert_eq!(
            tag_names(&read).unwrap(),
            [
                TagName {
                    id: "defences".to_owned(),
                    display: "Defences".to_owned()
                },
                TagName {
                    id: "life".to_owned(),
                    display: "Life".to_owned()
                },
            ]
        );
    }

    #[test]
    fn tag_names_should_fall_back_to_the_display_string_without_a_name_column() {
        // PoE2: the fourth column is unnamed in the schema.
        let read = reader(&[(
            "Tags",
            r#"{"table": "Tags", "columns": [
                {"name": "Id", "references": null},
                {"name": "HASH32", "references": null},
                {"name": "DisplayString", "references": null},
                {"name": null, "references": null}],
              "rows": [["boss", 1, "Boss", "Ignored"], ["life", 2, "", "Life"]]}"#,
        )]);
        assert_eq!(
            tag_names(&read).unwrap(),
            [TagName {
                id: "boss".to_owned(),
                display: "Boss".to_owned()
            }]
        );
    }

    #[test]
    fn tag_names_should_read_the_name_column_when_the_schema_has_it() {
        // PoE1: `Name` holds the mod tag names; `DisplayString` the monster
        // labels, ignored; an empty `Name` (a hidden tag) is left out.
        let read = reader(&[(
            "Tags",
            r#"{"table": "Tags", "columns": [
                {"name": "Id", "references": null},
                {"name": "HASH32", "references": null},
                {"name": "DisplayString", "references": null},
                {"name": "Name", "references": null}],
              "rows": [["life", 1, "", "Life"], ["resource", 2, "", ""],
                       ["pinnacle_boss", 3, "Pinnacle Atlas Boss", ""]]}"#,
        )]);
        assert_eq!(
            tag_names(&read).unwrap(),
            [TagName {
                id: "life".to_owned(),
                display: "Life".to_owned()
            }]
        );
    }

    #[test]
    fn column_should_take_the_first_name_the_table_has() {
        let t = table(&["ModType"]);
        assert_eq!(
            (
                column(&t, &["ModTypeKey", "ModType"]),
                column(&t, &["Nope"]).is_err()
            ),
            (Ok(0), true)
        );
    }
}
