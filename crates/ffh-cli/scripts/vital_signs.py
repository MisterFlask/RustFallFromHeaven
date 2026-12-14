#!/usr/bin/env python3
"""Core Subsystem Vital Signs: 1-page scorecard of how ffh-ai interfaces with every core system.

Reads the seed_*.json / seed_*.jsonl files written by autopsy.py (or plays games itself with
--bin) and prints a concise per-subsystem health dashboard:
  1. Economy, Workers & Land
  2. Governance & Civics
  3. Vassals, Puppets & Mandates
  4. Muster, Commissions & Soldier Curve
  5. Raids, Raid Wars & Casus Belli
  6. Armies, Squads, Engagements & Defense
  7. Trade Caravans & Diplomacy Deals
  8. Magic, Casters & World Spells
  9. Naval & Overseas
 10. Estimator Calibration (prediction ledger)
 11. City Orders: Writers & Conflicts (Phase 5a)

Usage:
  vital_signs.py --load DIR [--json OUT.json] [--compare BASE.json]
  vital_signs.py --bin target/release/ffh --seeds 1-24 --turns 300 --out DIR [--jobs 2]

Playing: each seed runs `ffh stats` with FFH_TELEMETRY_FILE, writing DIR/seed_N.json and
DIR/seed_N.jsonl (a seed whose two files exist is not played again); each game holds one
machine-wide CPU slot (docs/AGENTS.md). `calibration.py --load DIR --slice acted` and
`autopsy.py --load DIR` read the same directory.

The sections that measure the exit criteria of docs/AI_ARCHITECTURE.md (Phase 0; section 1.2
has the tables, Appendix B how each figure is computed):
- [5] Raid wars by arrival: each `raid_war` event paired with its `raid_war_end` (cause: quiet,
  peace, escalation = declared or cap, eliminated; `open` when the game ended first), and whether
  the raiding party stood on the enemy's land between them (a `raid_war` / `party` decision with
  why `abroad`, made at the start of the party's turn by the raider's leader; it names no enemy,
  so with several raid wars open it counts for the earliest declared, the party's target).
- [6] The army census at war and at peace: unit-turns by place (city, own land, enemy land,
  elsewhere), `outside` (outside cities and enemy land: idle@war's places, not idleness) and the
  share of those that moved that turn. The census records only war or peace, not the kind of war,
  so raid wars are apart by civ-game: each civ-game's war player-turns are rebuilt from the
  war/peace/raid_war events and split into full wars only, raid wars only, both, and not rebuilt.
- [6] City falls crossed, from the `city_fell` events (the owner: the civilization that lost the
  city): undefended (`def_n` 0 or no `siege_turn`), outclassed (power under 60% of the captor's;
  civilization captors), the owner's strength `near` (within 5 plots, outside the city) and near
  plus beyond (`other_cities`, `home_field`, `abroad`) against the captor's within 2 plots
  (`captor_near_str`), some of the owner's military near; by barbarian and civilization captor.
  Barbarian towns (the barbarian player's cities: no research and no gold) are counted apart.
- [6] Sieges and where the force stood, from the `battle` and `city_fell` events (the split of
  the falls between an owner too weak and force in the wrong place). A siege is a run of days on
  which one attacker (the barbarians, or the civilizations) launched battles at a
  civilization's city, at most 5 turns apart; a city taken with no battle is a siege of no
  length. Sieges are counted, with those that ended in the city's fall, their length in turns
  and the fall rate by the defenders' share of the strength in the fight on the first day (the
  owner's military on the plot, without the guards, over itself plus the attackers committed that
  day, summed over the day's battles). Each fall is then put where the owner's force that brings
  that share to 30% stood (by battle day, a city the barbarians attack at 30% or more falls within
  10 turns about one time in ten, against six in ten with no soldier): in the city when the siege began, within 5 plots (`near`), in the field (`home_field`,
  `abroad`), in its other cities' garrisons (`other_cities`), or nowhere (too weak). The owner's
  force is the snapshot at the fall, the attackers' the siege's first day; civilization captors
  also by outclassed. The share reads the attackers committed on the first day, not the band:
  the line after it reads the whole besieging force.
- [6] Besieged cities by force, from the military allocator's `alloc` / `relieve` decisions (one a
  turn for each city of a civilization with a besieger next to it; docs/AI_LOG.md, "Siege
  relief"): the owner's force in reach (its soldiers in the city and the groups offered that
  stand in it within 5 turns) over the besiegers' force at the first siege turn, with the falls
  in each band, and the job's outcome by city-turn (`outmatched`: less than the besiegers' force
  in reach, nothing sent; `none_in_reach`; `short` and `filled`: groups sent; `enough`).
- [10] Calibration: yes/no gates (every answer 0 or 100) as alarms (yes rate, precision, the
  outcome's rate when no, recall); probabilities as reliability tables by tenth (n, mean
  predicted, observed), acted and declined apart, with the skill score beside them, labelled.
  docs/CALIBRATION.md says how to read both.
- [11] Order conflicts within a turn (Phase 5's exit criterion): from the `order_write` decisions
  (every write `ffh-ai` makes to a city's orders goes through `production_alloc.rs`, tagged with its
  writer; docs/TELEMETRY.md), per civilization player-turn and city: the city player-turns written
  by more than one writer, and the writes that undo another writer's order of the same player-turn
  (a pop, clear or removal of it, or a push that takes the head of the queue from it), by writer
  pair. A player-turn is a city's writes between two of its productions: the writes in its owner's
  turn (`active`) at turn t, and those of its owner's turn processing at t-1 (`active` 0: the rules
  ask for production after the city produced). (Not exact: a governance change in the turn
  processing comes before the production, and a write in another player's turn may come before the
  owner's turn; both are rare.)
"""
import argparse
import glob
import json
import os
import subprocess
import sys
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor

try:
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'tools', 'agents'))
    import ffh_agents
except ImportError:
    ffh_agents = None
finally:
    del sys.path[0]

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import calibration as cal  # noqa: E402  (the ledger's measures: reliability tables, alarms)
del sys.path[0]

# The city-fall cross-table (docs/AI_ARCHITECTURE.md, section 1.2 and Appendix B).
# Outclassed: the city owner's power below this share of the captor's (civilization captors).
OUTCLASSED_POWER_RATIO = 0.60
# The old owner's military by where it stood (the `city_fell` event's [count, strength] fields):
# `near` is within 5 plots outside the city; beyond it, these.
BEYOND = ('other_cities', 'home_field', 'abroad')
# Raid war endings that turned it into a war of conquest.
ESCALATION = ('declared', 'cap')
# A reliability bin is flagged when its observed rate is this many points from its mean
# predicted pct, with at least FLAG_BIN_N answers (the acted slice, or all for kinds without it).
FLAG_BIN_GAP = 20.0
FLAG_BIN_N = 30
# The census split by the kind of war: a civ-game is attributed when its war player-turns rebuilt
# from the events are within this many turns (or 5%) of the census's own count (the rebuild is
# turn-grained: a declaration counts from its turn for every player).
CENSUS_REBUILT_SLACK = 3


def parse_seeds(s):
    out = []
    for part in s.split(','):
        part = part.strip()
        if not part:
            continue
        if '-' in part:
            a, b = part.split('-', 1)
            out.extend(range(int(a), int(b) + 1))
        else:
            out.append(int(part))
    return out


def ffh_binary(path):
    return os.path.join(path, 'ffh') if os.path.isdir(path) else path


def run_games(args):
    os.makedirs(args.out, exist_ok=True)
    binary = ffh_binary(args.bin)
    seeds = parse_seeds(args.seeds)

    def one(seed):
        js = os.path.join(args.out, f'seed_{seed}.json')
        ev = os.path.join(args.out, f'seed_{seed}.jsonl')
        if os.path.exists(js) and os.path.exists(ev):
            return seed, 'exists'
        cmd = [
            binary, 'stats',
            '--seed', str(seed),
            '--civs', str(args.civs),
            '--size', args.size,
            '--turns', str(args.turns),
            '--at', args.at,
        ]
        env = dict(os.environ, FFH_TELEMETRY_FILE=ev + '.part')
        for kv in args.env:
            k, _, v = kv.partition('=')
            env[k] = v
        # Each game holds one machine-wide CPU slot (docs/AGENTS.md); the events file means the
        # run cache cannot serve it.
        if ffh_agents:
            with ffh_agents.cpu_slots(1, ' '.join(cmd)):
                r = subprocess.run(cmd, capture_output=True, text=True, env=env)
        else:
            r = subprocess.run(cmd, capture_output=True, text=True, env=env)
        if r.returncode != 0:
            return seed, 'failed: ' + (r.stderr or r.stdout)[-400:]
        os.replace(ev + '.part', ev)
        with open(js, 'w') as f:
            f.write(r.stdout)
        return seed, 'ok'

    with ThreadPoolExecutor(max_workers=args.jobs) as ex:
        for seed, status in ex.map(one, seeds):
            if status.startswith('failed'):
                print(f'seed {seed}: {status}', file=sys.stderr)
            else:
                print(f'seed {seed}: {status}', file=sys.stderr)


def load_json_line(path):
    with open(path) as f:
        text = f.read().strip()
    try:
        return json.loads(text)
    except json.JSONDecodeError:
        for line in reversed(text.splitlines()):
            line = line.strip()
            if line.startswith('{'):
                return json.loads(line)
        raise


def pct(num, den):
    return 100.0 * num / den if den else 0.0


def mean(xs):
    return sum(xs) / len(xs) if xs else 0.0


def short(name):
    for pre in (
        'CIVIC_', 'BUILD_', 'UNIT_', 'BUILDING_', 'TRADE_', 'WARPLAN_',
        'MISSION_', 'MISSIONAI_', 'PROMOTION_', 'SPELL_', 'TECH_', 'RELIGION_',
    ):
        if name.startswith(pre):
            return name[len(pre):]
    return name


def strength(pair):
    return pair[1] if isinstance(pair, list) and len(pair) >= 2 else 0


# Sieges ([6]): battle days on one city at most this many turns apart are one siege.
SIEGE_GAP = 5
# The defenders' share of the strength in the fight that puts a fall "where enough force stood".
SIEGE_SHARE = 0.30
SIEGE_BINS = ((0.20, 'under 20%'), (0.40, '20-39%'), (2.0, '40% or more'))
SIEGE_WHERE = ('start', 'near', 'field', 'garrisons', 'nowhere')
SIEGE_WHERE_LABEL = {'start': 'in the city at the start', 'near': 'within 5 plots', 'field': 'in the field',
                     'garrisons': "other cities' garrisons", 'nowhere': 'nowhere (too weak)'}


def siege_new():
    return {who: {'sieges': 0, 'fell': 0, 'lengths': [], 'by_share': {label: [0, 0] for _, label in SIEGE_BINS},
                  'where': dict.fromkeys(SIEGE_WHERE, 0), 'where_outclassed': dict.fromkeys(SIEGE_WHERE, 0),
                  'empty_at_start': 0}
            for who in ('barb', 'civ')}


def siege_share(d, a):
    return d / (d + a) if d + a > 0 else 0.0


def siege_facts(total, battles, falls, barb_pids):
    """Add one game's sieges to `total` ([`siege_new`]): `battles` its `battle` events on a
    civilization's city, `falls` the `city_fell` events the scorecard counts."""
    days = defaultdict(dict)  # (owner, x, y, attacker) -> turn -> [the first battle's def_str, att_str summed]
    for b in battles:
        who = 'barb' if str(b.get('p')) in barb_pids else 'civ'
        d = days[(str(b.get('vs')), b['x'], b['y'], who)].setdefault(b['t'], [b.get('def_str', 0), 0])
        d[1] += b.get('att_str', 0)
    used = set()

    def where(row, f, d0, a0):
        near = strength(f.get('near'))
        field = strength(f.get('home_field')) + strength(f.get('abroad'))
        garr = strength(f.get('other_cities'))
        a0 = max(a0, 1)
        for key, force in (('start', d0), ('near', d0 + near), ('field', d0 + near + field),
                           ('garrisons', d0 + near + field + garr), ('nowhere', None)):
            if force is None or siege_share(force, a0) >= SIEGE_SHARE:
                row['where'][key] += 1
                if f.get('captor_power', 0) > 0 and f.get('power', 0) < OUTCLASSED_POWER_RATIO * f['captor_power']:
                    row['where_outclassed'][key] += 1
                return

    for (vs, x, y, who), dt in sorted(days.items()):
        ts = sorted(dt)
        runs = [[ts[0]]]
        for t in ts[1:]:
            if t - runs[-1][-1] <= SIEGE_GAP:
                runs[-1].append(t)
            else:
                runs.append([t])
        row = total[who]
        for run in runs:
            t0, t1 = run[0], run[-1]
            d0, a0 = dt[t0]
            fall = next((f for f in falls if id(f) not in used and str(f.get('p')) == vs and f.get('x') == x and f.get('y') == y
                         and ('barb' if f.get('barb') else 'civ') == who and t0 <= f['t'] <= t1 + SIEGE_GAP), None)
            row['sieges'] += 1
            row['empty_at_start'] += int(d0 == 0)
            label = next(lab for hi, lab in SIEGE_BINS if siege_share(d0, a0) < hi)
            row['by_share'][label][0] += 1
            if fall is not None:
                used.add(id(fall))
                row['fell'] += 1
                row['by_share'][label][1] += 1
                row['lengths'].append(fall['t'] - t0)
                where(row, fall, d0, a0)
    # A city taken with no battle since its last siege: walked into.
    for f in falls:
        if id(f) in used:
            continue
        row = total['barb' if f.get('barb') else 'civ']
        row['sieges'] += 1
        row['fell'] += 1
        row['empty_at_start'] += 1
        row['lengths'].append(0)
        label = SIEGE_BINS[0][1]
        row['by_share'][label][0] += 1
        row['by_share'][label][1] += 1
        where(row, f, 0, f.get('captor_near_str', 0))


RELIEF_BINS = ((0.5, 'under 50%'), (1.0, '50-99%'), (2.0, '100-199%'), (1e9, '200% or more'))


def relief_new():
    return {who: {'sieges': 0, 'by_reach': {label: [0, 0] for _, label in RELIEF_BINS}, 'why': defaultdict(int), 'no_soldier': 0}
            for who in ('barb', 'civ')}


def relief_facts(total, decisions, falls):
    """Add one game's besieged cities to `total` ([`relief_new`]) from the `alloc` / `relieve`
    decisions (one a turn for each city of a civilization with an enemy soldier next to it): a
    run of them at most `SIEGE_GAP` turns apart is one siege, read at its first turn. `barb`:
    every besieger that turn was a barbarian."""
    by_city = defaultdict(list)
    for d in decisions:
        a = d.get('alts') or {}
        total['barb' if a.get('barb') else 'civ']['why'][d.get('why', '')] += 1
        by_city[(str(d.get('p')), a.get('x'), a.get('y'))].append((d['t'], a))
    for (p, x, y), rows in sorted(by_city.items()):
        rows.sort(key=lambda r: r[0])
        runs = [[rows[0]]]
        for r in rows[1:]:
            if r[0] - runs[-1][-1][0] <= SIEGE_GAP:
                runs[-1].append(r)
            else:
                runs.append([r])
        for run in runs:
            t0, a = run[0]
            t1 = run[-1][0]
            fell = any(str(f.get('p')) == p and f.get('x') == x and f.get('y') == y and t0 <= f['t'] <= t1 + SIEGE_GAP for f in falls)
            ratio = a.get('reach', 0) / max(1, a.get('enemy', 0))
            label = next(lab for hi, lab in RELIEF_BINS if ratio < hi)
            r = total['barb' if a.get('barb') else 'civ']
            r['sieges'] += 1
            r['no_soldier'] += int(a.get('here', a.get('inside', 0)) == 0)
            r['by_reach'][label][0] += 1
            r['by_reach'][label][1] += int(fell)


def relief_lines(rl, ng):
    """Besieged cities by the owner's force in reach over the besiegers' ([6])."""
    if not rl or not any(rl[w]['sieges'] for w in rl):
        return []
    lines = ["  Cities with an enemy soldier next to them, by force (the military allocator's relief job, `alloc` / `relieve`;",
             "  reach: the owner's soldiers in the city and its groups offered within 5 turns over the force of the enemy next",
             "  to it, at the first turn; a run of turns at most 5 apart is one; under 100% the owner is the weaker in reach;",
             "  the city's guards and walls are on neither side):"]
    for who, label in (('barb', 'barbarians'), ('civ', 'civilizations')):
        r = rl[who]
        if not r['sieges']:
            continue
        under = [sum(v[i] for lab, v in r['by_reach'].items() if lab in ('under 50%', '50-99%')) for i in (0, 1)]
        fell = sum(v[1] for v in r['by_reach'].values())
        why = r['why']
        tot = max(1, sum(why.values()))
        lines.append(f"    {label:<14} {r['sieges']} ({r['sieges'] / max(1, ng):.1f}/game), fell {fell} ({pct(fell, r['sieges']):.0f}%), no soldier beyond the guards {r['no_soldier']}; "
                     f"weaker in reach {under[0]} ({pct(under[0], r['sieges']):.0f}%), with {under[1]} of the {fell} falls ({pct(under[1], fell):.0f}%)")
        lines.append("      fell by reach:  " + ", ".join(f"{lab} {v[1]}/{v[0]} ({pct(v[1], v[0]):.0f}%)" for lab, v in r['by_reach'].items() if v[0]))
        lines.append("      city-turns:     " + ", ".join(f"{k} {v} ({pct(v, tot):.0f}%)" for k, v in sorted(why.items(), key=lambda kv: -kv[1])))
    return lines


def siege_lines(sg, ng):
    """The sieges and where the force stood ([6])."""
    if not sg or not any(sg[w]['sieges'] for w in sg):
        return []
    lines = ["  Sieges of a civilization's city (a run of battle days at most 5 turns apart; share: the owner's soldiers in the",
             "  city over them plus the attackers committed on the first day; where: the owner's force that brings the share to",
             f"  {SIEGE_SHARE:.0%} at the first day, by where it stood at the fall; no soldier: none in the city on the first day):"]
    for who, label in (('barb', 'by barbarians'), ('civ', 'by civilizations')):
        r = sg[who]
        if not r['sieges']:
            continue
        ls = sorted(r['lengths'])
        med = ls[len(ls) // 2] if ls else 0
        lines.append(f"    {label:<17} {r['sieges']} ({r['sieges'] / max(1, ng):.1f}/game), fell {r['fell']} ({pct(r['fell'], r['sieges']):.0f}%), "
                     f"median {med} turns to the fall ({sum(1 for v in ls if v >= 4)} of 4 or more), no soldier {r['empty_at_start']}")
        lines.append("      fell by share:  " + ", ".join(f"{lab} {v[1]}/{v[0]} ({pct(v[1], v[0]):.0f}%)" for lab, v in r['by_share'].items() if v[0]))
        w = r['where']
        if who == 'barb':
            lines.append("      enough force:   " + ", ".join(f"{SIEGE_WHERE_LABEL[k]} {w[k]}" for k in SIEGE_WHERE))
        else:
            o = r['where_outclassed']
            lines.append("      enough force:   " + ", ".join(f"{SIEGE_WHERE_LABEL[k]} {w[k]} ({o[k]} outclassed)" for k in SIEGE_WHERE))
    return lines


def fall_facts(e):
    """The cross-table's facts of one `city_fell` event (Appendix B of docs/AI_ARCHITECTURE.md)."""
    barb = bool(e.get('barb'))
    captor = e.get('captor_near_str', 0)
    near = strength(e.get('near'))
    beyond = sum(strength(e.get(k)) for k in BEYOND)
    power, cpower = e.get('power', 0), e.get('captor_power', 0)
    near_n = e.get('near')[0] if isinstance(e.get('near'), list) and e.get('near') else 0
    return {
        'undefended': e.get('def_n', 0) == 0 or e.get('siege_turn') is None,
        'outclassed': (not barb) and cpower > 0 and power < OUTCLASSED_POWER_RATIO * cpower,
        'near_more': near > captor,
        'all_more': near + beyond > captor,
        'some_near': near_n > 0,
    }


FALL_COLS = ('n', 'undefended', 'outclassed', 'near_more', 'all_more', 'all_more_outclassed', 'some_near')


def add_fall(row, f):
    row['n'] += 1
    for k in ('undefended', 'outclassed', 'near_more', 'all_more', 'some_near'):
        row[k] += int(f[k])
    row['all_more_outclassed'] += int(f['all_more'] and f['outclassed'])


def raid_war_arrivals(events):
    """Each raid war of a game (a `raid_war` event paired with its `raid_war_end`): its cause
    (`open` when the game ended first) and whether the raiding party stood on the enemy's land
    between them (a `raid_war` / `party` decision with why `abroad`, made at the start of the
    party's turn by a player of the raider's team), and whether the party set out at the
    declaration (`party` / `sets_out`). The decisions name no enemy: while the team raids several
    (a declaration's cascade to the target's vassal or master opens their raid wars after the
    target's), each counts for the earliest declared one still open, the party's target, and the
    other raid wars open then are marked `shared`."""
    wars = []
    open_rw = {}
    for e in events:
        et = e.get('e')
        if et == 'raid_war':
            w = {'t': e['t'], 'team': e.get('team'), 'vs': e.get('vs'), 'players': set(e.get('players') or [e.get('p')]),
                 'cause': 'open', 'arrived': False, 'arrived_t': None, 'set_out': False, 'shared': False}
            open_rw[(e.get('team'), e.get('vs'))] = w
            wars.append(w)
        elif et == 'raid_war_end':
            w = open_rw.pop((e.get('team'), e.get('vs')), None)
            if w:
                w['cause'] = e.get('cause', 'other')
                w['end'] = e['t']
        elif et == 'decision' and e.get('kind') == 'raid_war' and e.get('choice') == 'party':
            # open_rw keeps declaration order: the first match is the earliest declared
            mine = [w for w in open_rw.values() if e.get('p') in w['players']]
            if e.get('why') == 'abroad' and mine:
                w = mine[0]
                if not w['arrived']:
                    w['arrived_t'] = e['t']
                w['arrived'] = True
                for o in mine[1:]:
                    o['shared'] = True
            elif e.get('why') == 'sets_out':
                now = [w for w in mine if w['t'] == e['t']]
                if now:
                    now[0]['set_out'] = True
    return wars


def war_turns(events, team_of, census_turns, final_turn):
    """Per player: (player-turns in a war of conquest with a civilization, player-turns in raid
    wars only), rebuilt from the `war` / `peace` / `raid_war` / `raid_war_end` / `civ_died`
    events, for each turn of the census (`census_turns[p]`: the player-turns it counted, ending
    at the player's death or the game's end). The census itself (`tel_autopsy_census`) records only
    whether the team was at war with a civilization, not the kind of war. Wars a team enters
    without a declaration event (a crusade Host is brought alive at war) are not rebuilt; the
    caller compares the total with the census's (CENSUS_REBUILT_SLACK)."""
    barb_teams = {team_of[p] for p in team_of if team_of.get(('barb', p))}
    died = {}
    for e in events:
        if e.get('e') == 'civ_died':
            died[e['p']] = e['t']
    team_players = defaultdict(set)
    for p, t in team_of.items():
        if not isinstance(p, tuple):
            team_players[t].add(p)

    def team_dead(t):
        ps = team_players.get(t, set())
        return max(died[p] for p in ps) if ps and all(p in died for p in ps) else None

    full, raid = [], []
    open_full, open_raid = {}, {}
    for e in events:
        et = e.get('e')
        key = (min(e.get('team', -1), e.get('vs', -1)), max(e.get('team', -1), e.get('vs', -1)))
        if et == 'war' and e.get('team') not in barb_teams and e.get('vs') not in barb_teams:
            if key not in open_full:
                open_full[key] = [e['t'], None]
                full.append((key, open_full[key]))
        elif et == 'peace':
            iv = open_full.pop(key, None)
            if iv:
                iv[1] = e['t']
        elif et == 'raid_war':
            if key not in open_raid:
                open_raid[key] = [e['t'], None]
                raid.append((key, open_raid[key]))
        elif et == 'raid_war_end':
            iv = open_raid.pop(key, None)
            if iv:
                iv[1] = e['t']

    def ends(key, iv):
        cands = [x for x in (iv[1], team_dead(key[0]), team_dead(key[1])) if x is not None]
        return min(cands) if cands else final_turn + 1

    full = [(key, iv[0], ends(key, iv)) for key, iv in full]
    raid = [(key, iv[0], ends(key, iv)) for key, iv in raid]
    out = {}
    for p, n in census_turns.items():
        t = team_of.get(p, p)
        last = died.get(p, final_turn)
        turns = range(last - n + 1, last + 1)
        mine_f = [(a, b) for key, a, b in full if t in key]
        mine_r = [(a, b) for key, a, b in raid if t in key]
        f = r = 0
        for x in turns:
            if any(a <= x < b for a, b in mine_f):
                f += 1
            elif any(a <= x < b for a, b in mine_r):
                r += 1
        out[p] = (f, r)
    return out


PLACES = ('city', 'home', 'enemy', 'other')

# `order_write` operations (production_alloc.rs) that take orders off a queue; the others put
# orders in (and may take one off: `push` with pop, a muster ending another).
ORDER_REMOVALS = ('pop', 'clear_own', 'remove_empire', 'muster_remove', 'governed', 'direct')


def order_key(name):
    """An order's identity in an `order_write` queue: its name without the empire (`E:`) or muster
    (`M:`) flag, which a governance change flips on the same order."""
    return name.split(':', 1)[1] if name[:2] in ('E:', 'M:') else name


def multiset_minus(a, b):
    left = list(b)
    out = []
    for x in a:
        if x in left:
            left.remove(x)
        else:
            out.append(x)
    return out


def order_conflicts(events):
    """The writes to city orders of one game's civilization players (`order_write` decisions, in
    file order) and their conflicts within a player-turn (module docstring, [11]): writes by writer
    ([all, changed the queue]), by operation; city player-turns written, and by more than one
    writer (by the set of writers); orders undone by another writer of the same player-turn
    (`undo`: the undoer, then the writer it undid) and pushes that took the head of the queue from
    another writer's order (`displace`); a writer undoing its own order (`self_undo`).

    Orders taken off are matched by name without the flags (a governance change flips them on the
    same order); orders put in and the head are compared with them (a muster pick of the same unit
    type as the order it goes in front of is another order)."""
    out = {'writes': defaultdict(lambda: [0, 0]), 'ops': defaultdict(int), 'city_turns': 0, 'multi': 0,
           'multi_sets': defaultdict(int), 'undo': defaultdict(int), 'displace': defaultdict(int),
           'self_undo': defaultdict(int)}
    live = defaultdict(list)  # (window, p, city) -> [[writer, name]] pushed this player-turn, still queued
    writers = defaultdict(set)  # (window, p, city) -> writers that changed the queue
    for e in events:
        a = e.get('alts') or {}
        w, op = e.get('choice'), e.get('why')
        out['writes'][w][0] += 1
        out['ops'][op] += 1
        if not e.get('value'):
            continue
        out['writes'][w][1] += 1
        key = (e['t'] + (0 if a.get('active') else 1), e.get('p'), a.get('city'))
        writers[key].add(w)
        before, after = a.get('before', []), a.get('after', [])
        mine = live[key]

        def latest(k):
            """The latest push still queued of an order named `k` (without the flags)."""
            for i in range(len(mine) - 1, -1, -1):
                if order_key(mine[i][1]) == k:
                    return i
            return None

        # The orders taken off: whose push they undo.
        for k in multiset_minus([order_key(x) for x in before], [order_key(x) for x in after]):
            i = latest(k)
            if i is not None:
                if mine[i][0] == w:
                    out['self_undo'][w] += 1
                else:
                    out['undo'][(w, mine[i][0])] += 1
                del mine[i]
        if op in ORDER_REMOVALS:
            continue
        # The orders put in: those the write named (a nested write's are its own events).
        named = set(x for x in a.get('order', '').split(',') if x)
        added = [x for x in multiset_minus(after, before) if not named or order_key(x).split('/', 1)[0] in named]
        # The head taken from another writer's order still queued.
        if before and after and before[0] != after[0] and after[0] in added and before[0] in after:
            i = latest(order_key(before[0]))
            if i is not None and mine[i][0] != w:
                out['displace'][(w, mine[i][0])] += 1
        mine.extend([w, x] for x in added)
    out['city_turns'] = len(writers)
    for ws in writers.values():
        if len(ws) > 1:
            out['multi'] += 1
            out['multi_sets']['+'.join(sorted(ws))] += 1
    return out


def merge_order_conflicts(total, one):
    for w, (n, ch) in one['writes'].items():
        total['writes'][w][0] += n
        total['writes'][w][1] += ch
    for k in ('ops', 'multi_sets', 'undo', 'displace', 'self_undo'):
        for kk, n in one[k].items():
            total[k][kk] += n
    total['city_turns'] += one['city_turns']
    total['multi'] += one['multi']


def collect(directory):
    json_files = sorted(glob.glob(os.path.join(directory, 'seed_*.json')) +
                        glob.glob(os.path.join(directory, 'seed[0-9]*.json')))
    # Deduplicate while preserving order
    seen = set()
    uniq_jsons = []
    for p in json_files:
        if p not in seen:
            seen.add(p)
            uniq_jsons.append(p)
    if not uniq_jsons:
        raise SystemExit(f'no seed json files found in {directory}')

    n_games = len(uniq_jsons)
    civ_games = 0
    total_turns = 0

    # Snapshots keyed by turn string -> list of alive non-barb civ rows
    snap_rows = defaultdict(list)
    snap_all_rows = defaultdict(list)  # including dead, non-barb
    world_snaps = defaultdict(list)

    # Telemetry aggregate accumulators across all non-barb civs
    counts = defaultdict(lambda: defaultdict(lambda: [0, 0]))
    decisions = defaultdict(lambda: defaultdict(lambda: [0, 0]))
    whys = defaultdict(lambda: defaultdict(int))
    intent_time = defaultdict(lambda: defaultdict(int))

    # Event-level accumulators (from .jsonl)
    war_standings = defaultdict(int)
    raid_war_games = 0
    vassal_games = 0
    mil_state_games = 0
    caravan_games = 0
    muster_games = 0
    city_fell_barb = 0
    city_fell_civ = 0
    city_fell_classes = defaultdict(lambda: defaultdict(int))  # who -> class -> n
    preds = defaultdict(list)  # kind -> list of (pct, outcome_bool)
    sea_fights = 0
    drowned = 0
    landings = 0
    trips = defaultdict(int)

    # The city-fall cross-table: rows -> column -> n
    fall_rows = {k: dict.fromkeys(FALL_COLS, 0) for k in ('barb', 'barb_undefended', 'civ', 'civ_undefended')}
    barb_towns = 0
    host_falls = 0
    sieges = siege_new()
    relief = relief_new()
    # Raid wars, each with its cause and whether the party arrived
    raid_wars = []
    # The army census by the kind of war of the civ-game's war turns (rebuilt from the events):
    # class -> army key -> [count, sum]
    census_kind = {k: defaultdict(lambda: [0, 0]) for k in ('full', 'raid', 'mixed', 'unattributed')}
    census_kind_games = defaultdict(int)
    war_turns_rebuilt = [0, 0]  # player-turns in a war of conquest / in raid wars only
    war_turns_census = 0  # player-turns at war in the census
    # Writes to city orders and their conflicts within a player-turn ([11])
    order_writes = {'writes': defaultdict(lambda: [0, 0]), 'ops': defaultdict(int), 'city_turns': 0, 'multi': 0,
                    'multi_sets': defaultdict(int), 'undo': defaultdict(int), 'displace': defaultdict(int),
                    'self_undo': defaultdict(int)}
    order_games = 0

    for jpath in uniq_jsons:
        st = load_json_line(jpath)
        final_turn = st.get('final_turn', st.get('turns', 300))
        total_turns += final_turn

        snaps = st.get('snapshots', {})
        worlds = st.get('world_at', {})
        for t, w in worlds.items():
            world_snaps[int(t)].append(w)

        # Identify non-barbarian players from all snapshots
        civ_pids = set()
        barb_pids = set()
        team_of = {}  # player -> team (from the snapshots); ('barb', player) -> True
        for t, rows in snaps.items():
            ti = int(t)
            for r in rows:
                team_of[int(r['p'])] = r.get('team', int(r['p']))
                if r.get('barb'):
                    barb_pids.add(str(r['p']))
                    team_of[('barb', int(r['p']))] = True
                    continue
                civ_pids.add(str(r['p']))
                snap_all_rows[ti].append(r)
                if r.get('alive'):
                    snap_rows[ti].append(r)

        tel = st.get('telemetry', {})
        t_players = tel.get('players', {})
        game_has_raid_war = False
        game_has_vassal = False
        game_has_mil_state = False
        game_has_caravan = False
        game_has_muster = False

        for pid in sorted(civ_pids, key=int):
            civ_games += 1
            tp = t_players.get(pid, {})
            for cat, items in tp.get('counts', {}).items():
                for k, pair in items.items():
                    n, s = pair[0], pair[1]
                    counts[cat][k][0] += n
                    counts[cat][k][1] += s
            if tp.get('counts', {}).get('raid_war', {}).get('declared', [0, 0])[0] > 0:
                game_has_raid_war = True
            if tp.get('counts', {}).get('vassal', {}):
                game_has_vassal = True
            if tp.get('counts', {}).get('civic', {}).get('CIVIC_MILITARY_STATE', [0, 0])[0] > 0:
                game_has_mil_state = True
            if tp.get('counts', {}).get('muster', {}).get('ordered', [0, 0])[0] > 0:
                game_has_muster = True
            if tp.get('decisions', {}).get('caravan', {}).get('establish', [0, 0])[0] > 0:
                game_has_caravan = True

            for kind, items in tp.get('decisions', {}).items():
                for k, pair in items.items():
                    decisions[kind][k][0] += pair[0]
                    decisions[kind][k][1] += pair[1]
            for kind, items in tp.get('whys', {}).items():
                for k, n in items.items():
                    whys[kind][k] += n
            for kind, line in tp.get('timelines', {}).items():
                for i, (t0, val) in enumerate(line):
                    end = line[i + 1][0] if i + 1 < len(line) else final_turn
                    intent_time[kind][val] += max(0, end - t0)

        raid_war_games += int(game_has_raid_war)
        vassal_games += int(game_has_vassal)
        mil_state_games += int(game_has_mil_state)
        caravan_games += int(game_has_caravan)
        muster_games += int(game_has_muster)

        # Read matching .jsonl if present
        epath = jpath[:-5] + '.jsonl'
        if os.path.exists(epath):
            events = []
            writes = []
            city_battles = []
            counted_falls = []
            relief_decisions = []
            with open(epath) as ef:
                for line in ef:
                    line = line.strip()
                    if not line:
                        continue
                    e = json.loads(line)
                    et = e.get('e')
                    if et in ('war', 'peace', 'raid_war', 'raid_war_end', 'civ_died') or (
                            et == 'decision' and e.get('kind') == 'raid_war'):
                        events.append(e)
                    if et == 'decision' and e.get('kind') == 'alloc' and e.get('choice') == 'relieve':
                        if str(e.get('p')) in civ_pids:
                            relief_decisions.append(e)
                        continue
                    if et == 'decision' and e.get('kind') == 'order_write':
                        if str(e.get('p')) in civ_pids:
                            writes.append(e)
                        continue
                    if et == 'war':
                        war_standings[e.get('standing', 'unknown')] += 1
                    elif et == 'prediction':
                        preds[e['kind']].append({k: e.get(k) for k in ('pct', 'outcome', 'acted', 'horizon')})
                    elif et == 'city_fell':
                        p = str(e.get('p'))
                        if p in barb_pids or (p not in civ_pids and not e.get('research') and not e.get('gold')):
                            barb_towns += 1  # a barbarian town (its owner has no research and no gold)
                            continue
                        if p not in civ_pids or e.get('owner_host') or e.get('host'):
                            host_falls += 1
                            continue
                        who = 'barb' if e.get('barb') else 'civ'
                        if who == 'barb':
                            city_fell_barb += 1
                        else:
                            city_fell_civ += 1
                        counted_falls.append(e)
                        f = fall_facts(e)
                        add_fall(fall_rows[who], f)
                        if f['undefended']:
                            add_fall(fall_rows[who + '_undefended'], f)
                        # The autopsy's first-match classes, with `empty` before `army_away`
                        if f['undefended']:
                            cls = 'empty'
                        elif f['outclassed']:
                            cls = 'outclassed'
                        elif e.get('captor_near_str', 0) > 0 and sum(strength(e.get(k)) for k in BEYOND) > e.get('captor_near_str', 0):
                            cls = 'army_away'
                        else:
                            cls = 'thin'
                        city_fell_classes[who][cls] += 1
                    elif et == 'battle':
                        if e.get('city') and str(e.get('vs')) in civ_pids:
                            city_battles.append(e)
                    elif et == 'sea_fight':
                        sea_fights += 1
                        drowned += e.get('drowned_att', 0) + e.get('drowned_def', 0)
                    elif et == 'trip':
                        trips[e.get('outcome', 'other')] += 1
                        if e.get('outcome') == 'landing':
                            landings += 1
            raid_wars.extend(raid_war_arrivals(events))
            siege_facts(sieges, city_battles, counted_falls, barb_pids)
            relief_facts(relief, relief_decisions, counted_falls)
            if writes:
                order_games += 1
                merge_order_conflicts(order_writes, order_conflicts(writes))
            # The census by the kind of war: each civ-game's war player-turns rebuilt from the events
            armies = {int(pid): t_players.get(pid, {}).get('counts', {}).get('army', {}) for pid in civ_pids}
            census_turns = {p: a.get('war_city', [0, 0])[0] + a.get('peace_city', [0, 0])[0] for p, a in armies.items()}
            rebuilt = war_turns(events, team_of, census_turns, final_turn)
            for p, a in armies.items():
                f, r = rebuilt.get(p, (0, 0))
                war_turns_rebuilt[0] += f
                war_turns_rebuilt[1] += r
                at_war = a.get('war_city', [0, 0])[0]
                war_turns_census += at_war
                if not at_war:
                    continue
                if abs(at_war - f - r) > max(CENSUS_REBUILT_SLACK, at_war // 20):
                    cls = 'unattributed'
                else:
                    cls = 'mixed' if f and r else 'full' if f else 'raid' if r else 'unattributed'
                census_kind_games[cls] += 1
                for k, pair in a.items():
                    census_kind[cls][k][0] += pair[0]
                    census_kind[cls][k][1] += pair[1]

    # Pick canonical checkpoint turns present
    avail_turns = sorted(snap_rows.keys())
    checkpoints = [t for t in (100, 200, 300) if t in snap_rows]
    if not checkpoints:
        checkpoints = avail_turns[-3:]

    def snap_avg(t, key):
        rows = snap_rows.get(t, [])
        return mean([r.get(key, 0) for r in rows if r.get(key) is not None])

    def snap_pct(t, pred_fn):
        rows = snap_rows.get(t, [])
        return pct(sum(1 for r in rows if pred_fn(r)), len(rows))

    def c_n(cat, k):
        return counts[cat][k][0]

    def c_s(cat, k):
        return counts[cat][k][1]

    def d_n(kind, k):
        return decisions[kind][k][0]

    # Build structured summary
    summary = {
        'meta': {
            'games': n_games,
            'civ_games': civ_games,
            'mean_final_turn': round(total_turns / max(1, n_games), 1),
            'checkpoints': checkpoints,
        },
        'snapshots': {},
        'world': {},
        'counts': {cat: {k: v for k, v in items.items()} for cat, items in counts.items()},
        'decisions': {kind: {k: v for k, v in items.items()} for kind, items in decisions.items()},
        'whys': {kind: dict(items) for kind, items in whys.items()},
        'intent_time': {kind: dict(items) for kind, items in intent_time.items()},
        'war_standings': dict(war_standings),
        'city_fell': {
            'barb': city_fell_barb,
            'civ': city_fell_civ,
            'classes': {k: dict(v) for k, v in city_fell_classes.items()},
            'cross': fall_rows,
            'barb_towns': barb_towns,
            'host': host_falls,
        },
        'sieges': sieges,
        'relief': {who: {'sieges': r['sieges'], 'no_soldier': r['no_soldier'], 'by_reach': r['by_reach'], 'why': dict(r['why'])} for who, r in relief.items()},
        'raid_wars': {
            'declared': len(raid_wars),
            'arrived': sum(1 for w in raid_wars if w['arrived']),
            'set_out': sum(1 for w in raid_wars if w['set_out']),
            'shared': sum(1 for w in raid_wars if w['shared']),
            'by_cause': {c: {'n': sum(1 for w in raid_wars if w['cause'] == c),
                             'arrived': sum(1 for w in raid_wars if w['cause'] == c and w['arrived'])}
                         for c in sorted({w['cause'] for w in raid_wars})},
            'turns_to_arrive': [w['arrived_t'] - w['t'] for w in raid_wars if w['arrived']],
        },
        'census': {
            'kinds': {k: {kk: list(vv) for kk, vv in v.items()} for k, v in census_kind.items()},
            'kind_games': dict(census_kind_games),
            'war_turns_rebuilt': {'full': war_turns_rebuilt[0], 'raid_only': war_turns_rebuilt[1]},
            'war_turns_census': war_turns_census,
        },
        'game_coverage': {
            'raid_war_games': raid_war_games,
            'vassal_games': vassal_games,
            'mil_state_games': mil_state_games,
            'caravan_games': caravan_games,
            'muster_games': muster_games,
        },
        'naval': {
            'sea_fights': sea_fights,
            'drowned': drowned,
            'landings': landings,
            'trips': dict(trips),
        },
        'calibration': {},
        'order_writes': {
            'games': order_games,
            'civ_games': civ_games,
            'writes': {k: list(v) for k, v in order_writes['writes'].items()},
            'ops': dict(order_writes['ops']),
            'city_turns': order_writes['city_turns'],
            'multi': order_writes['multi'],
            'multi_sets': dict(order_writes['multi_sets']),
            'undo': {f'{a}>{b}': n for (a, b), n in order_writes['undo'].items()},
            'displace': {f'{a}>{b}': n for (a, b), n in order_writes['displace'].items()},
            'self_undo': dict(order_writes['self_undo']),
        },
    }

    for t in checkpoints:
        rows = snap_rows[t]
        wrows = world_snaps.get(t, [])
        summary['snapshots'][str(t)] = {
            'alive_civs_per_game': round(len(rows) / max(1, n_games), 2),
            'cities': round(snap_avg(t, 'cities'), 2),
            'pop': round(snap_avg(t, 'pop'), 1),
            'workers': round(snap_avg(t, 'workers'), 2),
            'impr': round(snap_avg(t, 'impr'), 1),
            'impr_per_city': round(sum(r.get('impr', 0) for r in rows) / max(1, sum(r.get('cities', 0) for r in rows)), 2),
            'techs': round(snap_avg(t, 'techs'), 1),
            'research': round(snap_avg(t, 'research'), 1),
            'pct': round(snap_avg(t, 'pct'), 1),
            'maint': round(snap_avg(t, 'maint'), 1),
            'ucost': round(snap_avg(t, 'ucost'), 1),
            'civ_upkeep': round(snap_avg(t, 'civ_upkeep'), 1),
            'commerce': round(snap_avg(t, 'commerce'), 1),
            'unhappy_cities': round(snap_avg(t, 'unhappy_cities'), 2),
            'governed_pct': round(snap_pct(t, lambda r: r.get('governed')), 1),
            'vassal_pct': round(snap_pct(t, lambda r: r.get('vassal')), 1),
            'mil': round(snap_avg(t, 'mil'), 1),
            'soldiers': round(snap_avg(t, 'soldiers'), 1),
            'soldiers_counted': round(snap_avg(t, 'soldiers_counted'), 1),
            'over_allowance_pct': round(snap_pct(t, lambda r: r.get('soldiers_counted', 0) > 35), 1),
            'commissions': round(snap_avg(t, 'commissions'), 2),
            'guards': round(snap_avg(t, 'guards'), 1),
            'promo_ready': round(snap_avg(t, 'promo_ready'), 2),
            'routes_open': round(snap_avg(t, 'routes_open'), 2),
            'routes_domestic': round(snap_avg(t, 'routes_domestic'), 2),
            'routes_foreign': round(snap_avg(t, 'routes_foreign'), 2),
            'route_limit': round(snap_avg(t, 'route_limit'), 2),
            'route_fill_pct': round(pct(sum(r.get('routes_open', 0) for r in rows), sum(r.get('route_limit', 0) for r in rows)), 1),
            'caravans_idle': round(snap_avg(t, 'caravans_idle'), 2),
            'caravans_route': round(snap_avg(t, 'caravans_route'), 2),
            'trade_yield': round(snap_avg(t, 'trade_yield'), 1),
            'arcane': round(snap_avg(t, 'arcane'), 2),
            'arcane_mages': round(snap_avg(t, 'arcane_mages'), 2),
            'arcane_archmages': round(snap_avg(t, 'arcane_archmages'), 2),
            'mana_raw': round(snap_avg(t, 'mana_raw'), 2),
            'mana_types': round(snap_avg(t, 'mana_types'), 2),
            'world_spell_pct': round(snap_pct(t, lambda r: r.get('world_spell')), 1),
            'world_rituals': round(snap_avg(t, 'world_rituals'), 2),
            'ships': round(snap_avg(t, 'ships'), 2),
            'overseas': round(snap_avg(t, 'overseas'), 2),
            'path_res': round(mean([r['path_res'] for r in rows if r.get('path_res', -1) >= 0]), 1),
            'lost_barb': round(snap_avg(t, 'lost_barb'), 2),
            'lost_civ': round(snap_avg(t, 'lost_civ'), 2),
            'taken_civ': round(snap_avg(t, 'taken_civ'), 2),
            'taken_barb': round(snap_avg(t, 'taken_barb'), 2),
        }
        if wrows:
            tp = sum(w.get('team_pairs', 0) for w in wrows)
            ob = sum(w.get('open_border_pairs', 0) for w in wrows)
            summary['world'][str(t)] = {
                'armageddon': round(mean([w.get('armageddon', 0) for w in wrows]), 1),
                'war_pairs': round(mean([w.get('war_pairs', 0) for w in wrows]), 2),
                'open_border_pct': round(pct(ob, tp), 1),
                'religions': round(mean([w.get('religions', 0) for w in wrows]), 1),
            }

    # Final-turn cumulative arcane stats across all non-barb civs (alive or dead)
    last_t = max(snap_all_rows.keys())
    last_all = snap_all_rows[last_t]
    summary['arcane_final'] = {
        'made': sum(r.get('arcane_made', 0) for r in last_all),
        'lost': sum(r.get('arcane_lost', 0) for r in last_all),
        'lost_alone': sum(r.get('arcane_lost_alone', 0) for r in last_all),
        'upgraded': sum(r.get('arcane_upgraded', 0) for r in last_all),
        'turns': sum(r.get('arcane_turns', 0) for r in last_all),
        'ready_turns': sum(r.get('arcane_ready_turns', 0) for r in last_all),
        'mage_turns': sum(r.get('arcane_mage_turns', 0) for r in last_all),
    }

    # Calibration: yes/no gates as alarms, probabilities as reliability tables by tenth on the
    # acted and declined slices (calibration.py's measures).
    for kind, items in sorted(preds.items()):
        s = cal.summarize(items)
        if not s['n']:
            continue
        entry = {
            'n': s['n'],
            'pred_pct': round(s['mean_pct'], 1),
            'obs_pct': round(s['observed'], 1),
            'brier': round(s['brier'], 4),
            'skill': round(s['skill'], 3) if s['skill'] is not None else None,
            'gate': cal.is_gate(items),
        }
        if entry['gate']:
            entry['alarm'] = cal.alarm(items)
        else:
            entry['slices'] = {label: cal.summarize(es) for label, es in cal.acted_slices(items)}
        summary['calibration'][kind] = entry

    return summary


def census_row(label, army, state):
    """One row of the army census: unit-turns, the share by place, the share outside cities and
    enemy land (idle@war's places) and how many of those moved that turn."""
    tot = sum(army.get(f'{state}_{k}', [0, 0])[1] for k in PLACES)
    places = ' '.join(fmt_share(army.get(f'{state}_{k}', [0, 0])[1], tot) for k in PLACES)
    idle = sum(army.get(f'{state}_{k}', [0, 0])[1] for k in ('home', 'other'))
    still = sum(army.get(f'{state}_{k}_still', [0, 0])[1] for k in ('home', 'other'))
    moved = fmt_share(idle - still, idle)
    return f"    {label:<36} {tot:>10} {places} | {fmt_share(idle, tot)} {moved}"


def fmt_share(a, b):
    return f"{pct(a, b):6.1f}%" if b else '      -'


def census_lines(s, army):
    """The army census at war and at peace, then at war by the kind of war of the civ-game."""
    lines = ["  Army census (land military at the end of each turn; unit-turns by place; outside: outside cities and",
             "  enemy land, idle@war's places; moved: the share of those that spent movement that turn):",
             f"    {'':<36} {'unit-turns':>10} {'city':>7} {'home':>7} {'enemy':>7} {'other':>7} | {'outside':>7} {'moved':>7}",
             census_row('at war', army, 'war'),
             census_row('at peace', army, 'peace')]
    cen = s.get('census')
    if cen:
        names = {'full': 'full wars only', 'raid': 'raid wars only', 'mixed': 'both kinds', 'unattributed': 'not rebuilt'}
        for k in ('full', 'raid', 'mixed', 'unattributed'):
            n = cen['kind_games'].get(k, 0)
            if n:
                lines.append(census_row(f"  {names[k]} ({n} civ-games)", cen['kinds'][k], 'war'))
        rb = cen['war_turns_rebuilt']
        lines.append("    The census keys only war or peace, not the kind of war, so raid wars are apart by civ-game, its war")
        lines.append("    player-turns rebuilt from the war/peace/raid_war events. Not rebuilt: more than "
                     f"{CENSUS_REBUILT_SLACK} turns off the census, mostly")
        lines.append("    crusade Hosts (players brought alive at war, with no `war` event). Raid wars only: "
                     f"{pct(rb['raid_only'], rb['full'] + rb['raid_only']):.1f}% of the")
        lines.append(f"    {rb['full'] + rb['raid_only']} war player-turns rebuilt (the census counts {cen['war_turns_census']}).")
    return lines


FALL_HEADS = ('cities', 'undefended', 'outclassed', 'near > captor', 'near+beyond > captor', 'some near')


def fall_table_lines(cf, ng):
    """The city falls crossed (docs/AI_ARCHITECTURE.md, section 1.2): by captor, undefended at the
    first engagement, outclassed, the owner's strength near / near and beyond against the captor's
    within 2 plots, some of the owner's military near."""
    rows = cf.get('cross')
    if not rows:
        return []
    lines = ["  City falls crossed (owner: the civilization that lost it; strength: the rules' contribution value; near: within",
             "  5 plots outside the city; beyond: its other cities, home field and abroad; captor: the captor's within 2 plots):",
             f"    {'':<26} {FALL_HEADS[0]:<15} {FALL_HEADS[1]:>10} {FALL_HEADS[2]:>10} {FALL_HEADS[3]:>13} {FALL_HEADS[4]:>27} {FALL_HEADS[5]:>9}"]
    for key, label in (('barb', 'taken by barbarians'), ('barb_undefended', '... of which undefended'),
                       ('civ', 'taken by civilizations'), ('civ_undefended', '... of which undefended')):
        r = rows[key]
        cities = f"{r['n']} ({r['n'] / max(1, ng):.1f}/game)" if key in ('barb', 'civ') else str(r['n'])
        barb = key.startswith('barb')
        allm = str(r['all_more']) if barb else f"{r['all_more']} ({r['all_more_outclassed']} outclassed)"
        lines.append(f"    {label:<26} {cities:<15} {r['undefended']:>10} {'--' if barb else r['outclassed']:>10} "
                     f"{r['near_more']:>13} {allm:>27} {r['some_near']:>9}")
    tot = rows['barb']['n'] + rows['civ']['n']
    more = rows['barb']['all_more'] + rows['civ']['all_more']
    near = rows['barb']['near_more'] + rows['civ']['near_more']
    lines.append(f"    Also {cf.get('barb_towns', 0)} barbarian towns taken, not counted"
                 + (f", and {cf['host']} falls of or to crusade Hosts" if cf.get('host') else "")
                 + f". In {more} of {tot} falls ({pct(more, tot):.0f}%) the owner had more strength outside the city than the captor had at it; in {near}, near alone.")
    return lines


def order_conflict_total(ow):
    return sum(ow.get('undo', {}).values()) + sum(ow.get('displace', {}).values())


def order_write_lines(ow):
    """[11]: the writes to city orders by writer, and their conflicts within a player-turn."""
    lines = ["\n[11] CITY ORDERS: WRITERS & CONFLICTS (order_write decisions; a player-turn: a city's writes between two of its",
             "     productions; undo / displace: the first writer undid / took the head from the second's order of that player-turn)"]
    if not ow or not ow.get('games'):
        lines.append("  (no order_write events found)")
        return lines
    cg = max(1, ow.get('civ_games', 0))
    tot = sum(v[0] for v in ow['writes'].values())
    lines.append(f"  Writes (total, changed):   {tot}: " + ", ".join(
        f"{w} {v[0]} ({v[1]})" for w, v in sorted(ow['writes'].items(), key=lambda kv: -kv[1][0])))
    lines.append("  Operations:                " + ", ".join(f"{k} {n}" for k, n in sorted(ow['ops'].items(), key=lambda kv: -kv[1])))
    ct, mu = ow['city_turns'], ow['multi']
    lines.append(f"  City player-turns written: {ct}; by more than one writer {mu} ({pct(mu, ct):.1f}%)"
                 + (": " + ", ".join(f"{k} {n}" for k, n in sorted(ow['multi_sets'].items(), key=lambda kv: -kv[1])[:8]) if mu else ""))
    conflicts = order_conflict_total(ow)
    lines.append(f"  Conflicts (/civ-game):     {conflicts} ({conflicts / cg:.2f}): undone {sum(ow['undo'].values())}, "
                 f"head taken {sum(ow['displace'].values())}")
    pairs = sorted(set(ow['undo']) | set(ow['displace']), key=lambda k: -(ow['undo'].get(k, 0) + ow['displace'].get(k, 0)))
    if pairs:
        lines.append(f"    {'writer > the writer it undid':<36} {'undone':>7} {'head':>7}")
        for k in pairs:
            lines.append(f"    {k:<36} {ow['undo'].get(k, 0):>7} {ow['displace'].get(k, 0):>7}")
    if ow['self_undo']:
        lines.append("  Own order undone:          " + ", ".join(f"{k} {n}" for k, n in sorted(ow['self_undo'].items(), key=lambda kv: -kv[1])))
    return lines


def print_report(s, base=None):
    m = s['meta']
    ng = m['games']
    cg = max(1, m['civ_games'])
    cps = [str(t) for t in m['checkpoints']]
    snaps = s['snapshots']
    counts = s['counts']
    decs = s['decisions']
    cov = s['game_coverage']

    def c_n(cat, k):
        return counts.get(cat, {}).get(k, [0, 0])[0]

    def c_s(cat, k):
        return counts.get(cat, {}).get(k, [0, 0])[1]

    def c_sum(cat):
        return sum(v[0] for v in counts.get(cat, {}).values())

    def d_n(kind, k):
        return decs.get(kind, {}).get(k, [0, 0])[0]

    def fmt_cp(key, suffix=''):
        return ' / '.join(f"{snaps[t][key]}{suffix}" for t in cps)

    flags = []

    print(f"=== CORE SUBSYSTEM VITAL SIGNS ({ng} games, {m['civ_games']} civ-games, checkpoints T{'/T'.join(cps)}) ===")

    # 1. Economy, Workers & Land
    fin = s['intent_time'].get('finance', {})
    fin_tot = max(1, sum(fin.values()))
    builds_tot = c_sum('build')
    died_disb = c_n('died', 'disbanded')
    died_comb = c_n('died', 'combat')
    print("\n[1] ECONOMY, WORKERS & LAND (T" + "/T".join(cps) + ")")
    print(f"  Cities / Pop:              {fmt_cp('cities')}  |  pop {fmt_cp('pop')}")
    print(f"  Workers / Impr per city:   {fmt_cp('workers')}  |  impr/city {fmt_cp('impr_per_city')}")
    print(f"  Research / Slider %:       {fmt_cp('research')}  |  slider {fmt_cp('pct', '%')}")
    print(f"  Maint / UnitCost / Comm:   {fmt_cp('maint')} / {fmt_cp('ucost')} / {fmt_cp('commerce')}")
    print(f"  Finance turns:             ok {pct(fin.get('ok',0), fin_tot):.1f}%, losing {pct(fin.get('losing_gold',0), fin_tot):.1f}%, support_heavy {pct(fin.get('support_heavy',0), fin_tot):.1f}%, deficit {pct(fin.get('structural_deficit',0), fin_tot):.1f}%")
    print(f"  Worker builds / civ-game:  {builds_tot/cg:.1f}  |  disbanded {died_disb/cg:.2f} vs combat losses {died_comb/cg:.1f}")
    print(f"  Path resource readiness:   {fmt_cp('path_res', '%')}  |  unhappy cities {fmt_cp('unhappy_cities')}")
    top_builds = sorted(counts.get('build', {}).items(), key=lambda kv: -kv[1][0])[:6]
    if top_builds:
        print("  Top builds (/civ-game):    " + ", ".join(f"{short(k)} {v[0]/cg:.1f}" for k, v in top_builds))
    if snaps[cps[-1]]['impr_per_city'] < 4.5:
        flags.append(f"LAND: low improvements/city at T{cps[-1]} ({snaps[cps[-1]]['impr_per_city']})")
    if pct(fin.get('structural_deficit', 0), fin_tot) > 10.0:
        flags.append(f"FINANCE: structural_deficit {pct(fin.get('structural_deficit',0), fin_tot):.1f}% of turns")

    # 2. Governance & Civics
    civics = counts.get('civic', {})
    revs = c_n('revolution', 'n')
    anarchy = c_s('revolution', 'n')
    print("\n[2] GOVERNANCE & CIVICS (Two Ways to Grow)")
    print(f"  Governed civs %:           {fmt_cp('governed_pct', '%')}  |  revolutions {revs/cg:.2f}/civ-game ({anarchy/cg:.1f} anarchy turns)")
    gov_civics = ['CIVIC_CITY_STATES', 'CIVIC_ARISTOCRACY', 'CIVIC_GOD_KING', 'CIVIC_THEOCRACY', 'CIVIC_REPUBLIC', 'CIVIC_MAGOCRACY']
    print("  Govt adoptions (total):    " + ", ".join(f"{short(c)} {civics.get(c,[0,0])[0]}" for c in gov_civics))
    top_civics = sorted(civics.items(), key=lambda kv: -kv[1][0])[:8]
    print("  Top civics adopted:        " + ", ".join(f"{short(k)} {v[0]}" for k, v in top_civics))
    non_gov_adopts = sum(civics.get(c, [0, 0])[0] for c in ('CIVIC_THEOCRACY', 'CIVIC_REPUBLIC', 'CIVIC_MAGOCRACY'))
    if non_gov_adopts == 0:
        flags.append("CIVICS: AI never adopted Theocracy, Republic, or Magocracy in any game")

    # 3. Vassals, Puppets & Mandates
    v_cnt = counts.get('vassal', {})
    cv_dec = decs.get('capture_vassal', {})
    print("\n[3] VASSALS, PUPPETS & MANDATES")
    print(f"  Games with any vassal:     {cov['vassal_games']}/{ng} ({pct(cov['vassal_games'], ng):.0f}%)  |  vassal civs %: {fmt_cp('vassal_pct', '%')}")
    print(f"  Events (total):            became {v_cnt.get('became',[0,0])[0]}, capitulated {v_cnt.get('capitulated',[0,0])[0]}, formed_own {v_cnt.get('formed',[0,0])[0]}, formed_capture {v_cnt.get('formed_capture',[0,0])[0]}, given {v_cnt.get('given',[0,0])[0]}, absorbed {v_cnt.get('absorbed',[0,0])[0]}")
    print(f"  capture_vassal decisions:  " + (", ".join(f"{k}:{v[0]}" for k, v in sorted(cv_dec.items())) or "none"))
    vo_dec = decs.get('vassal_offer', {})
    print(f"  vassal_offer decisions:    " + (", ".join(f"{k}:{v[0]}" for k, v in sorted(vo_dec.items())) or "none"))
    if v_cnt.get('formed', [0, 0])[0] == 0:
        flags.append("VASSALS: AI formed 0 own-city vassals across all games")

    # 4. Muster, Commissions & Soldier Curve
    m_ord = c_n('muster', 'ordered')
    m_del = c_n('muster', 'delivered')
    m_wd = c_n('muster', 'withdrawn')
    m_dr = c_n('muster', 'dropped')
    cm_giv = c_n('commission', 'given')
    cm_end = c_n('commission', 'ended')
    wp_s = c_n('waypoint', 'sent')
    wp_a = c_n('waypoint', 'arrived')
    wp_e = c_n('waypoint', 'ended')
    ms_adopts = civics.get('CIVIC_MILITARY_STATE', [0, 0])[0]
    print("\n[4] MUSTER, COMMISSIONS & SOLDIER UPKEEP CURVE")
    print(f"  Soldiers / Counted:        {fmt_cp('soldiers')}  |  counted {fmt_cp('soldiers_counted')}  |  >35 cap: {fmt_cp('over_allowance_pct', '%')}")
    print(f"  Military State adopted:    {ms_adopts} times ({cov['mil_state_games']}/{ng} games)  |  commissions held: {fmt_cp('commissions')} (given {cm_giv}, ended {cm_end})")
    print(f"  Muster picks (total):      ordered {m_ord}, delivered {m_del} ({pct(m_del, m_ord):.1f}%), withdrawn {m_wd} ({pct(m_wd, m_ord):.1f}%), dropped {m_dr} ({cov['muster_games']}/{ng} games)")
    print(f"  Waypoints (total):         sent {wp_s}, arrived {wp_a} ({pct(wp_a, wp_s):.1f}%), ended {wp_e}")
    if m_ord > 0 and pct(m_del, m_ord) < 40.0:
        flags.append(f"MUSTER: low delivery rate ({pct(m_del, m_ord):.1f}% delivered, {pct(m_wd, m_ord):.1f}% withdrawn)")
    if ms_adopts == 0:
        flags.append("MUSTER: Military State never adopted (curve may rarely bind or civic undervalued)")

    # 5. Raids, Raid Wars & Casus Belli
    rw_dec = c_n('raid_war', 'declared')
    rw_gold = c_s('raid_war', 'gold')
    rw_gold_n = c_n('raid_war', 'gold')
    rwe = counts.get('raid_war_end', {})
    rwe_tot = sum(v[0] for v in rwe.values())
    r_ord = c_n('raid', 'order')
    r_drv = c_n('raid', 'driven_off')
    r_str = c_n('raid', 'stripped')
    sally_w = c_n('raid_sally', 'won')
    sally_l = c_n('raid_sally', 'lost')
    sally_e = c_n('raid_sally', 'even')
    rt_ov = c_n('raid_take', 'overrun')
    rt_co = c_n('raid_take', 'contested')
    rt_gold = c_s('raid_take', 'overrun') + c_s('raid_take', 'contested')
    ws = s['war_standings']
    print("\n[5] RAIDS, RAID WARS & CASUS BELLI")
    print(f"  Raid wars declared:        {rw_dec} ({rw_dec/ng:.2f}/game, {cov['raid_war_games']}/{ng} games)")
    if rwe_tot:
        end_str = ", ".join(f"{k} {v[0]} ({pct(v[0], rwe_tot):.0f}%)" for k, v in sorted(rwe.items(), key=lambda kv: -kv[1][0]))
        mean_dur = sum(v[1] for v in rwe.values()) / rwe_tot
        print(f"  Raid war endings:          {end_str} | mean {mean_dur:.1f} turns")
    print(f"  Raid orders / takes:       orders {r_ord}, driven_off {r_drv}, stripped {r_str} | takes: overrun {rt_ov}, contested {rt_co} ({rt_gold} gold; {rw_gold} in raid wars)")
    print(f"  Guard sallies:             won {sally_w}, lost {sally_l}, even {sally_e}")
    print(f"  Conquest war standings:    " + (", ".join(f"{k} {v}" for k, v in sorted(ws.items(), key=lambda kv: -kv[1])) or "none"))
    rws = s.get('raid_wars')
    if rws and rws['declared']:
        bc = rws['by_cause']

        def cause(c):
            v = bc.get(c, {'n': 0, 'arrived': 0})
            return v['n'], v['arrived']

        esc = [cause(c) for c in ESCALATION]
        esc_n, esc_a = sum(n for n, _ in esc), sum(a for _, a in esc)
        rest = [c for c in bc if c not in ('quiet', 'peace') + ESCALATION]
        tta = sorted(rws['turns_to_arrive'])
        print(f"  Raid wars by arrival:      {rws['declared']} declared; quiet {cause('quiet')[0]} (party arrived in {cause('quiet')[1]}), "
              f"peace {cause('peace')[0]} (arrived in {cause('peace')[1]}), escalation {esc_n} (arrived in {esc_a}; "
              + ", ".join(f"{c} {cause(c)[0]}" for c in ESCALATION) + ")"
              + "".join(f", {c} {cause(c)[0]} (arrived in {cause(c)[1]})" for c in rest))
        print(f"                             party arrived in {rws['arrived']} of {rws['declared']} ({pct(rws['arrived'], rws['declared']):.0f}%); "
              f"set out at the declaration in {rws['set_out']}"
              + (f"; turns to arrive: median {tta[len(tta) // 2]}" if tta else "")
              + (f"; {rws['shared']} more open beside the one the party stood abroad for (not credited)"
                 if rws['shared'] else ""))
        if pct(rws['arrived'], rws['declared']) < 50.0:
            flags.append(f"RAIDS: the raiding party reached the enemy's land in {rws['arrived']} of {rws['declared']} raid wars "
                         f"({cause('quiet')[1]} of the {cause('quiet')[0]} quiet ones)")
    if rw_dec > 0 and rwe_tot > 0 and pct(rwe.get('quiet', [0, 0])[0], rwe_tot) > 40.0:
        flags.append(f"RAIDS: {pct(rwe.get('quiet',[0,0])[0], rwe_tot):.0f}% of raid wars ended quietly (parties failing to arrive/raid)")

    # 6. Armies, Squads, Engagements & Defense
    eng = counts.get('engage', {})
    n_eng = sum(v[0] for v in eng.values())
    eng_rounds = sum(v[1] for v in eng.values())
    att_u = sum(v[1] for v in counts.get('engage_slots', {}).values())
    def_u = sum(v[1] for v in counts.get('engage_slots_def', {}).values())
    eforce = counts.get('engage_force', {})
    ef_tot = max(1, sum(v[0] for v in eforce.values()))
    army = counts.get('army', {})
    war_tot = sum(army.get(f'war_{k}', [0, 0])[1] for k in ('city', 'home', 'enemy', 'other'))
    war_idle = sum(army.get(f'war_{k}', [0, 0])[1] for k in ('home', 'other'))
    war_still = sum(army.get(f'war_{k}_still', [0, 0])[1] for k in ('city', 'home', 'enemy', 'other'))
    cf = s['city_fell']
    print("\n[6] ARMIES, SQUADS, ENGAGEMENTS & DEFENSE")
    print(f"  Engagements (/civ-game):   {n_eng/cg:.1f} | taken {pct(eng.get('taken',[0,0])[0], n_eng):.1f}%, cleared {pct(eng.get('cleared',[0,0])[0], n_eng):.1f}%, repulsed {pct(eng.get('repulsed',[0,0])[0], n_eng):.1f}%, held {pct(eng.get('held',[0,0])[0], n_eng):.1f}%")
    print(f"  Squad fill (units/battle): att {att_u/max(1,n_eng):.2f} vs def {def_u/max(1,n_eng):.2f} | mean rounds {eng_rounds/max(1,n_eng):.2f}")
    print("  Attacker role mix:         " + ", ".join(f"{k} {pct(v[0], ef_tot):.1f}%" for k, v in sorted(eforce.items(), key=lambda kv: -kv[1][0])))
    print(f"  Army census @ war:         idle@war {pct(war_idle, war_tot):.1f}%, still {pct(war_still, war_tot):.1f}% | upgrades {c_sum('upgrade_to')/cg:.1f}/cg, promo_ready {fmt_cp('promo_ready')}")
    for line in census_lines(s, army):
        print(line)
    print(f"  City guards / falls:       guards {fmt_cp('guards')} | fell to barb {cf['barb']} ({cf['barb']/ng:.2f}/game), to civ {cf['civ']} ({cf['civ']/ng:.2f}/game)")
    for who in ('barb', 'civ'):
        cl = cf['classes'].get(who, {})
        if cl:
            tot = sum(cl.values())
            print(f"    fell to {who:<4} classes:    " + ", ".join(f"{k} {v} ({pct(v, tot):.0f}%)" for k, v in sorted(cl.items(), key=lambda kv: -kv[1])))
    for line in fall_table_lines(cf, ng):
        print(line)
    for line in siege_lines(s.get('sieges'), ng):
        print(line)
    for line in relief_lines(s.get('relief'), ng):
        print(line)
    if cf['barb'] / ng > 2.5:
        flags.append(f"DEFENSE: high barbarian city captures ({cf['barb']/ng:.2f}/game, {cf['barb']} total)")
    if pct(war_idle, war_tot) > 35.0:
        peace_tot = sum(army.get(f'peace_{k}', [0, 0])[1] for k in PLACES)
        peace_idle = sum(army.get(f'peace_{k}', [0, 0])[1] for k in ('home', 'other'))
        idle_still = sum(army.get(f'war_{k}_still', [0, 0])[1] for k in ('home', 'other'))
        flags.append(f"ARMIES: high idle@war share ({pct(war_idle, war_tot):.1f}% outside cities & enemy land; "
                     f"{100 - pct(idle_still, war_idle):.0f}% of those moved; {pct(peace_idle, peace_tot):.1f}% at peace)")
    if snaps[cps[-1]]['promo_ready'] > 1.0:
        flags.append(f"UNITS: {snaps[cps[-1]]['promo_ready']} unspent promotions per civ at T{cps[-1]}")

    # 7. Trade Caravans & Diplomacy Deals
    car = decs.get('caravan', {})
    deals_n = c_n('deal', 'n')
    dg = counts.get('deal_gave', {})
    print("\n[7] TRADE CARAVANS & DIPLOMACY DEALS")
    print(f"  Route fill (open/limit):   {fmt_cp('route_fill_pct', '%')}  (open {fmt_cp('routes_open')} / limit {fmt_cp('route_limit')}; foreign {fmt_cp('routes_foreign')})")
    print(f"  Trade yield / Caravans:    yield {fmt_cp('trade_yield')} | active {fmt_cp('caravans_route')}, idle {fmt_cp('caravans_idle')} ({cov['caravan_games']}/{ng} games)")
    print(f"  Caravan decisions:         ask {car.get('ask',[0,0])[0]}, refused {car.get('ask_refused',[0,0])[0]}, establish {car.get('establish',[0,0])[0]}, failed {car.get('establish_failed',[0,0])[0]}, cargo {car.get('cargo',[0,0])[0]}, attacked {car.get('attack',[0,0])[0]}")
    ob_str = " / ".join(f"{s['world'].get(t,{}).get('open_border_pct',0)}%" for t in cps)
    print(f"  Open borders / Deals:      OB pairs {ob_str} | deals {deals_n/cg:.1f}/cg (resources {dg.get('TRADE_RESOURCES',[0,0])[0]/cg:.1f}, OB {dg.get('TRADE_OPEN_BORDERS',[0,0])[0]/cg:.1f}, DP {dg.get('TRADE_DEFENSIVE_PACT',[0,0])[0]/cg:.2f})")
    if snaps[cps[-1]]['route_fill_pct'] < 50.0:
        flags.append(f"TRADE: low trade route utilization at T{cps[-1]} ({snaps[cps[-1]]['route_fill_pct']}%)")

    # 8. Magic, Casters & World Spells
    af = s['arcane_final']
    cast_ut = c_s('casters', 'unit_turns')
    cast_id = c_s('casters', 'idle_castable')
    print("\n[8] MAGIC, CASTERS & WORLD SPELLS")
    print(f"  Arcane / Mages / Archm:    {fmt_cp('arcane')}  |  mages {fmt_cp('arcane_mages')}  |  archmages {fmt_cp('arcane_archmages')}")
    print(f"  Arcane lifecycle (total):  made {af['made']}, upgraded {af['upgraded']}, lost {af['lost']} (alone {af['lost_alone']}, {pct(af['lost_alone'], af['lost']):.0f}%), ready-wait {pct(af['ready_turns'], af['turns']):.1f}% of turns")
    print(f"  Caster idle w/ spell:      {pct(cast_id, cast_ut):.1f}% ({cast_id}/{cast_ut} caster-turns)")
    print(f"  Mana (raw / types):        raw {fmt_cp('mana_raw')} | types {fmt_cp('mana_types')} | world spell {fmt_cp('world_spell_pct', '%')} | rituals {fmt_cp('world_rituals')}")
    if af['lost'] > 0 and pct(af['lost_alone'], af['lost']) > 35.0:
        flags.append(f"MAGIC: {pct(af['lost_alone'], af['lost']):.0f}% of arcane losses occurred unguarded outside cities")
    if cast_ut > 0 and pct(cast_id, cast_ut) > 40.0:
        flags.append(f"MAGIC: casters idle with a castable spell {pct(cast_id, cast_ut):.1f}% of caster-turns")

    # 9. Naval & Overseas
    nav = s['naval']
    print("\n[9] NAVAL & OVERSEAS")
    print(f"  Ships / Overseas cities:   ships {fmt_cp('ships')} | overseas {fmt_cp('overseas')}")
    print(f"  Naval events (total):      sea_fights {nav['sea_fights']} ({nav['sea_fights']/ng:.1f}/game), landings {nav['landings']}, drowned {nav['drowned']}")
    if nav['trips']:
        print("  Transport trips:           " + ", ".join(f"{k} {v}" for k, v in sorted(nav['trips'].items(), key=lambda kv: -kv[1])))

    # 10. Estimator Calibration
    calib = s['calibration']
    print("\n[10] ESTIMATOR CALIBRATION (prediction ledger; calibration.py --load DIR --slice acted for more)")
    gates = sorted(k for k, v in calib.items() if v.get('gate'))
    probs = sorted(k for k, v in calib.items() if not v.get('gate') and 'slices' in v)
    if gates:
        print("  Yes/no gates and alarms (every answer 0 or 100), read as alarms:")
        for line in cal.ALARM_LEGEND.split('\n'):
            print('    ' + line)
        print('    ' + cal.ALARM_HEAD)
        for k in gates:
            print('    ' + cal.alarm_line(k, calib[k]['alarm']))
    if probs:
        print("  Probabilities: reliability by tenth of the predicted pct (n, mean predicted, observed), acted and declined")
        print("  apart; the skill score (1 - Brier / Brier of the observed rate) is beside it, not the measure:")
    for k in probs:
        slices = list(calib[k]['slices'].items())
        print(f"  {k}: " + "; ".join(f"{label} N {sm['n']}" + (f" (void {sm['void']})" if sm['void'] else '') + " skill "
                                    + ('-' if sm.get('skill') is None else f"{sm['skill']:+.2f}")
                                    for label, sm in slices))
        for line in cal.reliability_lines(slices):
            print(line)
        # Flag the worst bin of the acted slice (or of all, for kinds that do not record it)
        judged = [(label, sm) for label, sm in slices if label in ('acted', 'all')]
        for label, sm in judged:
            bad = [b for b in sm.get('bins', []) if b['n'] >= FLAG_BIN_N and abs(b['observed'] - b['mean_pct']) >= FLAG_BIN_GAP]
            if bad:
                b = max(bad, key=lambda b: b['n'] * abs(b['observed'] - b['mean_pct']))
                flags.append(f"CALIBRATION: '{k}' ({label}) {b['bin']}%: predicted {b['mean_pct']:.0f}%, observed {b['observed']:.0f}% (n {b['n']})")
    if not calib:
        print("  (no prediction events found)")

    # 11. City Orders: Writers & Conflicts
    for line in order_write_lines(s.get('order_writes')):
        print(line)

    # World context
    if s['world']:
        ac_str = " / ".join(f"{s['world'].get(t,{}).get('armageddon',0)}" for t in cps)
        rel_str = " / ".join(f"{s['world'].get(t,{}).get('religions',0)}" for t in cps)
        wp_str = " / ".join(f"{s['world'].get(t,{}).get('war_pairs',0)}" for t in cps)
        print(f"\n[WORLD] Armageddon: {ac_str} | Religions: {rel_str} | Active war pairs: {wp_str}")

    # Flags summary
    print("\n=== AUTO-DETECTED FLAGS ===")
    if flags:
        for fl in flags:
            print(f"  ! {fl}")
    else:
        print("  (none)")

    if base:
        b_snaps = base.get('snapshots', {})
        last = cps[-1]
        if last in b_snaps and last in snaps:
            print(f"\n=== DELTA vs BASE (at T{last}) ===")
            keys = [
                ('cities', 'Cities'),
                ('pop', 'Pop'),
                ('workers', 'Workers'),
                ('impr_per_city', 'Impr/city'),
                ('techs', 'Techs'),
                ('research', 'Research/t'),
                ('pct', 'Slider %'),
                ('mil', 'Mil units'),
                ('route_fill_pct', 'Route fill %'),
                ('governed_pct', 'Governed %'),
                ('vassal_pct', 'Vassal %'),
                ('lost_barb', 'Lost to barb'),
                ('lost_civ', 'Lost to civ'),
                ('taken_civ', 'Taken civ'),
                ('arcane', 'Arcane'),
            ]
            for k, lbl in keys:
                cur = snaps[last].get(k, 0)
                old = b_snaps[last].get(k, 0)
                print(f"  {lbl:<16} {old:>8.2f} -> {cur:>8.2f} ({cur - old:+.2f})")
            b_cf = base.get('city_fell', {})
            b_ng = max(1, base.get('meta', {}).get('games', 1))
            print(f"  {'Fell barb/game':<16} {b_cf.get('barb',0)/b_ng:>8.2f} -> {cf['barb']/ng:>8.2f} ({cf['barb']/ng - b_cf.get('barb',0)/b_ng:+.2f})")
            print(f"  {'Fell civ/game':<16} {b_cf.get('civ',0)/b_ng:>8.2f} -> {cf['civ']/ng:>8.2f} ({cf['civ']/ng - b_cf.get('civ',0)/b_ng:+.2f})")
            b_ow, ow = base.get('order_writes'), s.get('order_writes')
            if b_ow and ow and b_ow.get('games') and ow.get('games'):
                old = order_conflict_total(b_ow) / max(1, b_ow.get('civ_games', 0))
                cur = order_conflict_total(ow) / max(1, ow.get('civ_games', 0))
                print(f"  {'Order conflicts':<16} {old:>8.2f} -> {cur:>8.2f} ({cur - old:+.2f})  (per civ-game)")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--load', help='directory of seed_*.json / seed_*.jsonl files')
    ap.add_argument('--bin', help='ffh binary (or directory containing it) to play games')
    ap.add_argument('--out', help='output directory when playing games')
    ap.add_argument('--seeds', default='1-16', help='seed list/ranges (default: 1-16)')
    ap.add_argument('--civs', type=int, default=6)
    ap.add_argument('--size', default='WORLDSIZE_STANDARD')
    ap.add_argument('--turns', type=int, default=300)
    ap.add_argument('--at', default='100,200,300')
    ap.add_argument('--jobs', type=int, default=max(1, (os.cpu_count() or 2)))
    ap.add_argument('--env', action='append', default=[], help='extra K=V env var')
    ap.add_argument('--json', help='write structured summary JSON here')
    ap.add_argument('--compare', help='optional baseline summary JSON to compare against')
    args = ap.parse_args()

    if args.bin:
        if not args.out:
            ap.error('--out is required with --bin')
        run_games(args)
        directory = args.out
    elif args.load:
        directory = args.load
    else:
        ap.error('pass --load DIR or --bin PATH --out DIR')

    summary = collect(directory)
    if args.json:
        with open(args.json, 'w') as f:
            json.dump(summary, f, indent=2)
    base = json.load(open(args.compare)) if args.compare else None
    print_report(summary, base)


if __name__ == '__main__':
    main()
