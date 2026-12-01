// City guards (docs/SIEGES.md; docs/HUMAN.md, "Sieges"): how a city's guard squad reads in the
// client. The view's city tiles and the city query carry `guards` (`{type, name, alive, of, hp,
// max_hp, defense, muster: {percent, per_turn, turns, stopped, text}}`, view/guards.rs; the city
// query adds `text`, `calc` and `reminders`). The HD-2D plate draws a pip a guard place under the
// city's name (a living guard's filled by its HP left, a fallen one's an empty outline); Cataclysm's
// cities still send `sentinels` (HP left each, 0 breached), drawn by the same pips. The city screen
// shows a chip (`Guards 4/5 · Wall Guard`), the plot tooltip a count (`, Guards 4/5`).
// Pure: no DOM and no state, so the node tests read it.

/** The pips under `city`'s plate (a view city tile): `[{pct, fallen}]`, one a guard place (the
 *  living guards' HP left in percent, then a fallen pip for each missing guard), or, for a
 *  Cataclysm city, one a Sentinel (`fallen` false: a breached one is drawn empty). [] for none. */
export function platePips(city) {
  const g = city?.guards;
  if (g && Array.isArray(g.hp)) {
    const out = g.hp.map((p) => ({ pct: Math.max(0, Math.min(100, p)), fallen: false }));
    for (let i = out.length; i < (g.of ?? 0); i++) out.push({ pct: 0, fallen: true });
    return out;
  }
  if (Array.isArray(city?.sentinels)) return city.sentinels.map((p) => ({ pct: Math.max(0, Math.min(100, p)), fallen: false }));
  return [];
}

/** A pip's fill colour by its HP left (the Sentinel pips' colours); null for a fallen guard's
 *  (an outline only). */
export function pipColour(pip) {
  if (pip.fallen) return null;
  return pip.pct > 50 ? "#c8b89a" : pip.pct > 0 ? "#d88a3a" : "#5a1010";
}

/** The city screen's Guards chip: `Guards 4/5 · Wall Guard`; "" without guards. */
export function guardChipText(g) {
  if (!g) return "";
  return `Guards ${g.alive}/${g.of} · ${g.name}`;
}

/** The plot tooltip's count after the city's size: `, Guards 4/5`; "" without guards. */
export function guardTipText(city) {
  const g = city?.guards;
  return g ? `, Guards ${g.alive}/${g.of}` : "";
}

/** The guards' own entry in a garrison's list: `Guards: 5 Wall Guard` (by type, the most first;
 *  `types` the guards' unit types, `name(t)` a type's name); null for none. */
export function guardsEntry(types, name) {
  if (!types?.length) return null;
  const n = new Map();
  for (const t of types) n.set(t, (n.get(t) ?? 0) + 1);
  return `Guards: ${[...n].sort((a, b) => b[1] - a[1]).map(([t, k]) => `${k} ${name(t)}`).join(", ")}`;
}

/** The Besieged chip's tooltip, a line each: by how many units, then what the siege stops (with
 *  an open harbor, what it halves). `c`: the city query (`besiegers`, `harbour`). */
export function besiegedLines(c) {
  const n = c?.besiegers ?? 0;
  return [
    `Besieged by ${n} enemy unit${n === 1 ? "" : "s"} next to the city.`,
    c?.harbour?.state === "open" ? "City healing and guard muster run at half rate while the harbor stays open." : "No healing from the city. Guards do not heal or return.",
  ];
}

/** The Guards chip's tooltip lines around its calculation: the count (`Wall Guard: 4 of 5.`)
 *  first, the muster's line (none when the squad is full) last: `{head, muster}`. */
export function guardTipLines(g) {
  return { head: g?.text ?? "", muster: g?.muster?.text ?? null };
}
