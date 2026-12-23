// The rich tooltips of the game's types (a unit, a building, a promotion, a civic, ...): the
// name, a unit's numbers, what it does (the data's `effects`: the server's help texts, ports of
// C++ `CvGameTextMgr`; else its XML help), its strategy text and what a click does. Also the
// tooltips of a number by its parts (a city's mood and health, the gold rate, an attitude, the
// combat modifiers): one part a line, the numbers in a column (`partsList`).

import { h } from "./dom.js";
import { render as markup } from "./markup.js";
import { S, info, dname } from "./state.js";
import { remindersNode } from "./keywords.js";

/** The Unit Card of a unit type (unit_card.js `unitTypeCard`, which registers itself here when it
 *  loads: importing it would pull the art modules into every module that shows a tooltip, the
 *  node tests' too). */
let unitTypeCard = null;
export function setUnitTypeCard(f) {
  unitTypeCard = f;
}

/** What entry `i` of `kind` does, as markup: its generated `effects`, else its XML help; "". */
export function effectsOf(kind, i) {
  const e = info(kind, i);
  const base = e?.effects || e?.help || "";
  // Engagement combat (docs/ENGAGEMENTS.md): what a unit's or promotion's first strikes,
  // withdrawal, collateral, Blitz and combat limit mean in a battle (the data's
  // `effects_engagement`).
  const battle = e?.effects_engagement ?? null;
  return battle ? (base ? `${base}[NEWLINE]${battle}` : battle) : base;
}

/** What entry `[kind, i]` (`info`; null for none) does, as markup, for a choice labelled `label`:
 *  without a first line that only repeats the label. "" for nothing. */
export function choiceHelp(info, label) {
  const lines = info ? effectsOf(info[0], info[1]).split("[NEWLINE]") : [];
  if (lines.length && lines[0].replace(/\[[^\]]*\]/g, "").trim() === label) lines.shift();
  return lines.join("[NEWLINE]");
}

/** The rich tooltip (tips.js) of entry `i` of table `kind`: a function making the content when
 *  the tip shows. `hint`: what a click does; `extra`: nodes after the effects (a city's numbers,
 *  a reason it cannot be had); `effects` and `reminders`: in place of the static data's (a
 *  leader's as it is now, `leaderTip`). */
export function infoTip(kind, i, { hint = null, extra = null, title = null, effects = null, reminders = null } = {}) {
  return () => {
    const e = info(kind, i);
    if (!e) return hint ? h("div.tip-hint", hint) : null;
    // A unit type: the Unit Card (unit_card.js), the same card a unit on the map shows. Its
    // `effects` only when the data has no `sections` (an older server).
    if (kind === "UnitType" && unitTypeCard) return unitTypeCard(i, { hint, extra, title, effects: e.sections ? "" : effectsOf(kind, i) });
    const does = effects ?? effectsOf(kind, i);
    return [
      h("div.tip-title", title ?? dname(kind, i)),
      does ? h("div.tip-effects", markup(does)) : null,
      extra,
      e.strategy ? h("div.tip-strategy", markup(e.strategy)) : null,
      hint ? h("div.tip-hint", hint) : null,
      // Its keywords' reminder text: boxes beside the tooltip (tips.js), not in it.
      remindersNode(reminders ?? e.reminders),
    ];
  };
}

/** The tooltip of a player's leader with the traits it has now: `now` is the `players` query's
 *  `leader_now` (yours: `my_leader`). Traits change in a game (Adaptive, Insane, cards), and the
 *  static data has those the leader starts with. */
export function leaderTip(leader, now, title = null) {
  return infoTip("LeaderHeadType", leader, { title, effects: now?.help ?? null, reminders: now?.reminders ?? null });
}

/** Your leader's traits in a line (`now`: the `players` query's `my_leader`), or null for none. */
export function traitsText(now) {
  return now?.traits?.length ? `Your traits: ${now.traits.join(", ")}.` : null;
}

/** A number with its sign, a true minus for a loss: "+3", "−2", "0". */
function signedNum(n) {
  return n > 0 ? `+${n}` : n < 0 ? `−${-n}` : "0";
}

/** A number by its parts, as a tooltip's list: one part a line, its number right-aligned in a
 *  column before its label. Each group of `groups` is a head (`icon` node, `head`, `total` at the
 *  right) over its `rows` `[label, n]` (n 0 or null: a line without a number); a part counts for
 *  the reader when `n * sense` > 0 (green) and against when < 0 (red), `sense` 0 leaves it plain.
 *  `unit` follows each number ("%"); `sign` false shows counts without a "+". Groups without rows
 *  are left out; null when none has any. */
export function partsList(groups, { unit = "", sign = true } = {}) {
  const cells = [];
  for (const g of groups) {
    if (!g?.rows?.length) continue;
    if (g.head) cells.push(h("div.pl-head", g.icon ?? null, h("span", g.head), g.total !== null && g.total !== undefined ? h("span.pl-total", String(g.total)) : null));
    for (const [label, n] of g.rows) {
      const s = (n ?? 0) * (g.sense ?? 1);
      cells.push(h(`span.pl-n${s > 0 ? ".good" : s < 0 ? ".warn" : ""}`, n ? `${sign ? signedNum(n) : n}${unit}` : ""), h("span.pl-label", label));
    }
  }
  return cells.length ? h(`div.parts-list${groups.some((g) => g?.head) ? ".grouped" : ""}`, cells) : null;
}

/** What room city `c`'s mood (`happy`: the `city` query's `happiness`) or health leaves before
 *  trouble, in words: how many more citizens it takes, or what the excess costs. */
export function roomText(c, happy) {
  const room = happy ? c.happiness.happy - c.happiness.unhappy : c.health.good - c.health.bad;
  const s = Math.abs(room) > 1 ? "s" : "";
  if (happy) return room > 0 ? `Room for ${room} more citizen${s} before unrest` : room === 0 ? "At happiness limit: the next citizen will cause unrest" : `${-room} angry citizen${s} (not working)`;
  return room > 0 ? `Room for ${room} more citizen${s} before unhealthiness costs food` : room === 0 ? "At health limit: the next citizen costs 1 food/turn" : `Unhealthy: −${-room} food/turn`;
}

/** The tooltip of city `c`'s mood (`happy`) or health (the `city` query): its happy and unhappy
 *  (healthy and unhealthy) citizens by their causes, each list summing to its count, then the
 *  room left and `notes`; `icon(name)` makes an interface icon ("happy", "unhealthy", ...). */
export function moodTip(c, happy, icon, notes = []) {
  const groups = happy
    ? [
        { head: "Happy", icon: icon("happy"), total: c.happiness.happy, rows: c.happiness.happy_parts },
        { head: "Unhappy", icon: icon("unhappy"), total: c.happiness.unhappy, rows: c.happiness.unhappy_parts, sense: -1 },
      ]
    : [
        { head: "Healthy", icon: icon("health"), total: c.health.good, rows: c.health.good_parts },
        { head: "Unhealthy", icon: icon("unhealthy"), total: c.health.bad, rows: c.health.bad_parts, sense: -1 },
      ];
  return [
    h("div.tip-title", happy ? "Mood" : "Health"),
    partsList(groups) ?? h("div.dim", "Nothing either way."),
    h("div.tip-hint", roomText(c, happy)),
    notes.filter(Boolean).map((n) => h("div.tip-hint", n)),
  ];
}
