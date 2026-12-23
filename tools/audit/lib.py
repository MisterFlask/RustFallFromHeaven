"""Shared by the audit's scripts (docs/AUDIT.md): the merged tables, the texts, the ledger."""
import json
import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(REPO, "tools"))
import jsonc  # noqa: E402

DATA = os.environ.get("FFH_DATA_DIR") or os.path.join(REPO, "data")
# The tables whose rows are the audit's entities.
ENTITY_TABLES = ["units", "buildings", "spells", "projects", "techs", "civics", "promotions", "traits",
                 "civilizations", "leader_heads", "improvements", "bonuses", "religions", "specialists",
                 "events", "event_triggers"]


def tables():
    """{table: [row]} as the game loads them: each table's file, then the cards' rows (key
    `_file` says where a row comes from, `_index` its id)."""
    out = {}
    j = os.path.join(DATA, "json")
    for f in sorted(os.listdir(j)):
        if f.endswith(".jsonc"):
            doc = jsonc.load(os.path.join(j, f))
            if isinstance(doc, list):
                out[f[:-6]] = [dict(e, _file=f) for e in doc if isinstance(e, dict)]
    for f in sorted(os.listdir(os.path.join(j, "cards"))):
        if f.endswith(".jsonc"):
            for t, rows in jsonc.load(os.path.join(j, "cards", f)).items():
                if t != "text":
                    out[t].extend(dict(e, _file="cards/" + f) for e in rows)
    for rows in out.values():
        for i, r in enumerate(rows):
            r["_index"] = i
    return out


def texts():
    """{TXT_KEY: English}, the cards' texts replacing."""
    out = {}
    with open(os.path.join(DATA, "text", "en.tsv"), encoding="utf-8") as f:
        for line in f:
            k, _, v = line.rstrip("\n").partition("\t")
            if k:
                out[k] = v
    d = os.path.join(DATA, "json", "cards")
    for f in sorted(os.listdir(d)):
        if f.endswith(".jsonc"):
            out.update(jsonc.load(os.path.join(d, f)).get("text", {}))
    return out


def plain(s):
    """A text without Civ4 markup."""
    s = s.replace("[NEWLINE]", "\n").replace("[ICON_BULLET]", "\n- ")
    s = re.sub(r"\[PARAGRAPH:\d+\]", "\n", s)
    return re.sub(r"\[[^\]\n]*\]", "", s).strip()


def ledger():
    p = os.path.join(REPO, "docs", "audit", "findings.jsonl")
    if not os.path.exists(p):
        return []
    with open(p, encoding="utf-8") as f:
        return [json.loads(x) for x in f if x.strip()]
