//! Resolving a Build's item lines (Phase 2 plan, step 6; P2-6b).
//!
//! [`resolve_build`] runs the step 2 pipeline over every item of a
//! [`Build`] with the data of a validated bundle ([`BundleData`]) and
//! writes each modifier line's [`LineResolution`]. It is the harness's
//! per-item pipeline (`tools/parity-cli/src/resolve_corpus.rs`,
//! `count_item`), mapped onto the domain instead of the report:
//!
//! 1. **Base.** The import adapter names the item's base
//!    ([`ItemBaseName`]): a legacy format's naming rules stay in its
//!    adapter (plan decision 5), and this crate cannot depend on the
//!    adapter's crate. [`find_base`] gives the rows and the scope. An item
//!    without one gets [`UnresolvedReason::NoBase`] on every pending
//!    modifier line.
//! 2. **Runs.** Consecutive pending modifier lines of one section are
//!    resolved together ([`Index::resolve_lines_composed`]); any other
//!    line ends a run. A line read alone with no template is tried
//!    case-folded ([`tolerance::case_folded`]).
//! 3. **Ambiguity.** An ambiguous reading goes through the mod-row filter
//!    ([`mods::filter`]) with the base's rows, the rarity, the influences,
//!    and the first line's section and flags. One candidate left:
//!    resolved; otherwise [`UnresolvedReason::Ambiguous`] with the kept
//!    candidates' stats.
//! 4. **Split section.** A line with no template whose adjacent line of
//!    another section also has none, and which resolves with it as one
//!    two-line description ([`tolerance::split_section_with`]), takes the
//!    pair's reading: the earlier line is resolved with
//!    [`Adapted::SplitSection`], the later one continues it. The harness
//!    also pairs a line with a neighbour that resolved alone; here both
//!    halves must lack a template (a neighbour that resolved alone is
//!    skipped and the other neighbour tried), so a resolved line is never
//!    rewritten and the link is always valid (Spike B's 4 split-section
//!    lines are 2 such pairs).
//! 5. **Typed kinds.** A line still without a template is tried as a
//!    granted skill ([`Grafts::resolve`], with the gem from the bundle),
//!    then as an item property or catalyst quality
//!    ([`Properties::resolve`]).
//! 6. Anything left keeps its reason. A multi-line reading writes the
//!    result on the first line and [`LineResolution::Continues`] on the
//!    others; a multi-line reading that does not resolve gives each line
//!    the reason.
//!
//! Only [`LineResolution::Pending`] lines are touched: excluded lines keep
//! their exclusion, and a line resolved earlier keeps its result (and ends
//! a run, as any non-pending line does). No line is added, removed, or
//! changed but for its resolution, so source lines in equal source lines
//! out. Completeness is derived from the lines ([`Build::completeness`]).
//!
//! The harness's report-only details (the filter's evidence, mod backing,
//! the composed wrapper's ID, categories) are not written (P2-1 decision).
//!
//! [`Grafts::resolve`]: super::grafts::Grafts::resolve
//! [`Properties::resolve`]: super::properties::Properties::resolve

use std::collections::BTreeMap;

use loom_domain::{
    Adapted, Build, Completeness, DataVersion, Game, GemId, ItemBody, ItemId, ItemsEntry, LineKind,
    LineResolution, ModifierLine, NoBase, PropertyValue, Rarity, Resolved, StatId, StatLine,
    StatValue, TypedResolution, UnresolvedReason,
};

use super::base::{BaseError, BaseQuery, FoundBase, ItemData, find_base};
use super::bundle::{BundleData, IndexError};
use super::mods::{self, Context, LineContext};
use super::properties::PropertyMatch;
use super::tolerance;
use crate::resolve::{Candidate, Index, Outcome, RangeEnds, RawValue, ResolvedStat, Unresolved};

/// The base name an import adapter found for an item (owned
/// [`BaseQuery`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemBaseName {
    /// The name to look up.
    pub name: String,
    /// A name to look up when `name` is not a base (the adapter's own
    /// rule).
    pub fallback: Option<String>,
}

/// Why a build's items were not resolved. The build is unchanged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ResolveError {
    /// The bundle is for another game than the build.
    #[error("the build is {build:?} and the data bundle is {data:?}")]
    GameMismatch {
        /// The build's game.
        build: Game,
        /// The bundle's game.
        data: Game,
    },
    /// The build records another data bundle (ADR-010: a build is never
    /// reinterpreted with other data silently).
    #[error("the build records data {recorded:?}, not {data:?}")]
    DataVersionMismatch {
        /// The version the build records.
        recorded: DataVersion,
        /// The bundle's version.
        data: DataVersion,
    },
    /// The bundle's references did not all resolve: it was not validated.
    #[error("{skipped} data references did not resolve; validate the bundle first")]
    Unvalidated {
        /// References skipped ([`BundleData::skipped_references`]).
        skipped: usize,
    },
    /// A scope of the item rules gives no index.
    #[error(transparent)]
    Index(#[from] IndexError),
}

impl ResolveError {
    /// Stable code (ADR-014).
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::GameMismatch { .. } => "IMPORT_GAME_MISMATCH",
            Self::DataVersionMismatch { .. } => "IMPORT_DATA_VERSION_MISMATCH",
            Self::Unvalidated { .. } => "IMPORT_DATA_UNVALIDATED",
            Self::Index(e) => e.code(),
        }
    }
}

/// The data version a bundle gives a build (ADR-010).
#[must_use]
pub fn data_version(data: &BundleData<'_>) -> DataVersion {
    let b = data.bundle();
    DataVersion {
        game: b.game,
        schema_version: b.manifest.data_schema,
        steam_build: b.manifest.source.steam_build,
    }
}

/// The pipeline over one bundle: its data and the index of every scope,
/// built once.
#[derive(Debug)]
pub struct Resolver<'d, 'b> {
    data: &'d BundleData<'b>,
    indexes: BTreeMap<&'b str, Index<'b>>,
}

impl<'d, 'b> Resolver<'d, 'b> {
    /// Builds every scope's index.
    ///
    /// # Errors
    /// [`ResolveError::Unvalidated`] when references were skipped, and
    /// [`ResolveError::Index`] when a scope does not build.
    pub fn new(data: &'d BundleData<'b>) -> Result<Self, ResolveError> {
        let skipped = data.skipped_references();
        if skipped > 0 {
            return Err(ResolveError::Unvalidated { skipped });
        }
        Ok(Self {
            data,
            indexes: data.indexes()?,
        })
    }

    /// Resolves the pending modifier lines of every item of `build`
    /// (module docs) and records the bundle's data version on it.
    /// `base_of` is the import adapter's base name of an item, or its
    /// stable reason for naming none ([`NoBase::Unnamed`]).
    ///
    /// # Errors
    /// [`ResolveError::GameMismatch`] and
    /// [`ResolveError::DataVersionMismatch`]; the build is then unchanged.
    pub fn resolve_build(
        &self,
        build: &mut Build,
        base_of: impl FnMut(&ItemBody) -> Result<ItemBaseName, String>,
    ) -> Result<Completeness, ResolveError> {
        self.resolve_build_ranged(build, base_of)
            .map(|(completeness, _)| completeness)
    }

    /// [`Resolver::resolve_build`], also giving the exact ends of every
    /// range the call resolved ([`BuildRangeEnds`]), for a host that
    /// settles rolled values (P3-8b). A line resolved before the call
    /// (a build document read with its resolutions) has none.
    ///
    /// # Errors
    /// As [`Resolver::resolve_build`].
    pub fn resolve_build_ranged(
        &self,
        build: &mut Build,
        mut base_of: impl FnMut(&ItemBody) -> Result<ItemBaseName, String>,
    ) -> Result<(Completeness, BuildRangeEnds), ResolveError> {
        let version = data_version(self.data);
        if build.game() != version.game {
            return Err(ResolveError::GameMismatch {
                build: build.game(),
                data: version.game,
            });
        }
        match &build.data {
            Some(recorded) if *recorded != version => {
                return Err(ResolveError::DataVersionMismatch {
                    recorded: recorded.clone(),
                    data: version,
                });
            }
            Some(_) => {}
            None => build.data = Some(version),
        }
        let mut ends = BuildRangeEnds::new();
        for entry in build.items.entries.typed_mut() {
            if let ItemsEntry::Item(item) = entry {
                let base = base_of(&item.body);
                let item_ends =
                    self.resolve_item_ranged(&mut item.body, base.as_ref().map_err(String::as_str));
                if !item_ends.is_empty() {
                    ends.insert(item.id, item_ends);
                }
            }
        }
        self.resolve_custom_modifiers(build);
        Ok((build.completeness(), ends))
    }

    /// Resolves the pending custom modifier lines of every config set: its
    /// blocks' (P3-12c) and its inputs' (PoB's legacy `customMods`, P3-12d).
    /// A planner applies such a line to the character, as PoB adds the
    /// parsed line to the config's modifiers
    /// (`Classes/ConfigTab.lua`, `BuildModList`): each line is read alone
    /// in the default scope, with the case-folding tolerance item lines
    /// have. A ranged value stays a range. With no item base, the item
    /// filter cannot settle an ambiguous line; the reading is kept when it
    /// is the only global one (no stat local to an item) a mod row of an
    /// item domain backs
    /// ([`BundleData::item_domains`], P3-12j: "Onslaught" renders both
    /// the character's stat and a flask's display stat, which no mod row
    /// carries), else the line stays ambiguous. This is a prior, not
    /// PoB's parse: a player's custom line is read as something an item
    /// could carry. It never takes a local reading, needs exactly one kept
    /// reading, and is checked against PoB only by the fixtures and the
    /// public and corpus runs (`docs/phase-3/config-inputs.md`, "P3-12j").
    fn resolve_custom_modifiers(&self, build: &mut Build) {
        let scope = self.data.item_rules().default_scope.as_str();
        // `new` indexes every scope; were the default one not, the lines
        // would stay pending, which calc reports.
        let Some(index) = self.indexes.get(scope) else {
            return;
        };
        for set in build.config.sets.typed_mut() {
            let blocks = set.custom_modifiers.iter_mut().flat_map(|b| &mut b.lines);
            // A config input's lines (PoB's legacy `customMods`, P3-12d)
            // are read the same way.
            let inputs = set.inputs.typed_mut().flat_map(|i| &mut i.lines);
            for line in blocks.chain(inputs) {
                if line.resolution == LineResolution::Pending {
                    line.resolution = self.resolve_custom_line(index, &line.text);
                }
            }
        }
    }

    /// One custom modifier line as [`Resolver::resolve_build`] reads it
    /// (`text` as the build holds it: escapes stripped and trimmed), for
    /// checks against PoB's parse (`docs/phase-3/custom-lines.md`).
    #[must_use]
    pub fn resolve_custom_text(&self, text: &str) -> LineResolution {
        let scope = self.data.item_rules().default_scope.as_str();
        self.indexes.get(scope).map_or(
            LineResolution::Unresolved(UnresolvedReason::NoTemplate),
            |index| self.resolve_custom_line(index, text),
        )
    }

    /// One custom modifier line, alone, in `index`'s scope; with PoE1
    /// data, a line with no single reading is then tried as a curated
    /// pattern, then (with no template) as a note
    /// ([`super::poe1::custom`], ADR-015 Amendment 2: PoB's custom lines,
    /// read as its PoE1 parser reads them).
    fn resolve_custom_line(&self, index: &Index<'_>, text: &str) -> LineResolution {
        let resolution = self.resolve_custom_stats(index, text);
        // A pattern is tried when no description gives one reading: no
        // template, or several ("20% more Damage" renders three unique
        // `_final` stats, none of which PoB reads).
        let unread = matches!(
            resolution,
            LineResolution::Unresolved(
                UnresolvedReason::NoTemplate | UnresolvedReason::Ambiguous(_)
            )
        );
        let poe1 = self.data.bundle().manifest.game() == Some(Game::Poe1);
        if !unread || !poe1 {
            return resolution;
        }
        if let Some(typed) = super::poe1::custom::pattern(text) {
            return LineResolution::Resolved {
                result: Resolved::Typed(typed),
                adapted: None,
            };
        }
        // ADR-015 Amendment 5 (accepted 2026-11-30): a line still unread is
        // read again in the reviewed table's current wording, as an item
        // line is (Amendment 3), before it can be a note.
        if let Some(current) = super::poe1::reword::reword(text)
            && let LineResolution::Resolved {
                result: result @ Resolved::Stats(_),
                ..
            } = self.resolve_custom_stats(index, &current)
        {
            return LineResolution::Resolved {
                result,
                adapted: Some(Adapted::Reworded),
            };
        }
        if resolution != LineResolution::Unresolved(UnresolvedReason::NoTemplate) {
            return resolution;
        }
        let keystone = |t: &str| {
            self.data.bundle().passives.as_ref().is_some_and(|p| {
                p.passives
                    .iter()
                    .any(|n| n.keystone && n.name.eq_ignore_ascii_case(t))
            })
        };
        if super::poe1::custom::is_note(text, keystone) {
            return LineResolution::Resolved {
                result: Resolved::Typed(TypedResolution::CustomNote),
                adapted: None,
            };
        }
        resolution
    }

    /// One custom modifier line through the stat descriptions.
    fn resolve_custom_stats(&self, index: &Index<'_>, text: &str) -> LineResolution {
        let Some(composed) = index
            .resolve_lines_composed(&[text], self.data.compositions())
            .into_iter()
            .next()
        else {
            return LineResolution::Unresolved(UnresolvedReason::NoTemplate);
        };
        let mut resolution = composed.resolution;
        let mut adapted = None;
        if let Some(folded) =
            tolerance::case_folded(index, text, &resolution, composed.composition.is_some())
        {
            resolution = folded;
            adapted = Some(Adapted::CaseFolded);
        } else if let Some(signed) =
            tolerance::sign_added(index, text, &resolution, composed.composition.is_some())
        {
            resolution = signed;
            adapted = Some(Adapted::SignAdded);
        }
        match &resolution.outcome {
            // Only a one-line description: the block's lines are read alone.
            Outcome::Resolved(c) if resolution.lines == 1 => LineResolution::Resolved {
                result: Resolved::Stats(stats(&c.stats)),
                adapted,
            },
            Outcome::Resolved(_) => LineResolution::Unresolved(UnresolvedReason::NoTemplate),
            Outcome::Ambiguous(cs) => {
                // The readings an item's mod row could carry (P3-12j).
                let (mods, domains) = (self.data.mods(), self.data.item_domains());
                let kept: Vec<&Candidate> = cs
                    .iter()
                    .filter(|c| mods.backed_in(&c.stats, domains))
                    .collect();
                match kept.as_slice() {
                    [one] if resolution.lines == 1 => LineResolution::Resolved {
                        result: Resolved::Stats(stats(&one.stats)),
                        adapted,
                    },
                    _ => LineResolution::Unresolved(UnresolvedReason::Ambiguous(
                        cs.iter().map(stat_ids).collect(),
                    )),
                }
            }
            Outcome::Unresolved(u) => LineResolution::Unresolved(reason(u)),
        }
    }

    /// Resolves the pending modifier lines of one item (module docs), with
    /// the adapter's base name or its reason for naming none. Unlike
    /// [`Resolver::resolve_build`], it checks neither the game nor the data
    /// version, and records nothing on a build: the caller vouches that the
    /// item belongs to a build of the bundle's game.
    pub fn resolve_item(&self, body: &mut ItemBody, base: Result<&ItemBaseName, &str>) {
        self.resolve_item_ranged(body, base);
    }

    /// [`Resolver::resolve_item`], also giving the exact ends of the
    /// ranges it resolved ([`LineRangeEnds`]).
    pub fn resolve_item_ranged(
        &self,
        body: &mut ItemBody,
        base: Result<&ItemBaseName, &str>,
    ) -> LineRangeEnds {
        // A `{custom}` line is the player's text, applied as PoB applies
        // it (`Classes/Item.lua`: `BuildModList` takes every mod line,
        // custom or not; a line its parser does not read whole adds
        // nothing). So it is read as any line of the item, and stays a
        // reason only when it does not resolve (maintainer decision
        // 2026-11-20; `docs/phase-6/stat-mop-up.md`, "P6-11fh"). The
        // import keeps the exclusion, so a document saved before reads
        // the same.
        for line in &mut body.lines {
            if let LineKind::Modifier(m) = &mut line.kind
                && m.resolution == LineResolution::Excluded(loom_domain::Exclusion::Custom)
            {
                m.resolution = LineResolution::Pending;
            }
        }
        let found = match base {
            Err(reason) => Err(NoBase::Unnamed(reason.to_owned())),
            Ok(b) => find_base(
                self.data,
                BaseQuery {
                    name: &b.name,
                    fallback: b.fallback.as_deref(),
                },
            )
            .map_err(|e| match e {
                BaseError::NotABase => NoBase::NotFound,
                BaseError::ScopeConflict => NoBase::ScopeConflict,
            }),
        };
        let (written, ends) = match found {
            Err(reason) => (
                body.modifiers()
                    .filter(|(_, m)| m.resolution == LineResolution::Pending)
                    .map(|(n, _)| {
                        (
                            n,
                            LineResolution::Unresolved(UnresolvedReason::NoBase(reason.clone())),
                        )
                    })
                    .collect(),
                LineRangeEnds::new(),
            ),
            Ok(found) => match self.indexes.get(found.scope) {
                Some(index) => self.resolve_lines(body, &found, index),
                // Every rule scope is indexed by `new`; were one not, the
                // lines would stay pending, which is quarantined.
                None => (BTreeMap::new(), LineRangeEnds::new()),
            },
        };
        for (n, resolution) in written {
            if let Some(LineKind::Modifier(m)) = body.lines.get_mut(n).map(|l| &mut l.kind) {
                m.resolution = resolution;
            }
        }
        debug_assert!(body.check_links().is_ok(), "resolve_item broke a link");
        ends
    }

    /// Every pending modifier line's resolution, by line index, and the
    /// exact ends of their ranges; reads the body as read (`split_section`
    /// needs it so).
    fn resolve_lines(
        &self,
        body: &ItemBody,
        found: &FoundBase<'_>,
        index: &Index<'_>,
    ) -> (BTreeMap<usize, LineResolution>, LineRangeEnds) {
        let rules = &self.data.item_rules().mods;
        let ctx = Context {
            rules,
            mods: self.data.mods(),
            bases: found.rows,
            unique: body.rarity.is_none_or(Rarity::is_unique),
            influences: body
                .influences()
                .filter_map(|id| rules.influence_value(id))
                .collect(),
        };
        let mut out = Lines::default();
        // One run of the selected lines and one of the lines of variants
        // not selected: each runs on past the other's, so the selected
        // lines around another variant's can be one multi-line description
        // (a Timeless jewel's conqueror line and its "Passives in radius are
        // Conquered by" line, with the other conquerors' lines between them;
        // P6-10a). Both break at any other line and at a section change.
        let (mut other, mut selected): (Vec<(usize, &ModifierLine)>, Vec<_>) =
            (Vec::new(), Vec::new());
        for (n, line) in body.lines.iter().enumerate() {
            match &line.kind {
                LineKind::Modifier(m) if m.resolution == LineResolution::Pending => {
                    let run = if m.selected {
                        &mut selected
                    } else {
                        &mut other
                    };
                    if run
                        .last()
                        .is_some_and(|(_, prev)| prev.section != m.section)
                    {
                        self.resolve_run(&ctx, index, &std::mem::take(run), &mut out);
                    }
                    run.push((n, m));
                }
                // A resolved modifier line (a typed kind) breaks only its
                // own selection's run, as before for the selected lines.
                LineKind::Modifier(m) => {
                    let run = if m.selected {
                        &mut selected
                    } else {
                        &mut other
                    };
                    self.resolve_run(&ctx, index, &std::mem::take(run), &mut out);
                }
                _ => {
                    for run in [&mut other, &mut selected] {
                        self.resolve_run(&ctx, index, &std::mem::take(run), &mut out);
                    }
                }
            }
        }
        for run in [&other, &selected] {
            self.resolve_run(&ctx, index, run, &mut out);
        }
        out.pair_split_sections(index, body);
        self.typed_kinds(found.name, &mut out);
        if self.data.bundle().manifest.game() == Some(Game::Poe1) {
            self.reworded(&ctx, index, body, &mut out);
            self.numbered(index, &mut out);
            self.item_notes(&mut out);
        }
        out.finish()
    }

    /// Resolves one run of consecutive pending lines of one section.
    fn resolve_run(
        &self,
        ctx: &Context<'_>,
        index: &Index<'_>,
        run: &[(usize, &ModifierLine)],
        out: &mut Lines,
    ) {
        let texts: Vec<&str> = run.iter().map(|(_, m)| m.text.as_str()).collect();
        let compositions = self.data.compositions();
        let mut at = 0;
        for composed in index.resolve_lines_composed(&texts, compositions) {
            let mut resolution = composed.resolution;
            let mut adapted = None;
            if let Some(folded) = texts.get(at).and_then(|t| {
                tolerance::case_folded(index, t, &resolution, composed.composition.is_some())
            }) {
                resolution = folded;
                adapted = Some(Adapted::CaseFolded);
            } else if let Some(signed) = texts.get(at).and_then(|t| {
                tolerance::sign_added(index, t, &resolution, composed.composition.is_some())
            }) {
                resolution = signed;
                adapted = Some(Adapted::SignAdded);
            }
            let start = at;
            at += resolution.lines;
            let Some(&(first, first_line)) = run.get(start) else {
                continue;
            };
            let covered: Vec<usize> = run
                .iter()
                .skip(start)
                .take(resolution.lines)
                .map(|(n, _)| *n)
                .collect();
            let state = match &resolution.outcome {
                Outcome::Resolved(c) => Ok(c.stats.as_slice()),
                Outcome::Ambiguous(cs) => {
                    let kept = mods::filter(ctx, &LineContext::of(first_line), cs).kept;
                    match kept.as_slice() {
                        [one] if let Some(c) = cs.get(*one) => Ok(c.stats.as_slice()),
                        _ => Err(UnresolvedReason::Ambiguous(
                            kept.iter()
                                .filter_map(|i| cs.get(*i))
                                .map(stat_ids)
                                .collect(),
                        )),
                    }
                }
                Outcome::Unresolved(Unresolved::NoTemplate) if covered.len() == 1 => {
                    out.no_template.insert(first, resolution.line.clone());
                    continue;
                }
                Outcome::Unresolved(u) => Err(reason(u)),
            };
            match state {
                Ok(read) => out.resolved_stats(&covered, read, adapted),
                Err(reason) => {
                    if matches!(reason, UnresolvedReason::Ambiguous(_)) && covered.len() == 1 {
                        out.ambiguous.insert(first, resolution.line.clone());
                    }
                    for n in covered {
                        out.done
                            .insert(n, LineResolution::Unresolved(reason.clone()));
                    }
                }
            }
        }
        // `resolve_lines` covers every line; a line it did not would stay
        // pending (quarantined), never lost.
    }

    /// Step 5: granted skills, then properties, for lines still without a
    /// template.
    fn typed_kinds(&self, base: &str, out: &mut Lines) {
        let data = self.data;
        let typed: Vec<(usize, TypedResolution)> = out
            .no_template
            .iter()
            .filter_map(|(n, text)| {
                let skill = data.grafts().resolve(base, text).and_then(|g| {
                    // The validator checks every graft's gem
                    // (`BUNDLE_DANGLING_REF`), and `BundleData` maps every
                    // graft it reads, so a resolved graft always has one.
                    let gem = data.granted_gem(&g.graft.id);
                    debug_assert!(gem.is_some(), "graft {} has no gem", g.graft.id);
                    let gem = gem?;
                    Some(TypedResolution::GrantedSkill {
                        source: g.graft.id,
                        gem: GemId::new(gem),
                        level: g.level,
                    })
                });
                skill
                    .or_else(|| data.properties().resolve(text).map(property))
                    .map(|t| (*n, t))
            })
            .collect();
        for (n, t) in typed {
            out.no_template.remove(&n);
            out.resolved(&[n], Resolved::Typed(t), None);
        }
    }

    /// Step 6 (PoE1; ADR-015 Amendment 3): a line still without a template,
    /// or read alone as ambiguous, whose template the reviewed table (or
    /// rule) accepts is read again in its current wording, with the same
    /// numbers, alone; it resolves only as a one-line description, through
    /// the same mod filter as any line. An ambiguous line keeps its reason
    /// unless the current wording reads.
    fn reworded(&self, ctx: &Context<'_>, index: &Index<'_>, body: &ItemBody, out: &mut Lines) {
        let compositions = self.data.compositions();
        let found: Vec<(usize, Vec<ResolvedStat>)> = out
            .no_template
            .iter()
            .chain(&out.ambiguous)
            .filter_map(|(&n, text)| {
                let current = super::poe1::reword::reword(text)?;
                let composed = index
                    .resolve_lines_composed(&[current.as_str()], compositions)
                    .into_iter()
                    .next()?;
                // Case-folded as a line read alone is (step 2): PoB writes
                // "supported by" where 3.30 writes "Supported by" (the 1.0
                // data run).
                let resolution = tolerance::case_folded(
                    index,
                    &current,
                    &composed.resolution,
                    composed.composition.is_some(),
                )
                .unwrap_or(composed.resolution);
                if resolution.lines != 1 {
                    return None;
                }
                let read = match resolution.outcome {
                    Outcome::Resolved(c) => c.stats,
                    Outcome::Ambiguous(cs) => {
                        let LineKind::Modifier(m) = &body.lines.get(n)?.kind else {
                            return None;
                        };
                        let kept = mods::filter(ctx, &LineContext::of(m), &cs).kept;
                        match kept.as_slice() {
                            [one] => cs.into_iter().nth(*one)?.stats,
                            _ => return None,
                        }
                    }
                    Outcome::Unresolved(_) => return None,
                };
                Some((n, read))
            })
            .collect();
        for (n, read) in found {
            out.no_template.remove(&n);
            out.ambiguous.remove(&n);
            out.resolved_stats(&[n], &read, Some(Adapted::Reworded));
        }
    }

    /// Step 6b (PoE1; the 1.0 data run): a line still read alone as
    /// ambiguous between the stats of one numbered family
    /// ([`super::poe1::numbered`]: a Putrid Seed's anointments) is that
    /// family's next number, in the item's line order, as the game and PoB
    /// number them.
    fn numbered(&self, index: &Index<'_>, out: &mut Lines) {
        let compositions = self.data.compositions();
        let mut next: BTreeMap<&'static str, u32> = BTreeMap::new();
        let mut found = Vec::new();
        for (&n, text) in &out.ambiguous {
            let Some(composed) = index
                .resolve_lines_composed(&[text.as_str()], compositions)
                .into_iter()
                .next()
            else {
                continue;
            };
            let mut resolution = composed.resolution;
            let mut adapted = None;
            if let Some(folded) =
                tolerance::case_folded(index, text, &resolution, composed.composition.is_some())
            {
                resolution = folded;
                adapted = Some(Adapted::CaseFolded);
            }
            let Outcome::Ambiguous(cs) = &resolution.outcome else {
                continue;
            };
            if resolution.lines != 1 {
                continue;
            }
            let Some(family) = super::poe1::numbered::family(cs) else {
                continue;
            };
            let k = next.entry(family).or_insert(0);
            *k += 1;
            if let Some(read) = super::poe1::numbered::numbered(cs, family, *k) {
                found.push((n, read, adapted));
            }
        }
        for (n, read, adapted) in found {
            out.ambiguous.remove(&n);
            out.resolved_stats(&[n], &read, adapted);
        }
    }

    /// Step 7 (PoE1; ADR-015 Amendment 3, "Decided 2026-11-26"): a line
    /// still without a template that is a label, not a modifier (no
    /// digit, none of the modifier words, not a keystone's name: an
    /// author's note, a name), is a note with no effect, shown and kept
    /// for export, never a reason ([`super::poe1::custom::is_label`]).
    fn item_notes(&self, out: &mut Lines) {
        let keystone = |t: &str| {
            self.data.bundle().passives.as_ref().is_some_and(|p| {
                p.passives
                    .iter()
                    .any(|n| n.keystone && n.name.eq_ignore_ascii_case(t))
            })
        };
        let notes: Vec<usize> = out
            .no_template
            .iter()
            .filter(|(_, text)| super::poe1::custom::is_label(text, keystone))
            .map(|(&n, _)| n)
            .collect();
        for n in notes {
            out.no_template.remove(&n);
            out.resolved(&[n], Resolved::Typed(TypedResolution::CustomNote), None);
        }
    }
}

/// Resolves a build with a bundle's data ([`Resolver`]; module docs).
///
/// # Errors
/// [`ResolveError`]; the build is then unchanged.
pub fn resolve_build(
    build: &mut Build,
    data: &BundleData<'_>,
    base_of: impl FnMut(&ItemBody) -> Result<ItemBaseName, String>,
) -> Result<Completeness, ResolveError> {
    Resolver::new(data)?.resolve_build(build, base_of)
}

/// The exact ends of a resolved line's ranges, one per stat of its
/// resolution in order (`None`: not a range, or an end that is not one
/// raw value), by line index; only lines with at least one.
pub type LineRangeEnds = BTreeMap<usize, Vec<Option<RangeEnds>>>;

/// [`LineRangeEnds`] by item; only items with at least one.
pub type BuildRangeEnds = BTreeMap<ItemId, LineRangeEnds>;

/// The resolutions of one item while they are worked out.
#[derive(Debug, Default)]
struct Lines {
    /// Decided lines.
    done: BTreeMap<usize, LineResolution>,
    /// Lines read alone with no template, with their normalized text;
    /// steps 4 and 5 may still resolve them.
    no_template: BTreeMap<usize, String>,
    /// Lines read alone as ambiguous, with their normalized text; step 6
    /// may still read them reworded (3.30's granted-effect lines, D2e).
    ambiguous: BTreeMap<usize, String>,
    /// The ranges' exact ends of decided lines.
    ends: LineRangeEnds,
}

impl Lines {
    /// [`Lines::resolved`] with stats read from the line, keeping their
    /// ranges' exact ends on the first line.
    fn resolved_stats(
        &mut self,
        covered: &[usize],
        read: &[ResolvedStat],
        adapted: Option<Adapted>,
    ) {
        let ends: Vec<Option<RangeEnds>> = read
            .iter()
            .map(|s| match s.value {
                RawValue::Ranged(_, ends) => ends,
                _ => None,
            })
            .collect();
        if let (Some(&first), true) = (covered.first(), ends.iter().any(Option::is_some)) {
            self.ends.insert(first, ends);
        }
        self.resolved(covered, Resolved::Stats(stats(read)), adapted);
    }

    /// `result` on the first line of `covered`, the others continuing it.
    fn resolved(&mut self, covered: &[usize], result: Resolved, adapted: Option<Adapted>) {
        let Some((&first, rest)) = covered.split_first() else {
            return;
        };
        self.done
            .insert(first, LineResolution::Resolved { result, adapted });
        for n in rest {
            self.done
                .insert(*n, LineResolution::Continues { line: first });
        }
    }

    /// Step 4: pairs of adjacent no-template lines of two sections that
    /// resolve as one two-line description.
    fn pair_split_sections(&mut self, index: &Index<'_>, body: &ItemBody) {
        let lines: Vec<usize> = self.no_template.keys().copied().collect();
        for n in lines {
            if !self.no_template.contains_key(&n) {
                continue; // Taken by an earlier pair.
            }
            let pairs = |o: usize| self.no_template.contains_key(&o);
            let Some((other, r)) = tolerance::split_section_with(index, body, n, pairs) else {
                continue;
            };
            let Outcome::Resolved(c) = &r.outcome else {
                continue;
            };
            self.no_template.remove(&n);
            self.no_template.remove(&other);
            let pair = [n.min(other), n.max(other)];
            self.resolved_stats(&pair, &c.stats, Some(Adapted::SplitSection));
        }
    }

    /// Every decided line, the rest having no template, and the ranges'
    /// exact ends.
    fn finish(mut self) -> (BTreeMap<usize, LineResolution>, LineRangeEnds) {
        for n in std::mem::take(&mut self.no_template).into_keys() {
            self.done
                .insert(n, LineResolution::Unresolved(UnresolvedReason::NoTemplate));
        }
        (self.done, self.ends)
    }
}

fn reason(u: &Unresolved) -> UnresolvedReason {
    match u {
        Unresolved::NoTemplate => UnresolvedReason::NoTemplate,
        Unresolved::NoVariantFits(_) => UnresolvedReason::NoVariantFits,
        Unresolved::OnlyShadowed => UnresolvedReason::OnlyShadowed,
    }
}

fn stat_ids(c: &Candidate) -> Vec<StatId> {
    c.stats.iter().map(|s| StatId::new(&s.stat)).collect()
}

fn stats(stats: &[ResolvedStat]) -> Vec<StatLine> {
    stats
        .iter()
        .map(|s| StatLine {
            stat: StatId::new(&s.stat),
            value: value(&s.value),
        })
        .collect()
}

fn value(v: &RawValue) -> StatValue {
    match v {
        RawValue::Exact(s) => StatValue::Exact {
            min: s.min,
            max: s.max,
        },
        RawValue::Ranged(s, _) => StatValue::Ranged {
            min: s.min,
            max: s.max,
        },
        RawValue::Hidden { assumed, .. } => StatValue::Hidden { assumed: *assumed },
        RawValue::Lookup(keys) => StatValue::Lookup(keys.clone()),
    }
}

/// A property match on the domain (P2-2d decisions): a template or a
/// label is an item property; a quality type is a catalyst quality when it
/// has stats, else an item property with the quality as its one value.
fn property(p: PropertyMatch) -> TypedResolution {
    match p {
        PropertyMatch::Template { property, values } => TypedResolution::ItemProperty {
            property,
            values: values
                .into_iter()
                .map(|(slot, text)| PropertyValue { slot, text })
                .collect(),
        },
        PropertyMatch::Label { property, value } => TypedResolution::ItemProperty {
            property,
            values: vec![PropertyValue {
                slot: 0,
                text: value,
            }],
        },
        PropertyMatch::Quality {
            quality_type,
            stats,
            quality,
        } if stats.is_empty() => TypedResolution::ItemProperty {
            property: quality_type,
            values: vec![PropertyValue {
                slot: 0,
                text: quality,
            }],
        },
        PropertyMatch::Quality {
            quality_type,
            stats,
            quality,
        } => TypedResolution::CatalystQuality {
            quality_type,
            stats: stats
                .into_iter()
                .map(|(stat, v)| StatLine {
                    stat: StatId::new(stat),
                    value: StatValue::Exact { min: v, max: v },
                })
                .collect(),
            quality,
        },
    }
}
