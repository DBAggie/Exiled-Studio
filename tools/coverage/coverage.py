"""Full coverage probes (plan `dev/active/full-coverage/`, step F0).

Original code of this project (MIT); maintainer-run and agent-run, not in CI.
It builds synthetic builds that hold every gem, unique, mod, passive, mastery
effect, and config option PoB knows, reads what the engine reports for them,
classes every gap by PoB's own parse, and keeps the allowlist (gate 1).

    python tools/coverage/coverage.py gen    <out> --pob <pob-src> --bundle <bundle> [--tree 3_30]
    python tools/coverage/coverage.py texts  <out> --pob <pob-src> --bundle <bundle> [--tree 3_30]
    python tools/coverage/coverage.py tables <out> --pob <pob-src> --bundle <bundle> [--tree 3_30]
                                             [--public <run>] [--corpus <run>] [--tables <dir>]
    python tools/coverage/coverage.py check  <out> [--allowed tools/coverage/allowed.tsv] [--base <file>] [--freeze]

`run.sh` runs them in order with the engine and PoB. Every output is sorted
and carries no time, so two runs on the same inputs give the same bytes.
Private corpus builds are read only as counts: no line, name, or file of
theirs reaches an output (ADR-007).
"""
import argparse
import collections
import glob
import hashlib
import json
import os
import re
import sys
from xml.sax.saxutils import escape, quoteattr
import xml.etree.ElementTree as ET

# ---------------------------------------------------------------- common


def load(path):
    with open(path, encoding='utf-8') as f:
        return json.load(f)


def dump(obj, path, indent=1):
    os.makedirs(os.path.dirname(path) or '.', exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(obj, f, indent=indent, sort_keys=True, ensure_ascii=False)
        f.write('\n')


def write(path, text):
    os.makedirs(os.path.dirname(path) or '.', exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        f.write(text)


def write_tsv(path, header, rows):
    write(path, '\t'.join(header) + '\n' + ''.join('\t'.join(str(c) for c in r) + '\n' for r in rows))


def key(u):
    """A reason's key: its kind and what it is about, without where it came from."""
    if isinstance(u, str):
        return u
    k, p = next(iter(u.items()))
    if isinstance(p, dict):
        p = {a: b for a, b in p.items() if a not in ('source', 'node', 'slot', 'line', 'text', 'item')}
        w = p.get('stat') or p.get('what') or p.get('input') or json.dumps(p, sort_keys=True)[:110]
        if isinstance(w, dict):
            w = json.dumps(w, sort_keys=True)[:110]
    else:
        w = p
    return f'{k} | {w}'


def source(u):
    if isinstance(u, dict):
        p = next(iter(u.values()))
        if isinstance(p, dict):
            return p.get('source') or {}
    return {}


def reasons(doc):
    """Every reason of a calc result document, with duplicates removed."""
    seen = {}
    if doc is None:
        return []
    r = doc['result']
    for lst in r['reasons'].values():
        for u in lst:
            seen[json.dumps(u, sort_keys=True)] = u
    for fld in r['fields']:
        for k in ('unsupported', 'indeterminate'):
            for u in fld.get(k, []):
                seen[json.dumps(u, sort_keys=True)] = u
    return [seen[k] for k in sorted(seen)]


def document(run, name):
    p = os.path.join(run, 'documents', name + '.json')
    return load(p) if os.path.exists(p) else None


def item_lines(text):
    return [line.strip() for line in (text or '').split('\n') if line.strip()]


# ---------------------------------------------------------------- the probe builds

LEGACY = re.compile(r'\bPre \d')
JEWEL_NODES = '8948,21678,27659,32210,37671,41263,48778,54447,57226'  # the jewel-witch fixture's path
JEWEL_SOCKET = '41263'
WEAPON = [  # preference order: (class, base, two-handed)
    ('Two Hand Axe', 'Stone Axe', True), ('One Hand Sword', 'Rusted Sword', False),
    ('One Hand Axe', 'Rusted Hatchet', False), ('One Hand Mace', 'Driftwood Club', False),
    ('Sceptre', 'Driftwood Sceptre', False), ('Thrusting One Hand Sword', 'Rusted Spike', False),
    ('Two Hand Sword', 'Corroded Blade', True), ('Two Hand Mace', 'Driftwood Maul', True),
    ('Staff', 'Gnarled Branch', True), ('Warstaff', 'Iron Staff', True),
    ('Dagger', 'Glass Shank', False), ('Rune Dagger', 'Carving Knife', False),
    ('Claw', 'Nailed Fist', False), ('Bow', 'Short Bow', True), ('Wand', 'Driftwood Wand', False),
]
# Main skills tried for a support, in order: the first whose types meet its allowed types.
HOSTS = ['Fireball', 'Cleave', 'BurningArrow', 'RaiseZombie', 'FireTrap', 'Arc', 'Flameblast',
         'RighteousFire', 'HeraldOfAsh', 'Anger', 'StormBurst', 'Steelskin', 'LightningStrike',
         'BladeVortex', 'Firestorm', 'SummonSkitterbots', 'IceCrash', 'ToxicRain', 'ShieldCharge',
         'SearingBond', 'Bladefall', 'EnduringCry', 'Punishment', 'CorpseExplosion', 'VortexHarvest']


def gem_tag(sid, name, variant=None, game_id=None, level=20):
    extra = f' gemId="{game_id}"' if game_id else ''
    return (f'\t\t\t\t<Gem nameSpec={quoteattr(name or "")} skillId="{sid}" variantId="{variant or sid}"{extra} '
            f'level="{level}" quality="0" enabled="true" enableGlobal1="true" enableGlobal2="true" count="1"/>\n')


def build_xml(comment, *, cls='Witch', class_id=3, asc='None', asc_id=0, level=90, tree='3_30', nodes='',
              mastery='', sockets='', groups=(), items='', slots='', config='', full_dps=False):
    skills = ''
    for k, gs in enumerate(groups):
        main = ' mainActiveSkill="1" mainActiveSkillCalcs="1"' if k == 0 else ''
        skills += (f'\t\t\t<Skill{main} enabled="true" includeInFullDPS="{"true" if full_dps else "false"}">\n'
                   + ''.join(gs) + '\t\t\t</Skill>\n')
    me = f' masteryEffects="{mastery}"' if mastery else ''
    spec = (f'\t\t<Spec treeVersion="{tree}" classId="{class_id}" ascendClassId="{asc_id}" nodes="{nodes}"{me}>\n'
            f'{sockets}\t\t</Spec>\n')
    return f'''<?xml version="1.0" encoding="UTF-8"?>
<!-- coverage probe: {escape(comment)} -->
<PathOfBuilding>
\t<Build level="{level}" targetVersion="3_0" className="{cls}" ascendClassName="{asc}" mainSocketGroup="1" bandit="None" pantheonMajorGod="None" pantheonMinorGod="None"/>
\t<Tree activeSpec="1">
{spec}\t</Tree>
\t<Skills activeSkillSet="1">
\t\t<SkillSet id="1">
{skills}\t\t</SkillSet>
\t</Skills>
\t<Items activeItemSet="1">
{items}\t\t<ItemSet id="1">
{slots}\t\t</ItemSet>
\t</Items>
{config or chr(9) + '<Config/>' + chr(10)}</PathOfBuilding>
'''


def item_tag(n, text):
    return f'\t\t<Item id="{n}">\n{escape(text)}\n\t\t</Item>\n'


def pob_gems(pob):
    src = open(os.path.join(pob, 'Data/Gems.lua'), encoding='utf-8').read()
    gems = []
    for m in re.finditer(r'\n\t\["([^"]+)"\] = \{(.*?)\n\t\},', src, re.S):
        body = m.group(2)
        g = {'gameId': m.group(1)}  # the table key, unless the entry names its own (what PoB's export writes)
        for k in ('name', 'variantId', 'grantedEffectId', 'gameId'):
            mm = re.search(r'\n\t\t' + k + r' = "([^"]*)"', body)
            g[k] = mm.group(1) if mm else (g.get(k) if k == 'gameId' else None)
        mm = re.search(r'naturalMaxLevel = (\d+)', body)
        g['level'] = int(mm.group(1)) if mm else 20
        tags = re.search(r'tags = \{(.*?)\n\t\t\}', body, re.S)
        g['tags'] = re.findall(r'(\w+) = true', tags.group(1)) if tags else []
        gems.append(g)
    return gems


def gen_gems(pob, bundle, out, tree):
    gems = pob_gems(pob)
    ge = {x['id']: x for x in load(os.path.join(bundle, 'data/granted_effects.json'))}
    acts = {x['id']: x for x in load(os.path.join(bundle, 'data/active_skills.json'))}

    def weapon_for(effect):
        e = ge.get(effect)
        a = acts.get(e['active_skill']) if e else None
        classes = a['weapon_classes'] if a else []
        types = a['types'] if a else []
        if not classes or ('Spell' in types and 'Attack' not in types):
            return None, types
        for w in WEAPON:
            if w[0] in classes:
                return w, types
        return None, types

    def weapon_items(w):
        if not w:
            return '', ''
        items = item_tag(1, f'Rarity: NORMAL\n{w[1]}\nQuality: 0\nImplicits: 0')
        slots = '\t\t\t<Slot name="Weapon 1" itemId="1"/>\n'
        if w[0] == 'Bow':
            items += item_tag(2, 'Rarity: NORMAL\nTwo-Point Arrow Quiver\nQuality: 0\nImplicits: 0')
            slots += '\t\t\t<Slot name="Weapon 2" itemId="2"/>\n'
        elif not w[2]:
            items += item_tag(2, 'Rarity: NORMAL\nSplintered Tower Shield\nQuality: 0\nImplicits: 0')
            slots += '\t\t\t<Slot name="Weapon 2" itemId="2"/>\n'
        return items, slots

    def tag(g):
        return gem_tag(g['grantedEffectId'], g['name'], g['variantId'], g['gameId'], g['level'])

    by_effect = {g['grantedEffectId']: g for g in gems}
    fireball = by_effect['Fireball']
    index = {}
    common = dict(cls='Scion', class_id=0, tree=tree)
    for n, g in enumerate(gems):
        eid = g['grantedEffectId']
        name = f'{n:04d}.xml'
        if 'support' in g['tags'] or (eid or '').startswith('Support'):
            e = ge.get(eid)
            allowed = set(e['allowed_types']) if e else set()
            excluded = set(e['excluded_types']) if e else set()
            host = fireball
            for hid in HOSTS:
                he = ge.get(hid)
                ha = acts.get(he['active_skill']) if he else None
                t = set(ha['types']) if ha else set()
                if hid in by_effect and (not allowed or t & allowed) and not t & excluded:
                    host = by_effect[hid]
                    break
            items, slots = weapon_items(weapon_for(host['grantedEffectId'])[0])
            write(os.path.join(out, 'support', name), build_xml(
                f'{g["name"]} supporting {host["name"]}', groups=[[tag(host), tag(g)]], items=items, slots=slots,
                full_dps=True, **common))
            index[name] = {'gem': g['name'], 'effect': eid, 'kind': 'support', 'host': host['grantedEffectId']}
        else:
            w, _ = weapon_for(eid)
            items, slots = weapon_items(w)
            write(os.path.join(out, 'main', name), build_xml(
                f'{g["name"]} as the main skill', groups=[[tag(g)]], items=items, slots=slots, full_dps=True,
                **common))
            for d, full in (('other', True), ('other-nofull', False)):
                xml = build_xml(f'{g["name"]} beside Fireball', groups=[[tag(fireball)], [tag(g)]], full_dps=True,
                                **common)
                if not full:  # the second group out of the full DPS pass
                    head, sep, rest = xml.partition('</Skill>\n')
                    xml = head + sep + rest.replace('includeInFullDPS="true"', 'includeInFullDPS="false"', 1)
                write(os.path.join(out, d, name), xml)
            index[name] = {'gem': g['name'], 'effect': eid, 'kind': 'active', 'weapon': w[0] if w else None}
    dump(index, os.path.join(out, 'index.json'))
    return len(index)


UNIQUE_SLOT = {'amulet': 'Amulet', 'belt': 'Belt', 'body': 'Body Armour', 'boots': 'Boots', 'gloves': 'Gloves',
               'helmet': 'Helmet', 'ring': 'Ring 1', 'flask': 'Flask 1', 'shield': 'Weapon 2', 'quiver': 'Weapon 2',
               'axe': 'Weapon 1', 'bow': 'Weapon 1', 'claw': 'Weapon 1', 'dagger': 'Weapon 1', 'mace': 'Weapon 1',
               'staff': 'Weapon 1', 'sword': 'Weapon 1', 'wand': 'Weapon 1', 'jewel': 'Jewel',
               'tincture': 'Tincture 1', 'Generated': None, 'race': None}
WEAPON_KINDS = {'axe', 'bow', 'claw', 'dagger', 'mace', 'staff', 'sword', 'wand'}
HEADERS = ('Requires', 'Limited to', 'Radius', 'LevelReq', 'Item Level', 'Quality', 'Sockets', 'Has Alt Variant',
           'Selected Alt Variant', 'Catalyst', 'Talisman Tier', 'Evasion', 'Armour', 'Energy Shield', 'Ward',
           'Unique ID', 'Corrupted', 'Mirrored', 'Crafted:', 'Prefix:', 'Suffix:', 'Cluster Jewel')
RANGE = re.compile(r'\(-?[\d.]+-[\d.]+\)')


def jewel_parts(slot):
    if slot == 'Jewel':
        return '', f'\t\t\t<Sockets>\n\t\t\t\t<Socket nodeId="{JEWEL_SOCKET}" itemId="1"/>\n\t\t\t</Sockets>\n'
    return f'\t\t\t<Slot name="{slot}" itemId="1"/>\n', ''


def gen_uniques(pob, out, tree):
    """One build per PoB unique and current variant, as PoB's export writes it."""
    files = sorted(glob.glob(os.path.join(pob, 'Data/Uniques/*.lua'))
                   + glob.glob(os.path.join(pob, 'Data/Uniques/Special/*.lua')))
    index, n, legacy = {}, 0, 0
    for f in files:
        kind = os.path.basename(f)[:-4]
        if kind not in UNIQUE_SLOT:
            continue
        src = open(f, encoding='utf-8').read()
        for m in re.finditer(r'\[\[\n(.*?)\n\]\]', src, re.S):
            lines = [x for x in m.group(1).split('\n') if not x.startswith(('League:', 'Source:', 'Upgrade:'))]
            name, base = lines[0], lines[1] if len(lines) > 1 else ''
            slot = UNIQUE_SLOT[kind] or ('Jewel' if 'Jewel' in base else None)
            if slot is None:
                continue
            rest = lines[2:]
            bases = [lines[1]]
            while rest and rest[0].startswith('{variant:') and not re.search(r'\d', re.sub(r'\{[^}]*\}', '', rest[0])):
                bases.append(rest.pop(0))
            variants = [x for x in rest if x.startswith('Variant:')]
            rest = [x for x in rest if not x.startswith('Variant:')]
            hi = next((i for i, x in enumerate(rest) if x.startswith('Implicits:')), None)
            if hi is None:
                k = 0
                while k < len(rest) and rest[k].startswith(HEADERS):
                    k += 1
                rest = rest[:k] + ['Implicits: 0'] + rest[k:]
                hi = k
            rest = rest[:hi + 1] + [('{range:0.5}' + x if RANGE.search(x) and '{range:' not in x else x)
                                    for x in rest[hi + 1:]]
            numbers = range(1, len(variants) + 1) if variants else [None]
            for v in numbers:
                vname = variants[v - 1][len('Variant:'):].strip() if v else ''
                if v and LEGACY.search(vname):
                    legacy += 1
                    continue
                b = bases[0]
                for cand in bases:
                    mv = re.match(r'\{variant:([\d,]+)\}(.*)', cand)
                    if mv and v is not None and str(v) in mv.group(1).split(','):
                        b = mv.group(2)
                    elif not mv:
                        b = cand
                b = re.sub(r'^\{variant:[\d,]+\}', '', b)
                body = [name, b] + variants + ([f'Selected Variant: {v}'] if v else []) + rest
                text = 'Rarity: UNIQUE\n' + '\n'.join(body)
                main = (gem_tag('ElementalHitAltX', 'Elemental Hit of the Spectrum') if kind in WEAPON_KINDS
                        else gem_tag('Fireball', 'Fireball'))
                slots, sockets = jewel_parts(slot)
                fn = f'{n:05d}.xml'
                write(os.path.join(out, 'xml', fn), build_xml(
                    f'{name} {vname}'.strip(), tree=tree, nodes=JEWEL_NODES, sockets=sockets, groups=[[main]],
                    items=item_tag(1, text), slots=slots))
                index[fn] = {'name': name, 'variant': vname, 'kind': kind, 'slot': slot}
                n += 1
    dump(index, os.path.join(out, 'index.json'))
    return n, legacy


MOD_FILES = ['ModExplicit', 'ModMaster', 'ModCorrupted', 'ModVeiled', 'ModEldritch', 'ModDelve', 'ModSynthesis',
             'ModScourge', 'ModNecropolis', 'ModFoulborn', 'ModJewel', 'ModJewelAbyss', 'ModJewelCluster',
             'ModFlask', 'ModTincture', 'ModGraft', 'ModJewelCharm']
CLASS_SLOT = {'Amulet': 'Amulet', 'Ring': 'Ring 1', 'Belt': 'Belt', 'Body Armour': 'Body Armour', 'Boots': 'Boots',
              'Gloves': 'Gloves', 'Helmet': 'Helmet', 'Shield': 'Weapon 2', 'Quiver': 'Weapon 2',
              'LifeFlask': 'Flask 1', 'ManaFlask': 'Flask 1', 'HybridFlask': 'Flask 1', 'UtilityFlask': 'Flask 1',
              'Jewel': 'Jewel', 'AbyssJewel': 'Jewel', 'Tincture': 'Tincture 1'}
WEAPON_CLASSES = {w[0] for w in WEAPON}


def gen_mods(pob, bundle, out, tree):
    """PoB's mod tables as rare items of a base each mod rolls on, up to 60 lines an item."""
    bases = load(os.path.join(bundle, 'data/base_items.json'))
    tag_base, class_base = {}, {}
    for b in sorted(bases, key=lambda b: (b['drop_level'], b['name'])):
        c = b['item_class']
        if (c not in CLASS_SLOT and c not in WEAPON_CLASSES) or b['name'].startswith('[') or 'Talisman' in b['name']:
            continue
        class_base.setdefault(c, b)
        for t in b['tags']:
            if t != 'default':
                tag_base.setdefault(t, b)
    by_name = {b['name']: b for b in bases}
    items, unplaced, nmods = collections.defaultdict(list), [], 0
    for fn in MOD_FILES:
        p = os.path.join(pob, 'Data', fn + '.lua')
        if not os.path.exists(p):
            continue
        for row in open(p, encoding='utf-8'):
            row = row.strip()
            if not row.startswith(('["', '{ type')):
                continue
            mid = re.match(r'\["([^"]+)"\]', row)
            mid = mid.group(1) if mid else ''
            wk = re.search(r'weightKey = \{([^}]*)\}', row)
            wv = re.search(r'weightVal = \{([^}]*)\}', row)
            types = re.search(r'types = \{(.*?)\}, \}', row)
            tags = re.findall(r'"([^"]+)"', wk.group(1)) if wk else []
            vals = [int(x) for x in re.findall(r'-?\d+', wv.group(1))] if wv else []
            body = row
            for k in ('weightKey', 'weightVal', 'modTags', 'tradeHashes', 'weightMultiplierKey',
                      'weightMultiplierVal', 'types', 'statOrder', 'nodeType'):
                body = re.sub(k + r' = \{(?:[^{}]|\{[^{}]*\})*\}', '', body)
            body = re.sub(r'\w+ = "[^"]*"', '', body)
            body = re.sub(r'^\["[^"]+"\] = ', '', body)
            lines = re.findall(r'"((?:[^"\\]|\\.)*)"', body)
            if not lines:
                continue
            nmods += 1
            base = None
            if types:
                for c in re.findall(r'\["([^"]+)"\] = true', types.group(1)):
                    if c in class_base:
                        base = class_base[c]
                        break
            if base is None:
                pos = [t for t, v in zip(tags, vals) if v > 0 and t != 'default'] or [t for t in tags if t != 'default']
                base = next((tag_base[t] for t in pos if t in tag_base), None)
            if base is None and 'Jewel' in fn:
                base = by_name.get('Ghastly Eye Jewel' if 'Abyss' in fn else 'Crimson Jewel')
            if base is None and fn != 'ModGraft':
                txt = ' '.join(lines)
                if 'Local' in mid and re.search(r'Armour|Evasion|Energy Shield|Ward|Block', txt):
                    want = 'Plate Vest'
                elif 'Local' in mid or 'Weapon' in mid:
                    want = 'Rusted Sword'
                elif 'Flask' in mid or fn == 'ModFlask':
                    want = 'Small Life Flask'
                else:
                    want = 'Paua Amulet'
                base = by_name.get(want)
            if base is None:
                unplaced.append(f'{fn}:{mid}')
                continue
            items[(base['name'], base['item_class'])].append((f'{fn}:{mid}', lines))
    index, n = {}, 0
    for (bname, cls), mods in sorted(items.items()):
        chunks, chunk, count = [], [], 0
        for m in mods:
            if count + len(m[1]) > 60 and chunk:
                chunks.append(chunk)
                chunk, count = [], 0
            chunk.append(m)
            count += len(m[1])
        if chunk:
            chunks.append(chunk)
        for ch in chunks:
            text = ['Rarity: RARE', 'Probe', bname, 'Implicits: 0']
            owners = [''] * 4
            for owner, ls in ch:
                for line in ls:
                    line = line.replace('\\n', ' ')
                    text.append(('{range:0.5}' if RANGE.search(line) else '') + line)
                    owners.append(owner)
            weapon = cls in WEAPON_CLASSES
            slot = 'Weapon 1' if weapon else CLASS_SLOT[cls]
            main = gem_tag('ElementalHitAltX', 'Elemental Hit of the Spectrum') if weapon else gem_tag('Fireball', 'Fireball')
            slots, sockets = jewel_parts(slot)
            name = f'{n:05d}.xml'
            write(os.path.join(out, 'xml', name), build_xml(
                bname, tree=tree, nodes=JEWEL_NODES, sockets=sockets, groups=[[main]],
                items=item_tag(1, '\n'.join(text)), slots=slots))
            index[name] = {'name': bname, 'class': cls, 'owners': owners}
            n += 1
    dump(index, os.path.join(out, 'index.json'))
    dump(sorted(unplaced), os.path.join(out, 'unplaced.json'))
    return nmods, n, len(unplaced)


def gen_tree(bundle, out, tree):
    """Per ascendancy and mastery round (0 to 7): every main-tree node but cluster and anoint-only ones,
    the ascendancy's nodes, and each mastery's round-th effect."""
    data = lambda f: load(os.path.join(bundle, 'data', f + '.json'))  # noqa: E731
    passives = {p['node']: p for p in data('passives')}
    chars = {c['id']: c for c in data('characters')}
    groups = {g['id']: g for g in data('mastery_groups')}
    effects = {e['id']: e for e in data('mastery_effects')}
    in_tree = sorted({nd['node'] for g in data('passive_tree')['groups'] for nd in g['nodes']})
    index, n = {}, 0
    for a in sorted(data('ascendancies'), key=lambda a: a['id']):
        c = chars.get(a['character'])
        if not c:
            continue
        nodes = [x for x in in_tree if x in passives and not passives[x]['expansion']
                 and not passives[x]['anoint_only'] and passives[x]['ascendancy'] in (None, a['id'])]
        for k in range(8):
            eff = []
            for x in nodes:
                g = groups.get(passives[x]['mastery_group'])
                if g and g['effects'] and g['effects'][k % len(g['effects'])] in effects:
                    eff.append(f'{{{x},{effects[g["effects"][k % len(g["effects"])]]["hash"]}}}')
            name = f'{n:04d}.xml'
            write(os.path.join(out, 'xml', name), build_xml(
                f'tree {a["id"]} round {k}', cls=c['name'], class_id=c['class_number'], asc=a['name'],
                asc_id=a['class_number'], level=100, tree=tree, nodes=','.join(str(x) for x in nodes),
                mastery=','.join(eff), groups=[[gem_tag('Fireball', 'Fireball')]]))
            index[name] = {'ascendancy': a['id'], 'round': k}
            n += 1
    dump(index, os.path.join(out, 'index.json'))
    return n


def gen_config(catalogue, out, tree):
    index = {}
    for n, o in enumerate(load(catalogue)['options']):
        t = o['type']
        if t == 'check':
            attr = 'boolean="true"'
        elif t == 'list':
            vals = [c['val'] for c in o.get('list', []) if c['val'] != o.get('default')]
            if not vals:
                continue
            v = vals[-1]
            attr = f'number="{v}"' if isinstance(v, (int, float)) else f'string={quoteattr(str(v))}'
        else:
            attr = 'number="3"'
        config = (f'\t<Config activeConfigSet="1">\n\t\t<ConfigSet id="1" title="Default">\n'
                  f'\t\t\t<Input name="{o["var"]}" {attr}/>\n\t\t</ConfigSet>\n\t</Config>\n')
        name = f'{n:04d}.xml'
        write(os.path.join(out, 'xml', name), build_xml(
            f'config {o["var"]}', tree=tree, groups=[[gem_tag('Fireball', 'Fireball')]], config=config))
        index[name] = {'var': o['var'], 'type': t, 'label': o.get('label'), 'section': o.get('section')}
    dump(index, os.path.join(out, 'index.json'))
    return len(index)


def cmd_gen(a):
    p = os.path.join(a.out, 'probe')
    print('gems', gen_gems(a.pob, a.bundle, os.path.join(p, 'gems'), a.tree))
    print('uniques, legacy variants left out', gen_uniques(a.pob, os.path.join(p, 'uniques'), a.tree))
    print('mods, builds, unplaced', gen_mods(a.pob, a.bundle, os.path.join(p, 'mods'), a.tree))
    print('tree', gen_tree(a.bundle, os.path.join(p, 'tree'), a.tree))
    print('config', gen_config('ui/src/data/pob-config-options.json', os.path.join(p, 'config'), a.tree))


# ---------------------------------------------------------------- reading the runs

# label, probe folder, run folder (under <out>), xml folder (under the probe folder)
PROBES = [
    ('gem', 'gems', 'run-main', 'main'),
    ('gem-other', 'gems', 'run-other', 'other'),
    ('gem-other-nofull', 'gems', 'run-other-nofull', 'other-nofull'),
    ('support', 'gems', 'run-support', 'support'),
    ('unique', 'uniques', 'run-uniques', 'xml'),
    ('mod', 'mods', 'run-mods', 'xml'),
    ('tree', 'tree', 'run-tree', 'xml'),
    ('config', 'config', 'run-config', 'xml'),
]


class Probes:
    """The probe runs, each reason credited to its subject."""

    def __init__(self, out):
        self.out = out
        self.index = {}
        for label, folder, run, sub in PROBES:
            self.index[label] = load(os.path.join(out, 'probe', folder, 'index.json'))
        self._items = {}

    def xml(self, label, name):
        folder, sub = next((f, s) for lab, f, _, s in PROBES if lab == label)
        return os.path.join(self.out, 'probe', folder, sub, name)

    def items(self, label, name):
        k = (label, name)
        if k not in self._items:
            root = ET.parse(self.xml(label, name)).getroot()
            self._items[k] = {it.get('id'): item_lines(it.text) for it in root.iter('Item')}
        return self._items[k]

    def run(self, label):
        return os.path.join(self.out, next(r for lab, _, r, _ in PROBES if lab == label))

    def docs(self, label):
        idx = self.index[label]
        if label == 'support':
            idx = {k: v for k, v in idx.items() if v['kind'] == 'support'}
        elif label.startswith('gem'):
            idx = {k: v for k, v in idx.items() if v['kind'] == 'active'}
        for name in sorted(idx):
            yield name, idx[name], document(self.run(label), name)

    def subject(self, label, meta, u):
        """What a reason is about: the gem, unique and variant, mod, node, or option."""
        src = source(u)
        if label in ('gem', 'gem-other', 'gem-other-nofull'):
            return meta['effect']
        if label == 'support':
            return meta['effect']
        if label == 'unique':
            return meta['name'] + (f' ({meta["variant"]})' if meta['variant'] else '')
        if label == 'mod':
            it = src.get('item')
            if isinstance(it, dict) and it.get('line') is not None and it['line'] < len(meta['owners']):
                return meta['owners'][it['line']] or meta['name']
            return meta['name']
        if label == 'tree':
            p = src.get('passive')
            return f'node {p["node"]}' if isinstance(p, dict) else 'tree'
        if label == 'config':
            return meta['var']
        return ''

    def credited(self):
        """(label, subject, reason, build) for every reason a probe build adds, with the host's or
        Fireball's own reasons taken off by kind, stat, and subject: a support keeps a reason from its
        own gem (group 0, gem 1) and any reason its host alone does not have; a gem beside Fireball keeps
        the reasons of its own group (1) and any Fireball alone does not have."""
        main = {v['effect']: n for n, v in self.index['gem'].items() if v['kind'] == 'active'}
        host_keys = {}

        def own_keys(effect):
            if effect not in host_keys:
                n = main.get(effect)
                d = document(self.run('gem'), n) if n else None
                host_keys[effect] = {key(u) for u in reasons(d)}
            return host_keys[effect]

        for label, *_ in PROBES:
            for name, meta, d in self.docs(label):
                if d is None:
                    yield label, self.subject(label, meta, 'missing-document'), 'missing-document', name
                    continue
                base = set()
                group = None
                if label == 'support':
                    base, group = own_keys(meta['host']), 0
                elif label in ('gem-other', 'gem-other-nofull'):
                    base, group = own_keys('Fireball'), 1
                for u in reasons(d):
                    k = key(u)
                    g = source(u).get('gem')
                    if group is not None:
                        mine = isinstance(g, dict) and g.get('group') == group and (
                            label != 'support' or g.get('gem') == 1)
                        if not mine and k in base:
                            continue
                    yield label, self.subject(label, meta, u), u, name


# ---------------------------------------------------------------- texts and PoB's parse

NUMBER = re.compile(r'[+-]?\(?-?\d+(?:\.\d+)?(?:-\d+(?:\.\d+)?\))?%?')


def norm(text):
    """A line or description as a shape: no PoB tags, no markup, every number '#'."""
    t = re.sub(r'\{[^}]*\}', '', text)
    t = re.sub(r'\[[^\]|]*\|([^\]]*)\]', r'\1', t)
    t = re.sub(r'\[([^\]]*)\]', r'\1', t)
    t = NUMBER.sub('#', t)
    t = t.replace('+#', '#').replace('-#', '#').replace('#%', '#')
    return re.sub(r'\s+', ' ', t).strip().lower()


def plain(text):
    """A probe line as PoB's config tab reads it: no tags, a range at its top value."""
    t = re.sub(r'\{[^}]*\}', '', text)
    t = re.sub(r'\((-?[\d.]+)-(-?[\d.]+)\)', lambda m: m.group(2), t)
    return t.strip()


class Descriptions:
    """Every stat's description shapes, from the bundle."""

    def __init__(self, bundle):
        self.shapes = collections.defaultdict(set)
        for f in sorted(glob.glob(os.path.join(bundle, 'stat_descriptions', '*.json'))):
            for d in load(f)['descriptions']:
                for v in d['variants']:
                    text = re.sub(r'\{(\d+)(?::[^}]*)?\}', '#', v['text'])
                    s = norm(text.replace('\n', ' '))
                    for st in d['stats']:
                        self.shapes[st].add(s)

    def matches(self, stat, text):
        n = norm(text)
        return any(s and (s == n or s in n or n in s) for s in self.shapes.get(stat, ()))


class TreeText:
    """PoB's node lines for a tree version, split as PoB splits them (`PassiveTree.lua`, ProcessStats)."""

    def __init__(self, pob, tree):
        src = open(os.path.join(pob, 'TreeData', tree, 'tree.lua'), encoding='utf-8').read()
        self.lines = {}
        # A node block ends at the closing brace on its own indentation (tabs in 3_30, spaces before).
        for m in re.finditer(r'\n([ \t]+)\[(\d+)\]\s*=\s*\{(.*?)\n\1\}', src, re.S):
            body = m.group(3)
            if '["stats"]' not in body:
                continue
            out = []
            # The node's own stats, then each mastery effect's (all inside the block).
            for block in re.findall(r'\["stats"\]\s*=\s*\{(.*?)\}', body, re.S):
                # A Lua string may go on past a backslash at the end of a line (a new line in it).
                for r in re.findall(r'"((?:[^"\\]|\\.)*)"', block, re.S):
                    r = r.replace('\\\n', '\n').replace('\\n', '\n')
                    out.extend(x for x in r.split('\n') if x.strip())
            self.lines[int(m.group(2))] = out

    def candidates(self, node, start):
        """The texts PoB tries for line `start`: the line, then it joined with each later line."""
        ls = self.lines.get(node, [])
        return [' '.join(ls[start:end]) for end in range(start + 1, len(ls) + 1)]


def first_of_runs(indexes):
    """The first index of each run of consecutive indexes: a wrapped line's later parts are left out,
    since PoB reads them joined to the first."""
    s = sorted(set(indexes))
    return [x for k, x in enumerate(s) if k == 0 or s[k - 1] != x - 1]


def stat_texts(probes, descriptions, tree_text):
    """For every unmapped stat a probe reports: where it comes from and the PoB texts for it.
    Returns {stat: {'origins': Counter, 'texts': {text: [candidates]}, 'subjects': Counter, 'slots': Counter}}."""
    stats = {}
    for label, subject, u, name in probes.credited():
        if not isinstance(u, dict) or 'unmapped-stat' not in u:
            continue
        p = u['unmapped-stat']
        st = p['stat']
        e = stats.setdefault(st, {'origins': collections.Counter(), 'texts': {}, 'subjects': collections.Counter(),
                                  'slots': collections.Counter(), 'unmatched': 0})
        src = p.get('source', {})
        e['subjects'][subject] += 1
        if 'item' in src and isinstance(src['item'], dict):
            origin = {'unique': 'unique', 'mod': 'mod'}.get(label, 'item')
            meta = probes.index[label][name]
            e['slots'][meta.get('slot') or meta.get('class') or '?'] += 1
            # The reason names the modifier's first line; a modifier of several lines (a hybrid mod)
            # holds the stat on any of them, so the line whose description matches the stat is used.
            try:
                ls = probes.items(label, name)[str(src['item']['item'])]
                i = src['item']['line']
                near = [plain(x) for x in ls[i:i + 4]]
                hit = [j for j, x in enumerate(near) if descriptions.matches(st, x)] or [0]
                # PoB joins a line it cannot read with the next (`Item.lua`, ParseRaw); a matched line
                # right after another matched one is that line's second half.
                for j in first_of_runs(hit):
                    e['texts'].setdefault(near[j], [near[j]] + ([near[j] + ' ' + near[j + 1]]
                                                                if j + 1 < len(near) else []))
            except (KeyError, IndexError, TypeError):
                e['unmatched'] += 1
        elif 'passive' in src:
            origin = 'tree'
            node = src['passive']['node']
            ls = tree_text.lines.get(node, [])
            hit = [i for i, line in enumerate(ls) if descriptions.matches(st, line)]
            if not hit:  # a wrapped description: the lines it spans, joined
                hit = [i for i in range(len(ls)) for c in tree_text.candidates(node, i) if descriptions.matches(st, c)][:1]
            if not hit:
                e['unmatched'] += 1
                hit = list(range(len(ls)))
            for i in first_of_runs(hit):
                e['texts'].setdefault(ls[i], tree_text.candidates(node, i))
        elif 'gem' in src:
            origin = 'support' if label == 'support' else 'gem'
        else:
            origin = 'other'
        e['origins'][origin] += 1
    return stats


def cmd_texts(a):
    probes = Probes(a.out)
    stats = stat_texts(probes, Descriptions(a.bundle), TreeText(a.pob, a.tree))
    lines = sorted({c for e in stats.values() for cs in e['texts'].values() for c in cs if c and '\n' not in c})
    write(os.path.join(a.out, 'pob-lines.txt'), '\n'.join(lines) + '\n')
    print(len(stats), 'unmapped stats;', len(lines), 'lines for PoB to parse')


# ---------------------------------------------------------------- classes

NO_SLICE = set('''LootRarity LootQuantity LootQuantityNormalEnemies LootRarityMagicEnemies LightRadius EnemyStunDuration
EnemyStunThreshold DoubleEnemyStunDurationChance StunImmune AvoidStun StunThreshold StunDuration StunRecovery
AvoidInterruptStun EnemyKnockbackDistance EnemyKnockbackChance AvoidFreeze AvoidShock AvoidIgnite AvoidChill AvoidSap
AvoidBrittle AvoidScorch AvoidElementalAilments ShockImmune FreezeImmune IgniteImmune ChillImmune ElementalAilmentImmune
CurseImmune SelfChillEffect SelfShockEffect SelfFreezeEffect SelfBleedDuration SelfPoisonDuration
SelfElementalAilmentDuration SelfShockDuration SelfFreezeDuration SelfIgniteDuration SelfChillDuration SelfAilmentDuration
SelfScorchEffect SelfBrittleEffect SelfSapEffect SelfBleedEffect SelfIgniteEffect SelfPoisonEffect
ElementalReflectedDamageTaken PhysicalReflectedDamageTaken ReflectedDamageTaken StrRequirement DexRequirement
IntRequirement BrandAttachmentRange FlaskChargesGained FlaskChargesUsed FlaskChanceNotConsumeCharges
LifeFlaskChargesGenerated CanGainBrineCharges BrineChargeGainChance MeleeWeaponRangeMetre UnarmedRangeMetre
WeaponRangeMetre TrapDuration MineDuration'''.split())
SYSTEM = set('''ExtraSkill ExtraSupport ExtraSkillMod ExtraAura MinionModifier GemProperty JewelFunc JewelData Keystone
SocketProperty LocalEffect WeaponData ArmourData SkillData LinkedSupport GroupProperty ExtraCurse ExtraMinionSkill
ExplodeMod CanExplode EnableSkill DisableSkill ExtraLinkEffect GrantReservedManaAsAura FlasksApplyToMinion CanNotUseItem
EnemyModifier ExtraAuraEffect'''.split())
NEW_TAGS = {'PerStat', 'StatThreshold', 'PercentStat', 'ItemCondition', 'SocketedIn', 'SlotNumber', 'InSlot',
            'SlotName', 'DistanceRamp', 'MultiplierThreshold'}
CLASSES = {
    'W1 no-slice': 'PoB parses it; its modifiers reach no slice field: a NoEffect row, checked against PoB',
    'W2 row': 'PoB parses it with tags the engine knows: a mapping row and a fixture',
    'W3 row+state': 'as W2, with a condition, multiplier, or per-stat tag the engine lacks: the state, then the row',
    'W4 system': "PoB's modifier is a system: that system's port",
    'W5 skill-data': "a gem's own stat: the skill's port",
    'W6 pob-none': 'PoB does not parse the line: a game check (not in 1.0)',
    'W7 pob-partial': 'PoB parses part of the line: the part as W2 to W4, the rest a game check',
    'W8 no-text': 'no PoB text found for it: looked at by hand',
    'W9 pob-empty': 'PoB parses the line to nothing on purpose: a NoEffect row with that evidence',
}


def parse_status(entries):
    """PoB's reading of a line from its candidates: full, partial, empty (parsed to no modifier), or none."""
    best = None
    rank = {'full': 4, 'empty': 3, 'partial': 2, 'none': 1}
    for e in entries:
        if e is None:
            continue
        mods = e['mods'] or []
        if isinstance(mods, dict):
            mods = list(mods.values())
        if mods and not e['extra']:
            s = 'full'
        elif mods:
            s = 'partial'
        elif e['mods'] is not False and not e['extra']:
            s = 'empty'
        else:
            s = 'none'
        if best is None or rank[s] > rank[best[0]]:
            best = (s, mods)
    return best


def classify(stat, e, parse, literals, feeds=None):
    """The stat's work class. `feeds` (F14a) maps a PoB modifier to the outputs PoB shows it in: a
    modifier outside the slice that feeds an output 1.0 adds is a row, not a NoEffect row."""
    feeds = feeds or {}
    origin = e['origins'].most_common(1)[0][0] if e['origins'] else 'other'
    names, vars_, tagtypes, statuses = set(), set(), set(), []
    for text, cands in sorted(e['texts'].items()):
        b = parse_status([parse.get(c) for c in cands])
        if b is None:
            continue
        statuses.append(b[0])
        for m in b[1]:
            names.add(m['name'].split(':')[0])
            tags = m['tags'] if isinstance(m['tags'], list) else list((m['tags'] or {}).values())
            for tg in tags:
                if not isinstance(tg, dict):
                    continue
                tt = tg.get('type')
                tagtypes.add(tt)
                v = tg.get('var') or tg.get('stat')
                if tt in ('Condition', 'ActorCondition', 'Multiplier', 'MultiplierThreshold') and isinstance(v, str):
                    vars_.add(v)
    unknown = sorted(v for v in vars_ if v not in literals)
    if origin in ('gem', 'support'):
        status, w = 'skill', 'W5 skill-data'
    elif not statuses:
        status, w = 'no-text', 'W8 no-text'
    else:
        status = ('full' if 'full' in statuses and set(statuses) <= {'full', 'empty'} else
                  'partial' if 'full' in statuses or 'partial' in statuses else
                  'empty' if 'empty' in statuses else 'none')
        if status == 'none':
            w = 'W6 pob-none'
        elif status == 'empty':
            w = 'W9 pob-empty'
        elif status == 'partial':
            w = 'W7 pob-partial'
        elif names and names <= NO_SLICE and not any(n in feeds for n in names):
            w = 'W1 no-slice'
        elif names & SYSTEM:
            w = 'W4 system'
        elif unknown or tagtypes & NEW_TAGS:
            w = 'W3 row+state'
        else:
            w = 'W2 row'
    return {'class': w, 'origin': origin, 'status': status, 'mods': sorted(names),
            'tags': sorted(t for t in tagtypes if t), 'unknown': unknown,
            'feeds': sorted({o for n in names for o in feeds.get(n, ())})}


# ---------------------------------------------------------------- owners and the allowlist

def owner(label, k, stat_class):
    kind = k.split(' | ')[0]
    if kind == 'unmapped-stat':
        return {'W1': 'F2', 'W2': 'F4', 'W3': 'F5', 'W4': 'F9', 'W5': 'F6' if label == 'support' else 'F7',
                'W6': 'F13', 'W7': 'F13', 'W8': 'F0', 'W9': 'F2'}.get((stat_class or 'W8')[:2], 'F0')
    if kind == 'unmodelled-gem':
        return {'gem': 'F8', 'support': 'F6'}.get(label, 'F1')
    if kind == 'unmodelled-skill':
        return 'F6' if label == 'support' else 'F7'
    if kind == 'unmodelled-config':  # C1 (PoB only sets a condition) goes with F3's states
        return 'F3' if (stat_class or '').startswith('C1') else 'F10'
    if kind in ('unmodelled-condition',):
        return 'F3'
    if kind in ('unmodelled-passive', 'tree-version'):
        return 'F12'
    if kind in ('unresolved-line', 'scaled-line', 'excluded-line', 'unread-line', 'custom-note', 'unhandled-kind',
                'unsettled-value', 'unmodelled-item', 'missing-data'):
        return 'F11'
    return 'F0'


def entries(probes, classes, config_classes):
    """The allowlist's entries: one per probe, subject, and reason, with its class and owner."""
    out = {}
    for label, subject, u, name in probes.credited():
        if label == 'gem-other':  # the beside-Fireball probe counts without the full DPS pass
            continue
        k = key(u)
        if k.startswith('custom-note'):  # a note, not a gap
            continue
        st = u['unmapped-stat']['stat'] if isinstance(u, dict) and 'unmapped-stat' in u else None
        c = classes.get(st, {}).get('class') if st else None
        if isinstance(u, dict) and 'unmodelled-config' in u:
            c = config_classes.get(u['unmodelled-config'].get('input'))
        ek = f'{label}\t{subject}\t{k}'
        own = owner(label, k, c)
        if own == 'F13':  # a line PoB does not calculate: its game check (game-checks.tsv)
            own = f'GC:{st}'
        out[ek] = {'probe': label, 'subject': subject, 'reason': k, 'class': c, 'owner': own}
    # Mods with no base the probe can place them on (grafts have no slot): F11's slots.
    for m in load(os.path.join(probes.out, 'probe', 'mods', 'unplaced.json')):
        out[f'mod\t{m}\tunplaced | no slot'] = {'probe': 'mod', 'subject': m, 'reason': 'unplaced | no slot',
                                                'class': None, 'owner': 'F11'}
    return out


# ---------------------------------------------------------------- PoB's outputs (F14a)

# Q3's order (maintainer 2026-11-28, with Q11 of 2026-12-01: loot and the hand splits in, PvP out):
# the sidebar, then these Calcs sections in this order, then every other section in PoB's order.
SECTION_ORDER = ['MiscDefences', 'DamageAvoidance', 'EleAilments', 'Ignite', 'Poison', 'Bleed', 'Impale', 'Decay',
                 'DamageTaken', 'SkillTypeStats', 'Warcries', 'Pacts']
SIDE_STAT = re.compile(r'\{ stat = "([^"]+)", label = "([^"]*)"(.*)')


def pob_outputs(pob, slice_path):
    """PoB's outputs in Q3's order: the sidebar's player and minion stats (`BuildDisplayStats.lua`), then
    the Calcs sections (`CalcSections.lua`), each output with the modifiers PoB's rows name for it and
    the slice field it maps to. Returns (rows, feeds): feeds maps a PoB modifier name to the outputs
    whose rows name it."""
    fields = load(slice_path)['fields']
    by_key = {f['pob_key']: f['id'] for f in fields}
    rows, seen = [], set()

    def add(group, section, out, label, kind, mods):
        k = (group, section, out, kind)
        if k in seen:
            return
        seen.add(k)
        pvp = 'Pvp' in out or 'PvP' in label
        key_ = out if kind in ('output', 'minion') else f'{kind}.{out}'
        field = by_key.get(key_) or (by_key.get(f'Minion.{out}') if kind == 'minion' else None) or ''
        state = 'out: PvP' if pvp else 'in the slice' if field else 'to add'
        rows.append([group, section, out, kind, label, field, state, ','.join(sorted(mods))])

    src = open(os.path.join(pob, 'Modules/BuildDisplayStats.lua'), encoding='utf-8').read()
    for name, group in (('displayStats', 'sidebar'), ('minionDisplayStats', 'sidebar minion')):
        body = re.search(r'\nlocal ' + name + r' = \{(.*?)\n\}', src, re.S).group(1)
        for line in body.split('\n'):
            m = SIDE_STAT.search(line)
            if m:
                add(group, '', m.group(1), m.group(2), 'minion' if 'minion' in group else 'output', ())
    src = open(os.path.join(pob, 'Modules/CalcSections.lua'), encoding='utf-8').read()
    sections, current, label = collections.OrderedDict(), None, ''
    for line in src.split('\n'):
        h = re.match(r'\{ \d, "(\w+)", \d', line)
        if h:
            current = h.group(1)
            sections.setdefault(current, [])
        if current is None:
            continue
        lab = re.search(r'label = "([^"]*)"', line)
        label = lab.group(1) if lab else label
        mods = set()
        for mm in re.finditer(r'modName = (\{[^}]*\}|"[^"]*")', line):
            mods.update(re.findall(r'"([^"]+)"', mm.group(1)))
        for kind, out in re.findall(r'\b(output|mainhand|offhand|minion):(\w+)', line):
            sections[current].append((out, kind, label, mods))
        # A row that prints a modifier's sum ("{0:mod:1}", item quantity and rarity) has no output name:
        # it is named after its first modifier.
        if re.search(r'\{\d+:mod:\d', line) and mods:
            first = re.search(r'modName = (?:\{\s*)?"([^"]+)"', line).group(1)
            sections[current].append((first, 'mod', label, mods))
    order = SECTION_ORDER + [s for s in sections if s not in SECTION_ORDER]
    feeds = collections.defaultdict(set)
    for s in order:
        for out, kind, label, mods in sections.get(s, []):
            add('calcs', s, out, label, kind, mods)
            if 'Pvp' not in out:
                for m in mods:
                    feeds[m].add(f'{s}:{out}')
    return rows, feeds


# ---------------------------------------------------------------- the tables

def real_counts(run, hashed):
    """How many real builds report each stat and reason kind; names only for public builds."""
    stats, kinds = collections.Counter(), collections.Counter()
    if not run:
        return stats, kinds
    for f in sorted(glob.glob(os.path.join(run, 'documents', '*.json'))):
        d = load(f)
        seen_s, seen_k = set(), set()
        for u in reasons(d):
            k = key(u)
            seen_k.add(k)
            if isinstance(u, dict) and 'unmapped-stat' in u:
                seen_s.add(u['unmapped-stat']['stat'])
        stats.update(seen_s)
        kinds.update(seen_k)
    return stats, kinds


def manifest(a):
    def sha(path):
        h = hashlib.sha256()
        with open(path, 'rb') as f:
            h.update(f.read())
        return h.hexdigest()
    b = load(os.path.join(a.bundle, 'bundle.json'))
    pins = load('tools/oracle/manifest.json')
    commit = os.popen('git rev-parse HEAD').read().strip()
    return {'bundle': {'sha256': sha(os.path.join(a.bundle, 'bundle.json')), 'data_schema': b.get('data_schema'),
                       'steam_build': b.get('source', {}).get('steam_build')},
            'pob': pins['pob'].get('tag'), 'tree': a.tree, 'commit': commit}


def cmd_tables(a):
    probes = Probes(a.out)
    stats = stat_texts(probes, Descriptions(a.bundle), TreeText(a.pob, a.tree))
    parse_path = os.path.join(a.out, 'pob-parse.json')
    parse = {e['line']: e for e in load(parse_path)} if os.path.exists(parse_path) else {}
    src = ''.join(open(f, encoding='utf-8').read() for f in sorted(glob.glob('crates/loom-calc/src/**/*.rs', recursive=True)))
    literals = set(re.findall(r'"([A-Za-z][A-Za-z0-9]*)"', src))
    outputs, feeds = pob_outputs(a.pob, 'docs/phase-3/slice-fields.json')
    write_tsv(os.path.join(a.tables, 'outputs.tsv'), ['group', 'section', 'output', 'kind', 'label', 'slice field',
                                                      'state', 'PoB modifiers'], outputs)
    classes = {st: classify(st, e, parse, literals, feeds) for st, e in stats.items()}
    pub_s, pub_k = real_counts(a.public, False)
    cor_s, cor_k = real_counts(a.corpus, True)
    t = a.tables

    # stats.tsv: one row per stat and origin slot
    rows = []
    for st in sorted(stats):
        e, c = stats[st], classes[st]
        slots = ','.join(f'{s}:{n}' for s, n in sorted(e['slots'].items()))
        texts = ' | '.join(sorted(e['texts'])[:2])[:220]
        subj = ','.join(s for s, _ in sorted(e['subjects'].items(), key=lambda x: (-x[1], x[0]))[:4])[:160]
        rows.append([c['class'], c['origin'], st, slots, pub_s.get(st, 0), cor_s.get(st, 0), texts, c['status'],
                     ','.join(c['mods']), ','.join(c['tags']), ','.join(c['unknown']), subj,
                     ','.join(c['feeds'])[:200]])
    rows.sort()
    write_tsv(os.path.join(t, 'stats.tsv'), ['class', 'origin', 'stat', 'slots', 'public builds', 'corpus builds',
                                             'sample text', 'PoB parse', 'PoB mods', 'PoB tags',
                                             'vars the engine lacks', 'subjects', 'feeds PoB outputs'], rows)

    # game-checks.tsv (F13): the lines PoB does not calculate, as the maintainer's in-game check list.
    # One row per stat and subject (the unique, mod, or node to look at), lines real builds use first.
    # The follow-up ID is `GC:<stat>`; the allowlist's W6 and W7 entries name it.
    rows = []
    for st in sorted(stats):
        c = classes[st]
        if c['class'][:2] not in ('W6', 'W7'):
            continue
        e = stats[st]
        what = 'the unparsed part' if c['class'].startswith('W7') else 'the whole line'
        for subj in sorted(e['subjects']):
            rows.append([pub_s.get(st, 0) + cor_s.get(st, 0), f'GC:{st}', c['class'], c['origin'], subj, what,
                         ' | '.join(sorted(e['texts'])[:2])[:240], pub_s.get(st, 0), cor_s.get(st, 0)])
    rows.sort(key=lambda r: (-r[0], r[3], r[4], r[1]))
    write_tsv(os.path.join(t, 'game-checks.tsv'), ['follow-up', 'class', 'origin', 'subject', 'to check',
                                                   'PoB text', 'public builds', 'corpus builds'],
              [r[1:] for r in rows])

    # gems.tsv: what each gem needs
    by_gem = collections.defaultdict(lambda: collections.defaultdict(set))
    for label, subject, u, name in probes.credited():
        if label in ('gem', 'gem-other-nofull', 'support'):
            by_gem[subject][label].add(key(u))
    rows = []
    for name, meta in sorted(probes.index['gem'].items(), key=lambda kv: kv[1]['effect'] or ''):
        e = meta['effect']
        r = by_gem.get(e, {})
        need = []
        if meta['kind'] == 'active':
            if any(k.startswith('unmodelled-gem') for k in r.get('gem-other-nofull', ())):
                need.append('G1 non-main kind')
            m = r.get('gem', set())
            if any(k.startswith('unmodelled-gem') for k in m):
                need.append('G2 main path')
            if any('pob-skill-data' in k for k in m):
                need.append('G3 skill data')
            own = sorted(k.split(' | ')[1] for k in m if k.startswith('unmapped-stat'))
            if own:
                need.append(f'G4 own stats ({len(own)})')
            need += sorted('G5 ' + k.split(' | ', 1)[1] for k in m
                           if k.startswith(('unmodelled-skill', 'unmodelled-condition', 'unmodelled-item'))
                           and 'pob-skill-data' not in k)
            doc = document(probes.run('gem'), name)
            f = {x['field']: x['state'] for x in doc['result']['fields']} if doc else {}
            rows.append([meta['gem'], e, 'active', meta.get('weapon') or '', ' ; '.join(need) or 'none',
                         f.get('average-damage', ''), f.get('hit-dps', ''), f.get('dot-dps', ''),
                         ','.join(own)[:300]])
        else:
            s = r.get('support', set())
            if any(k.startswith('unmodelled-gem') for k in s):
                need.append('S1 not modelled')
            own = sorted(k.split(' | ')[1] for k in s if k.startswith('unmapped-stat'))
            if own:
                need.append(f'S2 own stats ({len(own)})')
            need += sorted('S3 ' + k.split(' | ', 1)[1] for k in s if k.startswith('unmodelled-skill'))
            rows.append([meta['gem'], e, 'support', meta.get('host', ''), ' ; '.join(need) or 'none', '', '', '',
                         ','.join(own)[:300]])
    write_tsv(os.path.join(t, 'gems.tsv'), ['gem', 'effect', 'kind', 'weapon or host', 'needs', 'average-damage',
                                            'hit-dps', 'dot-dps', 'unmapped own stats'], rows)

    # config.tsv: what PoB's apply does for each option the engine does not model
    config_classes = {}
    copts = open(os.path.join(a.pob, 'Modules/ConfigOptions.lua'), encoding='utf-8').read()
    bodies = {m.group(1): m.group(2) for m in re.finditer(r'\n\t\{ var = "([^"]+)"(.*?)(?=\n\t\{ )', copts, re.S)}
    uses = collections.defaultdict(set)
    for f in sorted(glob.glob(os.path.join(a.pob, 'Modules/*.lua'))):
        if f.endswith('ConfigOptions.lua'):
            continue
        s = open(f, encoding='utf-8').read()
        for v in re.findall(r'configInput\.(\w+)|input\.(\w+)|configInput\["(\w+)"\]', s):
            for x in v:
                if x:
                    uses[x].add(os.path.basename(f))
    rows = []
    for name, meta, d in probes.docs('config'):
        if not any(isinstance(u, dict) and 'unmodelled-config' in u for u in reasons(d)):
            continue
        body = bodies.get(meta['var'], '')
        mods = sorted(set(re.findall(r'NewMod\("([^"]+)"', body)))
        other = [m for m in mods if not m.startswith(('Condition:', 'Multiplier:'))]
        c = 'C1 condition-only' if mods and not other else 'C2 effect' if mods else 'C3 mode'
        config_classes[meta['var']] = c
        rows.append([c, meta['var'], meta['type'], meta.get('section') or '', (meta.get('label') or '')[:80],
                     ','.join(mods)[:200] + (' (enemy)' if 'enemyModList:NewMod' in body else ''),
                     ','.join(sorted(uses.get(meta['var'], ())))])
    rows.sort()
    write_tsv(os.path.join(t, 'config.tsv'), ['class', 'input', 'type', 'section', 'label', 'PoB apply mods',
                                              'PoB modules reading it'], rows)

    # other.tsv: every other reason kind by probe, with real-build counts
    skip = ('unmapped-stat', 'unmodelled-gem', 'unmodelled-skill', 'unmodelled-config')
    summ = collections.defaultdict(collections.Counter)
    for label, subject, u, name in probes.credited():
        k = key(u)
        if not k.startswith(skip):
            summ[k][label] += 1
    labels = [p[0] for p in PROBES if p[0] not in ('gem-other',)]
    rows = []
    for k in sorted(set(summ) | {k for k in pub_k if not k.startswith(skip)}):
        rows.append([k[:160]] + [summ[k].get(lab, 0) for lab in labels] + [pub_k.get(k, 0), cor_k.get(k, 0)])
    write_tsv(os.path.join(t, 'other.tsv'), ['reason'] + labels + ['public builds', 'corpus builds'], rows)

    # summary.json: the counts the plan quotes, and the manifest
    cls = collections.Counter(c['class'] for c in classes.values())
    origin = collections.Counter(c['origin'] for c in classes.values())
    gems = collections.Counter()
    for r in load_tsv(os.path.join(t, 'gems.tsv')):
        gems[(r['kind'], 'none' if r['needs'] == 'none' else 'needs')] += 1
        for n in r['needs'].split(' ; '):
            if n != 'none':
                gems[(r['kind'], n.split(' (')[0][:2])] += 1
    corpus_only = sum(1 for s in cor_s if s not in stats and s not in pub_s)
    summary = {
        'manifest': manifest(a),
        'stats': {'total': len(stats), 'by_class': dict(sorted(cls.items())), 'by_origin': dict(sorted(origin.items())),
                  'seen_in_public': sum(1 for s in stats if pub_s.get(s)),
                  'seen_in_corpus': sum(1 for s in stats if cor_s.get(s)),
                  'corpus_only_not_in_probes': corpus_only},
        'gems': {f'{k}:{n}': v for (k, n), v in sorted(gems.items())},
        'config': dict(sorted(collections.Counter(r[0] for r in rows_of(os.path.join(t, 'config.tsv'))).items())),
        'builds': {lab: len(list(probes.docs(lab))) for lab in labels},
        'outputs': {f'{g}: {s}': n for (g, s), n in sorted(collections.Counter(
            (r[0], r[6]) for r in outputs).items())},
        'outputs_to_add_distinct': len({(r[2], r[3]) for r in outputs if r[6] == 'to add'}),
        'unplaced_mods': len(load(os.path.join(a.out, 'probe', 'mods', 'unplaced.json'))),
    }
    dump(summary, os.path.join(t, 'summary.json'))
    dump(entries(probes, classes, config_classes), os.path.join(a.out, 'entries.json'))
    print(json.dumps(summary, indent=1, sort_keys=True))


def load_tsv(path):
    with open(path, encoding='utf-8') as f:
        head = f.readline().rstrip('\n').split('\t')
        return [dict(zip(head, line.rstrip('\n').split('\t'))) for line in f]


def rows_of(path):
    with open(path, encoding='utf-8') as f:
        f.readline()
        return [line.rstrip('\n').split('\t') for line in f]


ALLOWED_HEAD = ['probe', 'subject', 'reason', 'class', 'owner', 'approved']


def read_allowed(path):
    """The allowlist (gate 1): one sorted line per probe, subject, and reason, with its class, owning
    plan step, and the maintainer's approval (who and when) for any line added after the first freeze."""
    return {f'{r["probe"]}\t{r["subject"]}\t{r["reason"]}': r for r in load_tsv(path)}


def cmd_check(a):
    """Gate 1: every probe reason is on the allowlist; the allowlist only shrinks."""
    now = load(os.path.join(a.out, 'entries.json'))
    if a.freeze:
        old = read_allowed(a.allowed) if os.path.exists(a.allowed) else {}
        rows = [[e['probe'], e['subject'], e['reason'], e['class'] or '', e['owner'],
                 old.get(k, {}).get('approved', '')] for k, e in sorted(now.items())]
        write_tsv(a.allowed, ALLOWED_HEAD, rows)
        print('frozen', len(now), 'entries')
        return 0
    allowed = read_allowed(a.allowed)
    new = sorted(set(now) - set(allowed))
    gone = sorted(set(allowed) - set(now))
    unapproved = []
    if a.base and os.path.exists(a.base):
        base = read_allowed(a.base)
        unapproved = sorted(k for k in set(allowed) - set(base) if not allowed[k].get('approved'))
    for k in new[:50]:
        print('NEW (not on the allowlist):', k.replace('\t', ' | '))
    for k in unapproved[:50]:
        print('ADDED without approval:', k.replace('\t', ' | '))
    print(f'{len(now)} reasons; {len(new)} new; {len(gone)} gone (shrink the list with --freeze); '
          f'{len(unapproved)} added without approval')
    owners = collections.Counter('game checks' if e['owner'].startswith('GC:') else e['owner'] for e in now.values())
    print('by owner:', dict(sorted(owners.items())))
    return 1 if new or unapproved else 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('command', choices=['gen', 'texts', 'tables', 'check'])
    ap.add_argument('out')
    ap.add_argument('--pob', default='local/oracle/pob/src')
    ap.add_argument('--bundle')
    ap.add_argument('--tree', default='3_30')
    ap.add_argument('--public')
    ap.add_argument('--corpus')
    ap.add_argument('--tables', default='tools/coverage/tables')
    ap.add_argument('--allowed', default='tools/coverage/allowed.tsv')
    ap.add_argument('--base', help='the allowlist on dev, for the approval check')
    ap.add_argument('--freeze', action='store_true')
    a = ap.parse_args()
    return {'gen': cmd_gen, 'texts': cmd_texts, 'tables': cmd_tables, 'check': cmd_check}[a.command](a) or 0


if __name__ == '__main__':
    sys.exit(main())
