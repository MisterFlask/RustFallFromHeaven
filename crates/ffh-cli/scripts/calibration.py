#!/usr/bin/env python3
"""Calibration of the AI's estimators (docs/CALIBRATION.md): the prediction ledger's resolved
predictions, per kind, as a forecaster would be scored.

  calibration.py --bin DIR --seeds 1-24 --turns 300 --out DIR [--civs 6] [--size WORLDSIZE_X]
                 [--jobs N] [--option GAMEOPTION_X]       play the games, then report
  calibration.py --load DIR|FILE.jsonl [..]                report on games already played
  options: [--kind K[,K..]] [--by civ] [--slice KEY] [--threshold 50] [--json]

Playing: each seed runs `ffh stats` with FFH_TELEMETRY_FILE=<out>/seed<N>.jsonl (the stats JSON
goes to <out>/seed<N>.json); every game holds one machine-wide CPU slot (tools/agents,
docs/AGENTS.md). Telemetry files are not served by the run cache: each game is played. --load
also reads a vital_signs.py or autopsy.py directory (seed_<N>.jsonl).

The kinds come in two sorts, told apart by their answers:

- Yes/no gates and alarms (every answer 0 or 100: `garrison_holds`, `sortie`, `peril`,
  `war_takes_city`, `fight_on`): read as alarms, not by a Brier score. Per kind: answers, how
  often it says yes (100: the outcome predicted), precision (the outcome's rate when it says yes),
  the outcome's rate when it says no, and recall (the share of the outcomes it said yes to).
- Probabilities (`holds2_now`, `holds2_reinforced`, `strike2`, `assault2`, `attack2`, `field2`,
  `lost2_*`, `incoming*`, ...): the reliability table is the measure: per tenth of the predicted
  pct, n, the mean predicted pct and the observed rate (a calibrated estimator's rows sit on the
  diagonal). Beside it, labelled: N resolved, void, the mean predicted pct against the observed
  rate, the Brier score and its skill against always predicting the observed rate (one number
  that hides where the estimator is wrong: judge the table bin by bin), and the 2x2 table at
  --threshold (predicted yes = pct >= threshold) with precision and recall.

--slice KEY splits by a field of the prediction (`acted`, `civ`) or of its ctx (`src`, `vs_civ`,
`barbarian`, ...; `ctx.KEY` reads the ctx alone, for a ctx key that shares a prediction field's
name, e.g. `ctx.kind`); --by civ is --slice civ. `--slice acted` puts each kind's acted and declined
answers (the prediction's `acted`: whether the AI acted on the estimate) beside the whole, one
reliability table with a column group each; a kind that does not record it has the whole only.
A declined estimate is not tested by an action of ours, so judge calibration on the acted slice
and missed chances on the declined one. A slice key with more than 3 values prints a table per
value.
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


def parse_seeds(s):
    out = []
    for part in s.split(','):
        if '-' in part:
            a, b = part.split('-')
            out.extend(range(int(a), int(b) + 1))
        else:
            out.append(int(part))
    return out


def ffh_bin(path):
    return os.path.join(path, 'ffh') if os.path.isdir(path) else path


def play(args):
    os.makedirs(args.out, exist_ok=True)
    binary = ffh_bin(args.bin)

    def one(seed):
        jsonl = os.path.join(args.out, 'seed%d.jsonl' % seed)
        cmd = [binary, 'stats', '--seed', str(seed), '--civs', str(args.civs), '--size', args.size, '--turns', str(args.turns)]
        for opt in args.option:
            cmd += ['--option', opt]
        env = dict(os.environ, FFH_TELEMETRY_FILE=jsonl)
        slots = ffh_agents.cpu_slots(1, ' '.join(cmd)) if ffh_agents else None
        if slots:
            with slots:
                r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        else:
            r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        if r.returncode != 0:
            print('seed %d failed: %s' % (seed, (r.stderr or r.stdout)[-800:]), file=sys.stderr)
            return seed, False
        with open(os.path.join(args.out, 'seed%d.json' % seed), 'w') as f:
            f.write(r.stdout)
        print('seed %d done' % seed, file=sys.stderr)
        return seed, True

    with ThreadPoolExecutor(max_workers=args.jobs) as ex:
        res = list(ex.map(one, parse_seeds(args.seeds)))
    return [os.path.join(args.out, 'seed%d.jsonl' % s) for s, ok in res if ok]


def load(paths):
    files = []
    for p in paths:
        files.extend(sorted(glob.glob(os.path.join(p, '*.jsonl'))) if os.path.isdir(p) else [p])
    preds = []
    for i, path in enumerate(files):
        with open(path) as f:
            for line in f:
                if '"e":"prediction"' not in line:
                    continue
                e = json.loads(line)
                e['game'] = i
                preds.append(e)
    return files, preds


def field(e, key):
    if key.startswith('ctx.'):
        v = (e.get('ctx') or {}).get(key[4:], '-')
    elif key in e and key != 'ctx':
        v = e[key]
    else:
        v = (e.get('ctx') or {}).get(key, '-')
    if isinstance(v, bool):
        return 'true' if v else 'false'
    return str(v)


# ---------------------------------------------------------------- the measures (shared with vital_signs.py)

def resolved(preds):
    return [e for e in preds if e.get('outcome') is not None]


def is_gate(preds):
    """A yes/no gate or alarm: every resolved answer is 0 or 100."""
    res = resolved(preds)
    return bool(res) and all(e['pct'] in (0, 100) for e in res)


def tenth(pct):
    """The reliability bin of a pct: 0 (0-9) .. 9 (90-100)."""
    return min(9, max(0, pct) // 10)


BIN_LABELS = ['%d-%d' % (b * 10, b * 10 + 9) for b in range(9)] + ['90-100']


def summarize(preds, threshold=50):
    """A probability's scores: N, void, hits, mean predicted and observed pct, Brier and skill,
    the reliability bins by tenth (`bins`: bin, n, mean_pct, observed), the 2x2 table at
    `threshold` with precision and recall."""
    res = resolved(preds)
    void = len(preds) - len(res)
    n = len(res)
    out = {'n': n, 'void': void}
    if n == 0:
        return out
    hits = sum(1 for e in res if e['outcome'])
    rate = hits / n
    mean = sum(e['pct'] for e in res) / n / 100
    brier = sum((e['pct'] / 100 - (1 if e['outcome'] else 0)) ** 2 for e in res) / n
    ref = rate * (1 - rate)
    bins = []
    for b in range(10):
        inb = [e for e in res if tenth(e['pct']) == b]
        if inb:
            bins.append({'bin': BIN_LABELS[b], 'n': len(inb),
                         'mean_pct': sum(e['pct'] for e in inb) / len(inb),
                         'observed': 100 * sum(1 for e in inb if e['outcome']) / len(inb)})
    tp = sum(1 for e in res if e['pct'] >= threshold and e['outcome'])
    fp = sum(1 for e in res if e['pct'] >= threshold and not e['outcome'])
    fn = sum(1 for e in res if e['pct'] < threshold and e['outcome'])
    tn = n - tp - fp - fn
    out.update({
        'hits': hits, 'observed': 100 * rate, 'mean_pct': 100 * mean, 'brier': brier, 'brier_ref': ref,
        'skill': (1 - brier / ref) if ref > 0 else None, 'bins': bins,
        'table': {'tp': tp, 'fp': fp, 'fn': fn, 'tn': tn},
        'precision': tp / (tp + fp) if tp + fp else None, 'recall': tp / (tp + fn) if tp + fn else None,
    })
    return out


def alarm(preds):
    """A yes/no gate read as an alarm (yes: pct 100, the outcome predicted): answers, how often it
    says yes, precision (the outcome's rate when yes), the outcome's rate when no, recall (the
    share of the outcomes it said yes to). Rates in percent, None when undefined."""
    res = resolved(preds)
    yes = [e for e in res if e['pct'] >= 50]
    no = [e for e in res if e['pct'] < 50]
    hy = sum(1 for e in yes if e['outcome'])
    hn = sum(1 for e in no if e['outcome'])

    def rate(a, b):
        return 100.0 * a / b if b else None

    return {'n': len(res), 'void': len(preds) - len(res), 'yes': len(yes), 'no': len(no),
            'outcomes': hy + hn, 'outcomes_yes': hy, 'outcomes_no': hn,
            'yes_rate': rate(len(yes), len(res)), 'precision': rate(hy, len(yes)),
            'no_outcome_rate': rate(hn, len(no)), 'recall': rate(hy, hy + hn),
            'base_rate': rate(hy + hn, len(res)),
            'horizons': sorted({e['horizon'] for e in res if e.get('horizon') is not None})}


def acted_slices(preds):
    """[(label, preds)]: `acted` and `declined` (and `not recorded`, answers without the field)
    when the kind records whether the AI acted on the estimate, else one slice, `all`."""
    groups = defaultdict(list)
    for e in preds:
        a = e.get('acted')
        groups['not recorded' if a is None else ('acted' if a else 'declined')].append(e)
    if set(groups) == {'not recorded'}:
        return [('all', preds)]
    return [(k, groups[k]) for k in ('acted', 'declined', 'not recorded') if groups.get(k)]


def fmt_pct(x, width=6):
    return ('%*s' % (width, '-')) if x is None else ('%*.1f%%' % (width - 1, x))


def skill_text(s):
    """The one-number scores of a summary, labelled, for beside its reliability table."""
    if s['n'] == 0:
        return 'N 0, void %d' % s['void']
    skill = '-' if s['skill'] is None else '%+.2f' % s['skill']
    return ('N %d, void %d, predicted %.1f%%, observed %.1f%%; skill %s (Brier %.3f against %.3f for the '
            'observed rate)' % (s['n'], s['void'], s['mean_pct'], s['observed'], skill, s['brier'], s['brier_ref']))


def reliability_lines(groups, indent='    '):
    """The reliability table by tenth: a column group (n, mean predicted pct, observed rate) per
    (label, summary) in `groups`, side by side; rows only for the tenths with answers, then `all`."""
    used = sorted({b['bin'] for _, s in groups for b in s.get('bins', [])}, key=BIN_LABELS.index)
    lines = [indent + '%-7s' % 'tenth' + ''.join(' | %6s %6s %6s' % ('n', 'pred', 'obs') for _ in groups)]
    if any(label for label, _ in groups):
        lines.insert(0, (indent + '%-7s' % '' + ''.join(' | %-20s' % label[:20] for label, _ in groups)).rstrip())
    for lab in used + ['all']:
        row = indent + '%-7s' % lab
        for _, s in groups:
            b = s if lab == 'all' else next((b for b in s.get('bins', []) if b['bin'] == lab), None)
            if b and b['n']:
                row += ' | %6d %s %s' % (b['n'], fmt_pct(b['mean_pct']), fmt_pct(b['observed']))
            else:
                row += ' | %6s %6s %6s' % ('', '', '')
        lines.append(row.rstrip())
    return lines


ALARM_HEAD = '%-20s %7s %6s %6s %9s %8s %7s %8s' % (
    'kind', 'answers', 'yes', 'yes%', 'precision', 'when no', 'recall', 'horizon')


def alarm_line(label, a):
    """One row under ALARM_HEAD."""
    hz = ','.join(str(h) for h in a['horizons']) or '-'
    return '%-20s %7d %6d %s %s %s %s %8s' % (
        label[:20], a['n'], a['yes'], fmt_pct(a['yes_rate']), fmt_pct(a['precision'], 9),
        fmt_pct(a['no_outcome_rate'], 8), fmt_pct(a['recall'], 7), hz)


ALARM_LEGEND = ("yes = pct 100 (the outcome predicted); precision = the outcome's rate when yes; when no = its "
                "rate when no;\nrecall = the share of the outcomes that had a yes; horizon in turns (0: this turn)")


# ---------------------------------------------------------------- report

def pct(x):
    return '-' if x is None else '%.0f%%' % (100 * x)


def table_text(label, s, threshold):
    t = s['table']
    return ('    %sat %d%%: yes&happened %d, yes&not %d, no&happened %d, no&not %d; precision %s, recall %s'
            % (label + ' ' if label else '', threshold, t['tp'], t['fp'], t['fn'], t['tn'],
               pct(s['precision']), pct(s['recall'])))


def print_summary(title, s, threshold):
    if s['n'] == 0:
        print('%s: N 0, void %d' % (title, s['void']))
        return
    print('%s: %s' % (title, skill_text(s)))
    for line in reliability_lines([('', s)]):
        print(line)
    print(table_text('', s, threshold))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--bin', help='directory holding ffh (or the binary)')
    ap.add_argument('--seeds', default='1-24')
    ap.add_argument('--turns', type=int, default=300)
    ap.add_argument('--civs', type=int, default=6)
    ap.add_argument('--size', default='WORLDSIZE_STANDARD')
    ap.add_argument('--option', action='append', default=[])
    ap.add_argument('--jobs', type=int, default=os.cpu_count() or 4)
    ap.add_argument('--out', help='directory for the games played')
    ap.add_argument('--load', nargs='+', help='directories or .jsonl files already played')
    ap.add_argument('--kind', help='only these kinds (comma-separated)')
    ap.add_argument('--by', choices=['civ'], help='split by civilization')
    ap.add_argument('--slice', help='split by a prediction or ctx field (acted: acted / declined)')
    ap.add_argument('--threshold', type=int, default=50)
    ap.add_argument('--json', action='store_true')
    args = ap.parse_args()

    if args.load:
        paths = args.load
    elif args.bin and args.out:
        paths = play(args)
    else:
        ap.error('give --bin and --out to play games, or --load')
    files, preds = load(paths)
    if args.kind:
        kinds = set(args.kind.split(','))
        preds = [e for e in preds if e['kind'] in kinds]
    split = 'civ' if args.by == 'civ' else args.slice

    def groups_of(es):
        if split == 'acted':
            return [g for g in acted_slices(es) if g[0] != 'all']
        g = defaultdict(list)
        for e in es:
            g[field(e, split)].append(e)
        return sorted(g.items())

    by_kind = defaultdict(list)
    for e in preds:
        by_kind[e['kind']].append(e)
    report = {'games': len(files), 'kinds': {}}
    for kind in sorted(by_kind):
        es = by_kind[kind]
        entry = {'gate': is_gate(es), 'all': summarize(es, args.threshold)}
        if entry['gate']:
            entry['alarm'] = alarm(es)
        if split:
            groups = groups_of(es)
            entry['slices'] = {k: summarize(v, args.threshold) for k, v in groups}
            if entry['gate']:
                entry['slice_alarms'] = {k: alarm(v) for k, v in groups}
        report['kinds'][kind] = entry
    if args.json:
        json.dump(report, sys.stdout, indent=1)
        print()
        return

    print('%d games, %d predictions' % (len(files), len(preds)))
    label = (lambda k: k) if split == 'acted' else (lambda k: '%s=%s' % (split, k))
    gates = [k for k, v in report['kinds'].items() if v['gate']]
    if gates:
        print()
        print('Yes/no gates and alarms (every answer 0 or 100), read as alarms:')
        for line in ALARM_LEGEND.split('\n'):
            print('  ' + line)
        print('  ' + ALARM_HEAD)
        for kind in gates:
            entry = report['kinds'][kind]
            print('  ' + alarm_line(kind, entry['alarm']))
            for k, a in entry.get('slice_alarms', {}).items():
                print('  ' + alarm_line('  ' + label(k), a))
    for kind, entry in report['kinds'].items():
        if entry['gate']:
            continue
        print()
        slices = list(entry.get('slices', {}).items())
        if len(slices) > 3:
            print_summary(kind, entry['all'], args.threshold)
            for k, s in slices:
                print_summary('  %s %s' % (kind, label(k)), s, args.threshold)
            continue
        groups = [('all', entry['all'])] + [(label(k), s) for k, s in slices]
        print('%s: %s' % (kind, skill_text(entry['all'])))
        for k, s in groups[1:]:
            print('  %s: %s' % (k, skill_text(s)))
        for line in reliability_lines(groups):
            print(line)
        for k, s in groups:
            if s['n']:
                print(table_text(k, s, args.threshold))


if __name__ == '__main__':
    main()
