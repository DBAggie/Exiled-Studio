"""The W2 rows (full coverage F4): a reviewed table of stat mappings proposed from PoB's parse, and the
Rust table generated from its reviewed rows.

    python tools/coverage/w2rows.py propose <probe-out> --mods Speed,MovementSpeed --batch 1
        adds a proposed row for each W2 stat (tools/coverage/tables/stats.tsv) whose PoB parse names one of
        the modifiers, translated from PoB's parse of its sample line (pob-parse.json in a probe's output);
        a stat already in the table is left as it is.
    python tools/coverage/w2rows.py gen      writes crates/loom-calc/src/poe1/mapping_w2.rs from the rows
        whose status is `ok`.
    python tools/coverage/w2rows.py check    fails when the generated file is not the table's.

The table (tools/coverage/rows/w2.tsv) has one line per effect: stat, batch, status (`proposed`, `ok`
after review, `skip` with a note), quantity (a `Quantity` or `Poe1Quantity` variant), op, divisor,
all and any (engine `Flags` names joined with `|`), state (a PoB condition name, `!` for false), the
PoB modifier as parsed, and a note. A stat's effects are its lines in order. PoB's parse is the
proposal only; each batch's review and fixtures against PoB decide (plan, F4).
"""
import argparse
import csv
import json
import re
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
TABLE = os.path.join(ROOT, 'tools', 'coverage', 'rows', 'w2.tsv')
STATS = os.path.join(ROOT, 'tools', 'coverage', 'tables', 'stats.tsv')
OUT = os.path.join(ROOT, 'crates', 'loom-calc', 'src', 'poe1', 'mapping_w2.rs')
HEAD = ['stat', 'batch', 'status', 'quantity', 'op', 'divisor', 'all', 'any', 'state', 'pob', 'note']

# PoB's `ModFlag` bits (`Data/Global.lua` 103 to 134) and the engine's flag for each; a bit without
# one makes the proposal a skip.
MOD_FLAGS = {
    0x1: 'ATTACK', 0x2: 'SPELL', 0x4: 'HIT', 0x8: 'DOT', 0x10: 'CAST', 0x100: 'MELEE', 0x200: 'AREA',
    0x400: 'PROJECTILE', 0x800: 'AILMENT', 0x1000: 'MELEE_HIT', 0x2000: 'WEAPON', 0x10000: 'AXE',
    0x20000: 'BOW', 0x40000: 'CLAW', 0x80000: 'DAGGER', 0x100000: 'MACE', 0x200000: 'STAFF',
    0x400000: 'SWORD', 0x800000: 'WAND', 0x1000000: 'UNARMED', 0x2000000: 'FISHING',
    0x4000000: 'WEAPON_MELEE', 0x8000000: 'WEAPON_RANGED', 0x10000000: 'WEAPON_1H', 0x20000000: 'WEAPON_2H',
}
# `KeywordFlag` bits (136 to 168): any of them matches unless `MatchAll`.
KEYWORD_FLAGS = {
    0x2: 'KEYWORD_CURSE', 0x10: 'SKILL_PHYSICAL', 0x20: 'SKILL_FIRE', 0x40: 'SKILL_COLD',
    0x80: 'SKILL_LIGHTNING', 0x100: 'SKILL_CHAOS', 0x400: 'KEYWORD_BOW', 0x800: 'KEYWORD_ARROW',
    0x1000: 'KEYWORD_TRAP', 0x2000: 'KEYWORD_MINE', 0x4000: 'KEYWORD_TOTEM', 0x10000: 'KEYWORD_ATTACK',
    0x20000: 'KEYWORD_SPELL', 0x40000: 'HIT', 0x80000: 'AILMENT', 0x100000: 'SKILL_BRAND', 0x200000: 'POISON',
    0x400000: 'BLEED', 0x800000: 'IGNITE', 0x1000000: 'PHYSICAL_DOT', 0x2000000: 'LIGHTNING_DOT',
    0x4000000: 'COLD_DOT', 0x8000000: 'FIRE_DOT', 0x10000000: 'CHAOS_DOT',
}
MATCH_ALL = 0x40000000
OPS = {'INC': 'Increased', 'MORE': 'More', 'BASE': 'Base', 'FLAG': 'Flag', 'OVERRIDE': 'Override'}
# PoB modifier names and the engine's quantity for each, with the flags the name itself adds (all
# of, one of), as the hand-written rows read them (`fire_damage_+%`: FIRE; `elemental_damage_+%`:
# one of FIRE, COLD, LIGHTNING). Extended per batch.
QUANTITIES = {
    'Speed': ('Speed', [], []),
    'MovementSpeed': ('Poe1:MovementSpeed', [], []),
    'Damage': ('Damage', [], []),
    'PhysicalDamage': ('Damage', ['PHYSICAL'], []),
    'FireDamage': ('Damage', ['FIRE'], []),
    'ColdDamage': ('Damage', ['COLD'], []),
    'LightningDamage': ('Damage', ['LIGHTNING'], []),
    'ChaosDamage': ('Damage', ['CHAOS'], []),
    'ElementalDamage': ('Damage', [], ['FIRE', 'COLD', 'LIGHTNING']),
    'CritChance': ('CritChance', [], []),
    'CritMultiplier': ('CritMultiplier', [], []),
    'Armour': ('Armour', [], []),
    'Evasion': ('Evasion', [], []),
    'EnergyShield': ('EnergyShield', [], []),
    # Batch 5: defences, recovery, and ailment chances, as the hand-written rows (`mapping::ROWS`).
    'Accuracy': ('Accuracy', [], []),
    'FireResist': ('Resistance(DamageType::Fire)', [], []),
    'ColdResist': ('Resistance(DamageType::Cold)', [], []),
    'LightningResist': ('Resistance(DamageType::Lightning)', [], []),
    'ChaosResist': ('Resistance(DamageType::Chaos)', [], []),
    'BlockChance': ('BlockChance', [], []),
    'SpellBlockChance': ('Poe1:SpellBlockChance', [], []),
    'SpellSuppressionChance': ('Poe1:SpellSuppressionChance', [], []),
    'LifeRegenPercent': ('Poe1:RegenPercent(Pool::Life)', [], []),
    'LifeRegen': ('Poe1:Regen(Pool::Life)', [], []),
    'ManaRegen': ('Poe1:Regen(Pool::Mana)', [], []),
    'PoisonChance': ('Poe1:AilmentChance(Ailment::Poison)', [], []),
    'EnemyIgniteChance': ('Poe1:AilmentChance(Ailment::Ignite)', [], []),
    # Batch 6: costs, leech, damage reduction, gain as, double damage, projectiles and chains,
    # recovery rates, as the hand-written rows.
    'ManaCost': ('Poe1:ManaCost', [], []),
    'ManaCostNoMult': ('Poe1:ManaCostNoMult', [], []),
    'ManaCostEfficiency': ('Poe1:ManaCostEfficiency', [], []),
    'PhysicalDamageReduction': ('Poe1:DamageReduction(DamageType::Physical)', [], []),
    'DamageLifeLeech': ('Poe1:DamageLeech(Pool::Life, LeechSource::Any)', [], []),
    'DamageManaLeech': ('Poe1:DamageLeech(Pool::Mana, LeechSource::Any)', [], []),
    'DamageEnergyShieldLeech': ('Poe1:DamageLeech(Pool::EnergyShield, LeechSource::Any)', [], []),
    'PhysicalDamageGainAsRandom': ('Poe1:GainAsRandom', [], []),
    'DoubleDamageChance': ('Poe1:DoubleDamageChance', [], []),
    'TripleDamageChance': ('Poe1:TripleDamageChance', [], []),
    'ProjectileCount': ('Poe1:ProjectileCount', [], []),
    'ProjectileSpeed': ('Poe1:ProjectileSpeed', [], []),
    'ChainCountMax': ('Poe1:ChainCountMax', [], []),
    'LifeRecoveryRate': ('Poe1:RecoveryRate(Pool::Life)', [], []),
    'ManaRecoveryRate': ('Poe1:RecoveryRate(Pool::Mana)', [], []),
    'EnergyShieldRecoveryRate': ('Poe1:RecoveryRate(Pool::EnergyShield)', [], []),
    # Batch 7: the combined names' parts (`COMBINED`).
    'Ward': ('Poe1:Ward', [], []),
    'ArmourAndEvasionShared': ('Poe1:ArmourAndEvasionShared', [], []),
    # Batch 7: the damage you take, damage over time multipliers, the suppression effect, mana
    # before life, and the ailments' durations, as the hand-written rows.
    'DamageTaken': ('Poe1:SelfDamageTaken(TakenWhen::Always, TakenOf::All)', [], []),
    'DamageTakenWhenHit': ('Poe1:SelfDamageTaken(TakenWhen::Hit, TakenOf::All)', [], []),
    'DamageTakenOverTime': ('Poe1:SelfDamageTaken(TakenWhen::OverTime, TakenOf::All)', [], []),
    'ElementalDamageTaken': ('Poe1:SelfDamageTaken(TakenWhen::Always, TakenOf::Elemental)', [], []),
    'DotMultiplier': ('DotMultiplier', [], []),
    'SpellSuppressionEffect': ('Poe1:SpellSuppressionEffect', [], []),
    'DamageTakenFromManaBeforeLife': ('Poe1:ManaBeforeLife(TakenOf::All)', [], []),
    'EnemyPoisonDuration': ('Poe1:AilmentDuration', ['POISON'], []),
    'EnemyIgniteDuration': ('Poe1:AilmentDuration', ['IGNITE'], []),
    'EnemyBleedDuration': ('Poe1:AilmentDuration', ['BLEED'], []),
    # Batch 8: the remaining names with a hand-written row's quantity.
    'EnemyAilmentDuration': ('Poe1:AilmentDuration', [], []),
    'IgniteBurnFaster': ('Poe1:AilmentFaster', ['IGNITE'], []),
    'BleedChance': ('Poe1:AilmentChance(Ailment::Bleed)', [], []),
    'EnergyShieldRegenPercent': ('Poe1:RegenPercent(Pool::EnergyShield)', [], []),
    'ManaRegenPercent': ('Poe1:RegenPercent(Pool::Mana)', [], []),
    'EnergyShieldRecharge': ('Poe1:EnergyShieldRecharge', [], []),
    'EnergyShieldRechargeFaster': ('Poe1:EnergyShieldRechargeFaster', [], []),
    'Cost': ('Poe1:Cost', [], []),
    'CostEfficiency': ('Poe1:CostEfficiency', [], []),
    'Life': ('Life', [], []),
    'CannotLeechLife': ('Poe1:CannotLeech(Pool::Life)', [], []),
    'CannotLeechMana': ('Poe1:CannotLeech(Pool::Mana)', [], []),
    'ReduceCritExtraDamage': ('Poe1:CritExtraDamageReduction', [], []),
    'ChaosNotBypassEnergyShield': ('Poe1:ChaosNotBypassEs', [], []),
    'EnemyCurseLimit': ('Poe1:CurseLimit', [], []),
    'ChanceToIgnoreEnemyPhysicalDamageReduction': ('Poe1:IgnorePdrChance', [], []),
    'ImpaleEffect': ('Poe1:ImpaleEffect', [], []),
    'BrandActivationFrequency': ('Poe1:BrandActivationFrequency', [], []),
    'ElementalDamageLifeLeech': ('Poe1:DamageLeech(Pool::Life, LeechSource::Elemental)', [], []),
    'ElementalDamageManaLeech': ('Poe1:DamageLeech(Pool::Mana, LeechSource::Elemental)', [], []),
    # Batch 9: the condition flags a reader takes from a stat (`poe1::buffs`), under the
    # states the build settles; `NeverCrit` as the skill's flag (`poe1::hit`).
    'Condition:Onslaught': ('Poe1:Onslaught', [], []),
    'Condition:UnholyMight': ('Poe1:UnholyMight', [], []),
    'Condition:ChaoticMight': ('Poe1:ChaoticMight', [], []),
    'Condition:Tailwind': ('Poe1:HasTailwind', [], []),
    'Condition:CanBeElusive': ('Poe1:CanBeElusive', [], []),
    'Condition:CanWither': ('Poe1:CanWither', [], []),
    'NeverCrit': ('Poe1:NeverCrit', [], []),
    # Batch 10: a condition the build settles that a stat sets (`poe1::states::modifier_conditions`,
    # PoB's `GetCondition` reading `Condition:<var>`).
    'Condition:Phasing': ('Poe1:SetsCondition("Phasing")', [], []),
    # Batch 11: Fortified, settled from the config's check or a stat; the maximum the stacks read
    # (`poe1::enemy_hit::fortification_stacks`).
    'Condition:Fortified': ('Poe1:SetsCondition("Fortified")', [], []),
    'MaximumFortification': ('Poe1:MaximumFortification', [], []),
    # Batch 13: a pool's own degeneration (`poe1::degen`'s net regeneration).
    'LifeDegen': ('Poe1:PoolDegen(Pool::Life, false)', [], []),
    'LifeDegenPercent': ('Poe1:PoolDegen(Pool::Life, true)', [], []),
    'ManaDegen': ('Poe1:PoolDegen(Pool::Mana, false)', [], []),
    'ManaDegenPercent': ('Poe1:PoolDegen(Pool::Mana, true)', [], []),
    'EnergyShieldDegen': ('Poe1:PoolDegen(Pool::EnergyShield, false)', [], []),
    'EnergyShieldDegenPercent': ('Poe1:PoolDegen(Pool::EnergyShield, true)', [], []),
    # A type's degeneration of the character (`poe1::degen`'s build degeneration).
    'ChaosDegen': ('Poe1:Degen(DamageType::Chaos, DegenOf::Flat)', [], []),
    'FireDegen': ('Poe1:Degen(DamageType::Fire, DegenOf::Flat)', [], []),
    'PhysicalDegen': ('Poe1:Degen(DamageType::Physical, DegenOf::Flat)', [], []),
}
# Batch 10: "Cold Damage can Ignite", "Lightning Damage can Poison", and kin (`poe1::ailment`'s
# sources, `CalcOffence.lua` 4843 to 4862, 5153 to 5186).
for _t in ('Physical', 'Lightning', 'Cold', 'Chaos'):
    QUANTITIES[f'{_t}CanIgnite'] = (f'Poe1:CanInflictWith(Ailment::Ignite, DamageType::{_t})', [], [])
for _t in ('Lightning', 'Cold', 'Fire'):
    QUANTITIES[f'{_t}CanPoison'] = (f'Poe1:CanInflictWith(Ailment::Poison, DamageType::{_t})', [], [])
# A type's own damage avoidance, read by the effective health pool (batch 14).
for _t in ('Physical', 'Lightning', 'Cold', 'Fire', 'Chaos'):
    QUANTITIES[f'Avoid{_t}DamageChance'] = (f'Poe1:AvoidDamage(DamageType::{_t})', [], [])
# The enemy's penetration ignored in its hit, and lucky crit chance (batch 15).
for _t in ('Lightning', 'Cold', 'Fire', 'Chaos'):
    QUANTITIES[f'EnemyCannotPen{_t}Resistance'] = (f'Poe1:EnemyCannotPen(DamageType::{_t})', [], [])
QUANTITIES['CritChanceLucky'] = ('Poe1:CritChanceLucky', [], [])
# Conditions a stat sets, settled once for the character (batch 10): one with skill flags is the
# skill's in PoB (`GetCondition(var, cfg)`), not a settled state.
SETS_CONDITION = {'Condition:Phasing', 'Condition:Fortified'}
# Buff flags PoB reads with no skill (`modDB:Flag(nil, ...)`, `CalcPerform.lua` 728 to 790): one
# with skill flags never holds there, so it is not a row (batch 9).
NO_SKILL_FLAGS = {'Condition:Onslaught', 'Condition:UnholyMight', 'Condition:ChaoticMight',
                  'Condition:Tailwind', 'Condition:CanBeElusive', 'Condition:CanWither',
                  'Condition:ArcaneSurge'}
# Modifiers no reader takes, dropped with their line's others: `Condition:NeverCrit` beside
# `NeverCrit` ("Never deal Critical Strikes"), a state no mapped row reads (`poe1::keystones`'
# test).
DROPPED = {('Condition:NeverCrit', 'FLAG'),
           # Batch 11: beside `Condition:Fortified` ("You have your maximum Fortification"), only the
           # minimum stacks read it (`CalcPerform.lua` 678), no field of the slice; the stacks are the
           # maximum or the config's count either way.
           ('Condition:HaveMaxFortification', 'FLAG')}
for _t in ('Physical', 'Fire', 'Cold', 'Lightning', 'Chaos'):
    QUANTITIES[f'DealNo{_t}'] = (f'Poe1:DealNo(DamageType::{_t})', [], [])
    QUANTITIES[f'{_t}DamageLifeLeech'] = (f'Poe1:DamageLeech(Pool::Life, LeechSource::Type(DamageType::{_t}))', [], [])
    QUANTITIES[f'{_t}DamageManaLeech'] = (f'Poe1:DamageLeech(Pool::Mana, LeechSource::Type(DamageType::{_t}))', [], [])
for _t in ('Fire', 'Cold', 'Lightning'):
    QUANTITIES[f'ArmourAppliesTo{_t}DamageTaken'] = (f'Poe1:ArmourAppliesTo(DamageType::{_t})', [], [])
    QUANTITIES[f'{_t}Penetration'] = (f'Penetration(DamageType::{_t})', [], [])
for _t in ('Physical', 'Fire', 'Cold', 'Lightning', 'Chaos'):
    QUANTITIES[f'{_t}DamageTaken'] = (f'Poe1:SelfDamageTaken(TakenWhen::Always, TakenOf::Type(DamageType::{_t}))', [], [])
    QUANTITIES[f'{_t}DotMultiplier'] = ('DotMultiplier', [_t.upper()], [])
# PoB's combined names (batch 7) by type, as the modifiers each stands for in `CalcDefence.lua`:
# `ArmourAndEvasion` and `Defences` are in armour's and evasion's sums (811, 942 to 956, 1004),
# `Defences` in energy shield's and ward's too (897, 921), `ElementalResist` in each element's
# resistance (603, 604). An increase of armour and evasion is also Iron Reflexes' shared term,
# counted once (`phases::iron_reflexes_modifier`, as the hand-written `global_defences_+%`); a more
# of both has no row (that function's product), so it stays a skip, as other types.
COMBINED = {
    ('ArmourAndEvasion', 'BASE'): ['Armour', 'Evasion'],
    ('ArmourAndEvasion', 'INC'): ['Armour', 'Evasion', 'ArmourAndEvasionShared'],
    ('Defences', 'INC'): ['EnergyShield', 'Ward', 'Armour', 'Evasion', 'ArmourAndEvasionShared'],
    ('ElementalResist', 'BASE'): ['FireResist', 'ColdResist', 'LightningResist'],
    ('ElementalResist', 'INC'): ['FireResist', 'ColdResist', 'LightningResist'],
    ('ElementalPenetration', 'BASE'): ['FirePenetration', 'ColdPenetration', 'LightningPenetration'],
}


def expand(mods):
    """Each combined modifier as its parts, in `COMBINED`'s order."""
    out = []
    for m in mods:
        if (m['name'], m['type']) in DROPPED:
            continue
        parts = COMBINED.get((m['name'], m['type']))
        out += [dict(m, name=n, combined=m['name']) for n in parts] if parts else [m]
    return out
# One type's damage gained as another's ("Gain #% of Physical Damage as Extra Fire Damage"):
# `PhysicalDamageGainAsFire` BASE, the engine's `GainAs(Physical, Fire)`.
for _f in ('Physical', 'Fire', 'Cold', 'Lightning'):
    for _t in ('Physical', 'Fire', 'Cold', 'Lightning', 'Chaos'):
        if _f != _t:
            QUANTITIES[f'{_f}DamageGainAs{_t}'] = (f'Poe1:GainAs(DamageType::{_f}, DamageType::{_t})', [], [])
# Batch 12: one type's damage converted to a later one ("100% of Lightning Damage Converted to Chaos
# Damage"): `LightningDamageConvertToChaos` BASE, the engine's `Conversion(Lightning, Chaos)`; the
# elemental and non-chaos names as each type's, which PoB sums with them (`CalcOffence.lua` 1973 to
# 1981, later types only).
_ORDER = ('Physical', 'Lightning', 'Cold', 'Fire', 'Chaos')
for _i, _f in enumerate(_ORDER[:4]):
    for _t in _ORDER[_i + 1:]:
        QUANTITIES[f'{_f}DamageConvertTo{_t}'] = (f'Poe1:Conversion(DamageType::{_f}, DamageType::{_t})', [], [])
for _j, _t in enumerate(_ORDER):
    for _kind in ('ConvertTo', 'GainAs'):
        _elemental = [f'{f}Damage{_kind}{_t}' for f in _ORDER[1:4] if _ORDER.index(f) < _j]
        _non_chaos = [f'{f}Damage{_kind}{_t}' for f in _ORDER[:4] if _ORDER.index(f) < _j]
        if _elemental:
            COMBINED[(f'ElementalDamage{_kind}{_t}', 'BASE')] = _elemental
        if _non_chaos:
            COMBINED[(f'NonChaosDamage{_kind}{_t}', 'BASE')] = _non_chaos
# Added damage ("Adds # to # Fire Damage"): `FireMin` and `FireMax` BASE, the engine's
# `AddedDamage(Fire, Min)` and `(Fire, Max)`.
for _t in ('Physical', 'Fire', 'Cold', 'Lightning', 'Chaos'):
    for _b in ('Min', 'Max'):
        QUANTITIES[f'{_t}{_b}'] = (f'Added:{_t}:{_b}', [], [])


def load_tsv(path):
    with open(path, encoding='utf-8', newline='') as f:
        return list(csv.DictReader(f, delimiter='\t'))


def write_table(rows):
    os.makedirs(os.path.dirname(TABLE), exist_ok=True)
    rows = sorted(rows, key=lambda r: (r['stat'], int(r.get('_i', 0))))
    with open(TABLE, 'w', encoding='utf-8', newline='\n') as f:
        f.write('\t'.join(HEAD) + '\n')
        for r in rows:
            f.write('\t'.join(r.get(k, '') for k in HEAD) + '\n')


def flag_names(bits, table):
    names, left = [], bits
    for bit, name in sorted(table.items()):
        if bits & bit:
            names.append(name)
            left &= ~bit
    return names, left


def translate(mod):
    """One PoB modifier as a proposed row, or (None, why)."""
    if mod['name'] in NO_SKILL_FLAGS and (mod.get('flags', 0) or mod.get('keywordFlags', 0)):
        return None, f"{mod['name']} with skill flags: PoB reads it with no skill, so never"
    if mod['name'] in SETS_CONDITION and (mod.get('flags', 0) or mod.get('keywordFlags', 0)):
        return None, f"{mod['name']} with skill flags: the skill's condition in PoB, not a settled state"
    # Arcane Surge under a condition: the engine's `ArcaneSurgeWhen(state)` (`poe1::buffs`).
    if mod['name'] == 'Condition:ArcaneSurge' and mod['type'] == 'FLAG':
        tags = mod.get('tags') or []
        if len(tags) != 1 or tags[0].get('type') != 'Condition' or tags[0].get('neg') or 'var' not in tags[0]:
            return None, f"Condition:ArcaneSurge with tags {json.dumps(tags, sort_keys=True)}"
        return {
            'quantity': f'Poe1:ArcaneSurgeWhen("{tags[0]["var"]}")', 'op': 'Flag', 'divisor': '1',
            'all': '', 'any': '', 'state': '',
            'pob': f"{mod['name']} FLAG flags=0 kw=0 tags={json.dumps(tags, sort_keys=True, separators=(',', ':'))}",
        }, ''
    if mod['name'] not in QUANTITIES:
        return None, f"no quantity for {mod['name']}"
    q, name_all, name_any = QUANTITIES[mod['name']]
    op = OPS.get(mod['type'])
    if not op:
        return None, f"type {mod['type']}"
    all_flags, left = flag_names(mod.get('flags', 0), MOD_FLAGS)
    if left:
        return None, f'ModFlag bits {left:#x}'
    kw = mod.get('keywordFlags', 0)
    match_all = bool(kw & MATCH_ALL)
    any_flags, left = flag_names(kw & ~MATCH_ALL, KEYWORD_FLAGS)
    if left:
        return None, f'KeywordFlag bits {left:#x}'
    if match_all:
        all_flags += any_flags
        any_flags = []
    state = ''
    for tag in mod.get('tags', []):
        # `Global` marks an item's line as not local; a stat's mapping is global already.
        if tag == {'type': 'Global'}:
            continue
        if tag.get('type') == 'Condition' and 'var' in tag and not state:
            state = ('!' if tag.get('neg') else '') + tag['var']
        else:
            return None, f"tag {json.dumps(tag, sort_keys=True)}"
    # A lone keyword flag is all of one (no `any` to choose from).
    if len(any_flags) == 1:
        all_flags += any_flags
        any_flags = []
    all_flags = name_all + all_flags
    if name_any:
        if any_flags:
            return None, f"one of {name_any} and one of {any_flags}"
        any_flags = list(name_any)
    return {
        'quantity': q, 'op': op, 'divisor': '1', 'all': '|'.join(dict.fromkeys(all_flags)),
        'any': '|'.join(any_flags), 'state': state,
        'pob': f"{mod.get('combined', mod['name'])} {mod['type']} flags={mod.get('flags', 0)} kw={kw} "
               f"tags={json.dumps(mod.get('tags', []), sort_keys=True, separators=(',', ':'))}",
    }, ''


def own_lines(bundle, parse):
    """Per stat with a description of its own (one stat, in the bundle's `stat_descriptions.csd.json`):
    the lines PoB parsed whole that its first positive variant's text matches, for a value."""
    path = os.path.join(bundle, 'stat_descriptions', 'stat_descriptions.csd.json')
    whole = [line for line, e in parse.items() if not e.get('extra')]
    out = {}
    for d in json.load(open(path, encoding='utf-8'))['descriptions']:
        if len(d.get('stats') or []) != 1:
            continue
        for v in d.get('variants') or []:
            c = (v.get('conditions') or [{}])[0]
            if c.get('kind') == 'range' and (c.get('min') or 0) >= 1 and '\n' not in v['text']:
                pat = re.escape(v['text']).replace(re.escape('{0}'), r'[0-9]+(?:\.[0-9]+)?')
                pat = re.sub(r'\\\{0:\\\+d\\\}', r'\\+[0-9]+(?:\\.[0-9]+)?', pat)
                rx = re.compile('^' + pat + '$')
                out[d['stats'][0]] = [line for line in whole if rx.match(line)]
                break
    return out


# The description's value handlers: a divisor from the stat's value to the number shown (which PoB
# reads); a handler not here and not in SHOWN_ONLY marks the stat for review.
DIVISOR_HANDLERS = {'per_minute_to_per_second': 60, 'per_minute_to_per_second_2dp_if_required': 60,
                    'divide_by_one_hundred': 100, 'divide_by_four': 4, 'divide_by_five': 5}
SHOWN_ONLY = {'negate', 'reminderstring', 'canonical_line'}


def stat_handlers(bundle):
    """Per stat, the value handlers its descriptions apply to it (`stat` is the handler's 1-based stat
    index)."""
    path = os.path.join(bundle, 'stat_descriptions', 'stat_descriptions.csd.json')
    out = {}
    for d in json.load(open(path, encoding='utf-8'))['descriptions']:
        stats = d.get('stats') or []
        for v in d.get('variants') or []:
            for h in v.get('handlers') or []:
                i = h.get('stat', 1) - 1
                if 0 <= i < len(stats) and h['name'] not in SHOWN_ONLY:
                    out.setdefault(stats[i], set()).add(h['name'])
    return out


def own_bound(stat, mods):
    """An "Adds # to #" line is two stats' (a minimum and a maximum) and PoB parses both bounds from it:
    a stat keeps its own bound's modifiers."""
    for mine, other in (('minimum', 'Max'), ('maximum', 'Min')):
        if mine in stat:
            return [m for m in mods if not (m['name'].endswith(other) and m['name'][:-3] + ('Min' if other == 'Max' else 'Max') in {n['name'] for n in mods})]
    return mods


def cmd_propose(a):
    parse = {}
    for e in json.load(open(os.path.join(a.out, 'pob-parse.json'), encoding='utf-8')):
        parse.setdefault(e['line'], e)
    own = own_lines(a.bundle, parse)
    handlers_of = stat_handlers(a.bundle)
    mods = set(a.mods.split(','))
    rows = load_tsv(TABLE) if os.path.exists(TABLE) else []
    have = {r['stat'] for r in rows}
    added = skipped = 0
    for s in load_tsv(STATS):
        if s['class'] != 'W2 row' or s['stat'] in have:
            continue
        if not mods & set(s['PoB mods'].split(',')):
            continue
        # The stat's own description's lines first: a sample line can come
        # from a description of several stats (a hybrid mod's).
        samples = own.get(s['stat']) or s['sample text'].split(' | ')
        s = dict(s, **{'sample text': ' | '.join(samples[:4])})
        line = samples[0]
        e = parse.get(line)
        if not e or e.get('extra'):
            rows.append({'stat': s['stat'], 'batch': a.batch, 'status': 'skip',
                         'note': 'no full parse of the sample line'})
            skipped += 1
            continue
        out = []
        for i, mod in enumerate(expand(own_bound(s['stat'], e['mods']))):
            row, why = translate(mod)
            if not row:
                out = [{'stat': s['stat'], 'batch': a.batch, 'status': 'skip', 'note': why}]
                break
            row.update({'stat': s['stat'], 'batch': a.batch, 'status': 'proposed',
                        'note': f'line: {line}', '_i': str(i)})
            # A line with no number gives no value to check the stat's against: when PoB's value is
            # not 1, the stat may be a flag PoB reads as that number ("All Elemental Damage
            # Converted to Chaos Damage", 100; batch 12), so review the divisor.
            if row['op'] != 'Flag' and not re.search(r'[0-9]', line) and mod.get('value') not in (1, True):
                row['status'] = 'review'
                row['note'] += f" (no number in the line, PoB's value {mod.get('value')}: check the divisor)"
            out.append(row)
        # A sample line can come from another description of the stat (a
        # hybrid mod's): every sample line must read alike, else review it.
        if out and out[0]['status'] == 'proposed':
            shape = lambda rs: [tuple(r.get(k) for k in ('quantity', 'op', 'all', 'any', 'state')) for r in rs]
            for other in s['sample text'].split(' | ')[1:]:
                o = parse.get(other)
                rs = [translate(m)[0] for m in (expand(own_bound(s['stat'], o['mods'])) if o and not o.get('extra') else [])]
                if not o or o.get('extra') or None in rs or shape(rs) != shape(out):
                    for r in out:
                        r['status'] = 'review'
                        r['note'] += f' (differs: {other})'
                    break
        handlers = handlers_of.get(s['stat'], set())
        if out and out[0]['status'] != 'skip' and handlers:
            for r in out:
                if len(handlers) == 1 and next(iter(handlers)) in DIVISOR_HANDLERS:
                    name = next(iter(handlers))
                    r['divisor'] = str(DIVISOR_HANDLERS[name])
                    r['note'] += f' (divisor from {name})'
                else:
                    r['status'] = 'review'
                    r['note'] += f' (handlers: {", ".join(sorted(handlers))})'
        if out and out[0]['status'] == 'skip':
            skipped += 1
        else:
            added += 1
        rows.extend(out)
    write_table(rows)
    print(f'proposed {added}, skipped {skipped}')


def rust_quantity(q):
    if q.startswith('Poe1:'):
        return f'Quantity::Poe1(Poe1Quantity::{q[5:]})'
    if q.startswith('Added:'):
        _, t, b = q.split(':')
        return f'Quantity::AddedDamage(DamageType::{t}, Bound::{b})'
    return f'Quantity::{q}'


def rust_flags(names):
    if not names:
        return 'Flags::NONE'
    parts = [f'Flags::{n}' for n in names.split('|')]
    return parts[0] + ''.join(f'.union({p})' for p in parts[1:])


def generate():
    rows = [r for r in load_tsv(TABLE) if r['status'] == 'ok']
    by = {}
    for r in rows:
        by.setdefault(r['stat'], []).append(r)
    lines = []
    for stat in sorted(by):
        lines.append(f'    // {by[stat][0]["note"].replace("line: ", "")}')
        lines.append(f'    ("{stat}", &[')
        for r in by[stat]:
            state = r['state']
            st = 'None' if not state else f'Some(("{state.lstrip("!")}", {"false" if state.startswith("!") else "true"}))'
            div = r['divisor'] if '.' in r['divisor'] else r['divisor'] + '.0'
            lines.append(f'        ({rust_quantity(r["quantity"])}, Op::{r["op"]}, {div}, '
                         f'{rust_flags(r["all"])}, {rust_flags(r["any"])}, {st}),')
        lines.append('    ]),')
    lines.append('];')
    # The imports the rows use, in rustfmt's order.
    body = '\n'.join(lines)
    poe1 = [n for n in ('DegenOf', 'LeechSource', 'Poe1Quantity', 'Pool', 'TakenOf', 'TakenWhen') if f'{n}::' in body or f'{n}(' in body]
    quantity = [n for n in ('Bound', 'DamageType') if f'{n}::' in body] + ['Op', 'Quantity']
    head = [
        '//! Generated by `tools/coverage/w2rows.py gen` from the reviewed table',
        '//! `tools/coverage/rows/w2.tsv` (full coverage F4: the W2 rows, read as',
        "//! PoB's `ModParser.lua` reads their text). Do not edit; edit the table.",
        '',
        'use super::mapping::W2Row;',
        'use crate::condition::Flags;',
    ]
    if 'Ailment::' in body:
        head.append('use crate::poe1::ailment::Ailment;')
    if poe1:
        head.append('use crate::poe1::' + (poe1[0] if len(poe1) == 1 else '{' + ', '.join(poe1) + '}') + ';')
    head += [
        'use crate::quantity::{' + ', '.join(quantity) + '};',
        '',
        '/// The reviewed W2 rows, sorted by stat ID.',
        '#[rustfmt::skip]',
        'pub const ROWS: &[W2Row] = &[',
    ]
    return '\n'.join(head + lines) + '\n'


def cmd_gen(_a):
    open(OUT, 'w', encoding='utf-8', newline='\n').write(generate())
    print('wrote', OUT)


def cmd_check(_a):
    now = open(OUT, encoding='utf-8').read() if os.path.exists(OUT) else ''
    if now != generate():
        print(f'{OUT} is not the table\'s: run `python tools/coverage/w2rows.py gen` (then cargo fmt)')
        return 1
    print('mapping_w2.rs is the table\'s')
    return 0


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest='command', required=True)
    p = sub.add_parser('propose')
    p.add_argument('out')
    p.add_argument('--mods', required=True)
    p.add_argument('--batch', required=True)
    p.add_argument('--bundle', default='local/dr30/r4-3_25')
    sub.add_parser('gen')
    sub.add_parser('check')
    a = ap.parse_args()
    return {'propose': cmd_propose, 'gen': cmd_gen, 'check': cmd_check}[a.command](a) or 0


if __name__ == '__main__':
    sys.exit(main())
