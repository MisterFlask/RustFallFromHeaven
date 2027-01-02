#!/usr/bin/env python3
"""The ATK - DEF sheets (docs/SUBTRACTIVE_COMBAT.md): derives every land unit's `battle_stats`,
HP and action counts, and the careers' growth, from the ratio-combat data.

    subtractive_stats.py SRC_DATA DST_DATA [--table]

SRC_DATA is a data directory from before the change (it is only read); DST_DATA/json/units.jsonc
and promotions.jsonc are rewritten. The knobs are the tables below.
"""
import json
import math
import re
import sys

# A unit's rating against its tier's standard fighter decides its attack and HP; its defence is
# only what it is (armour, size, robes), never how advanced it is.
TIER = {1: 25, 2: 40, 3: 60, 4: 100}
BASE_DEF, BASE_MDEF, EVEN = 10, 8, 20

# Defence by unit (the first pattern that matches), else by unit combat.
DEF = [
    (r'PHALANX|WAR_TORTOISE|MAROS|NULLSTONE', 20), (r'TAR_DEMON|IRON_GOLEM|BONE_GOLEM|MITHRIL', 18),
    (r'IMMORTAL|STONESKIN|VERDANDI|OGRE_WARCHIEF|SKULD|VAMPIRE_LORD|BASIUM|HYBOREM|PALADIN|REPENTANT', 16),
    (r'CHAMPION|BATTLEMASTER|DRAGON_SLAYER|BOARDING|MIMIC|^OGRE$|^VAMPIRE$|STYGIAN|GARGOYLE|RADIANT_GUARD|PALACE_GUARD|MINOTAUR|CLOCKWORK|EARTH_ELEM|TREANT', 14),
    (r'ABASHI|^ACHERON|DRIFA|EURABATRES', 16),
    (r'CHARIOT|CENTAUR_CHARGER|KNIGHT|BISON|HORNGUARD|ROYAL|WOOD_GOLEM|CRUSADER|PARAMANDER', 12),
    (r'BERSERKER|BRUJAH|URD|LUNATIC|^BALOR|GOBLIN|SKELETON|SATYR', 5),
    (r'^MONK$|WARRIOR|BEASTMAN|BLOODPET|FREAK|MILITIA|TOWN_GUARD|PALISADE_GUARD|WALL_GUARD', 8), (r'CROSSBOW|ARQUEBUS', 8),
    (r'ASSASSIN|ALAZKAN|ANGEL_OF_DEATH|CHANTER|GHOST|TASKMASTER|RATHUS|SHADOW$|COURTESAN', 4),
]
DEF_CLASS = {'ADEPT': 2, 'DISCIPLE': 4, 'RECON': 8, 'ARCHER': 6, 'SIEGE': 2, 'MOUNTED': 8, 'ANIMAL': 8, 'BEAST': 12, 'MELEE': 10, 'NAVAL': 10}

# Archers are as tough as the line in front of them, so that two lines of archers do not shoot each
# other down at once; a city's guards keep their own.
ARCHER_HP = {1: 55, 2: 60, 3: 72, 4: 90}
ARCHER_BLOW = .75  # what they pay for it, of a blow on an even enemy (not one-shot archers)

# One big blow, or many small ones; the rest keep their two.
HEAVY = r'CATAPULT|TREBUCHET|CANNON|CHARIOT|CENTAUR_CHARGER|KNIGHT$|BISON|HORNGUARD|LANCER|WAR_TORTOISE|WAR_ELEPHANT|^ELEPHANT|GOLEM|OGRE|GIANT$|ARQUEBUS|CROSSBOW|TREANT|MINOTAUR|WILBOMAN|BARNAXUS|ABASHI|^ACHERON|DRIFA|EURABATRES|EARTH_ELEM'
FLURRY = r'SLINGER|WOLF|GOBLIN$|GOBLIN_BRAWLER|GOBLIN_SCORPION|HORSE_ARCHER|CAMEL|CENTAUR_ARCHER|FYRDWELL|NYXKIN|FLURRY|BERSERKER|BRUJAH|URD|LUNATIC|^MONK|SATYR|LION_PRIDE|BABY_SPIDER|SKELETON'

# The damage of each blow to an even enemy, against a two-blow unit's (tier 1 to 3, tier 4): one big
# blow lands before the enemy answers and at full force from any row, so it is less than twice.
PER_HIT = {1: (1.5, 1.25), 2: (1, 1), 3: (.7, .8)}

# Careers by rule: (ATK points a level, HP % a level, DEF once, MDEF once). MAG is for spheres.
CAREER = {
    'JUGGERNAUT': (1, 20, 0, 0), 'BULWARK': (1, 15, 5, 0), 'DUELIST': (1.5, 15, 0, 0), 'MAULER': (2, 14, 0, 0),
    'HARPOONIST': (1.5, 12, 0, 0), 'ABDUCTOR': (1.5, 14, 0, 0), 'WITCH_HUNTER': (1.5, 15, 0, 6), 'PIKEMAN': (1.5, 15, 2, 0),
    'BERSERKER': (2.5, 18, -3, 0), 'MARKSMAN': (2.5, 10, 0, 0), 'SKIRMISHER': (1.5, 16, 0, 0), 'BREACHER': (1.5, 13, 0, 0),
    'REAPER': (2, 11, 0, 0), 'FUSILLADE': (1.5, 12, 0, 0), 'PHYSICIAN': (1, 18, 0, 4), 'OWN': (1.5, 15, 0, 0), 'SPHERE': (1, 12, 0, 0),
}
MAG = {'FIRE': 2.5}


def load(path):
    """JSON with comments and trailing commas."""
    s, out, i, quoted = open(path).read(), [], 0, False
    while i < len(s):
        c = s[i]
        if quoted:
            out.append(c)
            if c == '\\':
                i += 1
                out.append(s[i])
            quoted = c != '"'
        elif c == '"':
            quoted = True
            out.append(c)
        elif s[i:i + 2] == '//':
            while i < len(s) and s[i] != '\n':
                i += 1
            continue
        else:
            out.append(c)
        i += 1
    return json.loads(re.sub(r',(\s*[\]}])', r'\1', ''.join(out)))


def rows_of(table):
    return next(v for v in table.values() if isinstance(v, list)) if isinstance(table, dict) else table


def sheet(u):
    s, name = u['stats'], u['type'][5:]
    rank = TIER.get(u.get('tier') or 0) or min(TIER.values(), key=lambda t: abs(t - s['attack']))
    extra = (u.get('tier') or 0) >= 4  # the extra action of a tier 4 unit
    grow = math.sqrt(rank / 40)
    cls = u.get('unit_combat', 'UNITCOMBAT_MELEE')[11:]
    d = next((v for p, v in DEF if re.search(p, name)), None)
    if d is None:
        d = DEF_CLASS.get(cls, 10)
        if cls == 'DISCIPLE' and not any(r['action'] == 'HEAL' for r in u['engage_rows']):
            d = 10
    counts = [r.get('count', 0) for r in u['engage_rows']]
    best, style = max(counts), 2
    if best == 2:
        style = 1 if re.search(HEAVY, name) else 3 if re.search(FLURRY, name) else 2
    per_hit = PER_HIT[style][extra]
    atk = BASE_DEF + 40 * s['attack'] / (s['attack'] + rank) * grow * per_hit
    dealt = max(40 * rank / (rank + s['defense']) - u.get('armor', 0), 4)
    hp = s['hp'] * max(BASE_DEF + EVEN * grow - d, 5) / dealt
    if cls == 'ARCHER' and not u.get('city_guard'):
        hp_new = max(hp, ARCHER_HP[u['tier']])
        if style > 1:
            atk = BASE_DEF + (atk - BASE_DEF) * ARCHER_BLOW
    else:
        hp_new = hp
    mag = BASE_MDEF + 40 * s['magic'] / (s['magic'] + rank * .75) * grow if s['magic'] else 0
    caster = .825 * rank
    spell = 40 * caster / (caster + s['magic_defense']) / s['hp'] * hp
    mdef = BASE_MDEF + 40 * .825 / (.825 + .75) * grow - spell
    new = {1: {2: 1}, 3: {2: 3}, 2: {}}[style]
    return dict(hp=round(hp_new), attack=round(atk), defense=d, magic=round(mag), magic_defense=min(30, max(0, round(mdef))),
                attack_growth={1: 150, 2: 100, 3: 70}[style]), new, style


def units(src, dst, table):
    info = {u['type']: u for u in rows_of(load(src))}
    out, name = [], None
    for line in open(src, newline=''):
        m = re.match(r'\s*"type": "(UNIT_\w+)"', line)
        if m:
            name = m.group(1)
        u = info.get(name)
        if u and u.get('stats') and u.get('engage_rows') and (u['stats']['attack'] or u['stats']['defense']):
            new, counts, style = sheet(u)
            if re.match(r'\s*"stats": ', line):
                eol = re.search(r'\r?\n$', line).group()
                line = re.sub(r'"hp": \d+', f'"hp": {new["hp"]}', line)
                line += '    "battle_stats": ' + json.dumps({k: new[k] for k in ('attack', 'defense', 'magic', 'magic_defense', 'attack_growth')}) + ',' + eol
                if table:
                    print(f'{name[5:]:28} T{u.get("tier") or 0} hits {style}  ' + ' '.join(f'{k} {v:3}' for k, v in new.items()))
            elif re.match(r'\s*"engage_rows": ', line):
                line = re.sub(r'"count": (\d+)', lambda m: f'"count": {counts.get(int(m.group(1)), int(m.group(1)))}', line)
            elif re.match(r'\s*"armor": ', line):
                continue  # armour is part of the defence now
        out.append(line)
    open(dst, 'w', newline='').write(''.join(out))


def promotions(src, dst):
    text = open(src, newline='').read()

    def career(m):
        line = m.group(0)
        if '"growth"' not in line:
            return line
        rule = re.search(r'"training": "(\w+)"', line).group(1)
        name = re.search(r'PROMOTION_(\w+)', line).group(1)
        sphere = name.startswith('PRIMARY_')
        atk, hp, d, md = CAREER['SPHERE' if sphere else rule if rule in CAREER else 'OWN']
        g = json.loads(re.search(r'"growth": (\{.*?\}\})', line).group(1))
        g['hp'] = {'percent': hp + (8 if name in ('PRIMARY_BODY', 'PRIMARY_NATURE') else 0)}
        g['attack'] = {'percent': round(atk * 10)}
        g['magic'] = {'percent': round(10 * (MAG.get(name[8:], 2) if sphere else 1))}
        g.pop('defense', None)
        g.pop('magic_defense', None)
        line = re.sub(r'"growth": \{.*?\}\}', lambda _: '"growth": ' + json.dumps(g), line)
        line = re.sub(r', "armor": \d+', '', line)
        fixed = re.search(r'"stat_changes": (\{.*?\}\})', line)
        s = json.loads(fixed.group(1)) if fixed else {}
        if d:
            s['defense'] = {'percent': 10 * d}
        if md:
            s['magic_defense'] = {'percent': 10 * md}
        if s:
            new = '"stat_changes": ' + json.dumps(s)
            line = line.replace(fixed.group(0), new) if fixed else line.replace('"growth":', new + ', "growth":')
        return line

    open(dst, 'w', newline='').write(re.sub(r'[^\n]*"type": "PROMOTION_(?:ARCHETYPE|ROLE|PRIMARY)_[^\n]*', career, text))


if __name__ == '__main__':
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    src, dst = sys.argv[1], sys.argv[2]
    units(f'{src}/json/units.jsonc', f'{dst}/json/units.jsonc', '--table' in sys.argv)
    promotions(f'{src}/json/promotions.jsonc', f'{dst}/json/promotions.jsonc')
