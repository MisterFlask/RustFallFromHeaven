// The raid war (docs/RAIDS.md, 13.14; docs/HUMAN.md, "Raid wars"): the pure helpers of its
// screens, tested in test/raid_war.test.mjs. The server writes every text (Foreign affairs' row:
// `raid_war`, `raid_declare`, `war_escalates`, `truce_until`; the view's `pending.raid_cap`; the
// confirms `raid_cap` and `raid_city`); this module only puts them in order.

/** Whether Foreign affairs offers `Declare war` on row `p`: when it may be declared and there is
 *  no war, or the war is a raid war (declaring war turns it into a war). */
export function offersWar(p) {
  return !!p?.can_declare_war && (!p.war || !!p.raid_war);
}

/** Whether the row offers `Declare a raid` (enabled or not: `p.raid_declare.enabled`). */
export function offersRaid(p) {
  return !!p?.raid_declare;
}

/** The relation of row `p` (no crusade's Host): `{kind: "raid" | "war" | "peace", state,
 *  truce}`; `state`: a raid war's state line (`squads on their land 1 of 2 · ...`); `truce`:
 *  `truce until turn 31` while a truce holds, else null. */
export function relation(p) {
  const truce = p?.truce_until !== null && p?.truce_until !== undefined ? `truce until turn ${p.truce_until}` : null;
  if (p?.raid_war) return { kind: "raid", state: p.raid_war.state, truce };
  return { kind: p?.war ? "war" : "peace", state: null, truce };
}

/** The lines of `Declare a raid`'s question (`raid_declare`): the head line (it names the
 *  target), then who is drawn in, the pacts, and what it costs with them. The rule is the
 *  keyword's reminder, in its own box. */
export function raidQuestion(raid) {
  return [...(raid?.lines ?? []), raid?.drawn, raid?.pacts, raid?.memory].filter(Boolean);
}

/** The war question's extra line in a raid war (`war_escalates`), or null. */
export function warEscalates(p) {
  return p?.raid_war && p.war_escalates ? p.war_escalates : null;
}

/** The End turn button's tooltip: the raid war's question while ending the turn would cross
 *  its cap (`pending.raid_cap`), each on its own line, before `base`. */
export function endTurnTitle(pending, base) {
  const lines = pending?.raid_cap ?? [];
  return lines.length ? [...lines, base].join("\n") : base;
}

/** The command to resend after a raid war's question was answered yes: the end turn (`raid_cap`)
 *  or the order onto a city (`raid_city`; a go-to mission is resent as the move it is). */
export function answerYes(c, confirm) {
  if (confirm.kind === "raid_cap") return { ...c, declare_war: true };
  if (c.c === "engage" || c.c === "move") return { ...c, declare_war: true };
  return { c: "move", units: c.units, x: c.data1, y: c.data2, append: c.append ?? false, declare_war: true };
}
