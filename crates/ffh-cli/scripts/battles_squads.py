#!/usr/bin/env python3
"""Squads per tech level for the balance lab (docs/ENGAGEMENTS.md, "Balance lab"): each level's
generic units (each class's default unit), squads at an equal budget (early 480, mid 960, late
1920 hammers) within 10 slots (a large unit 2) and at most a national class's limit at the
normal price (the over-limit price is a deliberate sink, not balanced for): every unit alone,
front-line pairs, a front type with each support type (3:1, and 1:1 for the main ones), triples.
Since 2026-11-21 a squad holds at most 5 places and a battle is one squad against one squad, so
the early, mid and late "squads" of up to 10 slots are sides of two squads (`ffh battles` sorts
them into two and fights one order: one squad of each).

The `opening` level: one squad a side, exactly 5 places (OPENING_PLACES), every multiset of the
tier-1 unit types in OPENING_UNITS (126 squads for 5 types; edit the list, or `--units A,B,..`),
and the reference squads of OPENING_REFS (names `ref-..`: battles_meta.py shows them and leaves
them out of the field, the equilibrium and the dominance). Unit types are not held to their
national limits here.

    battles_squads.py LEVEL [--compact] [--units A,B,..]
                                                 the squads, `name|spec` (compact: without the 1:1
                                                 front-and-support pairs)
    battles_squads.py specs OUT LEVELS [GROUNDS] [ONLY.json] [--chunks N] [--units A,B,..]
                                                 round-robin spec files for `ffh battles`
                                                 (GROUNDS from open,forest,hills,walls, default
                                                 open; ONLY: a {level: [squad names]} file to
                                                 restrict to; --units: the opening level's types)
    battles_squads.py spells OUT [--chunks N]   the casters' spells lab (docs/UNIT_ROLES.md,
                                                 section 9): for each charm, hex or heal of the
                                                 spheres, casters that know it and the same casters
                                                 without it (its sphere alone or with Fire's damage
                                                 spell of its tier), against a fixed field, open
                                                 and forest; OUT/pairs.json for `battles_meta.py
                                                 pairs`
    battles_squads.py casters OUT [GROUNDS [LEVELS]] [--chunks N]
                                                 the casters' marginal lab (docs/UNIT_ROLES.md,
                                                 section 9): a core squad and two of each sphere's
                                                 caster, the bolt caster, a healer or the core
                                                 units (GROUNDS: open,forest; LEVELS: early,mid;
                                                 late: the Archmages' sphere III)

    python3 crates/ffh-cli/scripts/battles_squads.py specs OUT early,mid,late open
    for f in OUT/part*.txt; do tools/agents/slot.sh $B/ffh battles $f --runs 40 > ${f%.txt}.jsonl & done; wait
    python3 crates/ffh-cli/scripts/battles_meta.py meta mid OUT/*.jsonl

    python3 crates/ffh-cli/scripts/battles_squads.py specs OUT opening     # 128 squads, 16384 matchups
"""
import itertools, json, os, random, re, sys
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..')
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import jsonc

U = {u['type'][5:]: u for u in jsonc.load(os.path.join(ROOT, 'data/json/units.jsonc'))}
C = {c['type']: c for c in jsonc.load(os.path.join(ROOT, 'data/json/unit_classes.jsonc'))}
COST = {k: u.get('cost', 0) for k, u in U.items()}
LARGE = {k for k, u in U.items() if u.get('large')}
CAP = {k: C[u['class']].get('max_player_instances', -1) for k, u in U.items()}
SLOTS = 10

SHORT = {
    'AXEMAN': 'axe', 'ARCHER': 'arch', 'HORSEMAN': 'horse', 'HUNTER': 'hunt', 'ADEPT': 'adept',
    'DISCIPLE_THE_ORDER': 'disc', 'CATAPULT': 'cat', 'CHARIOT': 'chariot', 'WAR_ELEPHANT': 'eleph',
    'SKIRMISHER': 'skirm', 'WARRIOR': 'war', 'SCOUT': 'scout', 'CHAMPION': 'champ', 'LONGBOWMAN': 'lb',
    'HORSE_ARCHER': 'ha', 'MAGE': 'mage', 'MAGE+FIRE1+FIRE2': 'fmage', 'PRIEST_OF_THE_ORDER': 'priest',
    'ASSASSIN': 'assn', 'RANGER': 'ranger', 'CRUSADER': 'crus', 'PHALANX': 'phal', 'IMMORTAL': 'imm',
    'KNIGHT': 'knight', 'CROSSBOWMAN': 'xbow', 'MARKSMAN': 'mksm', 'ARQUEBUS': 'arq',
    'ARCHMAGE': 'amage', 'ARCHMAGE+FIRE1+FIRE2': 'famage', 'HIGH_PRIEST_OF_THE_ORDER': 'hpriest',
    'CANNON': 'cannon', 'PALADIN': 'pal', 'BERSERKER': 'bers', 'BEASTMASTER': 'bmaster', 'DRUID': 'druid',
}
base = lambda s: s.split('+')[0]
size = lambda s: 2 if base(s) in LARGE else 1


def fill(template, budget):
    """Counts for `template` [(spec, share)], within the budget, the slots and national caps."""
    specs = [s for s, _ in template]
    share = dict(template)
    cap = lambda s: CAP[base(s)] if CAP[base(s)] > 0 else 99
    n = {s: min(cap(s), max(1, round(share[s] * budget / COST[base(s)]))) for s in specs}
    cost = lambda: sum(n[s] * COST[base(s)] for s in specs)
    slots = lambda: sum(n[s] * size(s) for s in specs)
    while cost() > budget or slots() > SLOTS:
        s = max((s for s in specs if n[s] > 1), key=lambda s: n[s] * COST[base(s)] / share[s], default=None)
        if s is None:
            break
        n[s] -= 1
    while True:
        ok = [s for s in specs if n[s] < cap(s) and cost() + COST[base(s)] <= budget and slots() + size(s) <= SLOTS]
        if not ok:
            break
        s = min(ok, key=lambda s: (n[s] * COST[base(s)] / share[s], specs.index(s)))
        n[s] += 1
    return n


# The rows a player would give an attacker the auto formation places worse (the auto formation is
# out of scope: docs/UNIT_ROLES.md): mounted units charge from the front. Only the attacker's
# formation follows these (`ffh battles`' `@row`); the defender's is the rules' auto formation.
ATTACK_ROWS = {'HORSEMAN': 'front', 'HORSE_ARCHER': 'front', 'KNIGHT': 'front', 'CHARIOT': 'front'}


def name_of(n):
    return '+'.join(f"{c}{SHORT[s]}" for s, c in sorted(n.items(), key=lambda kv: (-kv[1] * COST[base(kv[0])], kv[0])) if c)


def spec_of(n):
    row = lambda s: f"@{ATTACK_ROWS[base(s)]}" if base(s) in ATTACK_ROWS else ""
    return ', '.join(f"{c}*{s}{row(s)}" for s, c in n.items() if c)


LEVELS = {
    'early': dict(budget=480,
                  front=['AXEMAN', 'HORSEMAN', 'HUNTER', 'WAR_ELEPHANT', 'CHARIOT'],
                  support=['ARCHER', 'ADEPT', 'DISCIPLE_THE_ORDER', 'CATAPULT', 'SKIRMISHER'],
                  pure_only=['WARRIOR', 'SCOUT'],
                  triples=[('AXEMAN', 'ARCHER', x) for x in ['HORSEMAN', 'ADEPT', 'DISCIPLE_THE_ORDER', 'CATAPULT', 'SKIRMISHER', 'WAR_ELEPHANT']]
                  + [('HORSEMAN', 'ARCHER', x) for x in ['ADEPT', 'SKIRMISHER', 'WAR_ELEPHANT']],
                  half=['AXEMAN', 'HORSEMAN']),
    'mid': dict(budget=960,
                front=['CHAMPION', 'HORSE_ARCHER', 'RANGER', 'WAR_ELEPHANT', 'CRUSADER'],
                support=['LONGBOWMAN', 'MAGE', 'MAGE+FIRE1+FIRE2', 'PRIEST_OF_THE_ORDER', 'ASSASSIN', 'CATAPULT', 'ARCHER'],
                pure_only=['CHARIOT'],
                triples=[('CHAMPION', 'LONGBOWMAN', x) for x in ['HORSE_ARCHER', 'MAGE+FIRE1+FIRE2', 'ASSASSIN', 'PRIEST_OF_THE_ORDER', 'WAR_ELEPHANT', 'CATAPULT']]
                + [('HORSE_ARCHER', 'ASSASSIN', 'MAGE+FIRE1+FIRE2'), ('HORSE_ARCHER', 'LONGBOWMAN', 'MAGE+FIRE1+FIRE2')],
                half=['CHAMPION', 'HORSE_ARCHER']),
    'late': dict(budget=1920,
                 front=['PHALANX', 'IMMORTAL', 'KNIGHT', 'PALADIN', 'BERSERKER', 'BEASTMASTER'],
                 support=['CROSSBOWMAN', 'MARKSMAN', 'ARCHMAGE+FIRE1+FIRE2', 'ARCHMAGE', 'HIGH_PRIEST_OF_THE_ORDER', 'ARQUEBUS', 'CANNON', 'MAGE+FIRE1+FIRE2'],
                 pure_only=['CHAMPION', 'WAR_ELEPHANT'],
                 triples=[],
                 half=[]),
}


# The opening level (module comment): its tier-1 unit types, the places of its squads, and the
# reference squads shown beside it.
OPENING_UNITS = ['WARRIOR', 'SCOUT', 'SLINGER', 'APPRENTICE', 'ACOLYTE']
OPENING_PLACES = 5
OPENING_REFS = {'ref-3axe+2arch': '3*AXEMAN, 2*ARCHER', 'ref-3war+2skirm': '3*WARRIOR, 2*SKIRMISHER'}


def short(s):
    return SHORT.get(s, s.lower().replace('+', '_'))


def opening_squads(units):
    """Every multiset of `units` filling exactly OPENING_PLACES places, then the references."""
    missing = [u for u in units if base(u) not in U]
    if missing:
        sys.exit(f"opening: unknown unit types {missing}: edit OPENING_UNITS or pass --units A,B,..")
    out = {}

    def rec(i, left, n):
        if i == len(units):
            if left == 0:
                c = {s: k for s, k in n.items() if k}
                name = '+'.join(f"{k}{short(s)}" for s, k in c.items())
                out[name] = spec_of(c)
            return
        s = units[i]
        for k in range(left // size(s), -1, -1):
            rec(i + 1, left - k * size(s), {**n, s: k})

    rec(0, OPENING_PLACES, {})
    out.update(OPENING_REFS)
    return out


def squads(level):
    if level == 'opening':
        return opening_squads(OPENING)
    L = LEVELS[level]
    B = L['budget']
    out = {}

    def add(template):
        n = fill(template, B)
        out.setdefault(name_of(n), spec_of(n))

    for s in L['front'] + L['support'] + L['pure_only']:
        if CAP[base(s)] in (-1,) or CAP[base(s)] * COST[base(s)] >= B:
            add([(s, 1.0)])
    if level == 'late':
        # National classes: 4 each. Two front classes; a front and a support class; filler.
        for a, b in itertools.combinations(L['front'], 2):
            add([(a, 0.5), (b, 0.5)])
        for a in ['PHALANX', 'IMMORTAL', 'KNIGHT', 'BEASTMASTER', 'PALADIN']:
            for s in L['support']:
                add([(a, 0.5), (s, 0.5)])
        for a in ['PHALANX', 'KNIGHT', 'BEASTMASTER']:
            add([(a, 0.5), ('CHAMPION', 0.5)])
            add([(a, 0.5), ('WAR_ELEPHANT', 0.5)])
        add([('PHALANX', 0.25), ('KNIGHT', 0.25), ('CROSSBOWMAN', 0.25), ('MARKSMAN', 0.25)])
        add([('PHALANX', 0.25), ('KNIGHT', 0.25), ('MARKSMAN', 0.25), ('ARCHMAGE+FIRE1+FIRE2', 0.25)])
        add([('BEASTMASTER', 0.25), ('KNIGHT', 0.25), ('MARKSMAN', 0.25), ('CROSSBOWMAN', 0.25)])
        add([('PHALANX', 0.25), ('IMMORTAL', 0.25), ('MARKSMAN', 0.25), ('CROSSBOWMAN', 0.25)])
        return out
    for a, b in itertools.combinations(L['front'], 2):
        add([(a, 0.5), (b, 0.5)])
    for a in L['front']:
        for s in L['support']:
            add([(a, 0.75), (s, 0.25)])
            if a in L['half'] and not COMPACT:
                add([(a, 0.5), (s, 0.5)])
    for a, b, c in L['triples']:
        add([(a, 0.5), (b, 0.25), (c, 0.25)])
    if level == 'early':
        add([('WARRIOR', 0.75), ('ARCHER', 0.25)])
        add([('WARRIOR', 0.5), ('AXEMAN', 0.5)])
    return out


COMPACT = '--compact' in sys.argv
if COMPACT:
    sys.argv.remove('--compact')
OPENING = OPENING_UNITS
if '--units' in sys.argv:
    i = sys.argv.index('--units')
    OPENING = [u.strip().upper().removeprefix('UNIT_') for u in sys.argv[i + 1].split(',') if u.strip()]
    del sys.argv[i:i + 2]

GROUNDS = {'open': 'open', 'forest': 'forest', 'hills': 'hills', 'walls': 'walls fort:5 bombard:3'}


def specs(levels, grounds, only=None):
    """Round-robin lines `LEVEL:GROUND:A>B | A | B | ground` (every ordered pair, mirrors too)."""
    lines = []
    for lvl in levels:
        sq = squads(lvl)
        names = [n for n in sq if not only or n in only.get(lvl, [])]
        for g in grounds:
            for a, d in itertools.product(names, repeat=2):
                lines.append(f"{lvl}:{g}:{a}>{d} | {sq[a]} | {sq[d]} | {GROUNDS[g]}")
    return lines


SPHERES1 = ['AIR', 'BODY', 'CHAOS', 'DEATH', 'EARTH', 'ENCHANTMENT', 'ENTROPY', 'FIRE', 'ICE', 'LAW', 'LIFE',
            'METAMAGIC', 'MIND', 'NATURE', 'SHADOW', 'SPIRIT', 'SUN', 'WATER']
SPHERES2 = ['AIR', 'DEATH', 'EARTH', 'FIRE', 'ICE', 'LIFE', 'NATURE', 'SUN', 'WATER']


def caster_squads(level):
    """The marginal lab's squads: a core and two of X, by X's name."""
    if level == 'early':
        core = '4*AXEMAN, 2*ARCHER'
        xs = {s.lower(): f'ADEPT+{s}1' for s in SPHERES1}
        xs.update(bolt='ADEPT', axe='AXEMAN', arch='ARCHER', disc='DISCIPLE_THE_ORDER')
    elif level == 'mid':
        core = '4*CHAMPION, 2*LONGBOWMAN'
        xs = {f'{s.lower()}2': f'MAGE+{s}1+{s}2' for s in SPHERES2}
        xs.update(bodyenchantment='MAGE+BODY1+ENCHANTMENT1', enchantmentfire='MAGE+ENCHANTMENT1+FIRE1',
                  lawentropy='MAGE+LAW1+ENTROPY1', bolt='MAGE', priest='PRIEST_OF_THE_ORDER', lb='LONGBOWMAN',
                  champ='CHAMPION')
    else:
        core = '4*PHALANX, 2*MARKSMAN'
        xs = {f'{s.lower()}3': f'ARCHMAGE+{s}1+{s}2+{s}3' for s in SPHERES1}
        xs.update(fire2='ARCHMAGE+FIRE1+FIRE2', fire3law='ARCHMAGE+FIRE1+FIRE2+FIRE3+LAW1',
                  chaos3fire2='ARCHMAGE+CHAOS1+CHAOS2+CHAOS3+FIRE1+FIRE2', bolt='ARCHMAGE',
                  hpriest='HIGH_PRIEST_OF_THE_ORDER', phal='PHALANX', mksm='MARKSMAN')
    return {k: f'{core}, 2*{v}' for k, v in xs.items()}


def caster_specs(grounds, levels=('early', 'mid')):
    lines = []
    for lvl in levels:
        sq = caster_squads(lvl)
        for g in grounds:
            for a, d in itertools.product(sq, repeat=2):
                lines.append(f"{lvl}:{g}:{a}>{d} | {sq[a]} | {sq[d]} | {GROUNDS[g]}")
    return lines


# The spells lab: each level's core, caster and damage sphere (Fire up to the tier), and its field.
SPELL_LEVELS = {
    'early': ('4*AXEMAN, 2*ARCHER', 'ADEPT', 1, ['ADEPT', 'ADEPT+FIRE1', 'ADEPT+AIR1', 'ADEPT+BODY1', 'ADEPT+LIFE1',
                                                'ADEPT+EARTH1', 'AXEMAN', 'ARCHER']),
    'mid': ('4*CHAMPION, 2*LONGBOWMAN', 'MAGE', 2, ['MAGE', 'MAGE+FIRE1+FIRE2', 'MAGE+AIR1+AIR2', 'MAGE+ICE1+ICE2',
                                                   'MAGE+DEATH1+DEATH2', 'MAGE+LIFE1+LIFE2', 'MAGE+EARTH1+EARTH2', 'CHAMPION']),
    'late': ('4*PHALANX, 2*MARKSMAN', 'ARCHMAGE', 3, ['ARCHMAGE+FIRE1+FIRE2+FIRE3', 'ARCHMAGE+CHAOS1+CHAOS2+CHAOS3',
                                                     'ARCHMAGE+EARTH1+EARTH2+EARTH3', 'ARCHMAGE+NATURE1+NATURE2+NATURE3',
                                                     'ARCHMAGE+LIFE1+LIFE2+LIFE3', 'ARCHMAGE+SPIRIT1+SPIRIT2+SPIRIT3',
                                                     'ARCHMAGE+DEATH1+DEATH2+DEATH3', 'PHALANX']),
}


def sphere_spells():
    """(sphere, tier, spell type, kind) of every charm, hex and heal a sphere promotion gives."""
    out = []
    for sp in jsonc.load(os.path.join(ROOT, 'data/json/spells.jsonc')):
        m = re.fullmatch(r'PROMOTION_([A-Z]+)([123])', sp.get('promotion_prereq1') or '')
        if m and ('battle_charm' in sp or sp.get('battle_heal', 0) > 0):
            out.append((m.group(1), int(m.group(2)), sp['type'], 'heal' if 'battle_charm' not in sp else 'charm'))
    return out


def spell_specs():
    """The spells lab's lines and its pairs ({level, spell, context, with, without})."""
    lines, pairs = set(), []
    for lvl, (core, caster, tier, field) in SPELL_LEVELS.items():
        fire = '+'.join(f'FIRE{i}' for i in range(1, tier + 1))
        tests = set()
        for sphere, t, spell, kind in sphere_spells():
            if t != tier:
                continue
            own = '+'.join(f'{sphere}{i}' for i in range(1, tier + 1))
            below = '+'.join(f'{sphere}{i}' for i in range(1, tier))
            for context, w, wo in [('own', f'{caster}+{own}', f'{caster}+{below}' if below else caster),
                                   ('with Fire', f'{caster}+{fire}+{own}', f'{caster}+{fire}')]:
                pairs.append({'level': lvl, 'spell': spell, 'kind': kind, 'context': context, 'with': w.lower(), 'without': wo.lower(),
                              'field': [o.lower() for o in field]})
                tests.update([w, wo])
        for x in sorted(tests):
            for o in field:
                for g in ['open', 'forest']:
                    sq = lambda u: f'{core}, 2*{u}'
                    lines.add(f"{lvl}:{g}:{x.lower()}>{o.lower()} | {sq(x)} | {sq(o)} | {GROUNDS[g]}")
                    lines.add(f"{lvl}:{g}:{o.lower()}>{x.lower()} | {sq(o)} | {sq(x)} | {GROUNDS[g]}")
    return sorted(lines), pairs


def write_chunks(out, lines, chunks):
    random.Random(1).shuffle(lines)  # even chunks
    os.makedirs(out, exist_ok=True)
    for i in range(chunks):
        with open(os.path.join(out, f"part{i}.txt"), "w") as f:
            f.write("\n".join(lines[i::chunks]) + "\n")
    print(f"{len(lines)} matchups in {chunks} files under {out}")


if __name__ == '__main__':
    if len(sys.argv) >= 2 and sys.argv[1] == 'specs':
        # specs OUT LEVELS [GROUNDS] [ONLY.json] [--chunks N]
        rest = sys.argv[2:]
        chunks = 4
        if '--chunks' in rest:
            i = rest.index('--chunks')
            chunks = int(rest[i + 1])
            del rest[i:i + 2]
        out, levels, rest = rest[0], rest[1].split(','), rest[2:]
        grounds = ['open']
        if rest and not rest[0].endswith('.json'):
            grounds, rest = rest[0].split(','), rest[1:]
        only = json.load(open(rest[0])) if rest else None
        write_chunks(out, specs(levels, grounds, only), chunks)
    elif len(sys.argv) >= 2 and sys.argv[1] == 'spells':
        # spells OUT [--chunks N]
        rest = sys.argv[2:]
        chunks = int(rest[rest.index('--chunks') + 1]) if '--chunks' in rest else 4
        lines, pairs = spell_specs()
        write_chunks(rest[0], lines, chunks)
        with open(os.path.join(rest[0], 'pairs.json'), 'w') as f:
            json.dump(pairs, f, indent=1)
        print(f"{len(pairs)} pairs")
    elif len(sys.argv) >= 2 and sys.argv[1] == 'casters':
        # casters OUT [GROUNDS] [--chunks N]
        rest = sys.argv[2:]
        chunks = 4
        if '--chunks' in rest:
            chunks = int(rest[rest.index('--chunks') + 1])
            rest = rest[:rest.index('--chunks')]
        grounds = rest[1].split(',') if len(rest) > 1 else ['open', 'forest']
        levels = rest[2].split(',') if len(rest) > 2 else ['early', 'mid']
        write_chunks(rest[0], caster_specs(grounds, levels), chunks)
    else:
        for k, v in squads(sys.argv[1]).items():
            print(f"{k}|{v}")
