#!/usr/bin/env python3
"""What decides the AI's choices (check 8 of the audit, docs/AUDIT.md): reads the decision logs of
many games and names the values that never change anything.

A game writes its log (crates/ffh-ai/src/decision_log.rs) when `FFH_DECISIONS_FILE` names a file:

    FFH_DECISIONS_FILE=/tmp/dec/7.json ffh stats --seed 7 --civs 8 --turns 300
    python3 tools/audit/decisions.py /tmp/dec

    decisions.py FILE|DIR..  [--min N] [--share PCT] [--kind TEXT] [--leader TEXT] [--rows N]
                             [--show] [--json OUT]

--min    decisions an option or a term needs before it is judged (20)
--share  a term that decides more than this percent of the picks is reported (60)
--kind, --leader   only the kinds (`civic/CIVICOPTION_LABOR`), the leaders or civilizations that
                   hold TEXT
--rows   rows printed per list (40; 0: all); what is cut is counted
--show   the terms of every option and the last whole decisions, of what --kind and --leader keep
--json   every row of every list, uncut
"""
import argparse
import collections
import json
import os
import signal
import statistics
import sys

NOTHING = "(nothing)"
# Different values a log keeps per option (decision_log.rs, DISTINCT).
DISTINCT = 8
# The kinds the AI records; one with no decision in the logs is named as missing.
KINDS = ["civic", "tech", "production", "building", "unit", "project", "promotion", "spell", "specialist",
         "improvement", "religion"]


def new_option():
    return {"legal": 0, "picked": 0, "forced": 0, "unvalued": 0, "barred": collections.Counter(), "valued": 0,
            "min": None, "max": None, "sum": 0, "le0": 0, "distinct": set(), "lost": 0, "deficit": 0,
            "terms": collections.defaultdict(lambda: [0, 0]), "gaps": collections.Counter()}


def add_option(into, o):
    for k in ("legal", "picked", "forced", "unvalued", "valued", "sum", "le0", "lost", "deficit"):
        into[k] += o[k]
    into["barred"].update(o["barred"])
    if o["valued"]:
        into["min"] = o["min"] if into["min"] is None else min(into["min"], o["min"])
        into["max"] = o["max"] if into["max"] is None else max(into["max"], o["max"])
    into["distinct"].update(o["distinct"])
    for t, (s, n) in (o["terms"].items()):
        into["terms"][t][0] += s
        into["terms"][t][1] += n
    for t, v in o["gaps"].items():
        into["gaps"][t] += v


def new_kind():
    return {"games": 0, "decisions": 0, "picked": 0, "contested": 0, "not_by_value": 0,
            "rules": collections.Counter(), "decisive": collections.Counter(),
            "options": collections.defaultdict(new_option), "samples": []}


def add_kind(into, k, samples=True):
    for f in ("decisions", "picked", "contested", "not_by_value"):
        into[f] += k[f]
    into["games"] += k.get("games", 1)
    into["rules"].update(k["rules"])
    into["decisive"].update(k["decisive"])
    options = k["options"] if isinstance(k["options"], dict) else {o["name"]: o for o in k["options"]}
    for name, o in options.items():
        add_option(into["options"][name], o)
    if samples:
        into["samples"] = (into["samples"] + k["samples"])[-3:]


def files(paths):
    for p in paths:
        if os.path.isdir(p):
            for f in sorted(os.listdir(p)):
                yield os.path.join(p, f)
        else:
            yield p


def load(paths):
    """{(leader label, kind[/slot]): counts}, the files read, the files refused with why."""
    out, read, refused = collections.defaultdict(new_kind), [], []
    for path in files(paths):
        try:
            with open(path, encoding="utf-8") as f:
                doc = json.load(f)
            if not isinstance(doc, dict) or doc.get("version") != 1 or "kinds" not in doc:
                raise ValueError("not a decision log")
        except (OSError, ValueError) as e:
            refused.append((path, str(e)))
            continue
        read.append(path)
        for k in doc["kinds"]:
            who = "%s (%s)" % (k["leader"].replace("LEADER_", ""), k["civ"].replace("CIVILIZATION_", ""))
            add_kind(out[who, k["kind"] + ("/" + k["slot"] if k["slot"] else "")], k)
    return out, read, refused


def by_kind(data):
    """The counts of every leader together: {kind: counts}, and {kind: {leader: counts}}."""
    every, leaders = collections.defaultdict(new_kind), collections.defaultdict(dict)
    for (who, kind), k in data.items():
        add_kind(every[kind], k, samples=False)
        leaders[kind][who] = k
    return every, leaders


def short(name):
    for p in ("CIVIC_", "TECH_", "BUILDING_", "UNIT_", "PROMOTION_", "SPELL_", "BUILD_", "RELIGION_", "PROJECT_",
              "SPECIALIST_", "PROCESS_"):
        if name.startswith(p):
            return name[len(p):]
    return name


def mean(o):
    return o["sum"] / o["valued"] if o["valued"] else 0


def gaps(o, n=3):
    """The terms that cost option `o` most against the picks that beat it, a decision."""
    top = sorted(o["gaps"].items(), key=lambda t: -abs(t[1]))[:n]
    return ", ".join("%s %+.0f" % (t, -v / o["lost"]) for t, v in top if v)


def named_terms(k):
    return {t for o in k["options"].values() for t in o["terms"]}


def decisive_rows(every, leaders, a):
    """Per kind and term: its share over all leaders, and the leaders for whom it decides more than
    the bar though it does not for the others."""
    general, single, skipped = [], [], []
    for kind, k in sorted(every.items()):
        if len(named_terms(k)) < 2:
            if k["contested"]:
                skipped.append(kind)
            continue
        for term in sorted(named_terms(k)):
            shares = {w: 100 * l["decisive"][term] / l["contested"] for w, l in leaders[kind].items() if l["contested"] >= a.min}
            total = 100 * k["decisive"][term] / k["contested"] if k["contested"] >= a.min else 0
            over = {w: s for w, s in shares.items() if s > a.share}
            wide = total > a.share or (len(over) >= 3 and 2 * len(over) > len(shares))
            if wide:
                general.append({"kind": kind, "term": term, "share": round(total, 1), "contested": k["contested"], "leaders_over": len(over), "leaders": len(shares)})
            for w, s in over.items():
                rest = [x for y, x in shares.items() if y != w]
                usual = statistics.median(rest) if rest else 0
                if not wide or usual < a.share / 2:
                    l = leaders[kind][w]
                    winner = max(l["options"].items(), key=lambda o: o[1]["picked"] if o[0] != NOTHING else -1)
                    single.append({"kind": kind, "term": term, "leader": w, "share": round(s, 1), "contested": l["contested"], "others_median": round(usual, 1),
                                   "most_picked": winner[0], "its_value": round(mean(winner[1]), 1),
                                   "of_which_term": round(winner[1]["terms"][term][0] / max(winner[1]["valued"], 1), 1) if term in winner[1]["terms"] else 0})
    general.sort(key=lambda r: -r["share"])
    single.sort(key=lambda r: (-r["share"], -r["contested"]))
    return general, single, skipped


def option_rows(every, leaders, a):
    """Options always worth 0 or less, options whose value never varies, options never picked."""
    zero, constant, never = [], [], []
    for kind, k in sorted(every.items()):
        for name, o in sorted(k["options"].items()):
            if name.startswith("("):
                continue
            base = {"kind": kind, "option": name, "legal": o["legal"], "valued": o["valued"], "mean": round(mean(o), 1)}
            holders = [l["options"][name] for l in leaders[kind].values() if name in l["options"] and l["options"][name]["valued"] >= a.min]
            if o["valued"] >= a.min and o["le0"] == o["valued"]:
                zero.append(dict(base, picked=o["picked"], barred=dict(o["barred"])))
            elif o["valued"] >= a.min:
                n = sum(h["le0"] == h["valued"] for h in holders)
                if n:
                    zero.append(dict(base, picked=o["picked"], some_leaders="%d of %d" % (n, len(holders)),
                                     who=[w for w, l in leaders[kind].items() if name in l["options"] and l["options"][name]["valued"] >= a.min
                                          and l["options"][name]["le0"] == l["options"][name]["valued"]]))
                if len(o["distinct"]) == 1:
                    constant.append(dict(base, value=next(iter(o["distinct"])), picked=o["picked"]))
            if o["picked"] == 0 and o["legal"] >= a.min:
                row = dict(base, unvalued=o["unvalued"], barred=dict(o["barred"]), lost=o["lost"])
                if o["lost"]:
                    row.update(deficit=round(o["deficit"] / o["lost"], 1), gaps=gaps(o))
                never.append(row)
    zero.sort(key=lambda r: ("some_leaders" in r, r["kind"], -r["valued"]))
    constant.sort(key=lambda r: (r["kind"], -r["valued"]))
    never.sort(key=lambda r: (r["kind"], -r["lost"], -r["legal"]))
    return zero, constant, never


def cut(rows, a, line):
    n = a.rows or len(rows)
    for r in rows[:n]:
        print("  " + line(r))
    if len(rows) > n:
        print("  .. and %d more (--rows 0)" % (len(rows) - n))
    if not rows:
        print("  none")


def barred(b):
    return "; ".join("%s %d" % (w, n) for w, n in sorted(b.items(), key=lambda x: -x[1]))


def coverage(every, leaders, read, refused, skipped, a):
    print("COVERAGE")
    print("  %d logs read, %d refused, %d leaders" % (len(read), len(refused), len({w for l in leaders.values() for w in l})))
    for path, why in refused:
        print("  refused: %s: %s" % (path, why))
    missing = [k for k in KINDS if not any(e.split("/")[0] == k for e in every)]
    if missing:
        print("  no decision recorded of: " + ", ".join(missing))
    print("  %-34s %9s %9s %10s %11s %8s %8s %7s" % ("kind", "decisions", "contested", "uncontested", "valued opts", "barred", "unvalued", "other"))
    for kind, k in sorted(every.items()):
        ops = k["options"].values()
        size = sum(abs(t[0]) for o in ops for t in o["terms"].values())
        other = sum(abs(o["terms"]["other"][0]) for o in ops if "other" in o["terms"])
        print("  %-34s %9d %9d %10d %11d %8d %8d %6.1f%%" % (kind, k["decisions"], k["contested"], k["picked"] - k["contested"], sum(o["valued"] for o in ops),
                                                         sum(sum(o["barred"].values()) for o in ops), sum(o["unvalued"] for o in ops), 100 * other / size if size else 0))
    print("  contested: the pick won a comparison of two or more values (what decisive terms are counted over)")
    print("  uncontested: a ladder step or an override chose it, it was the only option, or it was outscored (a rule kept the old one)")
    print("  other: the part of the values no term names")
    if skipped:
        print("  no decisive terms for a kind whose values have one term: " + ", ".join(skipped))
    few = sum(1 for l in leaders.values() for k in l.values() if k["contested"] < a.min)
    print("  %d of %d leader and kind pairs have under %d contested picks: not judged for decisive terms" % (few, sum(map(len, leaders.values())), a.min))
    short_of = sum(1 for k in every.values() for n, o in k["options"].items() if not n.startswith("(") and o["legal"] < a.min)
    print("  %d options were legal under %d times: not judged" % (short_of, a.min))


def show(data):
    for (who, kind), k in sorted(data.items()):
        print("\n%s, %s: %d decisions, %d contested" % (who, kind, k["decisions"], k["contested"]))
        print("  rules: " + ", ".join("%s %d" % r for r in k["rules"].most_common()))
        if k["contested"]:
            print("  decisive: " + ", ".join("%s %.0f%%" % (t, 100 * n / k["contested"]) for t, n in k["decisive"].most_common()))
        for name, o in sorted(k["options"].items(), key=lambda o: (-o[1]["picked"], -mean(o[1]))):
            if not o["valued"]:
                continue
            terms = sorted(o["terms"].items(), key=lambda t: -abs(t[1][0]))
            print("  %-34s picked %d of %d, mean %.0f (%d to %d): %s" % (short(name), o["picked"], o["legal"], mean(o), o["min"], o["max"],
                                                                   ", ".join("%s %.0f" % (t, s / o["valued"]) for t, (s, _) in terms[:8])))
        for s in k["samples"]:
            print("  turn %d: %s (%s)" % (s["turn"], short(s["pick"]) or "no pick", s["rule"]))
            for o in s["options"]:
                if o.get("valued", True):
                    print("    %-32s value %d score %d%s  %s" % (short(o["name"]), o["value"], o["score"], " [%s]" % o["barred"] if "barred" in o else "",
                                                               ", ".join("%s %d" % t for t in o["terms"].items())))


def main():
    signal.signal(signal.SIGPIPE, signal.SIG_DFL)  # cut short by `head`
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("paths", nargs="+")
    p.add_argument("--min", type=int, default=20)
    p.add_argument("--share", type=float, default=60)
    p.add_argument("--kind", default="")
    p.add_argument("--leader", default="")
    p.add_argument("--rows", type=int, default=40)
    p.add_argument("--show", action="store_true")
    p.add_argument("--json")
    a = p.parse_args()
    a.min = max(a.min, 1)
    data, read, refused = load(a.paths)
    if not read:
        sys.exit("no decision log in " + " ".join(a.paths) + "".join("\n  %s: %s" % r for r in refused))
    data = {(w, k): v for (w, k), v in data.items() if a.kind.lower() in k.lower() and a.leader.lower() in w.lower()}
    if a.show:
        show(data)
        return
    every, leaders = by_kind(data)
    general, single, skipped = decisive_rows(every, leaders, a)
    zero, constant, never = option_rows(every, leaders, a)
    coverage(every, leaders, read, refused, skipped, a)

    print("\nONE TERM DECIDES FOR ONE LEADER (over %g%% of its contested picks, the other leaders' median beside it)" % a.share)
    cut(single, a, lambda r: "%-34s %-24s %-34s %5.1f%% of %d (others %.1f%%); most picked %s, worth %.0f, %.0f of it this term" % (
        r["leader"], r["term"], r["kind"], r["share"], r["contested"], r["others_median"], short(r["most_picked"]), r["its_value"], r["of_which_term"]))
    print("\nONE TERM DECIDES FOR EVERYONE (over %g%% of all contested picks, or for most leaders)" % a.share)
    cut(general, a, lambda r: "%-34s %-24s %5.1f%% of %d; over the bar for %d of %d leaders" % (
        r["kind"], r["term"], r["share"], r["contested"], r["leaders_over"], r["leaders"]))
    print("\nALWAYS WORTH 0 OR LESS THOUGH LEGAL (everyone first, then only some leaders)")
    cut(zero, a, lambda r: "%-34s %-34s %d of %d legal valued, mean %.0f, picked %d%s%s" % (
        r["kind"], short(r["option"]), r["valued"], r["legal"], r["mean"], r["picked"],
        "; only for %s leaders: %s" % (r["some_leaders"], ", ".join(r["who"][:4]) + (" .." if len(r["who"]) > 4 else "")) if "some_leaders" in r else "",
        "; barred: " + barred(r["barred"]) if r.get("barred") else ""))
    print("\nTHE VALUE NEVER VARIES")
    cut(constant, a, lambda r: "%-34s %-34s always %d (%d times), picked %d" % (r["kind"], short(r["option"]), r["value"], r["valued"], r["picked"]))
    print("\nNEVER PICKED (what the pick had over it, a decision: score; then the terms that cost it most)")
    cut(never, a, lambda r: "%-34s %-34s legal %d, valued %d%s%s" % (
        r["kind"], short(r["option"]), r["legal"], r["valued"],
        ", lost %d by %.0f on average (own mean %.0f): %s" % (r["lost"], r["deficit"], r["mean"], r["gaps"]) if r["lost"] else ", never compared with a pick",
        "; barred: " + barred(r["barred"]) if r["barred"] else ""))
    if a.json:
        with open(a.json, "w", encoding="utf-8") as f:
            json.dump({"one_leader": single, "everyone": general, "never_positive": zero, "constant": constant, "never_picked": never,
                       "logs": len(read), "refused": refused}, f, indent=1)
        print("\nevery row: " + a.json)


if __name__ == "__main__":
    main()
