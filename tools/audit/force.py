#!/usr/bin/env python3
"""Forced choice over many positions (docs/AUDIT.md, check 11): does a game that takes an option do
better than the same game in which the AI chooses? Drives `ffh force` (crates/ffh-cli/src/force.rs).

  force.py find --bin DIR --player CIVILIZATION_X --choice KIND:TYPE [--grant-tech TECH_Y]
           [--seeds 1-22] [--from 100] [--to 400] [--every 20] [--rolls 1] [--turns N]
        Plays each seed from turn --from, --every turns at a time, until the player is alive with a
        city, the option is legal and it is not in effect: that is the fork (one a seed). Then plays
        the forced and the unforced branch from it, --rolls reseeds each.
  force.py cases --bin DIR FILE
        The same at given forks. FILE: a JSON list of {"seed": 3, "turn": 160 | "save": "PATH",
        "player": "CIVILIZATION_X" | 2, "choice": "KIND:TYPE", "turns": 35, "grant": ["TECH_Y"],
        "when": "decision" | "now"}; the last three may be left out.
  force.py identity --bin DIR --player P [--seeds 1-3] [--turn 100] [--kinds civic,tech,..]
        Tests the instrument itself: the AI's own next pick of each kind (`KIND:own`), forced, must
        play the unforced game checksum for checksum up to the first turn on which the AI would have
        left the option, and the AI must be the one to take it first. Exit code 1 if a game does not,
        or if no pick was found to test. Give several players with commas.

`--choice KIND:all` (civic, tech, religion: kinds whose options the AI values against each other)
forces, one game each, every option the AI could legally take at the fork except its pick, and the
report ranks the measured gains against the AI's values.

DIR holds the `ffh` binary (`tools/agents/build-tree.sh --bins ffh`). Saves are kept in --out and
used again while the binary is the same; every game holds a CPU slot (tools/agents/slot.sh),
--jobs at a time. Every branch is a line of OUT/results.jsonl, every case one of OUT/cases.jsonl.
Horizon (--turns): 80 for a tech, 35 for the rest. A spell is forced with --when now (an option the
AI never casts has no decision to wait for), the rest at the AI's own decision.

Reading it: rates (prod, research, gold_rate, culture) are means over the last 10 turns, the rest is
the end's. `higher` counts the games in which the forced branch was higher. `t` is the paired t over
the forks (over the reseeds with a single fork): 2 is suggestive with 20 pairs, nothing with 4.
Reseeds of one fork are not independent forks: they are averaged first.
"""
import argparse
import hashlib
import json
import math
import os
import subprocess
import sys
import threading
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
SLOT = os.path.join(os.path.dirname(HERE), "agents", "slot.sh")
# (value, mean over the last turns, else the end's)
MEASURES = [("prod", True), ("research", True), ("gold_rate", True), ("culture", True), ("beakers", False), ("techs", False),
            ("pop", False), ("gold", False), ("power", False), ("army", False), ("cities", False), ("score", False)]
LAST = 10
KINDS = ["civic", "tech", "building", "unit", "project", "religion", "promotion", "spell", "improvement", "specialist"]
COMPARED = ("civic", "tech", "religion")
# Kinds whose `own` pick the AI must take by itself (`identity`): there the option cannot come before
# the AI's decision. (The citizens of a city are placed several times a turn, a worker may get a road
# first, a promotion or a cast may come on a later call of the turn, a deficit may turn the research.)
STRICT = ("civic", "religion", "building", "unit", "project")
HORIZON = {"tech": 80}
DEFAULT_HORIZON = 35


class Failed(Exception):
    """A command that did not do what it was asked; the message is its last line."""


class Runner:
    """Runs `ffh`, one CPU slot a command."""

    def __init__(self, a):
        self.ffh = os.path.join(a.bin, "ffh")
        if not os.path.exists(self.ffh):
            sys.exit(f"force.py: no {self.ffh}")
        self.out = a.out
        self.options = a.run.split()
        with open(self.ffh, "rb") as f:
            binary = hashlib.sha256(f.read())
        # A wrapper script says little about the build behind it: its build's description counts too.
        info = os.path.join(a.bin, "info.json")
        if os.path.exists(info):
            with open(info, "rb") as f:
                binary.update(f.read())
        self.key = hashlib.sha256((binary.hexdigest() + " ".join(self.options)).encode()).hexdigest()[:10]
        self.saves = os.path.join(a.out, "saves-" + self.key)
        os.makedirs(self.saves, exist_ok=True)
        self.lock = threading.Lock()
        self.results = open(os.path.join(a.out, "results.jsonl"), "w", encoding="utf-8")

    def ran(self, args):
        r = subprocess.run([SLOT, self.ffh] + args, capture_output=True, text=True)
        if r.returncode:
            lines = [x for x in (r.stderr or r.stdout).splitlines() if x.strip()]
            raise Failed(lines[-1] if lines else f"exit code {r.returncode}")
        return r.stdout

    def rows(self, args):
        return [json.loads(x) for x in self.ran(["force"] + args).splitlines() if x.startswith("{")]

    def save(self, seed, turn, before=None):
        """The save of `seed` at `turn`, played on from the save `before` if there is one."""
        path = os.path.join(self.saves, f"s{seed}-t{turn}.ffhsave")
        if os.path.exists(path):
            return path
        # Written beside and renamed: a stopped run leaves no half save.
        part = os.path.join(self.saves, f"part-s{seed}-")
        if before:
            then = int(os.path.basename(before)[:-len(".ffhsave")].split("-t")[1])
            self.ran(["resume", before, "--turns", str(turn - then), "--save-at", str(turn), "--save-to", part])
        else:
            self.ran(["save", f"{part}{turn}.ffhsave", "--to-turn", str(turn), "--seed", str(seed)] + self.options)
        if not os.path.exists(f"{part}{turn}.ffhsave"):
            raise Failed(f"the game of seed {seed} ended before turn {turn}")
        os.replace(f"{part}{turn}.ffhsave", path)
        return path

    def log(self, row):
        with self.lock:
            self.results.write(json.dumps(row) + "\n")
            self.results.flush()


def grants(case):
    return [x for t in case.get("grant", []) for x in ("--grant-tech", t)]


def status(run, save, case):
    return run.rows([save, "--player", str(case["player"]), "--status", "--choice", case["choice"]] + grants(case))[0]


def branch(run, case, reseed, forced):
    """One branch of a case: (its turns, its summary)."""
    args = [case["save"], "--player", str(case["player"]), "--turns", str(case["turns"]), "--reseed", str(reseed), "--summary", "--per-turn"] + grants(case)
    if forced:
        args += ["--choice", case["choice"], "--when", case["when"]]
    rows = run.rows(args)
    run.log({"fork": case["fork"], "choice": case["choice"] if forced else None, **rows[-1]})
    return rows[:-1], rows[-1]


def measured(turns, summary):
    """The measures of a branch."""
    out = {}
    for name, mean in MEASURES:
        if mean:
            last = [t["values"][name] for t in turns[1:][-LAST:]] or [summary["values"][name]]
            out[name] = sum(last) / len(last)
        else:
            out[name] = summary["values"][name]
    return out


def first_difference(xs, ys):
    for x, y in zip(xs, ys):
        if x["checksum"] != y["checksum"]:
            return x["turn"]
    return None if len(xs) == len(ys) else min(xs[-1]["turn"], ys[-1]["turn"]) + 1


def sound(own, forced, summary):
    """The branches are one game until the first intervention."""
    d, i = first_difference(own, forced), summary["first_intervention"]
    return d is None or (i is not None and d >= i)


def paired_t(ds):
    n = len(ds)
    if n < 2:
        return None
    m = sum(ds) / n
    var = sum((d - m) ** 2 for d in ds) / (n - 1)
    if var == 0:
        return 0.0 if m == 0 else math.copysign(math.inf, m)
    return m / math.sqrt(var / n)


def ranks(xs):
    """Ranks from 1, ties sharing their mean."""
    order = sorted(range(len(xs)), key=lambda i: xs[i])
    out = [0.0] * len(xs)
    i = 0
    while i < len(order):
        j = i
        while j + 1 < len(order) and xs[order[j + 1]] == xs[order[i]]:
            j += 1
        for k in order[i:j + 1]:
            out[k] = (i + j) / 2 + 1
        i = j + 1
    return out


def spearman(xs, ys):
    if len(xs) < 3:
        return None
    a, b = ranks(xs), ranks(ys)
    ma, mb = sum(a) / len(a), sum(b) / len(b)
    va, vb = sum((x - ma) ** 2 for x in a), sum((y - mb) ** 2 for y in b)
    if va == 0 or vb == 0:
        return None
    return sum((x - ma) * (y - mb) for x, y in zip(a, b)) / math.sqrt(va * vb)


def number(x):
    return "-" if x is None else ("inf" if x > 0 else "-inf") if math.isinf(x) else f"{x:.2f}"


def short(name):
    """An option's name without its class: `civic:CIVIC_GUILDS` is `civic:GUILDS`."""
    kind, _, rest = name.partition(":")
    return f"{kind}:{rest.partition('_')[2] or rest}"


def values_at(run, case):
    """The AI's next decisions of the case's kind at its fork: [{slot, options}]; [] if it makes none."""
    kind = case["choice"].partition(":")[0]
    try:
        return run.rows([case["save"], "--player", str(case["player"]), "--list", kind, "--summary"] + grants(case))
    except Failed:
        return []


def value_of(lists, choice):
    """(the option's value, the pick's value, the pick, how many options stood above it) in the
    AI's decision that held the option."""
    name = choice.partition(":")[2].partition("@")[0].partition("*")[0]
    for x in lists:
        for o in x["options"]:
            if o["name"] == name or o["name"].partition("_")[2] == name:
                pick = max((p for p in x["options"] if p["picked"]), key=lambda p: p["picked"], default=None)
                above = None if o["value"] is None else sum(1 for p in x["options"] if p["value"] is not None and p["value"] > o["value"])
                return {"slot": x["slot"], "value": o["value"], "pick": pick and pick["name"], "pick_value": pick and pick["value"], "above": above, "valued": sum(1 for p in x["options"] if p["value"] is not None)}
    return None


def expand(run, case):
    """`KIND:all` as a case for each legal option of the AI's next decisions but its pick."""
    kind, _, name = case["choice"].partition(":")
    if name != "all":
        return [case]
    out = []
    for x in case["lists"]:
        out += [dict(case, choice=f"{kind}:{o['name']}", group=f"{case['fork']} {x['slot'] or kind}") for o in x["options"] if o["legal"] and not o["picked"]]
    return out


def find_fork(run, seed, a):
    """The first position of `seed` that fits: (case, None) or (None, why not)."""
    case = {"player": a.player, "choice": a.choice, "grant": a.grant_tech, "turns": a.turns, "when": a.when, "seed": seed}
    any_option = a.choice.endswith(":all")
    save, why, turn = None, "", a.from_
    while turn <= a.to:
        try:
            save = run.save(seed, turn, save)
            s = run.rows([save, "--player", a.player, "--status"] + grants(case))[0] if any_option else status(run, save, case)
        except Failed as e:
            return None, f"turn {turn}: {e}"
        if not s["alive"]:
            why = "the player was not in the game" if s["player"] is None else "the player was dead"
        elif s["cities"] < 1:
            why = "the player had no city"
        elif any_option:
            return dict(case, save=save, turn=turn, fork=f"s{seed}-t{turn}"), None
        elif s["choices"][0]["in_effect"] and a.choice.partition(":")[0] in COMPARED:
            return None, f"turn {turn}: the AI already had it"
        elif not s["choices"][0]["legal"]:
            why = "not legal: " + str(s["choices"][0]["reason"])
        else:
            return dict(case, save=save, turn=turn, fork=f"s{seed}-t{turn}"), None
        turn += a.every
    return None, f"nothing up to turn {a.to}; there {why}"


def finish(case, a):
    """The case's defaults."""
    kind = case["choice"].partition(":")[0]
    if kind not in KINDS:
        sys.exit(f"force.py: --choice {case['choice']}: a kind of {', '.join(KINDS)}")
    case["turns"] = case.get("turns") or a.turns or HORIZON.get(kind, DEFAULT_HORIZON)
    case["when"] = case.get("when") or a.when or ("now" if kind == "spell" else "decision")
    case["rolls"] = a.rolls
    return case


def measure(run, pool, cases):
    """Plays every case. Unforced branches are shared by the cases of one fork."""
    base = {}
    for c in cases:
        for k in range(c["rolls"]):
            key = (c["save"], str(c["player"]), tuple(c.get("grant", [])), c["turns"], k)
            if key not in base:
                base[key] = pool.submit(branch, run, c, k, False)
    jobs = [(c, k, pool.submit(branch, run, c, k, True)) for c in cases for k in range(c["rolls"])]
    for c in cases:
        c.update(diffs=[], skipped=[], unsound=[], ended=[], events=[])
    for c, k, job in jobs:
        key = (c["save"], str(c["player"]), tuple(c.get("grant", [])), c["turns"], k)
        try:
            own, forced = base[key].result(), job.result()
        except Failed as e:
            c["skipped"].append(f"reseed {k}: {e}")
            continue
        if not sound(own[0], forced[0], forced[1]):
            c["unsound"].append(k)
        ch = forced[1]["choices"][0]
        c["events"].append({"reseed": k, "applied": ch["applied"], "by": ch["by"], "in_effect": ch["in_effect"], "interventions": forced[1]["interventions"]})
        if ch["applied"] is None:
            c["skipped"].append(f"reseed {k}: never applied: {ch['reason']}")
            continue
        if own[1]["turn"] != forced[1]["turn"]:
            c["ended"].append(k)
        x, y = measured(*own), measured(*forced)
        if x["cities"] < 1:
            # (Percentages of nothing: one such pair outweighs all others.)
            c["skipped"].append(f"reseed {k}: the player has no city left without the forced choice")
            continue
        c["diffs"].append({"reseed": k, "own": x, "forced": y, "by": ch["by"], "interventions": forced[1]["interventions"]})


def mean(xs):
    return sum(xs) / len(xs)


def report(cases, unplaced, out):
    """Prints the tables; returns whether every branch was sound."""
    by_choice = {}
    for c in cases:
        by_choice.setdefault((str(c["player"]), c["choice"], c["turns"]), []).append(c)
    rows = []
    for (player, choice, turns), cs in by_choice.items():
        used = [c for c in cs if c["diffs"]]
        rolls = [d for c in used for d in c["diffs"]]
        own_picks = sum(1 for d in rolls if d["by"] != "forced")
        same = sum(1 for d in rolls if not d["interventions"])
        row = {"player": player, "choice": choice, "turns": turns, "forks": len(used), "games": len(rolls), "ai_picked": own_picks, "same": same, "measures": {}}
        for name, _ in MEASURES:
            # One number a fork; with a single fork, its reseeds.
            if len(used) == 1:
                pairs = [(d["own"][name], d["forced"][name]) for d in used[0]["diffs"]]
            else:
                pairs = [(mean([d["own"][name] for d in c["diffs"]]), mean([d["forced"][name] for d in c["diffs"]])) for c in used]
            if pairs:
                ds = [y - x for x, y in pairs]
                row["measures"][name] = {"own": mean([p[0] for p in pairs]), "forced": mean([p[1] for p in pairs]), "diff": mean(ds), "t": paired_t(ds),
                                         "higher": sum(d > 0 for d in ds), "lower": sum(d < 0 for d in ds), "pairs": len(ds)}
        vs = [c["ai"] for c in used if c.get("ai") and c["ai"]["value"] is not None and c["ai"]["pick_value"] is not None]
        if vs:
            row["ai"] = {"value": mean([v["value"] for v in vs]), "pick_value": mean([v["pick_value"] for v in vs]), "forks": len(vs), "above": mean([v["above"] for v in vs]), "valued": mean([v["valued"] for v in vs])}
        rows.append(row)

    def gain(r):
        m = r["measures"].get("score")
        return m["diff"] if m else -math.inf

    rows.sort(key=gain, reverse=True)
    for r in rows:
        print(f"\n{short(r['choice'])} for {r['player']}, {r['turns']} turns on: {r['forks']} forks, {r['games']} pairs of games")
        if not r["measures"]:
            continue
        if r["ai_picked"]:
            print(f"  in {r['ai_picked']} of them the AI took it, or had it, by itself: those measure keeping it, not taking it")
        if r["same"]:
            print(f"  in {r['same']} of them nothing had to be forced: one game twice, a difference of 0 that counts as a pair")
        ai = r.get("ai")
        if ai:
            print(f"  the AI's value: {ai['value']:.0f}, its pick's {ai['pick_value']:.0f} ({ai['above']:.1f} of {ai['valued']:.0f} options above it; mean of {ai['forks']} forks)")
        print(f"  {'':<10} {'AI':>10} {'forced':>10} {'diff':>9} {'t':>6}  higher/lower of pairs")
        for name, m in r["measures"].items():
            print(f"  {name:<10} {m['own']:>10.1f} {m['forced']:>10.1f} {m['diff']:>+9.1f} {number(m['t']):>6}  {m['higher']}/{m['lower']} of {m['pairs']}")

    groups = {}
    for c in cases:
        if c.get("group") and c["diffs"] and c.get("ai") and c["ai"]["value"] is not None and c["ai"]["pick_value"] is not None:
            groups.setdefault(c["group"], []).append(c)
    ranked = []
    for g, cs in sorted(groups.items()):
        # The pick itself: no difference to the game in which it is picked.
        values = [cs[0]["ai"]["pick_value"]] + [c["ai"]["value"] for c in cs]
        for name in ("prod", "research", "score"):
            gains = [0.0] + [mean([d["forced"][name] - d["own"][name] for d in c["diffs"]]) for c in cs]
            ranked.append((g, name, len(values), spearman(values, gains)))
    if ranked:
        print("\nTHE AI'S ORDER AGAINST THE MEASURED ONE (Spearman's rank correlation over the options of one decision: 1 the same order, 0 none, -1 reversed)")
        for name in ("prod", "research", "score"):
            got = [r for r in ranked if r[1] == name and r[3] is not None]
            print(f"  {name:<9} mean {number(mean([r[3] for r in got]) if got else None)} over {len(got)} decisions: " + ", ".join(f"{r[0]} {r[3]:+.2f} ({r[2]})" for r in got[:12]) + (" .." if len(got) > 12 else ""))
        thin = len({r[0] for r in ranked if r[3] is None})
        if thin:
            print(f"  {thin} decisions with fewer than 3 valued options, or with all values or all gains equal, are left out of a mean")

    print("\nCOVERAGE")
    print(f"  {len(cases)} cases measured from {len({c['save'] for c in cases})} positions; {sum(len(c['diffs']) for c in cases)} pairs of games")
    for why in unplaced:
        print(f"  no fork: {why}")
    for c in cases:
        for s in c["skipped"]:
            print(f"  left out: {c['fork']} {short(c['choice'])} {s}")
        if c["ended"]:
            print(f"  not the same length: {c['fork']} {short(c['choice'])}: a branch ended early (reseeds {c['ended']}), its last turns stand beside later ones")
    silent = sorted({short(c["choice"]) for c in cases if c["choice"].partition(":")[0] in COMPARED and not c.get("ai")})
    if silent:
        print(f"  the AI never compared these within its look ahead, so they have no value beside them: {', '.join(silent)}")
    bad = [c for c in cases if c["unsound"]]
    for c in bad:
        print(f"  WRONG: {c['fork']} {short(c['choice'])}: the branches part before anything was forced (reseeds {c['unsound']})")
    with open(os.path.join(out, "cases.jsonl"), "w", encoding="utf-8") as f:
        for c in cases:
            f.write(json.dumps({k: v for k, v in c.items() if k != "lists"}) + "\n")
    print(f"  every case: {os.path.join(out, 'cases.jsonl')}; every branch: {os.path.join(out, 'results.jsonl')}")
    return not bad


def play(run, pool, forks, unplaced, a):
    """Measures the cases at `forks` and reports them."""
    forks = [finish(c, a) for c in forks]
    valued = [c for c in forks if c["choice"].partition(":")[0] in COMPARED]
    for c, lists in zip(valued, pool.map(lambda c: values_at(run, c), valued)):
        c["lists"] = lists
    cases = []
    for c in forks:
        if c["choice"].endswith(":all") and c not in valued:
            sys.exit(f"force.py: --choice {c['choice']}: `all` goes with {', '.join(COMPARED)}")
        got = expand(run, c)
        if not got:
            unplaced.append(f"{c['fork']}: the AI came to no {c['choice'].partition(':')[0]} decision with another legal option")
        cases += got
    for c in cases:
        c["ai"] = value_of(c.get("lists", []), c["choice"])
    measure(run, pool, cases)
    return report(cases, unplaced, a.out)


def cmd_find(run, pool, a):
    forks, unplaced = [], []
    for seed, (case, why) in zip(a.seeds, pool.map(lambda s: find_fork(run, s, a), a.seeds)):
        if case:
            forks.append(case)
        else:
            unplaced.append(f"seed {seed}: {why}")
    print(f"{len(forks)} of {len(a.seeds)} seeds have a fork: " + ", ".join(c["fork"] for c in forks))
    return play(run, pool, forks, unplaced, a)


def cmd_cases(run, pool, a):
    with open(a.file, encoding="utf-8") as f:
        given = json.load(f)
    unplaced, forks = [], []
    keys = {"seed", "turn", "save", "player", "choice", "turns", "grant", "when"}
    for c in given:
        if set(c) - keys or not {"player", "choice"} <= set(c) or not ("save" in c or {"seed", "turn"} <= set(c)):
            sys.exit(f"force.py: {a.file}: {c}: player, choice, and save or seed and turn; else of {', '.join(sorted(keys))}")
        if isinstance(c.get("grant"), str):
            c["grant"] = [c["grant"]]
    # Cases at one position share its save.
    places = sorted({(c["seed"], c["turn"]) for c in given if "save" not in c})

    def made(place):
        try:
            return run.save(*place), None
        except Failed as e:
            return None, str(e)

    saves = dict(zip(places, pool.map(made, places)))
    for c in given:
        if "save" in c:
            forks.append(dict(c, fork=os.path.basename(c["save"]).replace(".ffhsave", "")))
            continue
        path, why = saves[(c["seed"], c["turn"])]
        if path:
            forks.append(dict(c, save=path, fork=f"s{c['seed']}-t{c['turn']}"))
        else:
            unplaced.append(f"seed {c['seed']} turn {c['turn']}: {why}")
    return play(run, pool, forks, unplaced, a)


def cmd_identity(run, pool, a):
    kinds = a.kinds.split(",")
    if set(kinds) - set(KINDS):
        sys.exit(f"force.py: --kinds: of {', '.join(KINDS)}")

    def made(seed):
        try:
            return run.save(seed, a.turn), None
        except Failed as e:
            return None, str(e)

    def one(case):
        try:
            return branch(run, case, a.reseed, case["choice"] is not None), None
        except Failed as e:
            return None, str(e)

    cases, skipped = [], []
    for seed, (path, why) in zip(a.seeds, pool.map(made, a.seeds)):
        if not path:
            skipped.append(f"seed {seed}: {why}")
            continue
        for p in a.player.split(","):
            cases += [{"save": path, "fork": f"s{seed}-t{a.turn}", "player": p, "turns": a.turns or DEFAULT_HORIZON, "when": "decision", "choice": c} for c in [None] + [f"{k}:own" for k in kinds]]
    own, bad, tested = {}, 0, {k: [0, 0, 0, 0] for k in kinds}
    for c, (got, why) in zip(cases, pool.map(one, cases)):
        key = (c["save"], c["player"])
        if c["choice"] is None:
            own[key] = got
            if got is None:
                skipped.append(f"{c['fork']} player {c['player']}: {why}")
            continue
        kind = c["choice"].partition(":")[0]
        if got is None or own[key] is None:
            if own[key] is not None:
                skipped.append(f"{c['fork']} player {c['player']} {kind}: {why}")
            continue
        (rows, summary), (base, _) = got, own[key]
        differs, first = first_difference(base, rows), summary["first_intervention"]
        # Without this an instrument that takes every pick for another one would pass: it would
        # intervene at once, and all that follows is allowed to differ.
        missed = [x["choice"] for x in summary["choices"] if x["by"] not in ("ai", "")]
        ok = sound(base, rows, summary) and not (missed and kind in STRICT)
        what = ", ".join(x["choice"] for x in summary["choices"])
        same = first_difference(base, rows) is None
        applied = any(x["applied"] is not None for x in summary["choices"])
        tested[kind][0] += 1
        tested[kind][1] += same
        tested[kind][2] += applied
        tested[kind][3] += applied and not missed
        bad += not ok
        print(f"{'ok   ' if ok else 'WRONG'} {c['fork']} player {c['player']} {what}: " + ("the same game" if same else f"parts on turn {differs}") + f", {'first intervention on turn ' + str(first) if first is not None else 'no intervention'}" + ("" if applied else ", the option never came up") + (f", put in place before the AI took it: {', '.join(missed)}" if missed else ""))
    print("\nkind         tested  same game throughout  option in effect  the AI took it first")
    for k, (n, same, applied, by_ai) in tested.items():
        print(f"{k:<12} {n:>6}  {same:>20}  {applied:>16}  {by_ai:>20}")
    for s in skipped:
        print(f"skipped: {s}")
    n = sum(t[0] for t in tested.values())
    print(f"{bad} of {n} branches are wrong" + ("" if n else ": nothing was tested"))
    return bad == 0 and n > 0


def seeds(text):
    """`1-5,9`"""
    out = []
    for part in text.split(","):
        a, _, b = part.partition("-")
        out += range(int(a), int(b or a) + 1)
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)

    def command(name):
        p = sub.add_parser(name)
        p.add_argument("--bin", required=True, metavar="DIR", help="a build output holding `ffh`")
        p.add_argument("--out", metavar="DIR", default=os.path.join(os.environ.get("TMPDIR", "/tmp"), "ffh-force"))
        p.add_argument("--jobs", type=int, default=4)
        p.add_argument("--run", default="--civs 6 --size WORLDSIZE_STANDARD", help="the run options of the games (as `ffh stats`)")
        p.add_argument("--turns", type=int, help="the horizon")
        return p

    f, c, i = command("find"), command("cases"), command("identity")
    f.add_argument("--player", required=True)
    f.add_argument("--choice", required=True)
    f.add_argument("--grant-tech", action="append", default=[], metavar="TECH_X", help="given at the fork, in both branches")
    f.add_argument("--seeds", type=seeds, default=seeds("1-22"))
    f.add_argument("--from", dest="from_", type=int, default=100, metavar="T")
    f.add_argument("--to", type=int, default=400, metavar="T")
    f.add_argument("--every", type=int, default=20, metavar="N")
    c.add_argument("file")
    for p in (f, c):
        p.add_argument("--rolls", type=int, default=1, help="reseeds a fork (0, 1, ..)")
        p.add_argument("--when", choices=["decision", "now"])
    i.add_argument("--player", required=True)
    i.add_argument("--seeds", type=seeds, default=seeds("1-3"))
    i.add_argument("--turn", type=int, default=100)
    i.add_argument("--kinds", default=",".join(KINDS))
    i.add_argument("--reseed", type=int, default=0)
    a = ap.parse_args()
    if a.cmd != "identity" and a.rolls < 1 or a.jobs < 1:
        ap.error("--rolls and --jobs: at least 1")
    os.makedirs(a.out, exist_ok=True)
    run = Runner(a)
    with ThreadPoolExecutor(a.jobs) as pool:
        ok = {"find": cmd_find, "cases": cmd_cases, "identity": cmd_identity}[a.cmd](run, pool, a)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
