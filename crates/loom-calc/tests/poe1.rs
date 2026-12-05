//! The Path of Exile character fields end to end (Phase 3 plan, step 6):
//! attributes, life, mana, energy shield, unreserved life and mana, from
//! the class, per-level growth, passives, mastery effects, items, and
//! jewels; and a reason for each thing not modelled yet, never a silent
//! value.
//!
//! The expected values follow PoB v2.67.2's formulas (module docs of
//! `loom_calc::poe1::phases`); the mechanic fixtures check the same
//! against the oracle (`docs/phase-3/character-fields.md`).

use loom_calc::poe1::{Poe1Data, Poe1Field, Pool};
use loom_calc::{
    ArmourBase, BaseName, CalcData, CalcInput, CalcOptions, CalcResult, CharacterBase, DamageType,
    Field, FieldState, IndeterminateReason, ItemBase, LineValues, Node, PassiveState, Range,
    Scaling, Source, StatAmount, StateKind, Term, UnsupportedReason, WeaponBase, calculate,
};
use loom_data::bundle::poe1::{Flask, Pantheon, PantheonSoul};
use loom_domain::poe1::Poe1Choices;
use loom_domain::{
    Attribute, Build, ClassId, ConfigInput, ConfigSet, ConfigSetId, ConfigValue, DataVersion, Game,
    GameSpecific, Gem, Item, ItemBody, ItemId, ItemLine, ItemSet, ItemSetId, ItemsEntry,
    JewelSocket, LineKind, LineResolution, MasteryEffect, ModSection, ModifierLine, NodeId,
    Ordered, PassiveSpec, Resolved, SkillSet, SkillSetId, SlotEntry, SlotId, SocketGroup, Sourced,
    SpecId, StatId, StatLine, StatValue, TreeVersion,
};

// ---------------------------------------------------------------- helpers

fn amount(stat: &str, value: i64) -> StatAmount {
    StatAmount {
        stat: stat.to_owned(),
        value,
    }
}

/// The class start of the small tree: linked to passives 1 to 4; passive
/// 5 is linked to nothing, and 6 is a cluster jewel socket linked to
/// nothing (as one inside a subgraph).
const START: u32 = 100;

/// A small table: the Witch (as the game's characters table), the
/// per-level constants of `Character.ot`, passives 1 to 5 and the start,
/// mastery effect 77.
struct Data {
    passives: Vec<(u32, Vec<StatAmount>)>,
    masteries: Vec<(u32, Vec<StatAmount>)>,
    /// The pantheon (P3-12g): `None` as data without the table.
    pantheons: Option<Vec<Pantheon>>,
    /// Flask bases (P6-4b): `None` as data without the table.
    flasks: Option<Vec<Flask>>,
}

/// Made-up flask bases (P6-4b): a utility flask with a positive buff, one
/// with a negative buff, and a life flask.
fn flask_bases() -> Vec<Flask> {
    let flask = |name: &str, life: i64, stats: &[(&str, i64)]| Flask {
        base: format!("Test/Flasks/{name}"),
        name: name.to_owned(),
        life,
        mana: 0,
        duration: 50,
        buff: (!stats.is_empty()).then(|| "test_buff".to_owned()),
        stats: stats.iter().map(|(s, v)| ((*s).to_owned(), *v)).collect(),
    };
    vec![
        flask(
            "Test Fire Flask",
            0,
            &[("base_fire_damage_resistance_%", 40)],
        ),
        flask(
            "Test Cold Flask",
            0,
            &[("base_cold_damage_resistance_%", -10)],
        ),
        flask("Test Life Flask", 100, &[]),
    ]
}

/// Two made-up gods: a major one whose souls hold a mapped stat (life), a
/// `NoEffect` one, and an upgrade; a minor one with a stat the mapping
/// does not know.
fn gods() -> Vec<Pantheon> {
    let soul = |name: &str, stats: &[(&str, i64)]| PantheonSoul {
        name: name.to_owned(),
        stats: stats.iter().map(|(s, v)| ((*s).to_owned(), *v)).collect(),
    };
    vec![
        Pantheon {
            id: "TestMajor".to_owned(),
            major: true,
            souls: vec![
                soul(
                    "Soul of Test",
                    &[("base_maximum_life", 10), ("chaos_damage_taken_+%", -5)],
                ),
                soul("Test Upgrade", &[("base_maximum_life", 5)]),
            ],
        },
        Pantheon {
            id: "TestMinor".to_owned(),
            major: false,
            souls: vec![soul(
                "Soul of Minor",
                &[("keystone_unknown_to_the_mapping", 1)],
            )],
        },
    ]
}

impl Data {
    fn new() -> Self {
        Self {
            passives: vec![
                (
                    1,
                    vec![
                        amount("base_maximum_life", 10),
                        amount("maximum_life_+%", 8),
                    ],
                ),
                (2, vec![amount("additional_intelligence", 10)]),
                (3, vec![amount("keystone_unknown_to_the_mapping", 1)]),
                (4, vec![]),
                (5, vec![amount("base_maximum_life", 50)]),
                (6, vec![]),
                (START, vec![]),
            ],
            masteries: vec![(77, vec![amount("maximum_mana_+%", 10)])],
            pantheons: Some(gods()),
            flasks: Some(flask_bases()),
        }
    }
}

fn version() -> DataVersion {
    DataVersion {
        game: Game::Poe1,
        schema_version: 2,
        steam_build: Some(1),
    }
}

impl CalcData for Data {
    fn data_version(&self) -> DataVersion {
        version()
    }
    fn character(&self, class: &str) -> Option<CharacterBase> {
        (class == "Witch").then_some(CharacterBase {
            base_life: 38,
            base_mana: 34,
            strength: 14,
            dexterity: 14,
            intelligence: 32,
        })
    }
    fn character_constant(&self, stat: &str) -> Option<i64> {
        match stat {
            "life_per_level" => Some(12),
            "mana_per_level" => Some(6),
            "base_maximum_all_resistances_%" | "maximum_block_%" | "base_maximum_spell_block_%" => {
                Some(75)
            }
            "base_evasion_rating" => Some(15),
            // 1.75% of mana per second (P6-10b).
            "mana_regeneration_rate_per_minute_%" => Some(105),
            // 33.3% of energy shield per second (P6-10b).
            "energy_shield_recharge_rate_per_minute_%" => Some(2000),
            // The largest damage reduction (P6-10b part 5).
            "maximum_physical_damage_reduction_%" => Some(90),
            // The leech caps (P6-10b part 7).
            "maximum_life_leech_rate_%_per_minute" | "maximum_mana_leech_rate_%_per_minute" => {
                Some(1200)
            }
            "maximum_energy_shield_leech_rate_%_per_minute" => Some(600),
            // Three endurance charges, 4% damage reductions each (P6-11bq).
            "max_endurance_charges" => Some(3),
            "physical_damage_reduction_%_per_endurance_charge"
            | "elemental_damage_reduction_%_per_endurance_charge" => Some(4),
            "maximum_life_leech_amount_per_leech_%_max_life"
            | "maximum_mana_leech_amount_per_leech_%_max_mana"
            | "maximum_energy_shield_leech_amount_per_leech_%_max_energy_shield" => Some(10),
            _ => None,
        }
    }
    fn monster_constant(&self, _: &str) -> Option<i64> {
        None
    }
    fn item_base(&self, name: &str) -> Option<ItemBase> {
        let range = |min, max| Range { min, max };
        match name {
            // An armour base with a range, and an energy shield one.
            "Test Plate" => Some(ItemBase::Armour(ArmourBase {
                armour: range(100, 120),
                ..ArmourBase::default()
            })),
            "Test Robe" => Some(ItemBase::Armour(ArmourBase {
                energy_shield: range(50, 50),
                evasion: range(10, 20),
                ..ArmourBase::default()
            })),
            "Test Shield" => Some(ItemBase::Armour(ArmourBase {
                armour: range(10, 10),
                block: Some(24),
                ..ArmourBase::default()
            })),
            // An armour base without a shield row (as a shield the data
            // lacks a block chance for).
            "Test Mitts" => Some(ItemBase::Armour(ArmourBase {
                armour: range(10, 10),
                ..ArmourBase::default()
            })),
            "Test Sword" => Some(ItemBase::Weapon(WeaponBase {
                class: "One Hand Sword".to_owned(),
                physical: Range { min: 4, max: 9 },
                attack_time: 645,
                crit_chance: 500,
            })),
            "Test Quiver" => Some(ItemBase::Other),
            "Two-Toned Boots" => Some(ItemBase::Ambiguous),
            _ => None,
        }
    }
    fn passive_stats(&self, node: u32) -> Option<&[StatAmount]> {
        self.passives
            .iter()
            .find(|(n, _)| *n == node)
            .map(|(_, s)| s.as_slice())
    }
    fn mastery_effect_stats(&self, effect: u32) -> Option<&[StatAmount]> {
        self.masteries
            .iter()
            .find(|(n, _)| *n == effect)
            .map(|(_, s)| s.as_slice())
    }
    fn skill_gem(&self, _: &str) -> Option<&loom_calc::SkillGem> {
        None
    }
    fn gem_effect(&self, _: &str) -> Option<&loom_calc::GemEffect> {
        None
    }
    fn granted_effect(&self, _: &str) -> Option<&loom_calc::GrantedEffect> {
        None
    }
    fn active_skill(&self, _: &str) -> Option<&loom_calc::ActiveSkill> {
        None
    }
    fn stat_set(&self, _: &str) -> Option<&loom_calc::StatSet> {
        None
    }
    fn monster_level(&self, _: i64) -> Option<loom_calc::MonsterStats> {
        None
    }
    fn monster_type(&self, _: &str) -> Option<loom_calc::MonsterDefences> {
        None
    }
    fn game_constant(&self, _: &str) -> Option<(i64, i64)> {
        None
    }
    fn poe1(&self) -> Option<&dyn Poe1Data> {
        Some(self)
    }
}

impl Poe1Data for Data {
    fn pantheons(&self) -> Option<&[Pantheon]> {
        self.pantheons.as_deref()
    }
    fn flasks(&self) -> Option<&[Flask]> {
        self.flasks.as_deref()
    }
}

fn witch(level: u32) -> Build {
    let mut b = Build::new(Game::Poe1);
    b.data = Some(version());
    b.character.class = Some(ClassId::new("Witch"));
    b.character.level = Some(Sourced::new(level));
    b
}

fn options(tree: Option<&str>) -> CalcOptions {
    CalcOptions {
        tree_version: tree.map(TreeVersion::new),
        ..CalcOptions::default()
    }
}

fn run_with(b: &Build, options: &CalcOptions) -> CalcResult {
    run_on(&Data::new(), b, options)
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a failure fails the test"
)]
fn run_on(data: &Data, b: &Build, options: &CalcOptions) -> CalcResult {
    let options = &with_passives(b, options);
    let input = CalcInput::new(b, data, options);
    let r = calculate(&input).unwrap();
    r.graph.check().unwrap();
    r
}

/// The test tree as the host resolves it (`loom-pipeline`): the start
/// links nodes 1 to 4; 5 and 6 link nothing, 6 is a cluster jewel socket.
fn with_passives(b: &Build, options: &CalcOptions) -> CalcOptions {
    let mut o = options.clone();
    if let Some(spec) = loom_calc::poe1::collect::active_spec(b) {
        let nodes = spec.nodes.value();
        let start = nodes.iter().any(|n| n.0 == START);
        o.passives.nodes = nodes
            .iter()
            .map(|n| {
                let state = if n.0 & PassiveState::CLUSTER_NODE_BIT != 0 {
                    PassiveState::ClusterNode
                } else if start && matches!(n.0, START | 1..=4) {
                    PassiveState::Connected
                } else if n.0 == 6 {
                    PassiveState::ClusterSocket
                } else {
                    PassiveState::Unconnected
                };
                (*n, state)
            })
            .collect();
    }
    o
}

fn run(b: &Build) -> CalcResult {
    run_with(b, &options(Some("3_29")))
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a failure fails the test"
)]
fn value(r: &CalcResult, field: Field) -> f64 {
    r.fields[&field].value.unwrap()
}

fn state(r: &CalcResult, field: Field) -> StateKind {
    r.fields[&field].state.kind()
}

/// The fields P3-6 computes.
const CHARACTER: [Field; 8] = [
    Field::Strength,
    Field::Dexterity,
    Field::Intelligence,
    Field::Life,
    Field::Mana,
    Field::EnergyShield,
    Field::LifeUnreserved,
    Field::ManaUnreserved,
];

/// A spec with the class start and `nodes` allocated.
fn spec(nodes: &[u32]) -> PassiveSpec {
    let mut s = PassiveSpec::new(SpecId(1));
    s.tree_version = Some(TreeVersion::new("3_29"));
    s.nodes = Sourced::new(
        std::iter::once(START)
            .chain(nodes.iter().copied())
            .map(NodeId)
            .collect(),
    );
    s
}

fn with_spec(mut b: Build, s: PassiveSpec) -> Build {
    b.passives.specs.push(s);
    b
}

fn stat(id: &str, v: i64) -> StatLine {
    StatLine {
        stat: StatId::new(id),
        value: StatValue::Exact { min: v, max: v },
    }
}

fn modifier(stats: Vec<StatLine>) -> ItemLine {
    ItemLine {
        source: "a line".to_owned(),
        kind: LineKind::Modifier(ModifierLine {
            text: "a line".to_owned(),
            prefixes: Vec::new(),
            section: ModSection::Explicit,
            selected: true,
            resolution: LineResolution::Resolved {
                result: Resolved::Stats(stats),
                adapted: None,
            },
        }),
    }
}

fn item(id: u32, lines: Vec<ItemLine>) -> Item {
    Item {
        id: ItemId(id),
        body: ItemBody {
            lines,
            ..ItemBody::default()
        },
        layout: Ordered::new(),
        text_spacing: Vec::new(),
        attributes: Vec::new(),
    }
}

/// Adds items and one item set holding `slots` (`(slot, item, active)`).
fn with_items(mut b: Build, items: Vec<Item>, slots: &[(&str, u32, bool)]) -> Build {
    for i in items {
        b.items.entries.push(ItemsEntry::Item(i));
    }
    let mut set = ItemSet {
        id: ItemSetId(1),
        title: None,
        slots: Ordered::new(),
        attributes: Vec::new(),
    };
    for (slot, id, active) in slots {
        set.slots.push(SlotEntry {
            slot: SlotId::new(*slot),
            item: Some(ItemId(*id)),
            attributes: if *active {
                vec![Attribute::new("active", "true")]
            } else {
                Vec::new()
            },
        });
    }
    b.items.entries.push(ItemsEntry::Set(set));
    b
}

fn partial_reasons(r: &CalcResult, field: Field) -> Vec<&'static str> {
    match &r.fields[&field].state {
        FieldState::Partial(p) => p.iter().map(UnsupportedReason::name).collect(),
        other => panic!("{field}: {other:?}"),
    }
}

// ------------------------------------------------------------ base values

#[test]
fn a_bare_character_should_have_its_class_and_level_values() {
    // Level 90 Witch: Str 14, Dex 14, Int 32; Life 38 + 12 * 90 + 14 / 2 =
    // 1125; Mana 34 + 6 * 90 + 32 / 2 = 590; no energy shield.
    let r = run(&witch(90));
    let expect = [
        (Field::Strength, 14.0),
        (Field::Dexterity, 14.0),
        (Field::Intelligence, 32.0),
        (Field::Life, 1125.0),
        (Field::Mana, 590.0),
        (Field::EnergyShield, 0.0),
        (Field::LifeUnreserved, 1125.0),
        (Field::ManaUnreserved, 590.0),
        // P6-10b: no life regeneration; mana 590 x 105 / 60 / 100 = 10.325,
        // PoB's round to one decimal.
        (Field::Poe1(Poe1Field::LifeRegen), 0.0),
        (Field::Poe1(Poe1Field::ManaRegen), 10.3),
        // P6-10b: no energy shield, so nothing regenerates or recharges; the
        // recharge delay is the base 2 seconds.
        (Field::Poe1(Poe1Field::EnergyShieldRegen), 0.0),
        (Field::Poe1(Poe1Field::EnergyShieldRecharge), 0.0),
        (Field::Poe1(Poe1Field::EnergyShieldRechargeDelay), 2.0),
        // P6-10b part 7: life's rate cap 1200 / 60 = 20% of 1125, its
        // instance cap 10%; mana's the same of 590; energy shield's 0.
        (Field::Poe1(Poe1Field::MaxLifeLeechRatePercent), 20.0),
        (Field::Poe1(Poe1Field::MaxLeechRate(Pool::Life)), 225.0),
        (Field::Poe1(Poe1Field::MaxLeechInstance(Pool::Life)), 112.5),
        (Field::Poe1(Poe1Field::MaxLeechRate(Pool::Mana)), 118.0),
        (Field::Poe1(Poe1Field::MaxLeechInstance(Pool::Mana)), 59.0),
        (
            Field::Poe1(Poe1Field::MaxLeechRate(Pool::EnergyShield)),
            0.0,
        ),
        (
            Field::Poe1(Poe1Field::MaxLeechInstance(Pool::EnergyShield)),
            0.0,
        ),
    ];
    for (field, v) in expect {
        assert_eq!(value(&r, field), v, "{field}");
        assert_eq!(state(&r, field), StateKind::Complete, "{field}");
    }
    // The defences (P3-7): evasion 15 x (1 + floor(14 / 5) / 100) = 15.3,
    // 15; no armour; the act 10 penalty on each resistance; no block or
    // suppression.
    let defences = [
        (Field::Evasion, 15.0),
        (Field::Armour, 0.0),
        (Field::Resistance(DamageType::Fire), -60.0),
        (Field::Resistance(DamageType::Cold), -60.0),
        (Field::Resistance(DamageType::Lightning), -60.0),
        (Field::Resistance(DamageType::Chaos), -60.0),
        (Field::BlockChance, 0.0),
        (Field::Poe1(Poe1Field::SpellBlockChance), 0.0),
        (Field::Poe1(Poe1Field::SpellSuppressionChance), 0.0),
    ];
    for (field, v) in defences {
        assert_eq!(value(&r, field), v, "{field}");
        assert_eq!(state(&r, field), StateKind::Complete, "{field}");
    }
    // The other 7 slice fields (the main skill's) and the mana, life, and
    // energy shield costs (P6-10b) are not computed: the build has no skill.
    let not_computed = r
        .fields
        .values()
        .filter(|f| f.state == FieldState::Unsupported(UnsupportedReason::NotComputed))
        .count();
    assert_eq!(not_computed, 10);
    assert_eq!(r.state, StateKind::Unsupported);
}

#[test]
fn the_level_should_be_clamped_to_1_to_100() {
    assert_eq!(value(&run(&witch(0)), Field::Life), 38.0 + 12.0 + 7.0);
    assert_eq!(value(&run(&witch(200)), Field::Life), 38.0 + 1200.0 + 7.0);
    let mut b = witch(1);
    b.character.level = None;
    assert_eq!(value(&run(&b), Field::Life), 57.0);
}

#[test]
fn an_unknown_class_should_be_indeterminate() {
    let mut b = witch(1);
    b.character.class = Some(ClassId::new("Nobody"));
    let r = run(&b);
    for field in CHARACTER {
        assert_eq!(state(&r, field), StateKind::Indeterminate, "{field}");
    }
    assert!(
        r.reasons
            .indeterminate
            .contains(&IndeterminateReason::MissingData {
                table: "characters",
                key: "Nobody".to_owned()
            })
    );
}

// ---------------------------------------------------------------- sources

#[test]
fn passive_stats_should_reach_life_through_base_and_increased() {
    // (1125 + 10) * 1.08 = 1225.8, rounded half up: 1226.
    let r = run(&with_spec(witch(90), spec(&[1])));
    assert_eq!(value(&r, Field::Life), 1226.0);
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    assert_eq!(value(&r, Field::LifeUnreserved), 1226.0);
}

#[test]
fn life_gained_as_energy_shield_should_be_a_row_of_energy_shield() {
    // P6-11dd: life's base 1125 + 75 = 1200 (life 1200 x 1.2 = 1440); 50%
    // of it, 600, times life's and energy shield's increases summed with
    // intelligence's (Int 32: 3%), 1 + (20 + 30 + 3) / 100: a row of 918,
    // the only one.
    let r = witch_with(&[
        ("base_maximum_life", 75),
        ("maximum_life_+%", 20),
        ("maximum_energy_shield_+%", 30),
        ("maximum_life_%_to_add_as_maximum_energy_shield", 50),
    ]);
    assert_eq!(value(&r, Field::Life), 1440.0);
    assert_eq!(
        step(
            &r,
            Field::EnergyShield,
            "slot.conversion.life-to-energy-shield"
        ),
        Some(918.0)
    );
    assert_eq!(value(&r, Field::EnergyShield), 918.0);
    assert_eq!(state(&r, Field::EnergyShield), StateKind::Complete);
}

#[test]
fn elemental_resistances_should_be_capped_by_the_highest_maximum() {
    // P6-11dh: fire's maximum 75 + 4, the highest, caps every elemental
    // resistance (-60 + 200 = 140 each); chaos keeps its own maximum.
    let r = witch_with(&[
        (
            "elemental_resistances_are_limited_by_highest_maximum_elemental_resistance",
            1,
        ),
        ("base_maximum_fire_damage_resistance_%", 4),
        ("base_resist_all_elements_%", 200),
    ]);
    for t in [DamageType::Fire, DamageType::Cold, DamageType::Lightning] {
        let f = Field::Resistance(t);
        assert_eq!(value(&r, f), 79.0, "{f}");
        assert_eq!(state(&r, f), StateKind::Complete, "{f}");
    }
    let plain = witch_with(&[
        ("base_maximum_fire_damage_resistance_%", 4),
        ("base_resist_all_elements_%", 200),
    ]);
    assert_eq!(value(&plain, Field::Resistance(DamageType::Cold)), 75.0);
    assert_eq!(
        value(&r, Field::Resistance(DamageType::Chaos)),
        value(&plain, Field::Resistance(DamageType::Chaos))
    );
}

#[test]
fn an_attribute_from_a_passive_should_reach_mana_and_energy_shield() {
    // Int 42: mana 34 + 540 + 21 = 595.
    let r = run(&with_spec(witch(90), spec(&[2])));
    assert_eq!(value(&r, Field::Intelligence), 42.0);
    assert_eq!(value(&r, Field::Mana), 595.0);
    // No flat energy shield: no row, 0 whatever the increase.
    assert_eq!(value(&r, Field::EnergyShield), 0.0);
}

#[test]
fn a_mastery_effect_should_count_only_on_an_allocated_mastery() {
    let mut s = spec(&[4]);
    s.mastery_effects = Sourced::new(vec![
        MasteryEffect {
            node: NodeId(4),
            effect: 77,
        },
        MasteryEffect {
            node: NodeId(9),
            effect: 77,
        },
    ]);
    // Mana 590 * 1.1 = 649.
    let r = run(&with_spec(witch(90), s));
    assert_eq!(value(&r, Field::Mana), 649.0);
    assert_eq!(state(&r, Field::Mana), StateKind::Complete);
}

#[test]
fn an_empty_mana_pool_should_have_no_unreserved_mana() {
    // 100% reduced maximum mana: Mana 0; PoB writes no ManaUnreserved.
    let ring = item(1, vec![modifier(vec![stat("maximum_mana_+%", -100)])]);
    let r = run(&with_items(witch(90), vec![ring], &[("Ring 1", 1, false)]));
    assert_eq!(value(&r, Field::Mana), 0.0);
    assert_eq!(state(&r, Field::ManaUnreserved), StateKind::Unsupported);
    assert_eq!(value(&r, Field::LifeUnreserved), 1125.0);
}

#[test]
fn ring_lines_should_reach_attributes_and_global_energy_shield() {
    // Int 32 + 20 = 52; energy shield row 30 * (1 + 5 / 100) = 31.5,
    // rounded half up: 32.
    let ring = item(
        1,
        vec![modifier(vec![
            stat("base_maximum_energy_shield", 30),
            stat("additional_intelligence", 20),
        ])],
    );
    let r = run(&with_items(witch(90), vec![ring], &[("Ring 1", 1, false)]));
    assert_eq!(value(&r, Field::Intelligence), 52.0);
    assert_eq!(value(&r, Field::EnergyShield), 32.0);
    assert_eq!(state(&r, Field::EnergyShield), StateKind::Complete);
    // The row node and its parts, as slice-fields.json names them.
    let es = r.fields[&Field::EnergyShield].node.unwrap();
    let rows: Vec<_> = r
        .graph
        .iter()
        .filter(|(i, n, _)| {
            i.get() < es.get()
                && matches!(
                    n,
                    Node::Product {
                        term: Term::Step("slot.global"),
                        ..
                    }
                )
        })
        .map(|(_, _, v)| v)
        .collect();
    assert_eq!(rows, [31.5]);
}

#[test]
fn a_jewel_should_count_only_in_an_allocated_socket() {
    let jewel = item(5, vec![modifier(vec![stat("additional_strength", 16)])]);
    let socket = |node| JewelSocket {
        node: NodeId(node),
        item: Some(ItemId(5)),
        attributes: Vec::new(),
    };
    let mut s = spec(&[4]);
    s.jewel_sockets.push(socket(4));
    let mut b = with_spec(witch(1), s);
    b.items.entries.push(ItemsEntry::Item(jewel.clone()));
    let r = run(&b);
    assert_eq!(value(&r, Field::Strength), 30.0);
    // Life 50 + floor(30 / 2).
    assert_eq!(value(&r, Field::Life), 65.0);

    let mut s = spec(&[4]);
    s.jewel_sockets.push(socket(8));
    let mut b = with_spec(witch(1), s);
    b.items.entries.push(ItemsEntry::Item(jewel));
    assert_eq!(value(&run(&b), Field::Strength), 14.0);
}

/// An item a build puts in two slots counts in each, as PoB counts per
/// slot (`CalcSetup.lua` 701 to 722; close-out).
#[test]
fn an_item_in_two_slots_should_count_in_each() {
    let ring = item(1, vec![modifier(vec![stat("additional_intelligence", 20)])]);
    let r = run(&with_items(
        witch(90),
        vec![ring],
        &[("Ring 1", 1, false), ("Ring 2", 1, false)],
    ));
    assert_eq!(value(&r, Field::Intelligence), 72.0);
    assert_eq!(state(&r, Field::Intelligence), StateKind::Complete);
}

/// A jewel in "<parent> Abyssal Socket <n>" counts when the parent has at
/// least `n` abyssal sockets (`ItemSlotControl.lua` 98 to 111;
/// close-out); a parent that scales its abyss jewels scales the jewel's
/// modifiers (P6-11gi, PoB's `ScaleAddList`).
#[test]
fn an_abyssal_socket_should_count_by_its_parents_sockets() {
    let jewel = || item(3, vec![modifier(vec![stat("additional_strength", 16)])]);
    let belt = |line: &str| item(2, vec![modifier(vec![stat(line, 1)])]);
    let run_belt = |line: &str, socket: &str| {
        run(&with_items(
            witch(1),
            vec![belt(line), jewel()],
            &[("Belt", 2, false), (socket, 3, false)],
        ))
    };
    let r = run_belt("local_has_X_abyss_sockets", "Belt Abyssal Socket 1");
    assert_eq!(value(&r, Field::Strength), 30.0);
    assert_eq!(state(&r, Field::Strength), StateKind::Complete);
    // The belt has one socket: the second is empty.
    let r = run_belt("local_has_X_abyss_sockets", "Belt Abyssal Socket 2");
    assert_eq!(value(&r, Field::Strength), 14.0);
    assert_eq!(state(&r, Field::Strength), StateKind::Complete);
    // A parent with one socket and 50% increased effect: 16 x 1.5 = 24.
    let scaling = item(
        2,
        vec![
            modifier(vec![stat("local_has_X_abyss_sockets", 1)]),
            modifier(vec![stat("local_socketed_abyss_jewel_effect_+%", 50)]),
        ],
    );
    let r = run(&with_items(
        witch(1),
        vec![scaling, jewel()],
        &[("Belt", 2, false), ("Belt Abyssal Socket 1", 3, false)],
    ));
    assert_eq!(value(&r, Field::Strength), 38.0);
    assert_eq!(state(&r, Field::Strength), StateKind::Complete);
}

/// A jewel in two sockets counts in each; a unique one (PoB disables a
/// limited repeat) is a reason (close-out).
#[test]
fn a_jewel_in_two_sockets_should_count_twice_unless_unique() {
    let socket = |node| JewelSocket {
        node: NodeId(node),
        item: Some(ItemId(5)),
        attributes: Vec::new(),
    };
    let build = |rarity| {
        let mut jewel = item(5, vec![modifier(vec![stat("additional_strength", 16)])]);
        jewel.body.rarity = rarity;
        let mut s = spec(&[2, 4]);
        s.jewel_sockets.push(socket(2));
        s.jewel_sockets.push(socket(4));
        let mut b = with_spec(witch(1), s);
        b.items.entries.push(ItemsEntry::Item(jewel));
        b
    };
    let bare = value(&run(&with_spec(witch(1), spec(&[2, 4]))), Field::Strength);
    let r = run(&build(Some(loom_domain::Rarity::Rare)));
    assert_eq!(value(&r, Field::Strength), bare + 32.0);
    assert_eq!(state(&r, Field::Strength), StateKind::Complete);
    let r = run(&build(Some(loom_domain::Rarity::Unique)));
    assert_eq!(value(&r, Field::Strength), bare + 16.0);
    assert_eq!(partial_reasons(&r, Field::Strength), ["unmodelled-item"]);
}

// ------------------------------------------------------------ the gaps

#[test]
fn the_hosts_line_values_should_roll_or_scale_item_lines() {
    // Line 0: Int (10-30) rolled to 20 by the host; line 1: scaled.
    let ring = item(
        1,
        vec![
            modifier(vec![StatLine {
                stat: StatId::new("additional_intelligence"),
                value: StatValue::Ranged { min: 10, max: 30 },
            }]),
            modifier(vec![stat("additional_intelligence", 5)]),
        ],
    );
    let b = with_items(witch(90), vec![ring], &[("Ring 1", 1, false)]);
    // Without the host's values the range is unsettled.
    assert_eq!(
        state(&run(&b), Field::Intelligence),
        StateKind::Indeterminate
    );
    let mut o = options(Some("3_29"));
    o.item_lines.insert(
        ItemId(1),
        [
            (0, LineValues::Rolled(vec![Some(20)])),
            (1, LineValues::Scaled(Scaling::Catalyst)),
        ]
        .into(),
    );
    let r = run_with(&b, &o);
    // 32 + 20; the scaled line gives no effect and a reason.
    assert_eq!(value(&r, Field::Intelligence), 52.0);
    assert_eq!(partial_reasons(&r, Field::Intelligence), ["scaled-line"]);
    assert_eq!(state(&r, Field::Intelligence), StateKind::Partial);
}

#[test]
fn an_unmapped_stat_should_make_the_fields_partial() {
    let r = run(&with_spec(witch(90), spec(&[3])));
    for field in CHARACTER {
        assert_eq!(partial_reasons(&r, field), ["unmapped-stat"], "{field}");
    }
    // The values are still computed.
    assert_eq!(value(&r, Field::Life), 1125.0);
}

#[test]
fn a_stat_without_effect_on_the_slice_should_leave_the_fields_complete() {
    // Regeneration and movement speed reach no slice field (P3-8a).
    let ring = item(
        1,
        vec![modifier(vec![
            stat("life_regeneration_rate_per_minute_%", 60),
            stat("base_movement_velocity_+%", 10),
            stat("base_maximum_life", 10),
        ])],
    );
    let r = run(&with_items(witch(90), vec![ring], &[("Ring 1", 1, false)]));
    assert_eq!(value(&r, Field::Life), 1135.0);
    for field in CHARACTER {
        assert_eq!(state(&r, field), StateKind::Complete, "{field}");
    }
}

#[test]
fn an_unknown_passive_should_be_indeterminate() {
    let r = run(&with_spec(witch(90), spec(&[999])));
    assert_eq!(state(&r, Field::Life), StateKind::Indeterminate);
    assert!(
        r.reasons
            .indeterminate
            .contains(&IndeterminateReason::MissingData {
                table: "passives",
                key: "999".to_owned()
            })
    );
}

#[test]
fn an_unconnected_node_and_its_mastery_should_not_count() {
    // Node 5 (+50 life) is linked to nothing; PoB drops it on load. Its
    // mastery effect (10% increased mana) does not count either.
    let mut s = spec(&[1, 5]);
    s.mastery_effects = Sourced::new(vec![MasteryEffect {
        node: NodeId(5),
        effect: 77,
    }]);
    let r = run(&with_spec(witch(90), s));
    for field in CHARACTER {
        assert_eq!(
            partial_reasons(&r, field),
            ["unmodelled-passive"],
            "{field}"
        );
    }
    assert!(
        r.reasons
            .partial
            .contains(&UnsupportedReason::UnmodelledPassive {
                source: Source::Passive { node: NodeId(5) },
                what: "unconnected-node",
            })
    );
    // Node 1 counts (1226, as alone); node 5's life and the mastery do not.
    assert_eq!(value(&r, Field::Life), 1226.0);
    assert_eq!(value(&r, Field::Mana), 590.0);
}

#[test]
fn a_cluster_socket_off_the_tree_should_be_a_cluster_reason() {
    let r = run(&with_spec(witch(90), spec(&[6])));
    assert!(
        r.reasons
            .partial
            .contains(&UnsupportedReason::UnmodelledPassive {
                source: Source::Passive { node: NodeId(6) },
                what: "cluster-jewel-node",
            })
    );
    assert_eq!(value(&r, Field::Life), 1125.0);
}

#[test]
fn nodes_without_their_start_should_not_count() {
    // The start is the only root: without it nothing is connected.
    let mut s = spec(&[1]);
    s.nodes = Sourced::new(vec![NodeId(1)]);
    let r = run(&with_spec(witch(90), s));
    assert_eq!(value(&r, Field::Life), 1125.0);
    assert_eq!(partial_reasons(&r, Field::Life), ["unmodelled-passive"]);
}

#[test]
fn a_cluster_jewel_node_should_be_a_reason_not_missing_data() {
    // PoB's subgraph nodes have bit 16 set (65536 + the subgraph's index).
    let r = run(&with_spec(witch(90), spec(&[1, 0x1_0010])));
    for field in CHARACTER {
        assert_eq!(
            partial_reasons(&r, field),
            ["unmodelled-passive"],
            "{field}"
        );
    }
    assert!(r.reasons.indeterminate.is_empty());
    // Node 1 (base life 10, 8% increased) still counts.
    assert_eq!(value(&r, Field::Life), 1226.0);
}

#[test]
fn the_tree_version_should_be_checked_when_passives_are_allocated() {
    let b = with_spec(witch(90), spec(&[1]));
    let r = run_with(&b, &options(None));
    assert_eq!(partial_reasons(&r, Field::Life), ["unchecked-tree-version"]);
    let r = run_with(&b, &options(Some("3_28")));
    assert_eq!(state(&r, Field::Life), StateKind::Indeterminate);
    assert!(
        r.reasons
            .indeterminate
            .contains(&IndeterminateReason::TreeVersion {
                build: "3_29".to_owned(),
                data: "3_28".to_owned()
            })
    );
    // No allocated passive: nothing to check.
    let r = run_with(&witch(90), &options(None));
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
}

#[test]
fn items_beyond_their_lines_should_be_reasons() {
    let plain = || item(2, vec![]);
    for (slot, active, reason) in [
        ("Helmet", false, Some("unmodelled-item")),
        ("Weapon 1", false, Some("unmodelled-item")),
        ("Ring 3", false, Some("unmodelled-item")),
        // No belt, so no abyssal socket: PoB empties the slot (close-out).
        ("Belt Abyssal Socket 1", false, None),
        ("Flask 1", false, None),
        ("Weapon 1 Swap", false, None),
        ("Amulet", false, None),
    ] {
        let r = run(&with_items(witch(1), vec![plain()], &[(slot, 2, active)]));
        match reason {
            Some(name) => assert_eq!(partial_reasons(&r, Field::Life), [name], "{slot}"),
            None => assert_eq!(state(&r, Field::Life), StateKind::Complete, "{slot}"),
        }
    }
    // An active flask whose base the data does not know (P6-4b).
    let r = run(&with_items(
        witch(1),
        vec![plain()],
        &[("Flask 1", 2, true)],
    ));
    assert_eq!(partial_reasons(&r, Field::Life), ["unmodelled-item"]);
}

/// A flask item of base `base` with `lines` (P6-4b).
fn flask_item(id: u32, base: &str, lines: Vec<ItemLine>) -> Item {
    let mut it = item(id, lines);
    it.body.base = Some(base.to_owned());
    it
}

/// "#% increased effect" (the flask's own).
fn own_effect(v: i64) -> ItemLine {
    modifier(vec![stat("local_flask_effect_+%", v)])
}

/// Active flasks (P6-4b, review): the buff scaled by the flask's own and
/// the global effect, merged per base at the scale that gives each mod
/// its largest value, and the reasons.
#[test]
fn active_flasks_should_scale_and_merge_their_buffs() {
    let fire = Field::Resistance(DamageType::Fire);
    let cold = Field::Resistance(DamageType::Cold);
    let bare = run(&witch(1));
    let gain = |r: &CalcResult, f| value(r, f) - value(&bare, f);
    // One flask: its buff.
    let one = run(&with_items(
        witch(1),
        vec![flask_item(2, "Test Fire Flask", vec![])],
        &[("Flask 1", 2, true)],
    ));
    assert_eq!(state(&one, fire), StateKind::Complete);
    assert_eq!(gain(&one, fire), 40.0);
    // An inactive flask: nothing.
    let off = run(&with_items(
        witch(1),
        vec![flask_item(2, "Test Fire Flask", vec![])],
        &[("Flask 1", 2, false)],
    ));
    assert_eq!(gain(&off, fire), 0.0);
    // Two of one base, one at 50% increased effect: the largest value,
    // 40 x 1.5, not their sum.
    let two = run(&with_items(
        witch(1),
        vec![
            flask_item(2, "Test Fire Flask", vec![own_effect(50)]),
            flask_item(3, "Test Fire Flask", vec![]),
        ],
        &[("Flask 1", 2, true), ("Flask 2", 3, true)],
    ));
    assert_eq!(gain(&two, fire), 60.0);
    // A negative buff: the largest value is the smaller scale's, -10.
    let neg = run(&with_items(
        witch(1),
        vec![
            flask_item(2, "Test Cold Flask", vec![own_effect(50)]),
            flask_item(3, "Test Cold Flask", vec![]),
        ],
        &[("Flask 1", 2, true), ("Flask 2", 3, true)],
    ));
    assert_eq!(gain(&neg, cold), -10.0);
    // A scale below 1: trunc(40 x 0.5).
    let low = run(&with_items(
        witch(1),
        vec![flask_item(2, "Test Fire Flask", vec![own_effect(-50)])],
        &[("Flask 1", 2, true)],
    ));
    assert_eq!(gain(&low, fire), 20.0);
    // The global effect from another item: 40 x 1.2.
    let global = run(&with_items(
        witch(1),
        vec![
            flask_item(2, "Test Fire Flask", vec![]),
            item(3, vec![modifier(vec![stat("flask_effect_+%", 20)])]),
        ],
        &[("Flask 1", 2, true), ("Ring 1", 3, false)],
    ));
    assert_eq!(gain(&global, fire), 48.0);
    // Two flasks with the same lines: PoB merges them by their mods, not
    // modelled (a reason).
    let same = run(&with_items(
        witch(1),
        vec![
            flask_item(2, "Test Fire Flask", vec![own_effect(10)]),
            flask_item(3, "Test Fire Flask", vec![own_effect(10)]),
        ],
        &[("Flask 1", 2, true), ("Flask 2", 3, true)],
    ));
    assert_eq!(partial_reasons(&same, fire), ["unmodelled-item"]);
    // A life flask: no buff, and its duration reaches no slice field (its
    // recovery rate; P6-11gw).
    let life = run(&with_items(
        witch(1),
        vec![flask_item(
            2,
            "Test Life Flask",
            vec![modifier(vec![stat("local_flask_duration_+%", 10)])],
        )],
        &[("Flask 1", 2, true)],
    ));
    assert_eq!(state(&life, Field::Life), StateKind::Complete);
    // Data without the flask table: the active flask stays a reason.
    let mut data = Data::new();
    data.flasks = None;
    let r = run_on(
        &data,
        &with_items(
            witch(1),
            vec![flask_item(2, "Test Fire Flask", vec![])],
            &[("Flask 1", 2, true)],
        ),
        &options(Some("3_29")),
    );
    assert_eq!(partial_reasons(&r, fire), ["unmodelled-item"]);
}

#[test]
fn unread_lines_should_be_reasons() {
    let lines = vec![ItemLine {
        source: "???".to_owned(),
        kind: LineKind::Unrecognized,
    }];
    let r = run(&with_items(
        witch(1),
        vec![item(1, lines)],
        &[("Ring 1", 1, false)],
    ));
    assert_eq!(partial_reasons(&r, Field::Mana), ["unread-line"]);
}

#[test]
fn gems_config_and_choices_should_be_reasons() {
    let mut b = witch(1);
    let mut group = SocketGroup {
        label: None,
        enabled: true,
        slot: None,
        main_active_skill: None,
        gems: Ordered::new(),
        attributes: Vec::new(),
    };
    let gem = |enabled| Gem {
        gem: None,
        skill: None,
        name: None,
        level: Sourced::new(20),
        quality: Sourced::new(0),
        enabled,
        attributes: Vec::new(),
    };
    group.gems.push(gem(true));
    group.gems.push(gem(false));
    let mut set = SkillSet {
        id: SkillSetId(1),
        title: None,
        groups: Ordered::new(),
        attributes: Vec::new(),
    };
    set.groups.push(group);
    b.skills.sets.push(set);
    let r = run(&b);
    let FieldState::Partial(p) = &r.fields[&Field::LifeUnreserved].state else {
        panic!("not partial");
    };
    assert_eq!(
        p.iter().collect::<Vec<_>>(),
        [&UnsupportedReason::UnmodelledGem {
            source: Source::Gem { group: 0, gem: 0 }
        }],
        "the disabled gem gives none"
    );

    let mut b = witch(1);
    let mut config = ConfigSet {
        id: ConfigSetId(1),
        title: None,
        inputs: Ordered::new(),
        custom_modifiers: Vec::new(),
        attributes: Vec::new(),
    };
    config.inputs.push(ConfigInput {
        name: "ignoreJewelLimits".to_owned(),
        value: ConfigValue::Boolean(false),
        kind: loom_domain::ConfigInputKind::Input,
        lines: Vec::new(),
        attributes: Vec::new(),
    });
    b.config.sets.push(config);
    assert_eq!(
        partial_reasons(&run(&b), Field::Life),
        ["unmodelled-config"]
    );

    let mut b = witch(1);
    b.set_game_specific(GameSpecific::Poe1(Poe1Choices {
        bandit: Some("Alira".to_owned()),
        pantheon_major: Some("None".to_owned()),
        pantheon_minor: None,
    }))
    .unwrap();
    assert_eq!(
        partial_reasons(&run(&b), Field::Life),
        ["unmodelled-choice"]
    );
    let mut b = witch(1);
    b.set_game_specific(GameSpecific::Poe1(Poe1Choices {
        bandit: Some("None".to_owned()),
        pantheon_major: Some("None".to_owned()),
        pantheon_minor: Some("None".to_owned()),
    }))
    .unwrap();
    assert_eq!(state(&run(&b), Field::Life), StateKind::Complete);
    // A bandit PoB does not list applies nothing, whether the attribute
    // counts or not (the agent list, S8).
    let mut b = witch(1);
    b.set_game_specific(GameSpecific::Poe1(Poe1Choices {
        bandit: Some("Eramir".to_owned()),
        pantheon_major: None,
        pantheon_minor: None,
    }))
    .unwrap();
    assert_eq!(state(&run(&b), Field::Life), StateKind::Complete);
}

/// P3-12f: the bandit is the active config set's `bandit` input (PoB's
/// `env.configInput.bandit`); the build element's attribute counts only
/// without a config set, where it stays a reason.
#[test]
fn the_bandit_should_be_the_config_sets_choice() {
    let with = |value: Option<ConfigValue>, attribute: Option<&str>| {
        let mut b = witch(1);
        b.set_game_specific(GameSpecific::Poe1(Poe1Choices {
            bandit: attribute.map(str::to_owned),
            pantheon_major: None,
            pantheon_minor: None,
        }))
        .unwrap();
        let mut config = ConfigSet {
            id: ConfigSetId(1),
            title: None,
            inputs: Ordered::new(),
            custom_modifiers: Vec::new(),
            attributes: Vec::new(),
        };
        if let Some(value) = value {
            config.inputs.push(ConfigInput {
                name: "bandit".to_owned(),
                value,
                kind: loom_domain::ConfigInputKind::Input,
                lines: Vec::new(),
                attributes: Vec::new(),
            });
        }
        b.config.sets.push(config);
        run(&b)
    };
    let text = |v: &str| Some(ConfigValue::String(v.to_owned()));
    let bare = run(&witch(1));
    const COLD: Field = Field::Resistance(DamageType::Cold);
    const LIGHTNING: Field = Field::Resistance(DamageType::Lightning);
    const CHAOS: Field = Field::Resistance(DamageType::Chaos);
    // Alira: +15% to all elemental resistances, the attribute ignored.
    let r = with(text("Alira"), Some("Oak"));
    for f in [FIRE, COLD, LIGHTNING] {
        assert_eq!(state(&r, f), StateKind::Complete, "{f}");
        assert_eq!(value(&r, f), value(&bare, f) + 15.0, "{f}");
    }
    assert_eq!(value(&r, CHAOS), value(&bare, CHAOS));
    assert_eq!(value(&r, Field::Life), value(&bare, Field::Life));
    // Oak: +40 to maximum life.
    let r = with(text("Oak"), None);
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    assert_eq!(value(&r, Field::Life), value(&bare, Field::Life) + 40.0);
    // Kraityn: 8% increased movement speed (the agent list, S8).
    let movement = Field::Poe1(Poe1Field::MovementSpeedMod);
    let r = with(text("Kraityn"), None);
    assert_eq!(state(&r, movement), StateKind::Complete);
    assert!((value(&r, movement) - (value(&bare, movement) + 0.08)).abs() < 1e-9);
    assert_eq!(value(&r, Field::Life), value(&bare, Field::Life));
    // None, a set without the input (PoB's default, "None", whatever the
    // attribute), and any value PoB does not list (its `else` branch: one
    // passive point; "Eramir", which older PoB versions saved) reach no
    // slice field.
    for (choice, attribute) in [
        (text("None"), Some("Alira")),
        (None, Some("Alira")),
        (text("Eramir"), None),
        (Some(ConfigValue::Boolean(true)), None),
        (
            Some(ConfigValue::Number(Sourced::new(loom_domain::Number(1.0)))),
            None,
        ),
    ] {
        let r = with(choice, attribute);
        for f in [Field::Life, FIRE, COLD, movement] {
            assert_eq!(state(&r, f), StateKind::Complete, "{f}");
            assert_eq!(value(&r, f), value(&bare, f), "{f}");
        }
    }
}

/// A build with one config set holding `inputs` (each a typed input).
fn with_inputs(mut b: Build, inputs: &[(&str, ConfigValue)]) -> Build {
    let mut config = ConfigSet {
        id: ConfigSetId(1),
        title: None,
        inputs: Ordered::new(),
        custom_modifiers: Vec::new(),
        attributes: Vec::new(),
    };
    for (name, value) in inputs {
        config.inputs.push(ConfigInput {
            name: (*name).to_owned(),
            value: value.clone(),
            kind: loom_domain::ConfigInputKind::Input,
            lines: Vec::new(),
            attributes: Vec::new(),
        });
    }
    b.config.sets.push(config);
    b
}

/// P3-12g: the pantheon is the active config set's two inputs, read as
/// the bandit's; every soul of a chosen god acts through the stat mapping.
#[test]
fn the_pantheon_should_apply_every_soul_of_the_chosen_gods() {
    let text = |v: &str| ConfigValue::String(v.to_owned());
    let bare = run(&witch(1));
    // The major god: both souls' life (10 + 5); the NoEffect stat adds
    // nothing and no reason. The attribute beside a set is ignored.
    let mut b = witch(1);
    b.set_game_specific(GameSpecific::Poe1(Poe1Choices {
        bandit: None,
        pantheon_major: Some("Arakaali".to_owned()),
        pantheon_minor: Some("Yugul".to_owned()),
    }))
    .unwrap();
    let r = run(&with_inputs(b, &[("pantheonMajorGod", text("TestMajor"))]));
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    assert_eq!(value(&r, Field::Life), value(&bare, Field::Life) + 15.0);
    assert!(
        r.graph.iter().any(|(_, n, _)| matches!(
            n,
            Node::Contribution { source: Source::Config { input }, value, .. }
                if input == "pantheonMajorGod" && (*value == 10.0 || *value == 5.0)
        )),
        "the soul's life names the input"
    );
    // The minor god's stat is unknown to the mapping: a reason, not dropped.
    let r = run(&with_inputs(
        witch(1),
        &[
            ("pantheonMajorGod", text("None")),
            ("pantheonMinorGod", text("TestMinor")),
        ],
    ));
    assert_eq!(partial_reasons(&r, Field::Life), ["unmapped-stat"]);
    // "None", no input, and the last input of a name.
    for inputs in [
        vec![
            ("pantheonMajorGod", text("None")),
            ("pantheonMinorGod", text("None")),
        ],
        vec![],
        vec![
            ("pantheonMajorGod", text("TestMajor")),
            ("pantheonMajorGod", text("None")),
        ],
    ] {
        let r = run(&with_inputs(witch(1), &inputs));
        assert_eq!(state(&r, Field::Life), StateKind::Complete);
        assert_eq!(value(&r, Field::Life), value(&bare, Field::Life));
    }
    // A god the table does not hold, or a value that is not a name: a
    // reason under the input.
    for v in [text("Nobody"), ConfigValue::Boolean(true)] {
        let r = run(&with_inputs(witch(1), &[("pantheonMinorGod", v)]));
        assert_eq!(partial_reasons(&r, Field::Life), ["unmodelled-config"]);
    }
    // Data without the table: missing data, never a silent zero.
    let data = Data {
        pantheons: None,
        ..Data::new()
    };
    let r = run_on(
        &data,
        &with_inputs(witch(1), &[("pantheonMajorGod", text("TestMajor"))]),
        &options(Some("3_29")),
    );
    assert_eq!(state(&r, Field::Life), StateKind::Indeterminate);
    assert!(
        r.reasons
            .indeterminate
            .contains(&IndeterminateReason::MissingData {
                table: "pantheons",
                key: "TestMajor".to_owned()
            })
    );
    // No set: the attribute stays a reason (the domain cannot tell a build
    // without a config element from an empty one).
    let mut b = witch(1);
    b.set_game_specific(GameSpecific::Poe1(Poe1Choices {
        bandit: None,
        pantheon_major: Some("TestMajor".to_owned()),
        pantheon_minor: None,
    }))
    .unwrap();
    assert_eq!(
        partial_reasons(&run(&b), Field::Life),
        ["unmodelled-choice"]
    );
}

/// The config inputs some `NoEffect` rows rely on stay config reasons
/// (`NO_EFFECT_DEPENDS_ON_INPUTS`, P3-12g).
#[test]
fn inputs_a_no_effect_row_relies_on_should_stay_reasons() {
    use loom_calc::poe1::mapping::{NO_EFFECT, NO_EFFECT_DEPENDS_ON_INPUTS};
    assert!(
        NO_EFFECT_DEPENDS_ON_INPUTS
            .windows(2)
            .all(|w| w[0].0 < w[1].0)
    );
    for &(input, row) in NO_EFFECT_DEPENDS_ON_INPUTS {
        assert!(
            NO_EFFECT.iter().any(|(stat, _)| *stat == row),
            "{input}: {row} is not a NO_EFFECT row"
        );
        for value in [
            ConfigValue::Boolean(true),
            ConfigValue::Number(Sourced::new(loom_domain::Number(10.0))),
        ] {
            let r = run(&with_inputs(witch(1), &[(input, value)]));
            assert_eq!(
                partial_reasons(&r, Field::Life),
                ["unmodelled-config"],
                "{input}: modelling it must revisit {row}"
            );
        }
    }
}

// ------------------------------------------------------------- defences

fn spec_line(key: &str, value: &str) -> ItemLine {
    ItemLine {
        source: format!("{key}: {value}"),
        kind: LineKind::Spec {
            key: key.to_owned(),
            value: value.to_owned(),
            known: true,
        },
    }
}

/// Options naming each item's base (`(item, base name)`).
fn with_bases(bases: &[(u32, &str)]) -> CalcOptions {
    let mut o = options(Some("3_29"));
    for (id, name) in bases {
        o.item_bases.insert(
            ItemId(*id),
            BaseName {
                name: (*name).to_owned(),
                fallback: None,
            },
        );
    }
    o
}

const FIRE: Field = Field::Resistance(DamageType::Fire);
const COLD: Field = Field::Resistance(DamageType::Cold);
const SPELL_BLOCK: Field = Field::Poe1(Poe1Field::SpellBlockChance);
const SUPPRESSION: Field = Field::Poe1(Poe1Field::SpellSuppressionChance);

/// The value of the node with step term `name` below `field`'s node (the
/// nearest one, as `calc-parity` finds it).
fn step(r: &CalcResult, field: Field, name: &str) -> Option<f64> {
    let top = r.fields[&field].node?;
    r.graph
        .iter()
        .filter(|(i, _, _)| i.get() <= top.get())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .find(|(_, n, _)| match n {
            Node::Sum { term, .. }
            | Node::Product { term, .. }
            | Node::Trunc { term, .. }
            | Node::Ceil { term, .. }
            | Node::Min { term, .. }
            | Node::Max { term, .. }
            | Node::Floor { term, .. }
            | Node::RoundHalfUp { term, .. }
            | Node::PercentFactor { term, .. } => {
                matches!(term, Term::Step(s) if *s == name)
            }
            _ => false,
        })
        .map(|(_, _, v)| v)
}

#[test]
fn the_resistance_penalty_should_follow_its_config_input() {
    for (value, expect) in [(0.0, 0.0), (-30.0, -30.0)] {
        let mut b = witch(1);
        let mut config = ConfigSet {
            id: ConfigSetId(1),
            title: None,
            inputs: Ordered::new(),
            custom_modifiers: Vec::new(),
            attributes: Vec::new(),
        };
        config.inputs.push(ConfigInput {
            name: "resistancePenalty".to_owned(),
            value: ConfigValue::Number(Sourced::new(loom_domain::Number(value))),
            kind: loom_domain::ConfigInputKind::Input,
            lines: Vec::new(),
            attributes: Vec::new(),
        });
        b.config.sets.push(config);
        let r = run(&b);
        for t in DamageType::ALL.into_iter().skip(1) {
            let field = Field::Resistance(t);
            assert_eq!(value_of(&r, field), expect, "{field}");
            assert_eq!(state(&r, field), StateKind::Complete, "{field}");
        }
    }
}

fn value_of(r: &CalcResult, field: Field) -> f64 {
    value(r, field)
}

#[test]
fn resistances_should_be_capped_by_their_maximum_and_truncated() {
    // Fire: -60 + 200 + 10 = 150, maximum 75 + 20 + 2 = 97, capped at 90.
    // Cold: -60 + 10 = -50, maximum 77. Chaos: -60 + 3 = -57.
    let ring = item(
        1,
        vec![modifier(vec![
            stat("base_fire_damage_resistance_%", 200),
            stat("base_resist_all_elements_%", 10),
            stat("base_maximum_fire_damage_resistance_%", 20),
            stat("additional_maximum_all_resistances_%", 2),
            stat("base_chaos_damage_resistance_%", 3),
        ])],
    );
    let r = run(&with_items(witch(90), vec![ring], &[("Ring 1", 1, false)]));
    assert_eq!(value(&r, FIRE), 90.0);
    assert_eq!(step(&r, FIRE, "total"), Some(150.0));
    assert_eq!(step(&r, FIRE, "max"), Some(90.0));
    assert_eq!(step(&r, FIRE, "min"), Some(-200.0));
    assert_eq!(value(&r, COLD), -50.0);
    assert_eq!(step(&r, COLD, "max"), Some(77.0));
    assert_eq!(value(&r, Field::Resistance(DamageType::Chaos)), -57.0);
    assert_eq!(state(&r, FIRE), StateKind::Complete);
}

#[test]
fn an_armour_piece_should_add_its_local_value_as_a_row() {
    // Test Plate: armour 100 to 120. With no percentile line the roll is
    // the top: (100 + 20 + 20 x 1) x (1 + 50 / 100) x (1 + 20 / 100) =
    // 252; a global 10% increase: 252 x 1.1 = 277.2, 277.
    let plate = item(
        2,
        vec![
            spec_line("Quality", "20"),
            modifier(vec![
                stat("local_base_physical_damage_reduction_rating", 20),
                stat("local_physical_damage_reduction_rating_+%", 50),
            ]),
        ],
    );
    let ring = item(
        1,
        vec![modifier(vec![stat(
            "physical_damage_reduction_rating_+%",
            10,
        )])],
    );
    let b = with_items(
        witch(90),
        vec![plate, ring],
        &[("Body Armour", 2, false), ("Ring 1", 1, false)],
    );
    let r = run_with(&b, &with_bases(&[(2, "Test Plate")]));
    assert_eq!(value(&r, Field::Armour), 277.0);
    assert_eq!(state(&r, Field::Armour), StateKind::Complete);
    assert_eq!(
        step(&r, Field::Armour, "slot.body-armour"),
        Some(252.0 * 1.1)
    );
    assert_eq!(
        step(&r, Field::Armour, "slot.global"),
        None,
        "no flat armour"
    );
    // The local stats did not reach the global sum.
    assert_eq!(state(&r, Field::Life), StateKind::Complete);

    // A percentile line: (100 + 20 + 20 x 0.5) x 1.5 x 1.2 = 234.
    let plate = item(
        2,
        vec![
            spec_line("Quality", "+20%"),
            spec_line("Armour", "234"),
            spec_line("ArmourBasePercentile", "0.5"),
            modifier(vec![
                stat("local_base_physical_damage_reduction_rating", 20),
                stat("local_physical_damage_reduction_rating_+%", 50),
            ]),
        ],
    );
    let b = with_items(witch(90), vec![plate], &[("Body Armour", 2, false)]);
    let r = run_with(&b, &with_bases(&[(2, "Test Plate")]));
    assert_eq!(value(&r, Field::Armour), 234.0);
    assert_eq!(state(&r, Field::Armour), StateKind::Complete);
}

/// "Armour from Equipped Body Armour is doubled" (P6-11gq): the body
/// armour's armour row's more is 2, and under Iron Reflexes its evasion,
/// counted as armour, is doubled too; the global rows are not.
#[test]
fn iron_reflexes_should_count_a_doubled_body_armours_evasion_as_armour() {
    let doubled = || {
        modifier(vec![stat(
            "damage_reduction_rating_from_body_armour_doubled",
            1,
        )])
    };
    // Test Plate: armour 120 at the top, doubled: 240.
    let plate = item(2, vec![]);
    let ring = item(1, vec![doubled()]);
    let b = with_items(
        witch(90),
        vec![plate, ring],
        &[("Body Armour", 2, false), ("Ring 1", 1, false)],
    );
    let r = run_with(&b, &with_bases(&[(2, "Test Plate")]));
    assert_eq!(value(&r, Field::Armour), 240.0);
    assert_eq!(step(&r, Field::Armour, "slot.body-armour"), Some(240.0));
    assert_eq!(state(&r, Field::Armour), StateKind::Complete);
    // Test Robe (evasion 20 at the top) with Iron Reflexes: the robe's
    // evasion x 2 as armour (Iron Reflexes takes Dexterity's evasion bonus
    // away); the global 15 is not doubled; evasion 0.
    let robe = item(2, vec![]);
    let ring = item(
        1,
        vec![doubled(), modifier(vec![stat("keystone_iron_reflexes", 1)])],
    );
    let b = with_items(
        witch(90),
        vec![robe, ring],
        &[("Body Armour", 2, false), ("Ring 1", 1, false)],
    );
    let r = run_with(&b, &with_bases(&[(2, "Test Robe")]));
    assert_eq!(
        step(&r, Field::Armour, "piece-evasion-to-armour.body-armour"),
        Some(40.0)
    );
    assert_eq!(value(&r, Field::Armour), 55.0);
    assert_eq!(value(&r, Field::Evasion), 0.0);
}

#[test]
fn attribute_bonuses_should_scale_every_row() {
    // Test Robe in the helmet: energy shield 50, evasion 10 to 20 (20 at
    // the top). Int 32: 3% more... increased: 50 x 1.03 = 51.5, 52.
    // Evasion: helmet 20 x 1.02 = 20.4, global 15 x 1.02 = 15.3; 35.7, 36.
    let robe = item(3, vec![]);
    let b = with_items(witch(90), vec![robe], &[("Helmet", 3, false)]);
    let r = run_with(&b, &with_bases(&[(3, "Test Robe")]));
    assert_eq!(value(&r, Field::EnergyShield), 52.0);
    assert_eq!(value(&r, Field::Evasion), 36.0);
    assert_eq!(step(&r, Field::Evasion, "slot.helmet"), Some(20.0 * 1.02));
    assert_eq!(step(&r, Field::Evasion, "slot.global"), Some(15.0 * 1.02));
    assert_eq!(step(&r, Field::EnergyShield, "slot.helmet"), Some(51.5));
    for field in [Field::EnergyShield, Field::Evasion, Field::Armour] {
        assert_eq!(state(&r, field), StateKind::Complete, "{field}");
    }
}

#[test]
fn a_shield_should_give_block_and_block_increases_should_reach_spell_block() {
    // Shield 24 + 3 = 27, x 1.1 = 29.7, floored: 29. Attack block (29 + 5)
    // x 1.2 = 40.8, 41, below the maximum 77. Spell block 10 x 1.2 = 12.
    // Suppression 120, capped at 100.
    let shield = item(
        4,
        vec![modifier(vec![
            stat("local_additional_block_chance_%", 3),
            stat("local_block_chance_+%", 10),
        ])],
    );
    let ring = item(
        1,
        vec![modifier(vec![
            stat("additional_block_%", 5),
            stat("block_chance_+%", 20),
            stat("maximum_block_%", 2),
            stat("base_spell_block_%", 10),
            stat("base_spell_suppression_chance_%", 120),
        ])],
    );
    let b = with_items(
        witch(90),
        vec![shield, ring],
        &[("Weapon 2", 4, false), ("Ring 1", 1, false)],
    );
    let r = run_with(&b, &with_bases(&[(4, "Test Shield")]));
    assert_eq!(step(&r, Field::BlockChance, "shield-block"), Some(29.0));
    assert_eq!(value(&r, Field::BlockChance), 41.0);
    assert_eq!(step(&r, Field::BlockChance, "max"), Some(77.0));
    assert_eq!(value(&r, SPELL_BLOCK), 12.0);
    assert_eq!(value(&r, SUPPRESSION), 100.0);
    // The shield's armour is a row too: 10.
    assert_eq!(value(&r, Field::Armour), 10.0);
    for field in [Field::BlockChance, SPELL_BLOCK, SUPPRESSION, Field::Armour] {
        assert_eq!(state(&r, field), StateKind::Complete, "{field}");
    }
}

#[test]
fn armour_slots_without_a_known_base_should_be_reasons() {
    let r = |slot: &str, base: Option<&str>, lines: Vec<ItemLine>| {
        let b = with_items(witch(1), vec![item(2, lines)], &[(slot, 2, false)]);
        let o = base.map_or_else(|| options(Some("3_29")), |n| with_bases(&[(2, n)]));
        run_with(&b, &o)
    };
    let reason = |r: &CalcResult| {
        r.reasons
            .partial
            .iter()
            .find_map(|p| match p {
                UnsupportedReason::UnmodelledItem { what, .. } => Some(*what),
                _ => None,
            })
            .unwrap_or("none")
    };
    assert_eq!(reason(&r("Helmet", None, vec![])), "no-base-name");
    // A weapon in the off hand acts as the off hand's weapon (Phase 6,
    // dual wielding): no reason; a weapon in another armour slot is one.
    assert_eq!(reason(&r("Weapon 2", Some("Test Sword"), vec![])), "none");
    assert_eq!(
        reason(&r("Helmet", Some("Test Sword"), vec![])),
        "base-properties"
    );
    assert_eq!(
        reason(&r("Boots", Some("Two-Toned Boots"), vec![])),
        "ambiguous-base"
    );
    // A shown value without its percentile gives the percentile (PoB's
    // `Item.lua:2323-2337`): 113 of 100 to 120 is 0.65, giving 113 back;
    // 130 is past the range, so the percentile is 1 and the armour 120.
    let shown = r(
        "Body Armour",
        Some("Test Plate"),
        vec![spec_line("Armour", "113")],
    );
    assert_eq!(reason(&shown), "none");
    assert_eq!(value(&shown, Field::Armour), 113.0);
    assert_eq!(state(&shown, Field::Armour), StateKind::Complete);
    let past = r(
        "Body Armour",
        Some("Test Plate"),
        vec![spec_line("Armour", "130")],
    );
    assert_eq!(value(&past, Field::Armour), 120.0);
    // A quiver's lines are global; nothing is missing.
    let quiver = r("Weapon 2", Some("Test Quiver"), vec![]);
    assert_eq!(state(&quiver, Field::Armour), StateKind::Complete);
    // A base without armour properties in an armour slot is not a silent
    // nothing.
    assert_eq!(
        reason(&r("Helmet", Some("Test Quiver"), vec![])),
        "not-armour"
    );
    // A shield without a block chance in the data.
    let no_block = r("Weapon 2", Some("Test Mitts"), vec![]);
    assert_eq!(
        state(&no_block, Field::BlockChance),
        StateKind::Indeterminate
    );
    assert!(
        no_block
            .reasons
            .indeterminate
            .contains(&IndeterminateReason::MissingData {
                table: "shield_types",
                key: "Test Mitts".to_owned()
            })
    );
    // A base the data lacks.
    let unknown = r("Gloves", Some("Nothing"), vec![]);
    assert_eq!(state(&unknown, Field::Armour), StateKind::Indeterminate);
    assert!(
        unknown
            .reasons
            .indeterminate
            .contains(&IndeterminateReason::MissingData {
                table: "base_items",
                key: "Nothing".to_owned()
            })
    );
}

#[test]
fn enemy_inputs_should_be_modelled_when_the_enemy_model_reads_them() {
    let with = |inputs: Vec<(&str, ConfigValue)>| {
        let mut b = witch(1);
        let mut config = ConfigSet {
            id: ConfigSetId(1),
            title: None,
            inputs: Ordered::new(),
            custom_modifiers: Vec::new(),
            attributes: Vec::new(),
        };
        for (name, value) in inputs {
            config.inputs.push(ConfigInput {
                name: name.to_owned(),
                value,
                kind: loom_domain::ConfigInputKind::Input,
                lines: Vec::new(),
                attributes: Vec::new(),
            });
        }
        b.config.sets.push(config);
        run(&b)
    };
    let n = |v: f64| ConfigValue::Number(Sourced::new(loom_domain::Number(v)));
    let r = with(vec![
        ("enemyLevel", n(80.0)),
        ("enemyFireResist", n(0.0)),
        ("enemyArmour", n(1000.0)),
    ]);
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    // The boss kind as a string is modelled (P3-12f, `poe1::damage_taken`):
    // its other modifiers reach no field but the hit; as a number it is a
    // reason.
    for kind in ["None", "Boss", "Pinnacle", "Uber", "Shaper", "Eramir"] {
        let r = with(vec![("enemyIsBoss", ConfigValue::String(kind.to_owned()))]);
        assert_eq!(state(&r, Field::Life), StateKind::Complete, "{kind}");
    }
    let r = with(vec![("enemyIsBoss", n(1.0))]);
    assert_eq!(partial_reasons(&r, Field::Life), ["unmodelled-config"]);
    let r = with(vec![("enemyLevel", ConfigValue::Boolean(true))]);
    assert_eq!(partial_reasons(&r, Field::Life), ["unmodelled-config"]);
}

#[test]
fn inputs_that_only_set_named_conditions_should_not_be_reasons() {
    let with = |inputs: Vec<(&str, ConfigValue)>| {
        let mut b = witch(1);
        let mut config = ConfigSet {
            id: ConfigSetId(1),
            title: None,
            inputs: Ordered::new(),
            custom_modifiers: Vec::new(),
            attributes: Vec::new(),
        };
        for (name, value) in inputs {
            config.inputs.push(ConfigInput {
                name: name.to_owned(),
                value,
                kind: loom_domain::ConfigInputKind::Input,
                lines: Vec::new(),
                attributes: Vec::new(),
            });
        }
        b.config.sets.push(config);
        run(&b)
    };
    let n = |v: f64| ConfigValue::Number(Sourced::new(loom_domain::Number(v)));
    let yes = || ConfigValue::Boolean(true);
    // P3-12a (`poe1::config`): named conditions and multipliers only. Every
    // listed input, with each kind of value PoB saves (and false, 0), gives
    // the bare build's fields and states.
    let bare = run(&witch(1));
    let values = || {
        vec![
            yes(),
            ConfigValue::Boolean(false),
            n(3.0),
            n(0.0),
            ConfigValue::String("SAND".to_owned()),
        ]
    };
    for (input, _) in loom_calc::poe1::config::NAMED_ONLY {
        for value in values() {
            let r = with(vec![(input, value.clone())]);
            for field in [Field::Life, Field::Mana, FIRE, Field::Armour] {
                assert_eq!(state(&r, field), StateKind::Complete, "{input} {value:?}");
                assert_eq!(value_of(&r, field), value_of(&bare, field), "{input}");
            }
        }
    }
    let all: Vec<_> = loom_calc::poe1::config::NAMED_ONLY
        .iter()
        .map(|(input, _)| (*input, yes()))
        .collect();
    let r = with(all);
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    assert_eq!(state(&r, FIRE), StateKind::Complete);
    // An input with its own effects stays a reason, alone or beside them.
    // Tailwind and Elusive moved out in P6-4a (`poe1::buffs`,
    // `poe1::config`). Alchemist's Genius and Unholy Might left in open
    // items S8 (`poe1::config`, `poe1::buffs`; checked below). The
    // minions' full life and Feeding Frenzy left in RV-12
    // (`poe1::minion_actor`, `poe1::buffs`; checked below).
    {
        let input = "ignoreJewelLimits";
        let r = with(vec![("conditionFullLife", yes()), (input, yes())]);
        let FieldState::Partial(p) = &r.fields[&Field::Life].state else {
            panic!("{input}: not partial");
        };
        let config = |name: &str| UnsupportedReason::UnmodelledConfig {
            input: name.to_owned(),
        };
        assert_eq!(p.len(), 1, "{input}");
        assert!(p.contains(&config(input)), "{input}");
    }
    // RV-12: the minions' checks are the minions' modifiers; a character
    // field takes no reason and no value from them.
    for input in [
        "minionsConditionFullLife",
        "feedingFrenzyFeedingFrenzyActive",
    ] {
        let r = with(vec![(input, yes())]);
        for field in [Field::Life, Field::Mana, FIRE, Field::Armour] {
            assert_eq!(state(&r, field), StateKind::Complete, "{input}");
            assert_eq!(value_of(&r, field), value_of(&bare, field), "{input}");
        }
    }
    // Open items S8: Alchemist's Genius changes nothing without its
    // condition's stat, and Unholy Might is applied, not a reason.
    for input in ["buffAlchemistsGenius", "buffUnholyMight"] {
        let r = with(vec![(input, yes())]);
        assert_eq!(state(&r, Field::Life), StateKind::Complete, "{input}");
        assert_eq!(value_of(&r, Field::Life), value_of(&bare, Field::Life));
    }
}

/// P3-12b (`poe1::config`, module docs): a placeholder is classified as
/// its input; the enemy's derived ones are the enemy model's; any other is
/// a reason under its input's name.
#[test]
fn placeholders_should_be_classified_as_their_inputs() {
    use loom_domain::ConfigInputKind;

    let with = |entries: Vec<(&str, f64, ConfigInputKind)>| {
        let mut b = witch(1);
        let mut config = ConfigSet {
            id: ConfigSetId(1),
            title: None,
            inputs: Ordered::new(),
            custom_modifiers: Vec::new(),
            attributes: Vec::new(),
        };
        for (name, value, kind) in entries {
            config.inputs.push(ConfigInput {
                name: name.to_owned(),
                value: ConfigValue::Number(Sourced::new(loom_domain::Number(value))),
                kind,
                lines: Vec::new(),
                attributes: Vec::new(),
            });
        }
        b.config.sets.push(config);
        run(&b)
    };
    let bare = run(&witch(1));
    let placeholder = ConfigInputKind::Placeholder;
    let quiet: Vec<&str> = loom_calc::poe1::config::NAMED_ONLY
        .iter()
        .map(|(name, _)| *name)
        .chain(loom_calc::poe1::config::ENEMY_DAMAGE.iter().copied())
        .chain(loom_calc::poe1::enemy::RESET_PLACEHOLDERS)
        .collect();
    for value in [0.0, 1.0, 99.0] {
        let all = quiet.iter().map(|n| (*n, value, placeholder)).collect();
        let r = with(all);
        for field in [Field::Life, Field::Mana, FIRE, Field::Armour] {
            assert_eq!(state(&r, field), StateKind::Complete, "{value}");
            assert_eq!(value_of(&r, field), value_of(&bare, field), "{value}");
        }
    }
    // The enemy's damage is quiet as an input too.
    let r = with(vec![
        ("enemyPhysicalDamage", 5000.0, ConfigInputKind::Input),
        ("enemySpeed", 100.0, ConfigInputKind::Input),
    ]);
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    // Any other placeholder is a reason under its input's name; a
    // `resistancePenalty` placeholder is not the modelled input.
    for name in ["overrideEmptyRedSockets", "resistancePenalty"] {
        let r = with(vec![(name, 20.0, placeholder)]);
        let FieldState::Partial(p) = &r.fields[&Field::Life].state else {
            panic!("{name}: not partial");
        };
        assert_eq!(
            p.iter().collect::<Vec<_>>(),
            [&UnsupportedReason::UnmodelledConfig {
                input: name.to_owned()
            }],
            "{name}"
        );
    }
    let r = with(vec![("resistancePenalty", -30.0, placeholder)]);
    assert_eq!(value_of(&r, FIRE), value_of(&bare, FIRE));
}

#[test]
fn custom_modifier_lines_of_enabled_blocks_should_apply() {
    use loom_domain::{CustomModifierBlock, CustomModifierLine, Exclusion, UnresolvedReason};

    let resolved = |v: i64| LineResolution::Resolved {
        result: Resolved::Stats(vec![stat("base_maximum_life", v)]),
        adapted: None,
    };
    let block = |enabled: bool, lines: Vec<LineResolution>| CustomModifierBlock {
        title: Some("Default".to_owned()),
        enabled,
        text: String::new(),
        lines: lines
            .into_iter()
            .map(|resolution| CustomModifierLine {
                text: "line".to_owned(),
                resolution,
            })
            .collect(),
        attributes: Vec::new(),
    };
    let with = |blocks: Vec<CustomModifierBlock>| {
        let mut b = witch(1);
        b.config.sets.push(ConfigSet {
            id: ConfigSetId(1),
            title: None,
            inputs: Ordered::new(),
            custom_modifiers: blocks,
            attributes: Vec::new(),
        });
        run(&b)
    };
    let bare = run(&witch(1));
    let life = value_of(&bare, Field::Life);

    // An enabled block's resolved line acts as a character-wide modifier;
    // a disabled block, whatever it holds, and an empty one do nothing.
    let r = with(vec![
        block(true, vec![]),
        block(true, vec![resolved(10)]),
        block(
            false,
            vec![
                resolved(50),
                LineResolution::Unresolved(UnresolvedReason::NoTemplate),
            ],
        ),
    ]);
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    assert_eq!(value_of(&r, Field::Life), life + 10.0);
    let top = r.fields[&Field::Life].node.unwrap();
    assert!(
        r.graph
            .iter()
            .filter(|(i, _, _)| i.get() <= top.get())
            .any(|(_, n, _)| format!("{n:?}").contains("CustomModifier { block: 1, line: 0 }")),
        "the graph names the line"
    );

    // A line without a usable resolution is a reason, under its block and
    // line; the resolved line still acts.
    let r = with(vec![
        block(false, vec![resolved(50)]),
        block(
            true,
            vec![
                resolved(10),
                LineResolution::Unresolved(UnresolvedReason::NoTemplate),
                LineResolution::Pending,
                LineResolution::Excluded(Exclusion::Custom),
                LineResolution::Continues { line: 0 },
            ],
        ),
    ]);
    let FieldState::Partial(p) = &r.fields[&Field::Life].state else {
        panic!("not partial");
    };
    let at = |line| Source::CustomModifier { block: 1, line };
    assert_eq!(
        p.iter().cloned().collect::<Vec<_>>(),
        [
            UnsupportedReason::UnresolvedLine {
                source: at(1),
                reason: "no-template",
            },
            UnsupportedReason::ExcludedLine {
                source: at(3),
                exclusion: "custom",
            },
            UnsupportedReason::PendingLine { source: at(2) },
            UnsupportedReason::UnreadLine { source: at(4) },
        ]
    );

    assert_eq!(value_of(&r, Field::Life), life + 10.0);

    // A ranged line has no rolled value (the host rolls item lines only):
    // its value stays unsettled.
    let r = with(vec![block(
        true,
        vec![LineResolution::Resolved {
            result: Resolved::Stats(vec![StatLine {
                stat: StatId::new("base_maximum_life"),
                value: StatValue::Ranged { min: 10, max: 20 },
            }]),
            adapted: None,
        }],
    )]);
    let FieldState::Indeterminate { reasons, .. } = &r.fields[&Field::Life].state else {
        panic!("{:?}", r.fields[&Field::Life].state);
    };
    assert!(
        reasons
            .iter()
            .any(|i| matches!(i, IndeterminateReason::UnsettledValue { .. })),
        "{reasons:?}"
    );
}

/// PoB's legacy `customMods` input (P3-12d): PoB's `Load` makes its text
/// the set's only block when the set has no block or one block with empty
/// text (even a disabled one), and discards it otherwise; the last input
/// of the name counts (`ConfigTab.lua` 872 to 884).
#[test]
fn legacy_custom_mods_should_act_as_pob_migrates_them() {
    use loom_domain::{
        ConfigInput, ConfigInputKind, ConfigValue, CustomModifierBlock, CustomModifierLine,
        OpaqueNode, UnresolvedReason,
    };

    let resolved = |v: i64| LineResolution::Resolved {
        result: Resolved::Stats(vec![stat("base_maximum_life", v)]),
        adapted: None,
    };
    let legacy = |value: ConfigValue, lines: Vec<LineResolution>| ConfigInput {
        name: "customMods".to_owned(),
        value,
        kind: ConfigInputKind::Input,
        lines: lines
            .into_iter()
            .map(|resolution| CustomModifierLine {
                text: "line".to_owned(),
                resolution,
            })
            .collect(),
        attributes: Vec::new(),
    };
    let text = || ConfigValue::String("line".to_owned());
    let block = |enabled: bool, text: &str, life: Option<i64>| CustomModifierBlock {
        title: Some("Default".to_owned()),
        enabled,
        text: text.to_owned(),
        lines: life
            .map(|v| CustomModifierLine {
                text: "line".to_owned(),
                resolution: resolved(v),
            })
            .into_iter()
            .collect(),
        attributes: Vec::new(),
    };
    let set_of = |inputs: Vec<ConfigInput>, blocks: Vec<CustomModifierBlock>| {
        let mut set = ConfigSet {
            id: ConfigSetId(1),
            title: None,
            inputs: Ordered::new(),
            custom_modifiers: blocks,
            attributes: Vec::new(),
        };
        for i in inputs {
            set.inputs.push(i);
        }
        set
    };
    let with = |inputs: Vec<ConfigInput>, blocks: Vec<CustomModifierBlock>| {
        let mut b = witch(1);
        b.config.sets.push(set_of(inputs, blocks));
        run(&b)
    };
    let reasons = |r: &CalcResult| match &r.fields[&Field::Life].state {
        FieldState::Partial(p) => p.iter().cloned().collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let bare = run(&witch(1));
    let life = value_of(&bare, Field::Life);

    // No block: the lines act, with their input and line in the graph.
    let r = with(vec![legacy(text(), vec![resolved(10)])], vec![]);
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    assert_eq!(value_of(&r, Field::Life), life + 10.0);
    let top = r.fields[&Field::Life].node.unwrap();
    assert!(
        r.graph
            .iter()
            .filter(|(i, _, _)| i.get() <= top.get())
            .any(|(_, n, _)| format!("{n:?}")
                .contains("ConfigInputLine { input: \"customMods\", line: 0 }")),
        "the graph names the line"
    );
    // One block with empty (whitespace) text, even disabled: replaced.
    for enabled in [true, false] {
        let r = with(
            vec![legacy(text(), vec![resolved(10)])],
            vec![block(enabled, "\n\t\t\t", None)],
        );
        assert_eq!(value_of(&r, Field::Life), life + 10.0, "{enabled}");
        assert_eq!(state(&r, Field::Life), StateKind::Complete);
    }
    // A block with text (even one without a modifier line, or disabled),
    // or two blocks: PoB discards the input, and it is no reason.
    for blocks in [
        vec![block(true, "x", Some(5))],
        vec![block(false, "x", Some(5))],
        vec![block(true, "^1", None)],
        vec![block(true, "", None), block(true, "", None)],
    ] {
        let enabled_life: f64 = blocks
            .iter()
            .filter(|b| b.enabled)
            .map(|b| 5.0 * b.lines.len() as f64)
            .sum();
        let r = with(vec![legacy(text(), vec![resolved(10)])], blocks);
        assert_eq!(state(&r, Field::Life), StateKind::Complete);
        assert_eq!(value_of(&r, Field::Life), life + enabled_life);
    }
    // The last input of the name counts.
    let r = with(
        vec![
            legacy(text(), vec![resolved(50)]),
            legacy(text(), vec![resolved(10)]),
        ],
        vec![],
    );
    assert_eq!(value_of(&r, Field::Life), life + 10.0);
    // An empty text and `false` do nothing.
    for value in [
        ConfigValue::String(String::new()),
        ConfigValue::Boolean(false),
    ] {
        let r = with(vec![legacy(value, vec![])], vec![]);
        assert_eq!(state(&r, Field::Life), StateKind::Complete);
        assert_eq!(value_of(&r, Field::Life), life);
    }
    // A line without a usable resolution is a reason under its input and
    // line.
    let r = with(
        vec![legacy(
            text(),
            vec![
                resolved(10),
                LineResolution::Unresolved(UnresolvedReason::NoTemplate),
            ],
        )],
        vec![],
    );
    assert_eq!(
        reasons(&r),
        [UnsupportedReason::UnresolvedLine {
            source: Source::ConfigInputLine {
                input: "customMods".to_owned(),
                line: 1,
            },
            reason: "no-template",
        }]
    );
    assert_eq!(value_of(&r, Field::Life), life + 10.0);

    // Not known, so the input is a reason and its lines do not act: a
    // number or `true` (PoB fails on them), untyped content in the set,
    // or outside any set when the set is set 1.
    let unknown = UnsupportedReason::UnmodelledConfig {
        input: "customMods".to_owned(),
    };
    for value in [
        ConfigValue::Boolean(true),
        ConfigValue::Number(Sourced::new(loom_domain::Number(5.0))),
    ] {
        let r = with(vec![legacy(value, vec![])], vec![]);
        assert_eq!(reasons(&r), std::slice::from_ref(&unknown));
    }
    let mut set = set_of(vec![legacy(text(), vec![resolved(10)])], vec![]);
    set.inputs
        .push_opaque(OpaqueNode::element("CustomModifierBlock"));
    let mut b = witch(1);
    b.config.sets.push(set);
    let r = run(&b);
    assert!(reasons(&r).contains(&unknown));
    assert_eq!(value_of(&r, Field::Life), life);
    let mut b = witch(1);
    b.config
        .sets
        .push_opaque(OpaqueNode::element("CustomModifierBlock"));
    b.config
        .sets
        .push(set_of(vec![legacy(text(), vec![resolved(10)])], vec![]));
    let r = run(&b);
    assert!(reasons(&r).contains(&unknown));
    assert_eq!(value_of(&r, Field::Life), life);

    // Only the active set's input acts.
    let mut b = witch(1);
    b.config.active = Some(ConfigSetId(2));
    b.config
        .sets
        .push(set_of(vec![legacy(text(), vec![resolved(10)])], vec![]));
    let mut other = set_of(vec![], vec![]);
    other.id = ConfigSetId(2);
    b.config.sets.push(other);
    let r = run(&b);
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    assert_eq!(value_of(&r, Field::Life), life);

    // Lines on any other input (a build document can carry them) are a
    // reason under its name, never ignored or applied.
    let mut stray = legacy(text(), vec![resolved(10)]);
    stray.name = "conditionStationary".to_owned();
    let r = with(vec![stray], vec![]);
    assert_eq!(
        reasons(&r),
        [UnsupportedReason::UnmodelledConfig {
            input: "conditionStationary".to_owned(),
        }]
    );
    assert_eq!(value_of(&r, Field::Life), life);

    // PoB's layout before config sets (P3-12e): set 1 holds PoB's empty
    // default block before the blocks read. No block read: the lines act.
    // One block read, even an empty one, makes two: PoB discards the
    // input, and only the block's lines act.
    let flat = |blocks: Vec<CustomModifierBlock>| {
        let mut b = witch(1);
        b.config.layout = loom_domain::ConfigLayout::Flat;
        b.config
            .sets
            .push(set_of(vec![legacy(text(), vec![resolved(10)])], blocks));
        run(&b)
    };
    let r = flat(vec![]);
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    assert_eq!(value_of(&r, Field::Life), life + 10.0);
    for (blocks, added) in [
        (vec![block(true, "", None)], 0.0),
        (vec![block(false, "\n", None)], 0.0),
        (vec![block(true, "x", Some(5))], 5.0),
    ] {
        let r = flat(blocks);
        assert_eq!(state(&r, Field::Life), StateKind::Complete);
        assert_eq!(value_of(&r, Field::Life), life + added);
    }
}

#[test]
fn untyped_config_content_should_be_a_reason() {
    use loom_domain::OpaqueNode;

    let untyped = [&UnsupportedReason::UnmodelledConfig {
        input: "<untyped>".to_owned(),
    }];
    let partial = |b: &loom_domain::Build| {
        let r = run(b);
        let FieldState::Partial(p) = &r.fields[&Field::Life].state else {
            panic!("not partial");
        };
        p.iter().cloned().collect::<Vec<_>>()
    };
    // Content outside a config set (PoB loads it into set 1), with no set
    // and beside one.
    let mut b = witch(1);
    b.config
        .sets
        .push_opaque(OpaqueNode::element("CustomModifierBlock"));
    assert_eq!(partial(&b).iter().collect::<Vec<_>>(), untyped);
    b.config.sets.push(ConfigSet {
        id: ConfigSetId(1),
        title: None,
        inputs: Ordered::new(),
        custom_modifiers: Vec::new(),
        attributes: Vec::new(),
    });
    assert_eq!(partial(&b).iter().collect::<Vec<_>>(), untyped);
    // A block kept whole in a set.
    let mut b = witch(1);
    let mut set = ConfigSet {
        id: ConfigSetId(1),
        title: None,
        inputs: Ordered::new(),
        custom_modifiers: Vec::new(),
        attributes: Vec::new(),
    };
    set.inputs
        .push_opaque(OpaqueNode::element("CustomModifierBlock"));
    b.config.sets.push(set);
    assert_eq!(partial(&b).iter().collect::<Vec<_>>(), untyped);
}

#[test]
fn the_last_spec_line_of_a_key_should_count() {
    // Two quality lines: PoB keeps the last (10): 120 x 1.1 = 132.
    let plate = item(
        2,
        vec![spec_line("Quality", "20"), spec_line("Quality", "10")],
    );
    let b = with_items(witch(90), vec![plate], &[("Body Armour", 2, false)]);
    let r = run_with(&b, &with_bases(&[(2, "Test Plate")]));
    assert_eq!(value(&r, Field::Armour), 132.0);
}

#[test]
fn a_shield_in_the_swap_set_in_use_should_count_as_the_off_hand() {
    let shield = item(4, vec![]);
    let mut b = witch(90);
    b.items.entries.push(ItemsEntry::Item(shield));
    let mut set = ItemSet {
        id: ItemSetId(1),
        title: None,
        slots: Ordered::new(),
        attributes: vec![Attribute::new("useSecondWeaponSet", "true")],
    };
    set.slots.push(SlotEntry {
        slot: SlotId::new("Weapon 2 Swap"),
        item: Some(ItemId(4)),
        attributes: Vec::new(),
    });
    b.items.entries.push(ItemsEntry::Set(set));
    let r = run_with(&b, &with_bases(&[(4, "Test Shield")]));
    assert_eq!(value(&r, Field::BlockChance), 24.0);
    assert_eq!(value(&r, Field::Armour), 10.0);
    assert_eq!(state(&r, Field::BlockChance), StateKind::Complete);
}

#[test]
fn a_resistance_penalty_that_is_not_a_number_should_be_a_reason() {
    let mut b = witch(1);
    let mut config = ConfigSet {
        id: ConfigSetId(1),
        title: None,
        inputs: Ordered::new(),
        custom_modifiers: Vec::new(),
        attributes: Vec::new(),
    };
    config.inputs.push(ConfigInput {
        name: "resistancePenalty".to_owned(),
        value: ConfigValue::String("Act 5".to_owned()),
        kind: loom_domain::ConfigInputKind::Input,
        lines: Vec::new(),
        attributes: Vec::new(),
    });
    b.config.sets.push(config);
    let r = run(&b);
    assert_eq!(value(&r, FIRE), -60.0);
    assert_eq!(partial_reasons(&r, FIRE), ["unmodelled-config"]);
}

#[test]
fn rows_should_sum_in_pobs_slot_order() {
    // Every slot and the global row; the sum is taken in PoB's order.
    let bases = [
        (1, "Helmet"),
        (2, "Gloves"),
        (3, "Boots"),
        (4, "Body Armour"),
        (5, "Weapon 2"),
    ];
    let items = bases.iter().map(|(id, _)| item(*id, vec![])).collect();
    let slots: Vec<_> = bases.iter().map(|(id, s)| (*s, *id, false)).collect();
    let mut b = with_items(witch(90), items, &slots);
    b.items.entries.push(ItemsEntry::Item(item(
        9,
        vec![modifier(vec![
            stat("base_physical_damage_reduction_rating", 7),
            stat("physical_damage_reduction_rating_+%", 13),
        ])],
    )));
    let r = run_with(
        &b,
        &with_bases(&[
            (1, "Test Plate"),
            (2, "Test Plate"),
            (3, "Test Plate"),
            (4, "Test Plate"),
            (5, "Test Shield"),
        ]),
    );
    // Item 9 is in no slot: only the pieces. 120 x 4 + 10, no increase.
    assert_eq!(value(&r, Field::Armour), 490.0);
    let top = r.fields[&Field::Armour].node.unwrap();
    let rows: Vec<&'static str> = r
        .graph
        .iter()
        .filter(|(i, _, _)| i.get() < top.get())
        .filter_map(|(_, n, _)| match n {
            Node::Product {
                term: Term::Step(s),
                ..
            } if s.starts_with("slot.") => Some(*s),
            _ => None,
        })
        .collect();
    let armour_rows: Vec<_> = rows.iter().rev().take(5).rev().copied().collect();
    assert_eq!(
        armour_rows,
        [
            "slot.helmet",
            "slot.gloves",
            "slot.boots",
            "slot.body-armour",
            "slot.weapon-2"
        ]
    );
}

// ------------------------------------------------------------- the graph

#[test]
fn life_should_expose_its_breakdown_terms() {
    let r = run(&with_spec(witch(90), spec(&[1])));
    let life = r.fields[&Field::Life].node.unwrap();
    let all: Vec<_> = r
        .graph
        .iter()
        .filter(|(i, _, _)| i.get() < life.get())
        .collect();
    let below = |term: Term| {
        all.iter()
            .rev()
            .find(|(_, n, _)| match n {
                Node::Sum { term: t, .. }
                | Node::Product { term: t, .. }
                | Node::PercentFactor { term: t, .. } => *t == term,
                _ => false,
            })
            .map(|(_, _, v)| *v)
    };
    assert_eq!(below(Term::Base), Some(1135.0));
    assert_eq!(below(Term::Increased), Some(1.08));
    assert_eq!(below(Term::More), Some(1.0));
    assert!(matches!(
        r.graph.node(life),
        Some(Node::Max {
            term: Term::Result,
            ..
        })
    ));
}

#[test]
fn two_runs_should_give_the_same_result() {
    let b = with_spec(witch(90), spec(&[1, 2, 3]));
    assert_eq!(format!("{:?}", run(&b)), format!("{:?}", run(&b)));
}

// ------------------------------------------------------- an item's values

/// `loom_calc::item_values` (B-2 item evidence, E5): the nodes the
/// calculation builds for an item's own values, read for the item card.
#[test]
fn item_values_should_be_the_calculations_own_nodes() {
    use loom_calc::poe1::{ArmourSlot, Defence};
    let values = |b: &Build, o: &CalcOptions| {
        let data = Data::new();
        let options = with_passives(b, o);
        loom_calc::item_values(&CalcInput::new(b, &data, &options)).unwrap()
    };
    // A body armour's shown armour gives its roll back (E4); a shield's
    // block is floored.
    let b = with_items(
        witch(1),
        vec![item(2, vec![spec_line("Armour", "113")]), item(3, vec![])],
        &[("Body Armour", 2, false), ("Weapon 2", 3, false)],
    );
    let v = values(&b, &with_bases(&[(2, "Test Plate"), (3, "Test Shield")]));
    assert_eq!(
        v.defences,
        [
            (ArmourSlot::BodyArmour, Defence::Armour, 113.0),
            (ArmourSlot::Weapon2, Defence::Armour, 10.0)
        ]
    );
    assert_eq!(v.block, Some(24.0));
    assert_eq!(v.weapon, None);
    // A hybrid local flat is subtracted too, so the shown value comes back
    // (item-evidence.md, E4): Test Robe's evasion 10 to 20, +10 to
    // evasion and energy shield, shown 25: (25 - 10 - 10) / 10 = 0.5, so
    // 10 + 10 + 10 x 0.5 = 25. PoB subtracts only the base's 10, clamps
    // (25 - 10) / 10 to 1, and gives 30.
    let b = with_items(
        witch(1),
        vec![item(
            2,
            vec![
                spec_line("Evasion Rating", "25"),
                modifier(vec![stat("local_evasion_rating_and_energy_shield", 10)]),
            ],
        )],
        &[("Body Armour", 2, false)],
    );
    let v = values(&b, &with_bases(&[(2, "Test Robe")]));
    assert!(
        v.defences
            .contains(&(ArmourSlot::BodyArmour, Defence::Evasion, 25.0)),
        "{:?}",
        v.defences
    );
    // A sword at 20% quality: 4-9 physical scaled and rounded, 645 ms, 5%.
    let b = with_items(
        witch(1),
        vec![item(2, vec![spec_line("Quality", "+20%")])],
        &[("Weapon 1", 2, false)],
    );
    let v = values(&b, &with_bases(&[(2, "Test Sword")]));
    let weapon = v.weapon.unwrap();
    assert_eq!(weapon.damage, [(DamageType::Physical, 5.0, 11.0)]);
    assert_eq!(weapon.attack_rate, 1000.0 / 645.0);
    assert_eq!(weapon.crit_chance, 5.0);
    assert!(v.defences.is_empty());
    assert_eq!(v.block, None);
}

#[test]
fn a_granted_passive_should_read_the_tree_packs_stats() {
    // A ring that allocates node 5 (the data's: +50 maximum life).
    let ring = item(1, vec![modifier(vec![stat("mod_granted_passive_hash", 5)])]);
    let b = with_items(witch(90), vec![ring], &[("Ring 1", 1, false)]);
    let table = value(&run(&b), Field::Life);
    // The spec's tree version is a pack whose node 5 gives 70: the pack's
    // stats count, not the table's.
    let mut options = options(Some("3_29"));
    let mut pack = loom_calc::PackStats::default();
    pack.passives.insert(
        NodeId(5),
        loom_calc::PackNode {
            stats: vec![amount("base_maximum_life", 70)],
            kind: loom_calc::input::PassiveKind {
                notable: true,
                ascendancy: false,
                life_mastery: false,
            },
            unresolved: Vec::new(),
            buffs: Vec::new(),
        },
    );
    options.passives.pack = Some(pack.clone());
    let packed = value(&run_with(&b, &options), Field::Life);
    // 20 more base life, times the level's increase (none here).
    assert_eq!(packed - table, 20.0);
    // A node the pack lacks is not read from the table.
    pack.passives.clear();
    options.passives.pack = Some(pack);
    let r = run_with(&b, &options);
    assert_eq!(state(&r, Field::Life), StateKind::Indeterminate);
}

/// A level 90 Witch with `stats` as one enabled block of resolved custom
/// lines (P6-10b review tests).
fn witch_with(stats: &[(&str, i64)]) -> CalcResult {
    witch_with_inputs(stats, &[])
}

/// [`witch_with`] with config inputs of the same set.
fn witch_with_inputs(stats: &[(&str, i64)], inputs: &[(&str, ConfigValue)]) -> CalcResult {
    use loom_domain::{CustomModifierBlock, CustomModifierLine};
    let mut b = witch(90);
    let mut set_inputs = Ordered::new();
    for (name, value) in inputs {
        set_inputs.push(ConfigInput {
            name: (*name).to_owned(),
            value: value.clone(),
            kind: loom_domain::ConfigInputKind::Input,
            lines: Vec::new(),
            attributes: Vec::new(),
        });
    }
    b.config.sets.push(ConfigSet {
        id: ConfigSetId(1),
        title: None,
        inputs: set_inputs,
        custom_modifiers: vec![CustomModifierBlock {
            title: None,
            enabled: true,
            text: String::new(),
            lines: stats
                .iter()
                .map(|(id, v)| CustomModifierLine {
                    text: (*id).to_owned(),
                    resolution: LineResolution::Resolved {
                        result: Resolved::Stats(vec![stat(id, *v)]),
                        adapted: None,
                    },
                })
                .collect(),
            attributes: Vec::new(),
        }],
        attributes: Vec::new(),
    });
    run(&b)
}

/// Zealot's Oath (P6-10b): life regenerates nothing and its flat
/// regeneration is energy shield's; life's reasons go with it (review).
#[test]
fn zealots_oath_should_move_life_regeneration_and_its_reasons() {
    let life_regen = Field::Poe1(Poe1Field::LifeRegen);
    let es_regen = Field::Poe1(Poe1Field::EnergyShieldRegen);
    // 600 per minute: 10 life per second.
    let flat = ("base_life_regeneration_rate_per_minute", 600);
    let es = ("base_maximum_energy_shield", 100);
    let r = witch_with(&[flat, es]);
    assert_eq!(value_of(&r, life_regen), 10.0);
    assert_eq!(value_of(&r, es_regen), 0.0);
    assert_eq!(state(&r, es_regen), StateKind::Complete);

    let oath = ("regenerate_energy_shield_instead_of_life", 1);
    let r = witch_with(&[flat, es, oath]);
    assert_eq!(value_of(&r, life_regen), 0.0);
    assert_eq!(value_of(&r, es_regen), 10.0);
    assert_eq!(state(&r, es_regen), StateKind::Complete);

    // Life regeneration per level (close-out M2; until then the example of
    // a regeneration reason carried to energy shield): 60 per minute, 1 per
    // second per level, moved to energy shield too.
    let per_level = ("life_regeneration_rate_per_minute_per_level", 60);
    let r = witch_with(&[flat, es, oath, per_level]);
    assert_eq!(value_of(&r, life_regen), 0.0);
    assert_eq!(value_of(&r, es_regen), 100.0);
    assert_eq!(state(&r, es_regen), StateKind::Complete);
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    assert_eq!(
        state(&r, Field::Poe1(Poe1Field::ManaRegen)),
        StateKind::Complete
    );
}

/// Life regenerated per endurance charge (P6-11bq): the stat per minute,
/// read per second, times the count; nothing without the charges.
#[test]
fn life_regeneration_per_endurance_charge_should_follow_the_count() {
    let life_regen = Field::Poe1(Poe1Field::LifeRegen);
    // 6000 per minute: 100 life per second per charge.
    let line = ("life_regen_per_minute_per_endurance_charge", 6000);
    let r = witch_with(&[line]);
    assert_eq!(value_of(&r, life_regen), 0.0);
    assert_eq!(state(&r, life_regen), StateKind::Complete);
    let r = witch_with_inputs(
        &[line],
        &[("useEnduranceCharges", ConfigValue::Boolean(true))],
    );
    assert_eq!(value_of(&r, life_regen), 300.0);
    assert_eq!(state(&r, life_regen), StateKind::Complete);
}

/// Life regenerated per fortification (P6-11bu): 0.1% of life per second
/// per stack (6 per minute) at the default 20 stacks while fortified, 2% of
/// life; nothing when not fortified.
#[test]
fn life_regeneration_per_fortification_should_follow_the_stacks() {
    let life_regen = Field::Poe1(Poe1Field::LifeRegen);
    let line = ("life_regeneration_per_minute_%_per_fortification", 6);
    let r = witch_with(&[line]);
    assert_eq!(value_of(&r, life_regen), 0.0);
    assert_eq!(state(&r, life_regen), StateKind::Complete);
    let r = witch_with_inputs(
        &[line],
        &[("buffFortification", ConfigValue::Boolean(true))],
    );
    let want = value_of(&r, Field::Life) * 0.02;
    assert!((value_of(&r, life_regen) - want).abs() <= 0.05, "{want}");
    assert_eq!(state(&r, life_regen), StateKind::Complete);
}

/// "#% increased Movement Speed if you have Equipped Boots with no Socketed
/// Gems" (the agent list; P6-10b's movement marker before): with no boots
/// equipped the state is settled false, so the line gives nothing and
/// every field stays `Complete`. (The marker lists keep their own test in
/// `poe1::mapping`; no marker stat is left for this build's fields.)
#[test]
fn the_boots_line_should_follow_its_settled_state() {
    let r = witch_with(&[("movement_velocity_+%_while_no_gems_in_boots", 5)]);
    assert_eq!(value_of(&r, Field::Poe1(Poe1Field::MovementSpeedMod)), 1.0);
    for field in [
        Field::Life,
        Field::Mana,
        Field::Poe1(Poe1Field::LifeRegen),
        Field::Poe1(Poe1Field::ManaRegen),
        Field::Poe1(Poe1Field::MovementSpeedMod),
        Field::Poe1(Poe1Field::EffectiveMovementSpeedMod),
    ] {
        assert_eq!(state(&r, field), StateKind::Complete, "{field}");
    }
}

/// Movement speed (P6-10b): `(1 + inc / 100) x more`, and the effective
/// one times the action speed modifier, never below 0.
#[test]
fn movement_speed_should_follow_pob() {
    let movement = Field::Poe1(Poe1Field::MovementSpeedMod);
    let effective = Field::Poe1(Poe1Field::EffectiveMovementSpeedMod);
    let r = witch_with(&[]);
    assert_eq!(value_of(&r, movement), 1.0);
    assert_eq!(value_of(&r, effective), 1.0);
    // 20% increased movement speed, 10% reduced action speed.
    let r = witch_with(&[("base_movement_velocity_+%", 20), ("action_speed_-%", 10)]);
    assert_eq!(value_of(&r, movement), 1.2);
    assert_eq!(value_of(&r, effective), 1.2 * 0.9);
    assert_eq!(state(&r, effective), StateKind::Complete);
    // 150% reduced action speed: the modifier stops at 0.
    let r = witch_with(&[("action_speed_-%", 150)]);
    assert_eq!(value_of(&r, effective), 0.0);
}

#[test]
fn the_calculation_modes_should_change_nothing_without_their_skills() {
    // Full coverage F3: the armour mode sets only the conditions of
    // unmapped stats; the warcry mode is a reason only with a warcry.
    let bare = run(&witch(1));
    let text = |v: &str| ConfigValue::String(v.to_owned());
    for (name, v) in [
        ("armourCalculationMode", "MIN"),
        ("armourCalculationMode", "AVERAGE"),
        ("armourCalculationMode", "MAX"),
        ("warcryMode", "AVERAGE"),
        ("warcryMode", "MAX"),
    ] {
        let r = run(&with_inputs(witch(1), &[(name, text(v))]));
        assert_eq!(state(&r, Field::Life), StateKind::Complete, "{name} {v}");
        assert_eq!(value(&r, Field::Life), value(&bare, Field::Life));
    }
    // A value of another type: the armour mode is a reason; the warcry
    // mode still needs a warcry.
    let r = run(&with_inputs(
        witch(1),
        &[("armourCalculationMode", ConfigValue::Boolean(true))],
    ));
    assert_eq!(partial_reasons(&r, Field::Life), ["unmodelled-config"]);
}

#[test]
fn the_skill_counts_on_you_should_change_nothing_without_their_lines() {
    // Full coverage F3, batch 10: each only sets a named multiplier.
    let bare = run(&witch(1));
    let n = |v: f64| ConfigValue::Number(Sourced::new(loom_domain::Number(v)));
    for name in [
        "bannerValour",
        "configSnipeStages",
        "curseOverlaps",
        "minionPactLife",
        "multiplierHexDoom",
        "multiplierUsedVaalSkillInPast8Seconds",
        "voltaxicBurstSpellsQueued",
        // Batch 12: the enemy's bleeds and poisons (their ailments only).
        "multiplierBleedsOnEnemy",
        "multiplierPoisonOnEnemy",
        // Batch 13: four counts on the enemy.
        "multiplierCurseDurationExpiredOnEnemy",
        "multiplierCurseExpiredOnEnemy",
        "multiplierFrozenByYouSeconds",
        "multiplierRuptureStacks",
        // Batch 19: the non-Vaal and permanent minion counts.
        "multiplierNonVaalSummonedMinion",
        "multiplierPermanentMinion",
        // Batch 14: the counts PoB gives named skills.
        "barkskinStacks",
        "bloodsoakedBannerStages",
        "conditionCorruptingCryStages",
    ] {
        let r = run(&with_inputs(witch(1), &[(name, n(3.0))]));
        assert_eq!(state(&r, Field::Life), StateKind::Complete, "{name}");
        assert_eq!(value(&r, Field::Life), value(&bare, Field::Life));
    }
    // Batch 14: the checks PoB gives named skills, and Fanaticism and Wild
    // Savagery without the lines that grant them.
    for name in [
        "bladestormInBloodstorm",
        "buffFanaticism",
        "buffWildSavagery",
        "iceNovaCastOnFrostbolt",
        "vortexCastOnFrostbolt",
    ] {
        let r = run(&with_inputs(
            witch(1),
            &[(name, ConfigValue::Boolean(true))],
        ));
        assert_eq!(state(&r, Field::Life), StateKind::Complete, "{name}");
        assert_eq!(value(&r, Field::Life), value(&bare, Field::Life));
    }
    // Batch 16: the gem flasks' checks, read only by the Chalices' lines.
    for name in [
        "conditionUsedAmethystFlaskRecently",
        "conditionUsedRubyFlaskRecently",
        "conditionUsedSapphireFlaskRecently",
        "conditionUsedTopazFlaskRecently",
    ] {
        let r = run(&with_inputs(
            witch(1),
            &[(name, ConfigValue::Boolean(true))],
        ));
        assert_eq!(state(&r, Field::Life), StateKind::Complete, "{name}");
        assert_eq!(value(&r, Field::Life), value(&bare, Field::Life));
    }
    // Batch 18: Bleeding on you without its chill line, and the enemy
    // Excommunicated or affected by Hallowing Flame without the lines that
    // let you inflict them.
    for name in [
        "conditionBleeding",
        "conditionEnemyExcommunicated",
        "conditionEnemyHallowingFlame",
        // Batch 21: the single bleed check without Blood Sap Tincture's
        // line, and the non-poisoned check without a poison.
        "conditionNonPoisonedOnly",
        "conditionSingleBleed",
    ] {
        let r = run(&with_inputs(
            witch(1),
            &[(name, ConfigValue::Boolean(true))],
        ));
        assert_eq!(state(&r, Field::Life), StateKind::Complete, "{name}");
        assert_eq!(value(&r, Field::Life), value(&bare, Field::Life));
    }
    // Batch 15: Sacrificial Zeal reaches only a spell's hit (its fixture);
    // the character's own fields stay complete.
    let r = run(&with_inputs(
        witch(1),
        &[("buffSacrificialZeal", ConfigValue::Boolean(true))],
    ));
    assert_eq!(state(&r, Field::Life), StateKind::Complete);
    assert_eq!(value(&r, Field::Life), value(&bare, Field::Life));
}

/// F4 batch 13: a pool's own degeneration takes from its net regeneration,
/// and Death's Oath's chaos degeneration counts in the build's degeneration
/// when its condition holds. As PoB's on the batch's fixtures (level 90
/// Witch: life 1125, mana 590, mana regeneration 10.3, no energy shield).
#[test]
fn a_pools_own_degeneration_should_take_from_its_net_regeneration() {
    let close = |a: f64, b: f64| (a - b).abs() < 0.05;
    // Death's Oath, 27000 per minute; "Lose 7% of Mana per Second", 420
    // per minute; "Lose 2% of Life per second if you have been Hit
    // Recently", 120 per minute.
    let armour = item(
        1,
        vec![modifier(vec![stat(
            "deaths_oath_debuff_on_kill_base_chaos_damage_to_deal_per_minute",
            27000,
        )])],
    );
    let boots = item(
        2,
        vec![modifier(vec![stat("mana_degeneration_per_minute_%", 420)])],
    );
    let ring = item(
        3,
        vec![modifier(vec![stat(
            "life_loss_%_per_minute_if_have_been_hit_recently",
            120,
        )])],
    );
    let b = with_items(
        witch(90),
        vec![armour, boots, ring],
        &[
            ("Body Armour", 1, false),
            ("Boots", 2, false),
            ("Ring 1", 3, false),
        ],
    );
    let degen = Field::Poe1(Poe1Field::TotalBuildDegen);
    let net = |r: &CalcResult, pool| value(r, Field::Poe1(Poe1Field::NetRegen(pool)));
    // Without the kill, no build degeneration and no net fields.
    let r = run(&b);
    assert!(r.fields.get(&degen).and_then(|f| f.value).is_none());
    // The kill: 450 per second, times the -60% chaos resistance, 720, all
    // from life. Mana: 10.3 - 590 x 7% = -31.0. Life, not hit: -720.
    let r = run(&with_inputs(
        b.clone(),
        &[("conditionKilledLast3Seconds", ConfigValue::Boolean(true))],
    ));
    assert!(close(value(&r, degen), 720.0), "{}", value(&r, degen));
    assert!(close(net(&r, Pool::Mana), -31.0), "{}", net(&r, Pool::Mana));
    assert!(
        close(net(&r, Pool::Life), -720.0),
        "{}",
        net(&r, Pool::Life)
    );
    // Hit recently too: 1125 x 2% = 22.5 more off life.
    let r = run(&with_inputs(
        b,
        &[
            ("conditionKilledLast3Seconds", ConfigValue::Boolean(true)),
            ("conditionBeenHitRecently", ConfigValue::Boolean(true)),
        ],
    ));
    assert!(
        close(net(&r, Pool::Life), -742.5),
        "{}",
        net(&r, Pool::Life)
    );
    assert!(close(net(&r, Pool::Mana), -31.0), "{}", net(&r, Pool::Mana));
}
