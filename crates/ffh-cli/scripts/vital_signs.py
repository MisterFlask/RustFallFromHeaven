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

Usage:
  vital_signs.py --load DIR [--json OUT.json] [--compare BASE.json]
  vital_signs.py --bin target/release/ffh --seeds 1-24 --turns 300 --out DIR [--jobs 2]
"""
import argparse
import glob
import json
import os
import subprocess
import sys
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor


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

    # Per-game raid war arrival check from jsonl events
    raid_wars_started = 0
    raid_wars_with_take = 0
    raid_wars_with_order = 0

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
        for t, rows in snaps.items():
            ti = int(t)
            for r in rows:
                if r.get('barb'):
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
            # Track raid wars in this game by (team, vs) intervals
            active_rw = {}  # (team, vs) -> {'order': bool, 'take': bool}
            with open(epath) as ef:
                for line in ef:
                    line = line.strip()
                    if not line:
                        continue
                    e = json.loads(line)
                    et = e.get('e')
                    if et == 'war':
                        war_standings[e.get('standing', 'unknown')] += 1
                    elif et == 'prediction':
                        if e.get('outcome') is not None:
                            preds[e['kind']].append((e['pct'], bool(e['outcome'])))
                    elif et == 'city_fell':
                        if str(e.get('p')) not in civ_pids or e.get('owner_host') or e.get('host'):
                            continue
                        who = 'barb' if e.get('barb') else 'civ'
                        if who == 'barb':
                            city_fell_barb += 1
                        else:
                            city_fell_civ += 1
                        # Classify like autopsy.py
                        def_n = e.get('def_n', 0)
                        captor_near = e.get('captor_near_str', 0)
                        power = e.get('power', 0)
                        cpower = e.get('captor_power', 0)
                        away = 0
                        for k in ('other_cities', 'home_field', 'abroad'):
                            v = e.get(k)
                            if isinstance(v, list) and len(v) >= 2:
                                away += v[1]
                        if def_n == 0 or e.get('siege_turn') is None:
                            cls = 'empty'
                        elif who == 'civ' and cpower > 0 and power < 0.60 * cpower:
                            cls = 'outclassed'
                        elif captor_near > 0 and away > captor_near:
                            cls = 'army_away'
                        else:
                            cls = 'thin'
                        city_fell_classes[who][cls] += 1
                    elif et == 'raid_war':
                        raid_wars_started += 1
                        key = (e.get('team'), e.get('vs'))
                        active_rw[key] = {'order': False, 'take': False}
                    elif et == 'raid_order':
                        for k, st_rw in active_rw.items():
                            # rough attribution if player is in raid war
                            st_rw['order'] = True
                    elif et == 'raid_take':
                        for k, st_rw in active_rw.items():
                            st_rw['take'] = True
                    elif et == 'raid_war_end':
                        key = (e.get('team'), e.get('vs'))
                        st_rw = active_rw.pop(key, None)
                        if st_rw:
                            if st_rw['order']:
                                raid_wars_with_order += 1
                            if st_rw['take']:
                                raid_wars_with_take += 1
                    elif et == 'sea_fight':
                        sea_fights += 1
                        drowned += e.get('drowned_att', 0) + e.get('drowned_def', 0)
                    elif et == 'trip':
                        trips[e.get('outcome', 'other')] += 1
                        if e.get('outcome') == 'landing':
                            landings += 1
            for st_rw in active_rw.values():
                if st_rw['order']:
                    raid_wars_with_order += 1
                if st_rw['take']:
                    raid_wars_with_take += 1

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

    # Calibration summary
    for kind, items in sorted(preds.items()):
        n = len(items)
        if not n:
            continue
        obs = sum(1 for _, o in items if o) / n
        mp = sum(p / 100.0 for p, _ in items) / n
        brier = sum((p / 100.0 - (1.0 if o else 0.0)) ** 2 for p, o in items) / n
        ref = obs * (1.0 - obs)
        skill = (1.0 - brier / ref) if ref > 1e-9 else 0.0
        summary['calibration'][kind] = {
            'n': n,
            'pred_pct': round(mp * 100, 1),
            'obs_pct': round(obs * 100, 1),
            'brier': round(brier, 4),
            'skill': round(skill, 3),
        }

    return summary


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
    print(f"  City guards / falls:       guards {fmt_cp('guards')} | fell to barb {cf['barb']} ({cf['barb']/ng:.2f}/game), to civ {cf['civ']} ({cf['civ']/ng:.2f}/game)")
    for who in ('barb', 'civ'):
        cl = cf['classes'].get(who, {})
        if cl:
            tot = sum(cl.values())
            print(f"    fell to {who:<4} classes:    " + ", ".join(f"{k} {v} ({pct(v, tot):.0f}%)" for k, v in sorted(cl.items(), key=lambda kv: -kv[1])))
    if cf['barb'] / ng > 2.5:
        flags.append(f"DEFENSE: high barbarian city captures ({cf['barb']/ng:.2f}/game, {cf['barb']} total)")
    if pct(war_idle, war_tot) > 35.0:
        flags.append(f"ARMIES: high idle@war share ({pct(war_idle, war_tot):.1f}% outside cities & enemy land)")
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
    cal = s['calibration']
    print("\n[10] ESTIMATOR CALIBRATION (prediction ledger)")
    if cal:
        print(f"  {'kind':<20} {'N':>7} {'pred%':>7} {'obs%':>7} {'err':>7} {'Brier':>7} {'skill':>7}")
        for k, v in sorted(cal.items(), key=lambda kv: -kv[1]['n']):
            err = v['pred_pct'] - v['obs_pct']
            print(f"  {k:<20} {v['n']:>7} {v['pred_pct']:>6.1f}% {v['obs_pct']:>6.1f}% {err:>+6.1f}% {v['brier']:>7.4f} {v['skill']:>+7.3f}")
            if v['n'] >= 50 and (abs(err) >= 15.0 or v['skill'] < 0.0):
                flags.append(f"CALIBRATION: '{k}' pred {v['pred_pct']:.0f}% vs obs {v['obs_pct']:.0f}% (skill {v['skill']:+.2f}, N={v['n']})")
    else:
        print("  (no prediction events found)")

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
