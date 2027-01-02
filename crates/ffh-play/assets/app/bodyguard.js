// Who guards whom in a squad (docs/ENGAGEMENTS.md, "Bodyguard"): a bodyguard takes, once per battle,
// a hit that would kill the nearest ally behind it in its lane. The squad grids, the unit card and
// the battle plan mark each pair with one sign, a shield; a hit taken in battle bears it too.

import { h } from "./dom.js";

/** The pairs among `units` (`[{id, lane, row, large, guard}]`, one side's or one squad's; row 0 the
 *  front): `[{guard, ally, lane, from, to}]`, ids, their shared lane and their rows. The nearest unit
 *  ahead in a lane guards, if it is a bodyguard (`Run::bodyguard` in the rules). Each pair once (two
 *  large units share two lanes). */
export function guardPairs(units) {
  const inLane = (u, l) => l === u.lane || (u.large && l === u.lane + 1);
  const out = [];
  for (const ally of units) {
    for (const lane of ally.large ? [ally.lane, ally.lane + 1] : [ally.lane]) {
      let ahead = null;
      for (const u of units) if (u.row < ally.row && inLane(u, lane) && (!ahead || u.row > ahead.row)) ahead = u;
      if (ahead?.guard && !out.some((p) => p.ally === ally.id && p.guard === ahead.id)) out.push({ guard: ahead.id, ally: ally.id, lane, from: ahead.row, to: ally.row });
    }
  }
  return out;
}

/** The units of squad `s` (`cells`: 9 ids, row * 3 + lane; its bound summons) for `guardPairs`; a
 *  summon's id is `summon:<its cell>`. */
export function squadUnits(s, unitOf) {
  const at = new Map();
  (s.cells ?? []).forEach((id, c) => {
    if (id === null || id === undefined) return;
    if (at.has(id)) at.get(id).large = true;
    else at.set(id, { id, lane: c % 3, row: Math.floor(c / 3), large: false, guard: !!unitOf(id)?.engage_bodyguard });
  });
  for (const m of s.summons ?? []) at.set(`summon:${m.cell}`, { id: `summon:${m.cell}`, lane: m.cell % 3, row: Math.floor(m.cell / 3), large: !!m.large, guard: false });
  return [...at.values()];
}

/** The pairs of squad `s`. */
export const squadPairs = (s, unitOf) => guardPairs(squadUnits(s, unitOf));

/** The 9 cells of a squad once unit `id` goes to `t` (`moveTargets`' `{cell, size, swap}`): the unit
 *  it trades places with takes the cells it left (null: it came from another squad). */
export function cellsAfter(cells, id, t) {
  const from = cells.indexOf(id);
  const out = Array.from({ length: 9 }, (_, c) => (cells[c] === id || (t.swap !== null && cells[c] === t.swap) ? null : cells[c] ?? null));
  for (let k = 0; k < t.size; k++) {
    if (t.swap !== null && from >= 0) out[from + k] = t.swap;
    out[t.cell + k] = id;
  }
  return out;
}

/** What `pairs` say of unit `id`, a sentence each; `nameOf(id)` a unit's name. */
export function guardLines(pairs, id, nameOf) {
  const out = pairs.filter((p) => p.guard === id).map((p) => `Guards: ${nameOf(p.ally)}. Once per battle, takes a hit that would kill it.`);
  const by = pairs.filter((p) => p.ally === id).map((p) => nameOf(p.guard));
  if (by.length) out.push(`Guarded by: ${by.join(", ")}.`);
  return out;
}

// The sign: a shield with a cross, in a box of 19 by 21.
const SHIELD = "M9.5 1 L17.5 3.6 V10 C17.5 15 14 18.3 9.5 20 C5 18.3 1.5 15 1.5 10 V3.6 Z";
const CROSS = "M9.5 5 V16 M5.5 9 H13.5";

/** The sign as an element, `cls` its class. */
export function shieldEl(cls) {
  const box = h(`span.${cls}`, { "aria-hidden": "true" });
  box.innerHTML = `<svg viewBox="0 0 19 21"><path d="${SHIELD}" fill="#2c5b8f" stroke="#d9efff" stroke-width="1.6"/><path d="${CROSS}" fill="none" stroke="#d9efff" stroke-width="1.6"/></svg>`;
  return box;
}

/** The sign on a canvas, centred on (x, y), `hgt` px high. */
export function drawShield(g, x, y, hgt) {
  const k = hgt / 21;
  const body = new Path2D(SHIELD);
  g.save();
  g.translate(x - 9.5 * k, y - 10.5 * k);
  g.scale(k, k);
  g.lineJoin = "round";
  g.lineWidth = 4.5;
  g.strokeStyle = "rgba(8, 6, 18, 0.92)";
  g.stroke(body);
  g.fillStyle = "#2c5b8f";
  g.fill(body);
  g.lineWidth = 1.6;
  g.strokeStyle = "#d9efff";
  g.stroke(body);
  g.stroke(new Path2D(CROSS));
  g.restore();
}

/** The marks of `pairs` on a squad grid (`.sq-grid`): a shield between the two units, on a line
 *  through the empty cell between them when there is one. */
export const guardMarks = (pairs) =>
  pairs.map((p) => h("div.sq-guard", { class: p.to - p.from > 1 ? "far" : "", style: { gridColumn: String(p.lane + 2), gridRow: `${p.from + 1} / ${p.to + 2}` } }, shieldEl("sq-shield")));
