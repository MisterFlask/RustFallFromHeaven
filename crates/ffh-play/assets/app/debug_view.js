// What the Debug menu (debug_menu.js) chooses from and keeps: no page, no requests.

/** The units of a side's list `types` as rows `[{type, n}]`, in the order they were added. */
export function unitRows(types) {
  const rows = [];
  for (const type of types) {
    const row = rows.find((r) => r.type === type);
    if (row) row.n++;
    else rows.push({ type, n: 1 });
  }
  return rows;
}

/** The places `types` take in a squad (a large unit takes two). `units`: the lists' units. */
export function placesOf(types, units) {
  return types.reduce((n, t) => n + (units.find((u) => u.type === t)?.places ?? 1), 0);
}

/** `units` by name; those that share a name get their type's words too. */
export function unitChoices(units) {
  const same = new Map();
  for (const u of units) same.set(u.name, (same.get(u.name) ?? 0) + 1);
  const words = (type) => type.replace(/^UNIT_/, "").toLowerCase().replaceAll("_", " ");
  return units.map((u) => ({ ...u, label: same.get(u.name) > 1 ? `${u.name} (${words(u.type)})` : u.name })).sort((a, b) => a.label.localeCompare(b.label) || a.type.localeCompare(b.type));
}

/** The averages of a battle (`debug_averages`) as a table's rows, a row a side:
 *  `[side, damage dealt, casualties]`. */
export function averageRows({ sides }) {
  const num = (x100) => (x100 / 100).toFixed(1);
  return sides.map((s, i) => [["Attackers", "Defenders"][i], `${num(s.damage)} HP`, `${num(s.lost)} of ${s.units} unit${s.units === 1 ? "" : "s"}`]);
}

/** What was chosen last, or the first choices; what the lists no longer have is left out. */
export function choicesFrom(saved, lists) {
  const keep = (types, attack) => {
    const ok = Array.isArray(types) ? types.filter((t) => lists.units.some((u) => u.type === t && (!attack || u.attacks))) : [];
    return placesOf(ok, lists.units) <= lists.places ? ok : [];
  };
  const among = (list, v) => (list.some((x) => x.type === v) ? v : list[0]?.type);
  return {
    attackers: keep(saved?.attackers ?? ["UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_ARCHER"], true),
    defenders: keep(saved?.defenders ?? ["UNIT_WARRIOR", "UNIT_WARRIOR", "UNIT_ARCHER"], false),
    ground: among(lists.grounds, saved?.ground),
    with: Array.isArray(saved?.with) ? saved.with.filter((w) => lists.situations.some((s) => s.type === w)) : lists.situations.map((s) => s.type),
    seal: among(lists.seals, saved?.seal),
  };
}
