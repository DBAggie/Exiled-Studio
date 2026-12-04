//! `CalcData::item_base` on a real bundle: the synthetic PoE1 fixture
//! bundle of `loom-data` (made-up rows), read from its folder as the app
//! reads a bundle. The calculation tests use a stub; this checks the join
//! of base items, armour types, shield types, and weapon types.

mod common;

use common::bundle;
use loom_calc::{ArmourBase, CalcData, ItemBase, Range, WeaponBase};
use loom_data::bundle::BaseItem;
use loom_data::bundle::properties::{ArmourType, ShieldType, ValueRange};

#[test]
fn bases_should_join_their_property_tables() {
    let b = bundle();
    assert_eq!(
        b.item_base("Plain Test Shield"),
        Some(ItemBase::Armour(ArmourBase {
            armour: Range { min: 9, max: 12 },
            block: Some(24),
            // The table's movement penalty (P6-10b).
            movement_speed: -3,
            ..ArmourBase::default()
        }))
    );
    assert_eq!(
        b.item_base("Plain Test Wand"),
        Some(ItemBase::Weapon(WeaponBase {
            class: "TestRing".to_owned(),
            physical: Range { min: 5, max: 9 },
            attack_time: 714,
            crit_chance: 700,
        }))
    );
    assert_eq!(b.item_base("Plain Test Ring"), Some(ItemBase::Other));
    assert_eq!(b.item_base("No Such Base"), None);
}

#[test]
fn rows_of_one_name_should_agree_or_be_ambiguous() {
    let mut b = bundle();
    let row = |id: &str| BaseItem {
        id: id.to_owned(),
        name: "Plain Test Shield".to_owned(),
        domain: 1,
        item_class: None,
        tags: None,
        implicits: Vec::new(),
        drop_level: None,
        requirements: None,
    };
    let props = b.properties.as_mut().unwrap();
    let mut same: ArmourType = props.armour_types[0].clone();
    same.base_item = "Test/Items/Shield2".to_owned();
    props.armour_types.push(same);
    props.shield_types.push(ShieldType {
        base_item: "Test/Items/Shield2".to_owned(),
        block: 24,
    });
    b.base_items.push(row("Test/Items/Shield2"));
    assert!(
        matches!(b.item_base("Plain Test Shield"), Some(ItemBase::Armour(_))),
        "equal properties under one name are one base"
    );

    let props = b.properties.as_mut().unwrap();
    let mut other: ArmourType = props.armour_types[0].clone();
    other.base_item = "Test/Items/Shield3".to_owned();
    other.armour = ValueRange { min: 1, max: 2 };
    props.armour_types.push(other);
    b.base_items.push(row("Test/Items/Shield3"));
    assert_eq!(b.item_base("Plain Test Shield"), Some(ItemBase::Ambiguous));
}

#[test]
fn a_battle_royale_base_should_not_make_a_name_ambiguous() {
    let mut b = bundle();
    let props = b.properties.as_mut().unwrap();
    let mut royale: ArmourType = props.armour_types[0].clone();
    royale.base_item = "Test/Items/ShieldRoyale1".to_owned();
    royale.armour = ValueRange { min: 1, max: 2 };
    props.armour_types.push(royale);
    b.base_items.push(BaseItem {
        id: "Test/Items/ShieldRoyale1".to_owned(),
        name: "Plain Test Shield".to_owned(),
        domain: 1,
        item_class: None,
        tags: None,
        implicits: Vec::new(),
        drop_level: None,
        requirements: None,
    });
    // PoB's base export skips the `Royale` bases (`bases.lua` 343).
    assert!(matches!(
        b.item_base("Plain Test Shield"),
        Some(ItemBase::Armour(ArmourBase {
            armour: Range { min: 9, max: 12 },
            ..
        }))
    ));
}

#[test]
fn a_bundle_without_property_tables_should_know_no_base() {
    let mut b = bundle();
    b.properties = None;
    assert_eq!(b.item_base("Plain Test Shield"), None);
    assert_eq!(b.item_base("Plain Test Ring"), None);
}
