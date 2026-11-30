//! The main skill's hit as an attack with the weapon in the main hand
//! (Phase 3 plan, step 10): the weapon's values, PoB's skill parts,
//! strength's melee physical damage, conversion, accuracy and the chance
//! to hit, the enemy's armour, and which attacks the engine computes.
//!
//! The data is made up (an attack with Smite's shape under its ID, so its
//! PoB parts apply; a one-handed axe); the expected values follow PoB
//! v2.67.2's formulas (module docs of `loom_calc::poe1::hit`). The mechanic
//! fixtures check the same against the oracle (`docs/phase-3/attack-hits.md`).

use loom_calc::{
    ActiveSkill, BaseName, CalcData, CalcInput, CalcOptions, CalcResult, CharacterBase,
    EffectLevel, Field, FieldState, GemEffect, GrantedEffect, ItemBase, Range, SkillGem,
    StatAmount, StatSet, StatSetLevel, StateKind, UnsupportedReason, WeaponBase, calculate, math,
};
use loom_data::bundle::skills::{ConstantStat, LevelStat};
use loom_domain::{
    Attribute, Build, ClassId, ConfigInput, ConfigSet, ConfigSetId, ConfigValue, DataVersion, Game,
    Gem, GemId, Item, ItemBody, ItemId, ItemLine, ItemSet, ItemSetId, ItemsEntry, LineKind,
    LineResolution, ModSection, ModifierLine, Ordered, Resolved, SkillId, SkillSet, SkillSetId,
    SlotEntry, SlotId, SocketGroup, Sourced, StatId, StatLine, StatValue,
};

// ---------------------------------------------------------------- data

fn version() -> DataVersion {
    DataVersion {
        game: Game::Poe1,
        schema_version: 2,
        steam_build: Some(1),
    }
}

/// An attack effect: no cooldown, an attack speed multiplier of -20%.
fn effect(id: &str, active: &str) -> GrantedEffect {
    GrantedEffect {
        id: id.to_owned(),
        support: false,
        active_skill: Some(active.to_owned()),
        cast_time: 1000,
        attribute: None,
        allowed_types: Vec::new(),
        added_types: Vec::new(),
        excluded_types: Vec::new(),
        added_minion_types: Vec::new(),
        supports_gems_only: false,
        cannot_be_supported: false,
        stat_sets: vec![id.to_owned()],
        levels: vec![EffectLevel {
            level: 1,
            costs: Vec::new(),
            cost_multiplier: 100,
            cooldown: 0,
            stored_uses: 0,
            attack_speed_multiplier: -20,
            attack_time: 0,
            reservations: Vec::new(),
            level_requirement: 0,
            vaal_souls: 0,
            vaal_stored_uses: 0,
            soul_gain_prevention: 0,
        }],
        quality: Vec::new(),
    }
}

/// Smite's shape: 50% of physical converted to lightning, 20% less area
/// damage; base multiplier and effectiveness 100%.
fn stat_set(id: &str) -> StatSet {
    // `TestOverStrike` converts 150%, which PoB scales to 100%.
    let conversion = if id == "TestOverStrike" { 150 } else { 50 };
    StatSet {
        id: id.to_owned(),
        implicit_stats: Vec::new(),
        constant_stats: vec![ConstantStat {
            stat: "skill_physical_damage_%_to_convert_to_lightning".to_owned(),
            value: conversion,
        }],
        base_effectiveness: 1.0,
        incremental_effectiveness: 0.0,
        damage_incremental_effectiveness: None,
        levels: vec![StatSetLevel {
            level: 1,
            spell_crit_chance: 0,
            attack_crit_chance: 0,
            base_multiplier: 0,
            damage_effectiveness: Some(0),
            float_stats: Vec::new(),
            stats: vec![LevelStat {
                stat: "active_skill_area_damage_+%_final".to_owned(),
                value: -20,
                interpolation: Some(1),
            }],
            flags: Vec::new(),
            granted_effects: Vec::new(),
        }],
    }
}

/// Intimidating Cry (close-out): an 8 s cooldown, one stored use, two
/// exerted attacks, no warcry speed.
fn intimidating_cry_effect() -> GrantedEffect {
    GrantedEffect {
        cast_time: 800,
        levels: vec![EffectLevel {
            level: 1,
            costs: Vec::new(),
            cost_multiplier: 100,
            cooldown: 8000,
            stored_uses: 1,
            attack_speed_multiplier: 0,
            attack_time: 0,
            reservations: Vec::new(),
            level_requirement: 0,
            vaal_souls: 0,
            vaal_stored_uses: 0,
            soul_gain_prevention: 0,
        }],
        ..effect("IntimidatingCry", "intimidating-cry")
    }
}

fn intimidating_cry_set() -> StatSet {
    StatSet {
        id: "IntimidatingCry".to_owned(),
        implicit_stats: Vec::new(),
        constant_stats: vec![
            ConstantStat {
                stat: "intimidating_cry_movement_speed_+%_per_5_power_up_to_cap".to_owned(),
                value: 3,
            },
            ConstantStat {
                stat: "skill_empowers_next_x_melee_attacks".to_owned(),
                value: 2,
            },
        ],
        base_effectiveness: 1.0,
        incremental_effectiveness: 0.0,
        damage_incremental_effectiveness: None,
        levels: vec![StatSetLevel {
            level: 1,
            spell_crit_chance: 0,
            attack_crit_chance: 0,
            base_multiplier: 0,
            damage_effectiveness: Some(0),
            float_stats: Vec::new(),
            stats: vec![LevelStat {
                stat: "warcry_speed_+%".to_owned(),
                value: 0,
                interpolation: Some(1),
            }],
            flags: Vec::new(),
            granted_effects: Vec::new(),
        }],
    }
}

fn active(id: &str, classes: &[&str]) -> ActiveSkill {
    ActiveSkill {
        id: id.to_owned(),
        name: id.to_owned(),
        types: ["Attack", "Damage", "Melee", "Area"]
            .iter()
            .map(|t| (*t).to_owned())
            .collect(),
        minion_types: Vec::new(),
        weapon_classes: classes.iter().map(|c| (*c).to_owned()).collect(),
        manually_cast: true,
    }
}

fn gem_row(id: &str) -> (SkillGem, GemEffect) {
    (
        SkillGem {
            base_item: format!("Test/Gems/{id}"),
            strength: 100,
            dexterity: 0,
            intelligence: 0,
            vaal: false,
            effects: vec![id.to_owned()],
        },
        GemEffect {
            id: id.to_owned(),
            name: id.to_owned(),
            granted_effect: Some(id.to_owned()),
            additional_granted_effects: Vec::new(),
            tags: Vec::new(),
        },
    )
}

/// A Templar (20 strength, 10 dexterity), the constants the hit reads, and
/// these skills: `Smite` (PoB's parts apply) and `TestStrike` (the same
/// data, not vetted), both for one-handed axes; `TestMaceStrike` for maces
/// only. Bases: `Test Axe` (one-handed axe, 10 to 20, 800 ms, 5%) and
/// `Test Shield`.
struct Data {
    effects: Vec<GrantedEffect>,
    sets: Vec<StatSet>,
    actives: Vec<ActiveSkill>,
    gems: Vec<SkillGem>,
    gem_effects: Vec<GemEffect>,
}

impl Data {
    fn new() -> Self {
        let ids = [
            "Smite",
            "TestStrike",
            "TestMaceStrike",
            "TestOverStrike",
            "IntimidatingCry",
        ];
        let (gems, gem_effects) = ids.iter().map(|id| gem_row(id)).unzip();
        let mut sets: Vec<StatSet> = ids[..4].iter().map(|id| stat_set(id)).collect();
        sets.push(intimidating_cry_set());
        Self {
            effects: vec![
                effect("Smite", "smite"),
                effect("TestStrike", "smite"),
                effect("TestMaceStrike", "mace-strike"),
                effect("TestOverStrike", "smite"),
                intimidating_cry_effect(),
            ],
            sets,
            actives: vec![
                active("smite", &["One Hand Axe"]),
                active("mace-strike", &["One Hand Mace"]),
                ActiveSkill {
                    id: "intimidating-cry".to_owned(),
                    name: "Intimidating Cry".to_owned(),
                    types: ["Area", "Buff", "Cooldown", "Duration", "Warcry"]
                        .iter()
                        .map(|t| (*t).to_owned())
                        .collect(),
                    minion_types: Vec::new(),
                    weapon_classes: Vec::new(),
                    manually_cast: true,
                },
            ],
            gems,
            gem_effects,
        }
    }
}

impl CalcData for Data {
    fn data_version(&self) -> DataVersion {
        version()
    }
    fn character(&self, class: &str) -> Option<CharacterBase> {
        (class == "Templar").then_some(CharacterBase {
            base_life: 38,
            base_mana: 34,
            strength: 20,
            dexterity: 10,
            intelligence: 10,
        })
    }
    fn character_constant(&self, stat: &str) -> Option<i64> {
        match stat {
            "life_per_level" => Some(12),
            "mana_per_level" => Some(6),
            "accuracy_rating_per_level" => Some(2),
            "base_maximum_all_resistances_%" | "maximum_block_%" | "base_maximum_spell_block_%" => {
                Some(75)
            }
            "base_evasion_rating" => Some(15),
            "base_critical_strike_multiplier" => Some(150),
            _ => None,
        }
    }
    fn monster_constant(&self, stat: &str) -> Option<i64> {
        match stat {
            "base_maximum_all_resistances_%" | "maximum_physical_damage_reduction_%" => Some(75),
            _ => None,
        }
    }
    fn item_base(&self, name: &str) -> Option<ItemBase> {
        match name {
            "Test Axe" => Some(ItemBase::Weapon(WeaponBase {
                class: "One Hand Axe".to_owned(),
                physical: Range { min: 10, max: 20 },
                attack_time: 800,
                crit_chance: 500,
            })),
            "Test Mace" => Some(ItemBase::Weapon(WeaponBase {
                class: "One Hand Mace".to_owned(),
                physical: Range { min: 10, max: 20 },
                attack_time: 800,
                crit_chance: 500,
            })),
            // The Q11 check's attack time (Siege Axe, 667 ms).
            "Test Siege Axe" => Some(ItemBase::Weapon(WeaponBase {
                class: "One Hand Axe".to_owned(),
                physical: Range { min: 10, max: 20 },
                attack_time: 667,
                crit_chance: 500,
            })),
            "Broken Axe" => Some(ItemBase::Weapon(WeaponBase {
                class: "One Hand Axe".to_owned(),
                physical: Range { min: 10, max: 20 },
                attack_time: 0,
                crit_chance: 500,
            })),
            "Test Staff" => Some(ItemBase::Weapon(WeaponBase {
                class: "Staff".to_owned(),
                physical: Range { min: 10, max: 20 },
                attack_time: 800,
                crit_chance: 500,
            })),
            "Test Warstaff" => Some(ItemBase::Weapon(WeaponBase {
                class: "Warstaff".to_owned(),
                physical: Range { min: 10, max: 20 },
                attack_time: 800,
                crit_chance: 500,
            })),
            "Test Plate" => Some(ItemBase::Armour(loom_calc::ArmourBase::default())),
            "Test Shield" => Some(ItemBase::Armour(loom_calc::ArmourBase {
                block: Some(20),
                ..loom_calc::ArmourBase::default()
            })),
            _ => None,
        }
    }
    fn passive_stats(&self, _: u32) -> Option<&[StatAmount]> {
        None
    }
    fn mastery_effect_stats(&self, _: u32) -> Option<&[StatAmount]> {
        None
    }
    fn skill_gem(&self, base_item: &str) -> Option<&SkillGem> {
        self.gems.iter().find(|g| g.base_item == base_item)
    }
    fn gem_effect(&self, id: &str) -> Option<&GemEffect> {
        self.gem_effects.iter().find(|e| e.id == id)
    }
    fn granted_effect(&self, id: &str) -> Option<&GrantedEffect> {
        self.effects.iter().find(|e| e.id == id)
    }
    fn active_skill(&self, id: &str) -> Option<&ActiveSkill> {
        self.actives.iter().find(|a| a.id == id)
    }
    fn stat_set(&self, id: &str) -> Option<&StatSet> {
        self.sets.iter().find(|s| s.id == id)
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
}

// ---------------------------------------------------------------- builds

/// A level 1 Templar attacking with `skill` (its `skillPart` when given),
/// holding the items of `slots` (`(slot, base)`), against an enemy
/// configured with `enemy` (armour, evasion, and resistances given, so no
/// monster table is read).
fn build(skill: &str, part: Option<&str>, slots: &[(&str, &str)], enemy: &[(&str, f64)]) -> Build {
    let mut b = Build::new(Game::Poe1);
    b.data = Some(version());
    b.character.class = Some(ClassId::new("Templar"));
    b.character.level = Some(Sourced::new(1));
    b.character.main_socket_group = Some(Sourced::new(1));
    let mut group = SocketGroup {
        label: None,
        enabled: true,
        slot: None,
        main_active_skill: None,
        gems: Ordered::new(),
        attributes: Vec::new(),
    };
    group.gems.push(Gem {
        gem: Some(GemId::new(format!("Test/Gems/{skill}"))),
        skill: Some(SkillId::new(skill)),
        name: None,
        level: Sourced::new(1),
        quality: Sourced::new(0),
        enabled: true,
        attributes: part
            .map(|p| vec![Attribute::new("skillPart", p)])
            .unwrap_or_default(),
    });
    let mut set = SkillSet {
        id: SkillSetId(1),
        title: None,
        groups: Ordered::new(),
        attributes: Vec::new(),
    };
    set.groups.push(group);
    b.skills.sets.push(set);
    let mut items = ItemSet {
        id: ItemSetId(1),
        title: None,
        slots: Ordered::new(),
        attributes: Vec::new(),
    };
    for (i, (slot, _)) in slots.iter().enumerate() {
        let id = ItemId(u32::try_from(i).unwrap_or(0) + 1);
        b.items.entries.push(ItemsEntry::Item(Item {
            id,
            body: ItemBody::default(),
            layout: Ordered::new(),
            text_spacing: Vec::new(),
            attributes: Vec::new(),
        }));
        items.slots.push(SlotEntry {
            slot: SlotId::new(*slot),
            item: Some(id),
            attributes: Vec::new(),
        });
    }
    b.items.entries.push(ItemsEntry::Set(items));
    let mut config = ConfigSet {
        id: ConfigSetId(1),
        title: None,
        inputs: Ordered::new(),
        custom_modifiers: Vec::new(),
        attributes: Vec::new(),
    };
    for (name, v) in enemy {
        config.inputs.push(ConfigInput {
            name: (*name).to_owned(),
            value: ConfigValue::Number(Sourced::new(loom_domain::Number(*v))),
            kind: loom_domain::ConfigInputKind::Input,
            lines: Vec::new(),
            attributes: Vec::new(),
        });
    }
    b.config.sets.push(config);
    b
}

/// Gives item `n` (1-based) these resolved stat lines.
fn with_lines(mut b: Build, n: u32, stats: &[(&str, i64)]) -> Build {
    for entry in b.items.entries.typed_mut() {
        if let ItemsEntry::Item(item) = entry
            && item.id == ItemId(n)
        {
            for (stat, v) in stats {
                item.body.lines.push(ItemLine {
                    source: "a line".to_owned(),
                    kind: LineKind::Modifier(ModifierLine {
                        text: "a line".to_owned(),
                        prefixes: Vec::new(),
                        section: ModSection::Explicit,
                        selected: true,
                        resolution: LineResolution::Resolved {
                            result: Resolved::Stats(vec![StatLine {
                                stat: StatId::new(*stat),
                                value: StatValue::Exact { min: *v, max: *v },
                            }]),
                            adapted: None,
                        },
                    }),
                });
            }
        }
    }
    b
}

/// Sets the item set's second weapon set in use.
fn second_weapon_set(mut b: Build) -> Build {
    for entry in b.items.entries.typed_mut() {
        if let ItemsEntry::Set(set) = entry {
            set.attributes
                .push(Attribute::new("useSecondWeaponSet", "true"));
        }
    }
    b
}

/// An enemy without armour or evasion and no lightning resistance.
const OPEN: [(&str, f64); 3] = [
    ("enemyArmour", 0.0),
    ("enemyEvasion", 0.0),
    ("enemyLightningResist", 0.0),
];

const AXE: [(&str, &str); 1] = [("Weapon 1", "Test Axe")];

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a failure fails the test"
)]
fn run(b: &Build, slots: &[(&str, &str)]) -> CalcResult {
    let data = Data::new();
    let mut options = CalcOptions::default();
    for (i, (_, base)) in slots.iter().enumerate() {
        options.item_bases.insert(
            ItemId(u32::try_from(i).unwrap_or(0) + 1),
            BaseName {
                name: (*base).to_owned(),
                fallback: None,
            },
        );
    }
    let input = CalcInput {
        build: b,
        data: &data,
        options: &options,
    };
    let r = calculate(&input).unwrap();
    r.graph.check().unwrap();
    r
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a failure fails the test"
)]
fn value(r: &CalcResult, field: Field) -> f64 {
    r.fields[&field].value.unwrap()
}

/// The reasons that block `Complete` beyond the monster tables this
/// data leaves out (the enemy's placeholders read them even when the
/// config sets the values): none expected.
fn partial(r: &CalcResult, field: Field) -> Vec<&'static str> {
    match &r.fields[&field].state {
        FieldState::Complete => Vec::new(),
        FieldState::Partial(p) => p.iter().map(UnsupportedReason::name).collect(),
        FieldState::Indeterminate { reasons, partial } => {
            assert!(
                reasons.iter().all(|x| x.name() == "missing-data"),
                "{field}: {reasons:?}"
            );
            partial.iter().map(UnsupportedReason::name).collect()
        }
        other @ FieldState::Unsupported(_) => panic!("{field}: {other:?}"),
    }
}

/// A pass's average (`min / 2 + max / 2`) of a type's damage times `all`.
fn pass(min: f64, max: f64, all: f64) -> f64 {
    (min * all) / 2.0 + (max * all) / 2.0
}

// ---------------------------------------------------------------- tests

#[test]
fn a_melee_hit_should_convert_and_take_strengths_bonus() {
    let r = run(&build("Smite", Some("1"), &AXE, &OPEN), &AXE);
    // Accuracy 2 x 1 - 2 + 10 x 2 = 20 against no evasion: 125%, capped.
    assert_eq!(value(&r, Field::HitChance), 100.0);
    assert_eq!(value(&r, Field::CritChance), 5.0);
    assert_eq!(value(&r, Field::CritMultiplier), 1.5);
    // Physical 10 to 20 with floor(20 / 5) = 4% increased melee physical
    // damage: round(10.4) = 10, round(20.8) = 21; half kept. Lightning: the
    // other half of the physical damage (with lightning's modifiers too,
    // none), fractional until it is lightning, then rounded (PoB v2.69.0,
    // `calcDamage` with `convDst`): round(10.4 x 0.5) = 5, round(20.8 x
    // 0.5) = 10. No armour, no resistance.
    let hit = pass(10.0, 21.0, 0.5) * 1.0 + pass(5.0, 10.0, 1.0) * 1.0;
    let crit = pass(10.0, 21.0, 0.5 * 1.5) * 1.0 + pass(5.0, 10.0, 1.5) * 1.0;
    let average = (hit * (1.0 - 5.0 / 100.0) + crit * 5.0 / 100.0) * 100.0 / 100.0;
    assert_eq!(value(&r, Field::AverageDamage).to_bits(), average.to_bits());
    // 1 / (1 / (1000 / floor(800 x 100 / 100) x (1 - 20 / 100)) / 1) = 1.
    assert_eq!(value(&r, Field::Speed), 1.0);
    assert_eq!(value(&r, Field::HitDps), average);
    for f in [
        Field::HitChance,
        Field::CritChance,
        Field::CritMultiplier,
        Field::AverageDamage,
        Field::Speed,
        Field::HitDps,
    ] {
        assert!(partial(&r, f).is_empty(), "{f}");
    }
    assert_eq!(
        r.fields[&Field::HitSpeed].state.kind(),
        StateKind::Unsupported
    );
}

#[test]
fn an_area_hit_should_take_the_area_more_and_not_the_melee_bonus() {
    let r = run(&build("Smite", Some("2"), &AXE, &OPEN), &AXE);
    // 20% less area damage: 8 to 16, half kept; lightning 4 to 8.
    let hit = pass(8.0, 16.0, 0.5) + pass(4.0, 8.0, 1.0);
    let crit = pass(8.0, 16.0, 0.5 * 1.5) + pass(4.0, 8.0, 1.5);
    let average = (hit * (1.0 - 5.0 / 100.0) + crit * 5.0 / 100.0) * 100.0 / 100.0;
    assert_eq!(value(&r, Field::AverageDamage).to_bits(), average.to_bits());
    // A part above the count is the last (PoB's `m_min`); none is part 1.
    let last = run(&build("Smite", Some("5"), &AXE, &OPEN), &AXE);
    assert_eq!(
        value(&last, Field::AverageDamage),
        value(&r, Field::AverageDamage)
    );
    let first = run(&build("Smite", None, &AXE, &OPEN), &AXE);
    let melee = run(&build("Smite", Some("1"), &AXE, &OPEN), &AXE);
    assert_eq!(
        value(&first, Field::AverageDamage),
        value(&melee, Field::AverageDamage)
    );
}

#[test]
fn the_hit_chance_should_follow_the_enemys_evasion() {
    let enemy = [
        ("enemyArmour", 0.0),
        ("enemyEvasion", 1000.0),
        ("enemyLightningResist", 0.0),
    ];
    let r = run(&build("Smite", Some("1"), &AXE, &enemy), &AXE);
    // round(20 / (20 + (1000 / 5) ^ 0.9) x 125), at least 5.
    let chance = (20.0 / (20.0 + math::pow(1000.0 / 5.0, 0.9)) * 125.0 + 0.5)
        .floor()
        .clamp(5.0, 100.0);
    assert_eq!(value(&r, Field::HitChance), chance);
    assert_eq!(value(&r, Field::HitChance), 18.0);
    // Crit chance and average damage both scale by it.
    assert_eq!(value(&r, Field::CritChance), 5.0 * 18.0 / 100.0);
    let open = run(&build("Smite", Some("1"), &AXE, &OPEN), &AXE);
    assert!(value(&r, Field::AverageDamage) < value(&open, Field::AverageDamage) * 0.19);
}

/// P3-12g (`poe1::damage_taken`): a blinded enemy has 20% less evasion
/// (`floor(-20 x 1)` MORE, before PoB's rounding), and an intimidated one
/// takes 10% increased attack damage; Unnerve is for spells only.
#[test]
fn blind_and_intimidate_should_act_on_an_attack() {
    let with = |enemy: &[(&str, f64)], checks: &[&str]| {
        let mut b = build("Smite", Some("1"), &AXE, enemy);
        for set in b.config.sets.typed_mut() {
            for name in checks {
                set.inputs.push(ConfigInput {
                    name: (*name).to_owned(),
                    value: ConfigValue::Boolean(true),
                    kind: loom_domain::ConfigInputKind::Input,
                    lines: Vec::new(),
                    attributes: Vec::new(),
                });
            }
        }
        run(&b, &AXE)
    };
    let evasive = [
        ("enemyArmour", 0.0),
        ("enemyEvasion", 1000.0),
        ("enemyLightningResist", 0.0),
    ];
    let r = with(&evasive, &["conditionEnemyBlinded"]);
    // round(20 / (20 + (round(1000 x 0.8) / 5) ^ 0.9) x 125).
    let chance = (20.0 / (20.0 + math::pow(800.0 / 5.0, 0.9)) * 125.0 + 0.5)
        .floor()
        .clamp(5.0, 100.0);
    assert_eq!(value(&r, Field::HitChance), chance);
    assert_eq!(value(&r, Field::HitChance), 21.0);
    assert!(partial(&r, Field::HitChance).is_empty());
    // Intimidate: each type's pass times 1.1; Unnerve: nothing on an attack.
    let open = with(&OPEN, &[]);
    let r = with(&OPEN, &["conditionEnemyIntimidated"]);
    let hit = pass(10.0, 21.0, 0.5) * 1.1 + pass(5.0, 10.0, 1.0) * 1.1;
    let crit = pass(10.0, 21.0, 0.5 * 1.5) * 1.1 + pass(5.0, 10.0, 1.5) * 1.1;
    let average = (hit * (1.0 - 5.0 / 100.0) + crit * 5.0 / 100.0) * 100.0 / 100.0;
    assert!((value(&r, Field::AverageDamage) - average).abs() < 1e-9);
    assert!(partial(&r, Field::AverageDamage).is_empty());
    // The enemy's other evasion inputs (Corrosion's BASE, Brine ground's
    // INC: `ConfigOptions.lua` 1816 to 1819, 2003 to 2010) stay reasons
    // beside Blind: modelling one must revisit `hit::accuracy_hit_chance`.
    let mut corroded = evasive.to_vec();
    corroded.push(("multiplierCorrosionStackCount", 2.0));
    for (enemy, checks) in [
        (corroded, vec!["conditionEnemyBlinded"]),
        (
            evasive.to_vec(),
            vec!["conditionEnemyBlinded", "conditionEnemyOnBrineGround"],
        ),
    ] {
        let r = with(&enemy, &checks);
        assert!(
            partial(&r, Field::HitChance).contains(&"unmodelled-config"),
            "{checks:?}"
        );
    }
    let r = with(&OPEN, &["conditionEnemyUnnerved", "conditionEnemyBlinded"]);
    for f in [Field::AverageDamage, Field::HitChance, Field::HitDps] {
        assert_eq!(value(&r, f).to_bits(), value(&open, f).to_bits(), "{f}");
    }
}

#[test]
fn the_enemys_armour_should_reduce_physical_damage_per_pass() {
    let enemy = [
        ("enemyArmour", 100.0),
        ("enemyEvasion", 0.0),
        ("enemyLightningResist", 0.0),
    ];
    let r = run(&build("Smite", Some("1"), &AXE, &enemy), &AXE);
    // `armour / (armour + hit x 5) x 100`, at most 75, per pass.
    let effect = |hit: f64| {
        let reduction = (100.0 / (100.0 + hit * 5.0) * 100.0).clamp(0.0, 75.0);
        1.0 - reduction / 100.0
    };
    let physical = pass(10.0, 21.0, 0.5);
    let physical_crit = pass(10.0, 21.0, 0.5 * 1.5);
    let hit = physical * effect(physical) + pass(5.0, 10.0, 1.0);
    let crit = physical_crit * effect(physical_crit) + pass(5.0, 10.0, 1.5);
    let average = (hit * (1.0 - 5.0 / 100.0) + crit * 5.0 / 100.0) * 100.0 / 100.0;
    assert_eq!(value(&r, Field::AverageDamage).to_bits(), average.to_bits());
}

#[test]
fn only_attacks_with_a_usable_main_hand_weapon_should_be_computed() {
    let not_computed = |r: &CalcResult| {
        [Field::HitChance, Field::AverageDamage, Field::Speed]
            .iter()
            .all(|f| r.fields[f].state.kind() == StateKind::Unsupported)
    };
    // No weapon (unarmed is not modelled).
    assert!(not_computed(&run(&build("Smite", None, &[], &OPEN), &[])));
    // Dual wielding (Phase 6, P6-2a): computed, one pass per hand; two
    // equal weapons give each hand's average damage (PoB's `DPS` mode
    // halves the sum).
    let two = [("Weapon 1", "Test Axe"), ("Weapon 2", "Test Axe")];
    let dual = run(&build("Smite", None, &two, &OPEN), &two);
    assert!(!not_computed(&dual));
    let one = run(&build("Smite", None, &AXE, &OPEN), &AXE);
    assert_eq!(
        value(&dual, Field::AverageDamage),
        value(&one, Field::AverageDamage)
    );
    assert_eq!(
        value(&dual, Field::HitChance),
        value(&one, Field::HitChance)
    );
    // A weapon the skill cannot use.
    assert!(not_computed(&run(
        &build("TestMaceStrike", None, &AXE, &OPEN),
        &AXE
    )));
    // A shield in the off hand is fine.
    let shield = [("Weapon 1", "Test Axe"), ("Weapon 2", "Test Shield")];
    let r = run(&build("Smite", None, &shield, &OPEN), &shield);
    assert!(partial(&r, Field::AverageDamage).is_empty());
}

/// Phase 6, P6-2a: two different weapons, one with local accuracy. Each
/// hand's pass reads its own weapon's accuracy (PoB's `MainHandAttack` and
/// `OffHandAttack` conditions), and the hit chance and average damage are
/// the two hands' averaged (`combineStat` `AVERAGE` and `DPS`), the hit DPS
/// their product with the combined speed (P6-11b); an off-hand
/// weapon the skill cannot use disables the skill.
#[test]
fn dual_wielding_should_combine_each_hands_own_pass() {
    let evasive = [
        ("enemyArmour", 0.0),
        ("enemyEvasion", 2000.0),
        ("enemyLightningResist", 0.0),
    ];
    let accuracy = [("local_accuracy_rating", 400)];
    let both = [("Weapon 1", "Test Axe"), ("Weapon 2", "Test Siege Axe")];
    let dual = run(
        &with_lines(build("Smite", Some("1"), &both, &evasive), 2, &accuracy),
        &both,
    );
    let main = run(&build("Smite", Some("1"), &AXE, &evasive), &AXE);
    let siege = [("Weapon 1", "Test Siege Axe")];
    let off = run(
        &with_lines(build("Smite", Some("1"), &siege, &evasive), 1, &accuracy),
        &siege,
    );
    // The off hand's accuracy reaches its own pass only.
    assert!(value(&off, Field::HitChance) > value(&main, Field::HitChance));
    for field in [Field::HitChance, Field::AverageDamage] {
        let expected = (value(&main, field) + value(&off, field)) / 2.0;
        assert_eq!(value(&dual, field), expected, "{field}");
    }
    // Each hand's DPS reads the combined speed (`CalcOffence.lua` 3712,
    // `globalOutput.Speed`; P6-11b): the hit DPS is the combined average
    // times the combined speed, not the hands' own DPS averaged.
    let (average, speed) = (
        value(&dual, Field::AverageDamage),
        value(&dual, Field::Speed),
    );
    assert_eq!(value(&dual, Field::HitDps), average * speed);
    let own = (value(&main, Field::HitDps) + value(&off, Field::HitDps)) / 2.0;
    assert_ne!(value(&dual, Field::HitDps), own);
    // A mace the skill cannot use in the off hand: not computed.
    let mace = [("Weapon 1", "Test Axe"), ("Weapon 2", "Test Mace")];
    let r = run(&build("Smite", Some("1"), &mace, &OPEN), &mace);
    assert_eq!(
        r.fields[&Field::AverageDamage].state.kind(),
        StateKind::Unsupported
    );
}

#[test]
fn an_attack_the_oracle_has_not_checked_should_be_partial() {
    let r = run(&build("TestStrike", None, &AXE, &OPEN), &AXE);
    assert_eq!(partial(&r, Field::AverageDamage), ["unmodelled-skill"]);
    assert!(format!("{:?}", r.fields[&Field::AverageDamage].state).contains("pob-skill-data"));
    // Without PoB's parts its flags are the game's (melee, and no
    // `is_area_damage`): the melee hit's value.
    let smite = run(&build("Smite", Some("1"), &AXE, &OPEN), &AXE);
    assert_eq!(
        value(&r, Field::AverageDamage),
        value(&smite, Field::AverageDamage)
    );
}

#[test]
fn the_weapons_local_lines_should_act_on_it() {
    // 50% increased physical damage (its "No Physical Damage" stat at 0, as
    // the canonical line carries it): the weapon round(10 x 1.5) = 15,
    // round(20 x 1.5) = 30; the hit with strength's 4%: round(15.6) = 16,
    // round(31.2) = 31; half converted: round(8) = 8, round(15.5) = 16.
    let lines = [
        ("local_physical_damage_+%", 50),
        ("local_weapon_no_physical_damage", 0),
    ];
    let b = with_lines(build("Smite", Some("1"), &AXE, &OPEN), 1, &lines);
    let r = run(&b, &AXE);
    assert!(partial(&r, Field::AverageDamage).is_empty());
    let hit = pass(16.0, 31.0, 0.5) + pass(8.0, 16.0, 1.0);
    let crit = pass(16.0, 31.0, 0.5 * 1.5) + pass(8.0, 16.0, 1.5);
    let average = (hit * (1.0 - 5.0 / 100.0) + crit * 5.0 / 100.0) * 100.0 / 100.0;
    assert_eq!(value(&r, Field::AverageDamage).to_bits(), average.to_bits());
    // "No Physical Damage" itself is not modelled: a reason.
    let b = with_lines(
        build("Smite", Some("1"), &AXE, &OPEN),
        1,
        &[("local_weapon_no_physical_damage", 1)],
    );
    let r = run(&b, &AXE);
    assert_eq!(partial(&r, Field::AverageDamage), ["unmodelled-item"]);
    assert!(format!("{:?}", r.fields[&Field::AverageDamage].state).contains("no-physical-damage"));
}

#[test]
fn the_weapons_attack_time_should_be_floored_to_whole_milliseconds() {
    // The game's model (Q11, a `game-truth` divergence): 800 ms with 15%
    // increased local attack speed is floor(80000 / 115) = floor(695.65) =
    // 695 ms, 1000 / 695 = 1.4388 attacks per second. PoB's round(1.25 x
    // 1.15, 2) = 1.44 is not taken.
    let b = with_lines(
        build("Smite", Some("1"), &AXE, &OPEN),
        1,
        &[("local_attack_speed_+%", 15)],
    );
    let r = run(&b, &AXE);
    assert!(partial(&r, Field::Speed).is_empty());
    let weapon: f64 = 1000.0 / 695.0;
    // Smite's 20% less attack speed (its multiplier), then no global
    // modifier: round(1 x 1, 2) = 1.
    let speed = 1.0 / (1.0 / (weapon * (1.0 + -20.0 / 100.0)) / 1.0);
    assert_eq!(value(&r, Field::Speed).to_bits(), speed.to_bits());
    let pob = 1.0 / (1.0 / (1.44 * (1.0 + -20.0 / 100.0)) / 1.0);
    assert!((value(&r, Field::Speed) - pob).abs() > 1e-4);
    // An exact quotient stays exact: 800 ms with 25% is 640 ms.
    let b = with_lines(
        build("Smite", Some("1"), &AXE, &OPEN),
        1,
        &[("local_attack_speed_+%", 25)],
    );
    let r = run(&b, &AXE);
    let speed: f64 = 1.0 / (1.0 / (1000.0 / 640.0 * (1.0 + -20.0 / 100.0)) / 1.0);
    assert_eq!(value(&r, Field::Speed).to_bits(), speed.to_bits());

    // The in-game check's weapon: 667 ms with 15% is 66700 / 115 = 580 ms,
    // 1000 / 580 = 1.7241 (the tooltip's 1.72; PoB's 1.73).
    let siege = [("Weapon 1", "Test Siege Axe")];
    let at = |local: i64| {
        let b = with_lines(
            build("Smite", Some("1"), &siege, &OPEN),
            1,
            &[("local_attack_speed_+%", local)],
        );
        value(&run(&b, &siege), Field::Speed)
    };
    let smite = |ms: f64| -> f64 { 1.0 / (1.0 / (1000.0 / ms * (1.0 + -20.0 / 100.0)) / 1.0) };
    assert_eq!(at(15).to_bits(), smite(580.0).to_bits());
    // A reduction, where dividing by the factor would floor wrongly: 667 /
    // (1 - 42 / 100) is 1149.99... in doubles, 66700 / 58 is exactly 1150.
    assert!((667.0_f64 / (1.0 + -42.0 / 100.0)).floor() < 1150.0);
    assert_eq!(at(-42).to_bits(), smite(1150.0).to_bits());
}

#[test]
fn the_weapon_set_in_use_should_hold_the_weapon() {
    let swap = [("Weapon 1 Swap", "Test Axe")];
    let open = run(&build("Smite", Some("1"), &AXE, &OPEN), &AXE);
    let r = run(
        &second_weapon_set(build("Smite", Some("1"), &swap, &OPEN)),
        &swap,
    );
    assert_eq!(
        value(&r, Field::AverageDamage),
        value(&open, Field::AverageDamage)
    );
    // The swap set not in use: no weapon.
    let r = run(&build("Smite", Some("1"), &swap, &OPEN), &swap);
    assert_eq!(
        r.fields[&Field::AverageDamage].state.kind(),
        StateKind::Unsupported
    );
}

#[test]
fn an_off_hand_of_unknown_base_or_a_bad_part_should_not_be_computed() {
    let unknown = [("Weapon 1", "Test Axe"), ("Weapon 2", "Mystery")];
    let r = run(&build("Smite", None, &unknown, &OPEN), &unknown);
    assert_eq!(
        r.fields[&Field::HitChance].state.kind(),
        StateKind::Unsupported
    );
    // Part 0: PoB would index a part that does not exist.
    let r = run(&build("Smite", Some("0"), &AXE, &OPEN), &AXE);
    assert_eq!(
        r.fields[&Field::HitChance].state.kind(),
        StateKind::Unsupported
    );
    // Not a number: part 1, as PoB's `tonumber` gives nil.
    let r = run(&build("Smite", Some("x"), &AXE, &OPEN), &AXE);
    let melee = run(&build("Smite", Some("1"), &AXE, &OPEN), &AXE);
    assert_eq!(
        value(&r, Field::AverageDamage),
        value(&melee, Field::AverageDamage)
    );
}

#[test]
fn conversion_above_100_should_be_scaled_to_100() {
    let r = run(&build("TestOverStrike", None, &AXE, &OPEN), &AXE);
    // `skillConv x 100 / skillTotal`, then `/ 100`; physical keeps 0.
    let share = 150.0 * (100.0 / 150.0) / 100.0;
    let lightning = |m: f64| (m * share + 0.5).floor();
    let (min, max) = (lightning(10.0), lightning(21.0));
    let hit = pass(10.0, 21.0, 0.0) + pass(min, max, 1.0);
    let crit = pass(10.0, 21.0, 0.0) + pass(min, max, 1.5);
    let average = (hit * (1.0 - 5.0 / 100.0) + crit * 5.0 / 100.0) * 100.0 / 100.0;
    assert_eq!(value(&r, Field::AverageDamage).to_bits(), average.to_bits());
}

#[test]
fn another_weapon_class_and_a_base_without_attack_time() {
    let mace = [("Weapon 1", "Test Mace")];
    let r = run(&build("TestMaceStrike", None, &mace, &OPEN), &mace);
    assert_eq!(partial(&r, Field::Speed), ["unmodelled-skill"]);
    assert_eq!(value(&r, Field::Speed), 1.0);
    // Smite cannot use the mace.
    let r = run(&build("Smite", None, &mace, &OPEN), &mace);
    assert_eq!(r.fields[&Field::Speed].state.kind(), StateKind::Unsupported);
    // No attack time: missing data, never an infinite rate taken as known.
    let broken = [("Weapon 1", "Broken Axe")];
    let r = run(&build("Smite", None, &broken, &OPEN), &broken);
    let FieldState::Indeterminate { reasons, .. } = &r.fields[&Field::Speed].state else {
        panic!("not indeterminate");
    };
    assert!(format!("{reasons:?}").contains("attack_time"));
}

/// Weapon conditions (P3-8f): "while wielding a Staff" and "while holding
/// a Shield" apply as PoB's `UsingStaff` and `UsingShield` say; an off hand
/// of unknown base leaves `UsingShield` unsettled, a reason.
#[test]
fn weapon_conditions_should_follow_the_hands() {
    let staff = [("Weapon 1", "Test Staff")];
    let axe = [("Weapon 1", "Test Axe")];
    let shield = [("Weapon 1", "Test Axe"), ("Weapon 2", "Test Shield")];
    let unknown = [("Weapon 1", "Test Axe"), ("Weapon 2", "Mystery Thing")];
    let block = |slots: &[(&str, &str)], stat: &str, field: Field| {
        let b = with_lines(build("Smite", Some("1"), slots, &OPEN), 1, &[(stat, 10)]);
        let r = run(&b, slots);
        let reasons = partial(&r, field);
        // The test skill cannot use a staff (a gem reason); no condition
        // reason is left where the hands are known.
        let settled = !reasons.contains(&"unmodelled-condition");
        (value(&r, field), settled, reasons)
    };
    // +10% block while wielding a staff: with the staff, not the axe.
    assert_eq!(block(&staff, "staff_block_%", Field::BlockChance).0, 10.0);
    assert_eq!(block(&axe, "staff_block_%", Field::BlockChance).0, 0.0);
    // +10% spell block while holding a shield.
    let (with_shield, settled, _) = block(
        &shield,
        "shield_spell_block_%",
        Field::Poe1(loom_calc::poe1::Poe1Field::SpellBlockChance),
    );
    let (without, _, _) = block(
        &axe,
        "shield_spell_block_%",
        Field::Poe1(loom_calc::poe1::Poe1Field::SpellBlockChance),
    );
    assert!(settled);
    assert_eq!(with_shield - without, 10.0);
    // An off hand the engine cannot read: the condition is not settled.
    let (_, _, reasons) = block(
        &unknown,
        "shield_spell_block_%",
        Field::Poe1(loom_calc::poe1::Poe1Field::SpellBlockChance),
    );
    assert!(reasons.contains(&"unmodelled-condition"), "{reasons:?}");
}

/// The review's cases (P3-8f): a warstaff is a staff; the swap set's staff
/// counts when that set is in use; an off-hand armour base without block
/// is no shield; a main hand of unknown base leaves `UsingStaff` unsettled.
#[test]
fn weapon_conditions_should_cover_warstaves_swaps_and_unknown_hands() {
    let block = |b: Build, slots: &[(&str, &str)], field: Field| {
        let r = run(&b, slots);
        (value(&r, field), partial(&r, field))
    };
    let line = |slots: &[(&str, &str)], n: u32, stat: &str| {
        with_lines(build("Smite", Some("1"), slots, &OPEN), n, &[(stat, 10)])
    };
    let warstaff = [("Weapon 1", "Test Warstaff")];
    assert_eq!(
        block(
            line(&warstaff, 1, "staff_block_%"),
            &warstaff,
            Field::BlockChance
        )
        .0,
        10.0
    );
    // The staff in the swap set, the axe in the first: only with the
    // second set in use.
    let swap = [("Weapon 1", "Test Axe"), ("Weapon 1 Swap", "Test Staff")];
    let b = line(&swap, 2, "staff_block_%");
    assert_eq!(block(b.clone(), &swap, Field::BlockChance).0, 0.0);
    assert_eq!(
        block(second_weapon_set(b), &swap, Field::BlockChance).0,
        10.0
    );
    // An armour base without block in the off hand is not a shield.
    let plate = [("Weapon 1", "Test Axe"), ("Weapon 2", "Test Plate")];
    let spell_block = Field::Poe1(loom_calc::poe1::Poe1Field::SpellBlockChance);
    let (v, reasons) = block(line(&plate, 1, "shield_spell_block_%"), &plate, spell_block);
    assert_eq!(v, 0.0);
    assert!(!reasons.contains(&"unmodelled-condition"), "{reasons:?}");
    // A main hand of unknown base: `UsingStaff` is not settled.
    let unknown = [("Weapon 1", "Mystery Thing")];
    let (_, reasons) = block(
        line(&unknown, 1, "staff_block_%"),
        &unknown,
        Field::BlockChance,
    );
    assert!(reasons.contains(&"unmodelled-condition"), "{reasons:?}");
}

/// Minion modifiers reach the attack through their redirects only (P3-8j,
/// `loom_calc::poe1::minions`): minion attack speed with "Increases and
/// Reductions to Minion Attack Speed also affect you", minion damage with
/// its own redirect; minion cast speed never reaches an attack.
#[test]
fn minion_modifiers_should_reach_the_attack_through_their_redirects() {
    let hit = |stats: &[(&str, i64)]| {
        let b = with_lines(build("Smite", Some("1"), &AXE, &OPEN), 1, stats);
        let r = run(&b, &AXE);
        assert!(partial(&r, Field::Speed).is_empty());
        assert!(partial(&r, Field::AverageDamage).is_empty());
        (value(&r, Field::Speed), value(&r, Field::AverageDamage))
    };
    let minion = [
        ("minion_attack_speed_+%", 10),
        ("minion_cast_speed_+%", 30),
        ("minion_damage_+%", 20),
    ];
    let (speed, average) = hit(&[]);
    // Without a redirect, nothing changes.
    assert_eq!(hit(&minion), (speed, average));
    // The attack speed redirect: 10% increased attack speed, after the
    // weapon's floored time; the damage stays.
    let mut with = minion.to_vec();
    with.push((
        "additive_modifiers_to_minion_attack_speed_also_affect_you",
        1,
    ));
    let (s, a) = hit(&with);
    assert!((s - speed * 1.1).abs() < 1e-9, "{s} {speed}");
    assert_eq!(a, average);
    // The cast speed redirect reaches no attack.
    let mut with = minion.to_vec();
    with.push(("additive_modifiers_to_minion_cast_speed_also_affect_you", 1));
    assert_eq!(hit(&with), (speed, average));
    // The damage redirect: more damage, the same speed.
    let mut with = minion.to_vec();
    with.push(("minion_damage_increases_and_reductions_also_affects_you", 1));
    let (s, a) = hit(&with);
    assert_eq!(s, speed);
    assert!(a > average, "{a} {average}");
}

/// Resolute Technique on an attack (P3-8m, `poe1::keystones`): its hits
/// cannot be evaded, so the chance to hit is 100 whatever the enemy's
/// evasion (PoB's `CannotBeEvaded`: `AccuracyHitChance = 100`), and it
/// never crits (crit chance and multiplier 0).
#[test]
fn resolute_technique_should_always_hit_and_never_crit() {
    let evasive = [
        ("enemyArmour", 0.0),
        ("enemyEvasion", 1000.0),
        ("enemyLightningResist", 0.0),
    ];
    let rt = |enemy: &[(&str, f64)]| {
        let b = with_lines(
            build("Smite", Some("1"), &AXE, enemy),
            1,
            &[("resolute_technique", 1)],
        );
        run(&b, &AXE)
    };
    let r = rt(&evasive);
    for f in [
        Field::HitChance,
        Field::CritChance,
        Field::CritMultiplier,
        Field::AverageDamage,
    ] {
        assert!(partial(&r, f).is_empty(), "{f}");
    }
    assert_eq!(value(&r, Field::HitChance), 100.0);
    assert_eq!(value(&r, Field::CritChance), 0.0);
    assert_eq!(value(&r, Field::CritMultiplier), 0.0);
    // The same hit against an enemy that evades nothing.
    let open = rt(&OPEN);
    assert_eq!(
        value(&r, Field::AverageDamage).to_bits(),
        value(&open, Field::AverageDamage).to_bits()
    );
    // Without it, against no evasion: 5% crits at 150%.
    let base = run(&build("Smite", Some("1"), &AXE, &OPEN), &AXE);
    assert_eq!(value(&base, Field::HitChance), 100.0);
    let expected = value(&base, Field::AverageDamage) / (0.95 + 1.5 * 0.05);
    let got = value(&open, Field::AverageDamage);
    assert!((got - expected).abs() < 1e-9 * expected, "{got} {expected}");
}

/// Resolute Technique reads neither accuracy nor the enemy's evasion
/// (P3-8m review): without the evasion's data the chance to hit stays
/// complete, where the plain attack's is not. Bitter Frost on Smite: its
/// physical damage and the lightning it converts to are both refused, so
/// the hit deals nothing, as PoB's `canDeal`.
#[test]
fn resolute_technique_and_bitter_frost_should_skip_what_they_do_not_read() {
    let no_evasion = [("enemyArmour", 0.0), ("enemyLightningResist", 0.0)];
    let plain = run(&build("Smite", Some("1"), &AXE, &no_evasion), &AXE);
    assert!(!matches!(
        plain.fields[&Field::HitChance].state,
        FieldState::Complete
    ));
    let b = with_lines(
        build("Smite", Some("1"), &AXE, &no_evasion),
        1,
        &[("resolute_technique", 1)],
    );
    let r = run(&b, &AXE);
    assert_eq!(r.fields[&Field::HitChance].state, FieldState::Complete);
    assert_eq!(value(&r, Field::HitChance), 100.0);
    let b = with_lines(
        build("Smite", Some("1"), &AXE, &OPEN),
        1,
        &[("keystone_cold_purist", 1)],
    );
    let r = run(&b, &AXE);
    assert!(partial(&r, Field::AverageDamage).is_empty());
    assert_eq!(value(&r, Field::AverageDamage), 0.0);
}

/// Intimidating Cry's exerted attacks (close-out; `CalcOffence.lua` 2592 to
/// 2600, 3200 to 3201): PoB adds their uptime to the double damage chance,
/// `min((exerts / rate) / (cooldown + cast time), 1) x 100 x stored uses`,
/// the cooldown rounded up to server ticks and the cast time `0.8 / (1 +
/// warcry speed)`. The uptime divides by the attack rate, so a rate that
/// differs from PoB's (Q11) moves the average damage too (the Smite gate
/// builds' register entries).
#[test]
fn intimidating_cry_uptime_should_divide_its_exerts_by_the_attack_rate() {
    let plain = run(&build("Smite", Some("1"), &AXE, &OPEN), &AXE);
    let mut b = build("Smite", Some("1"), &AXE, &OPEN);
    let mut cry = SocketGroup {
        label: None,
        enabled: true,
        slot: None,
        main_active_skill: None,
        gems: Ordered::new(),
        attributes: Vec::new(),
    };
    cry.gems.push(Gem {
        gem: Some(GemId::new("Test/Gems/IntimidatingCry")),
        skill: Some(SkillId::new("IntimidatingCry")),
        name: None,
        level: Sourced::new(1),
        quality: Sourced::new(0),
        enabled: true,
        attributes: Vec::new(),
    });
    for set in b.skills.sets.typed_mut() {
        set.groups.push(cry.clone());
    }
    let r = run(&b, &AXE);
    assert!(
        partial(&r, Field::AverageDamage).is_empty(),
        "{:?}",
        partial(&r, Field::AverageDamage)
    );
    // The axe's 800 ms with Smite's -20% multiplier: 1 attack per second.
    let rate = value(&r, Field::Speed);
    assert_eq!(rate, value(&plain, Field::Speed));
    let tick = 1.0 / 0.033;
    let cooldown = math::ceil(8.0 * tick) / tick;
    let uptime = ((2.0 / rate) / (cooldown + 0.8)).min(1.0) * 100.0;
    let expected = value(&plain, Field::AverageDamage) * (1.0 + uptime / 100.0);
    let got = value(&r, Field::AverageDamage);
    assert!((got - expected).abs() < 1e-9 * expected, "{got} {expected}");
}

/// Dual wielding (P6-11c review): the uptime reads `globalOutput.Speed`,
/// the hands' combined speed (`CalcOffence.lua` 2444 before 2598), for
/// both hands' damage, so the combined average is the plain one times one
/// uptime factor from the combined speed.
#[test]
fn intimidating_cry_uptime_should_read_the_combined_speed_when_dual_wielding() {
    let both = [("Weapon 1", "Test Axe"), ("Weapon 2", "Test Siege Axe")];
    let plain = run(&build("Smite", Some("1"), &both, &OPEN), &both);
    let mut b = build("Smite", Some("1"), &both, &OPEN);
    let mut cry = SocketGroup {
        label: None,
        enabled: true,
        slot: None,
        main_active_skill: None,
        gems: Ordered::new(),
        attributes: Vec::new(),
    };
    cry.gems.push(Gem {
        gem: Some(GemId::new("Test/Gems/IntimidatingCry")),
        skill: Some(SkillId::new("IntimidatingCry")),
        name: None,
        level: Sourced::new(1),
        quality: Sourced::new(0),
        enabled: true,
        attributes: Vec::new(),
    });
    for set in b.skills.sets.typed_mut() {
        set.groups.push(cry.clone());
    }
    let r = run(&b, &both);
    assert!(partial(&r, Field::AverageDamage).is_empty());
    let rate = value(&r, Field::Speed);
    assert_eq!(rate, value(&plain, Field::Speed));
    let tick = 1.0 / 0.033;
    let cooldown = math::ceil(8.0 * tick) / tick;
    let uptime_at = |rate: f64| ((2.0 / rate) / (cooldown + 0.8)).min(1.0) * 100.0;
    let uptime = uptime_at(rate);
    // Each hand's own rate gives another uptime, none capped: a per-hand
    // uptime would not give one factor (P6-11d review).
    let siege = [("Weapon 1", "Test Siege Axe")];
    for own in [
        value(
            &run(&build("Smite", Some("1"), &AXE, &OPEN), &AXE),
            Field::Speed,
        ),
        value(
            &run(&build("Smite", Some("1"), &siege, &OPEN), &siege),
            Field::Speed,
        ),
    ] {
        assert_ne!(own, rate);
        assert!(uptime_at(own) < 100.0);
    }
    assert!(uptime < 100.0);
    let expected = value(&plain, Field::AverageDamage) * (1.0 + uptime / 100.0);
    let got = value(&r, Field::AverageDamage);
    assert!((got - expected).abs() < 1e-9 * expected, "{got} {expected}");
}
