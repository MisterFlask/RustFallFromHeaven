#!/usr/bin/env python3
"""The archetype lab: is each martial primary worth picking, and for what?
(docs/PROMOTIONS.md, "Balance and roles")

    battles_primaries.py FFH_BINARY OUT.json [--runs N] [--level L] [--jobs J] [--class melee,..]
    battles_primaries.py report OUT.json [BEFORE.json]

Each cell is a squad of five holding two veterans of one primary, at level L (default 4, three
growths), against one of the fields below, attacking and defending. Its value is the squad's net
share of HP less that of the same squad with the class's other primaries, on average: above 0 the
primary is the better pick there. The report gives for each class and primary the mean over the
fields (its general strength) and the fields it is best in (its roles). A primary with no field
is replaceable; one that leads most fields makes the others so.
"""
import collections
import json
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

POOLS = {
    'melee': 'JUGGERNAUT BULWARK DUELIST MAULER WITCH_HUNTER PIKEMAN BERSERKER BREACHER',
    'mounted': 'JUGGERNAUT DUELIST ABDUCTOR WITCH_HUNTER BERSERKER SKIRMISHER REAPER',
    'recon': 'DUELIST ABDUCTOR WITCH_HUNTER MARKSMAN SKIRMISHER REAPER',
    'archer': 'HARPOONIST WITCH_HUNTER MARKSMAN SKIRMISHER FUSILLADE',
    'healer': 'JUGGERNAUT BULWARK DUELIST PHYSICIAN',
    'crusader': 'JUGGERNAUT BULWARK DUELIST WITCH_HUNTER PIKEMAN',
    'siege': 'BULWARK MAULER HARPOONIST MARKSMAN BREACHER FUSILLADE',
    'animal': 'JUGGERNAUT DUELIST MAULER BERSERKER SKIRMISHER REAPER',
    'beast': 'JUGGERNAUT BULWARK MAULER BERSERKER REAPER',
}
# The two veterans (X), and the rest of their squad.
SQUADS = {
    'melee': [('SWORDSMAN', '1*SWORDSMAN,2*ARCHER', 'early'), ('CHAMPION', '1*CHAMPION,2*LONGBOWMAN', 'mid')],
    'mounted': [('HORSEMAN', '1*SWORDSMAN,2*ARCHER', 'early'), ('HORSE_ARCHER', '1*CHAMPION,2*LONGBOWMAN', 'mid')],
    'recon': [('HUNTER', '3*SWORDSMAN', 'early'), ('RANGER', '3*CHAMPION', 'mid'), ('ASSASSIN', '3*CHAMPION', 'mid')],
    'archer': [('ARCHER', '3*SWORDSMAN', 'early'), ('LONGBOWMAN', '3*CHAMPION', 'mid')],
    'healer': [('DISCIPLE_THE_ORDER', '3*SWORDSMAN', 'early'), ('PRIEST_OF_THE_ORDER', '3*CHAMPION', 'mid')],
    'crusader': [('CRUSADER', '1*CHAMPION,2*LONGBOWMAN', 'mid')],
    'siege': [('CATAPULT', '3*SWORDSMAN', 'early'), ('CATAPULT', '3*CHAMPION', 'mid')],
    'animal': [('BEAR', '1*SWORDSMAN,2*ARCHER', 'early')],
    'beast': [('HILL_GIANT', '1*LONGBOWMAN', 'mid')],
}
A = 'ARCHETYPE_'
# Each field: the defended ground, then the squad per tier ({V} is `:level`).
FIELDS = {
    'infantry': ('open', '4*{M}{V},1*{B}{V}'),
    'armour': ('open', '3*{M}+' + A + 'BULWARK{V},2*{B}{V}'),
    'giants': ('open', '3*{M}+' + A + 'JUGGERNAUT{V},2*{B}{V}'),
    'bruisers': ('open', '3*{M}+' + A + 'BERSERKER{V},2*{B}{V}'),
    'cavalry': ('open', '4*{H}+' + A + 'REAPER{V}@front,1*{M}{V}'),
    'raiders': ('open', '3*{H}+' + A + 'ABDUCTOR{V}@front,2*{M}{V}'),
    'archers': ('open', '2*{M}{V},3*{B}+' + A + 'MARKSMAN{V}'),
    'casters': ('open', '3*{M}{V},2*{C}{V}'),
    'healers': ('open', '3*{M}{V},2*{P}+' + A + 'PHYSICIAN{V}'),
    'evasive': ('open', '3*{R}+' + A + 'DUELIST{V},2*{R}+' + A + 'SKIRMISHER{V}'),
    'forest': ('forest', '3*{M}{V},1*{B}{V},1*{R}{V}'),
    'walls': ('walls', '3*{M}{V},2*{B}{V}'),
    'guards': ('walls guards', '-'),
}
TIER = {
    'early': dict(M='SWORDSMAN', B='ARCHER', H='HORSEMAN', C='ADEPT+PRIMARY_FIRE+FIRE1', P='DISCIPLE_THE_ORDER', R='HUNTER'),
    'mid': dict(M='CHAMPION', B='LONGBOWMAN', H='HORSE_ARCHER', C='MAGE+PRIMARY_FIRE+FIRE1+FIRE2', P='PRIEST_OF_THE_ORDER', R='RANGER'),
}


def lines(classes, level):
    v = f':{level}'
    for c in classes:
        for x, core, tier in SQUADS[c]:
            core = ','.join(f'{u}{v}' for u in core.split(','))
            for p in POOLS[c].split():
                row = '@front' if c in ('mounted',) else ''
                me = f'2*{x}+{A}{p}{v}{row}'
                # The first unit gives the order, and an engine would bombard a city instead.
                me = f'{core},{me}' if c == 'siege' else f'{me},{core}'
                for f, (ground, squad) in FIELDS.items():
                    if c == 'siege' and f == 'guards':
                        continue  # a stack with engines bombards the guards instead of assaulting
                    foe = squad.format(V=v, **TIER[tier])
                    name = f'{c}/{x}/{tier}/{p}/{f}'
                    yield f'{name}/att | {me} | {foe} | {ground}'
                    if squad == '-':
                        continue  # the city's own guards: only an assault
                    # A walled city is held in defence as well.
                    yield f'{name}/def | {foe} | {me} | {ground}'


def run(binary, out, runs, level, jobs, classes):
    todo = list(lines(classes, level))
    chunks = [todo[i::jobs * 4] for i in range(jobs * 4)]

    def one(chunk):
        with tempfile.NamedTemporaryFile('w', suffix='.txt') as f:
            f.write('\n'.join(chunk) + '\n')
            f.flush()
            r = subprocess.run([binary, 'battles', f.name, '--runs', str(runs)], capture_output=True, text=True)
        if r.returncode:
            sys.exit(r.stderr[-2000:])
        return [json.loads(l) for l in r.stdout.splitlines()]

    cells = {}
    with ThreadPoolExecutor(jobs) as pool:
        for part in pool.map(one, [c for c in chunks if c]):
            for j in part:
                name, role = j['name'].rsplit('/', 1)
                mean = j['net_hp'][0] / max(j['runs'], 1)
                cells.setdefault(name, {})[role] = mean if role == 'att' else -mean
    json.dump(cells, open(out, 'w'), indent=0, sort_keys=True)


def table(path):
    """class -> primary -> field -> value, less the class's mean in that field; over its unit types."""
    raw = collections.defaultdict(list)
    for name, roles in json.load(open(path)).items():
        c, x, tier, p, f = name.split('/')
        raw[c, x, tier, f].append((p, sum(roles.values()) / len(roles)))
    out = collections.defaultdict(lambda: collections.defaultdict(lambda: collections.defaultdict(list)))
    for (c, _, _, f), ps in raw.items():
        mean = sum(v for _, v in ps) / len(ps)
        for p, v in ps:
            out[c][p][f].append(v - mean)
    return {c: {p: {f: sum(v) / len(v) for f, v in fs.items()} for p, fs in ps.items()} for c, ps in out.items()}


def report(path, before=None):
    t, b = table(path), table(before) if before else {}
    for c, ps in t.items():
        fields = [f for f in FIELDS if f in next(iter(ps.values()))]
        print(f'\n{c:13}' + ''.join(f'{f[:8]:>9}' for f in fields) + '     MEAN' + ('   BEFORE' if b else '') + '  best in')
        mean = {p: sum(fs.values()) / len(fs) for p, fs in ps.items()}
        for p in sorted(ps, key=lambda p: -mean[p]):
            best = [f for f in fields if ps[p][f] > 0.5 and ps[p][f] >= max(q[f] for q in ps.values()) - 1e-9]
            was = f'{sum(b[c][p].values()) / len(b[c][p]):9.1f}' if b.get(c, {}).get(p) else ''
            print(f'{p:13}' + ''.join(f'{ps[p][f]:9.1f}' for f in fields) + f'{mean[p]:9.1f}{was}  {",".join(best)}')
        print(f'spread of the means: {max(mean.values()) - min(mean.values()):.1f}')


if __name__ == '__main__':
    a = sys.argv[1:]
    if len(a) < 2:
        sys.exit(__doc__)
    if a[0] == 'report':
        report(*a[1:3])
    else:
        opt = dict(zip(a[2::2], a[3::2]))
        classes = opt['--class'].split(',') if '--class' in opt else list(POOLS)
        run(a[0], a[1], int(opt.get('--runs', 150)), int(opt.get('--level', 4)), int(opt.get('--jobs', 2)), classes)
        report(a[1])
