// The units of the plot tooltip as text (units.js showTip): alike units together, grouped by owner,
// each owner named only on a plot that is not all yours, and only what is not the normal case (a
// level above 1, health below 100%) in parentheses. Pure: no DOM, no state.

/** The units of a plot as rows of alike units, in order of first appearance: `{key, u, health, n,
 *  force}`. Alike: same owner, type, level and health. Only special names split a group. A unit with a line of its own (Wounds,
 *  a card, a caravan) is a row of its own (`key` null). `known` maps a unit id to the plot query's
 *  fields for it, merged over the view's. */
export function unitRows(units, known = new Map()) {
  const rows = [];
  for (const u0 of units) {
    const u = { ...u0, ...(known.get(u0.id) ?? {}) };
    const health = u.hp < u.max_hp ? Math.round((100 * u.hp) / u.max_hp) : 100;
    const own = Boolean(u.wounds || u.caravan);
    // List a lone recruit by name, but keep whole companies legible.
    const name = u.look?.sex ? "" : u.name ?? "";
    const key = own ? null : `${u.owner}|${u.type}|${name}|${u.level}|${health}`;
    const same = key && rows.find((r) => r.key === key);
    const f = u.force ?? 0;
    if (same) {
      if (same.u.look?.sex) same.u.name = null;
      same.n += 1;
      same.force += f;
    } else rows.push({ key, u, health, n: 1, force: f });
  }
  return rows;
}

/** A tile's defense (hills, forest, a fort) in short and in words. Land units get it only against
 *  missiles (docs/ENGAGEMENTS.md); ships get it in their battles, so on water the number stands alone.
 *  A land bridge (the Causeway) carries land units on water, where every attack is a duel that counts it.
 *  A city's guards grow with the city's own part of it in every battle. */
export function tileDefense(defense, { water = false, city = false, bridge = false } = {}) {
  const n = `${defense}%`;
  if (!defense || bridge) return { short: n, long: n };
  return { short: water ? n : `${n} vs. missiles`, long: `${n} (land units${city ? " except city guards" : ""}: only against missiles)` };
}

/** The lines of the city screen's defense chip: whom the city's defense helps (as `tileDefense`),
 *  and the damage bombardment did to it. */
export function cityDefenseLines(damage = 0) {
  return [
    "Raises the HP, defence, and magic defence of the city's guards.",
    "Other land units in the city get it only against missiles.",
    damage ? `Damaged by ${damage}` : null,
  ].filter(Boolean);
}

/** The parenthesis of a row, without the parentheses: `level L` when L > 1, `H% health` below
 *  100; "" for the normal case. */
export function rowMeta(row) {
  const bits = [];
  if (row.u.level > 1) bits.push(`level ${row.u.level}`);
  if (row.health < 100) bits.push(`${row.health}% health`);
  return bits.join(", ");
}

/** One entry's text: `Warrior ×2 (level 3)`. */
export function entryText(e) {
  return `${e.name}${e.n > 1 ? ` ×${e.n}` : ""}${e.meta ? ` (${e.meta})` : ""}`;
}

/** The rows by owner, in order of first appearance, at most `cap` rows in all:
 *  `{groups: [{owner, label, entries: [{name, n, meta}], own: [{row, name, n, meta}]}], rest}`.
 *  `label` is the owner's name when the plot holds units that are not `me`'s, else null; `own` are
 *  the rows with a line of their own, shown after their owner's line; `rest` counts the units of
 *  the rows past the cap. `nameOf(u)` and `ownerName(player)` give the names. */
export function stackGroups(rows, { me, nameOf, ownerName, cap = 8 }) {
  const mixed = rows.some((r) => r.u.owner !== me);
  const groups = [];
  for (const row of rows.slice(0, cap)) {
    let g = groups.find((x) => x.owner === row.u.owner);
    if (!g) groups.push((g = { owner: row.u.owner, label: mixed ? ownerName(row.u.owner) : null, entries: [], own: [] }));
    const entry = { name: nameOf(row.u), n: row.n, meta: rowMeta(row) };
    if (row.key === null) g.own.push({ row, ...entry });
    else g.entries.push(entry);
  }
  const rest = rows.slice(cap).reduce((t, r) => t + r.n, 0);
  return { groups, rest };
}
