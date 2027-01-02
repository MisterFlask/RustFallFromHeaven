// What the Debug menu (debug_menu.js) chooses from and keeps, and its formation board's rules: no
// page, no requests.
//
// A side is a list of units `{type, level, promotions, cell, places}`: `cell` is `row * 3 + lane`, row
// 0 the front (a large unit's first cell), `places` what the unit takes in a squad (its bound summon's
// places too). `units` is the lists' units (`{type, name, size, places, rows, attacks}`).

export const LANES = 3;
const CELLS = 9;
export const SIDES = ["attackers", "defenders"];

const entry = (units, type) => units.find((u) => u.type === type);

/** The places the units of a side take. */
export const placesOf = (side) => side.reduce((n, u) => n + u.places, 0);

/** The cells unit `u` fills at `cell`, or null where it does not fit in the grid. */
function cellsAt(units, u, cell) {
  const size = entry(units, u.type).size;
  return cell >= 0 && cell < CELLS && (cell % LANES) + size <= LANES ? Array.from({ length: size }, (_, k) => cell + k) : null;
}

/** The units of `side` in any of `cells`. */
const standing = (units, side, cells) => side.filter((u) => cellsAt(units, u, u.cell).some((c) => cells.includes(c)));

/** The free cell for a new unit `u` on `side`: in the rows it prefers, the centre lane first. Null
 *  without one. */
export function freeCell(units, side, u) {
  const { rows } = entry(units, u.type);
  for (const row of [...new Set([...(rows ?? []), 0, 1, 2])]) {
    for (const lane of [1, 0, 2]) {
      const cells = cellsAt(units, u, row * LANES + lane);
      if (cells && !standing(units, side, cells).length) return row * LANES + lane;
    }
  }
  return null;
}

/** Why `side` (named `key`) has no room for a unit `u`, or null. */
export function refusal(units, side, key, most, u) {
  if (key === "attackers" && !entry(units, u.type).attacks) return "It cannot attack.";
  const free = most - placesOf(side);
  if (u.places > free) return free < 1 ? "The squad is full." : `It takes ${u.places} places; ${free} ${free === 1 ? "is" : "are"} free.`;
  return freeCell(units, side, u) === null ? "No cell has room for it." : null;
}

/** `side` with unit `u` added, in `cell` when it has room there, else where it prefers. */
export function withUnit(units, side, u, cell = null) {
  const fits = [cell, cell === null ? null : cell - 1].find((c) => {
    const cells = c === null ? null : cellsAt(units, u, c);
    return cells?.includes(cell) && !standing(units, side, cells).length;
  });
  return [...side, { ...u, cell: fits ?? freeCell(units, side, u) }];
}

/** The two sides after unit `i` of side `from` goes to `cell` of side `to`: to free cells, or, on its
 *  own side, in place of a unit of its size, which takes its cell. `{sides, i}` (`i`: where the unit is
 *  listed then); null where it may not go. */
export function moved(units, sides, most, { from, i }, { to, cell }) {
  const u = sides[from][i];
  const size = entry(units, u.type).size;
  // (The pointer may be on a large unit's second cell.)
  for (const at of size > 1 ? [cell, cell - 1] : [cell]) {
    const cells = cellsAt(units, u, at);
    if (!cells?.includes(cell)) continue;
    const there = standing(units, sides[to], cells).filter((x) => x !== u);
    if (from !== to) {
      if (there.length || refusal(units, sides[to], to, most, u)) continue;
      return { sides: { ...sides, [from]: sides[from].toSpliced(i, 1), [to]: [...sides[to], { ...u, cell: at }] }, i: sides[to].length };
    }
    const swap = there[0];
    if (there.length > 1 || (swap && (entry(units, swap.type).size !== size || swap.cell !== at))) continue;
    return { sides: { ...sides, [from]: sides[from].map((x) => (x === u ? { ...u, cell: at } : x === swap ? { ...x, cell: u.cell } : x)) }, i };
  }
  return null;
}

/** `units` by name; those that share a name get their type's words too. */
export function unitChoices(units) {
  const same = new Map();
  for (const u of units) same.set(u.name, (same.get(u.name) ?? 0) + 1);
  const words = (type) => type.replace(/^UNIT_/, "").toLowerCase().replaceAll("_", " ");
  return units.map((u) => ({ ...u, label: same.get(u.name) > 1 ? `${u.name} (${words(u.type)})` : u.name })).sort((a, b) => a.label.localeCompare(b.label) || a.type.localeCompare(b.type));
}

/** The glossary's rows (`{label, combat, tier, stats: {key: number | null}}`) that hold every word of
 *  `search` in their name, of `combat` and `tier` (null: any), sorted by `by` ("label", "combat",
 *  "tier" or a stat), `down` the greatest first; rows without the number last. */
export function glossaryRows(rows, { search = "", combat = null, tier = null, by = "label", down = false } = {}) {
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const value = (r) => (by in r ? r[by] : r.stats[by]) ?? null;
  const less = (a, b) => (typeof a === "string" ? a.localeCompare(b) : a - b);
  return rows
    .filter((r) => words.every((w) => r.label.toLowerCase().includes(w)) && (combat === null || r.combat === combat) && (tier === null || r.tier === tier))
    .sort((a, b) => {
      const [x, y] = [value(a), value(b)];
      if (x === null || y === null) return (x === null) - (y === null) || a.label.localeCompare(b.label);
      return (down ? less(y, x) : less(x, y)) || a.label.localeCompare(b.label);
    });
}

/** The averages of a battle (`debug_averages`) as a table's rows, a row a side:
 *  `[side, damage dealt, casualties]`. */
export function averageRows({ sides }) {
  const num = (x100) => (x100 / 100).toFixed(1);
  return sides.map((s, i) => [["Attackers", "Defenders"][i], `${num(s.damage)} HP`, `${num(s.lost)} of ${s.units} unit${s.units === 1 ? "" : "s"}`]);
}

/** What was chosen last, or the first choices; what the lists no longer have is left out. */
export function choicesFrom(saved, lists) {
  const keep = (list, key) => {
    let side = [];
    // (Saved before the board: type names alone.)
    for (const x of Array.isArray(list) ? list.map((x) => (typeof x === "string" ? { type: x } : x)) : []) {
      const of = entry(lists.units, x?.type);
      if (!of) continue;
      const u = {
        type: x.type,
        level: Number.isInteger(x.level) && x.level >= 1 && x.level <= lists.max_level ? x.level : 1,
        promotions: Array.isArray(x.promotions) ? x.promotions.filter((p) => typeof p === "string") : [],
        places: Number.isInteger(x.places) && x.places >= of.size ? x.places : of.places,
      };
      if (!refusal(lists.units, side, key, lists.places, u)) side = withUnit(lists.units, side, u, Number.isInteger(x.cell) ? x.cell : null);
    }
    return side;
  };
  const among = (list, v) => (list.some((x) => x.type === v) ? v : list[0]?.type);
  return {
    attackers: keep(saved?.attackers ?? ["UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_ARCHER"], "attackers"),
    defenders: keep(saved?.defenders ?? ["UNIT_WARRIOR", "UNIT_WARRIOR", "UNIT_ARCHER"], "defenders"),
    ground: among(lists.grounds, saved?.ground),
    with: Array.isArray(saved?.with) ? saved.with.filter((w) => lists.situations.some((s) => s.type === w)) : lists.situations.map((s) => s.type),
    seal: among(lists.seals, saved?.seal),
  };
}
