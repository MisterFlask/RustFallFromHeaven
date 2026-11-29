// Casus belli (docs/RAIDS.md, section 14; docs/HUMAN.md, "Casus belli"): the pure helpers of its
// screens, tested in test/casus_belli.test.mjs. The server writes every text (Foreign affairs'
// row: `casus_belli`, `standing`, `declare_standing`; the view's `players[].declared_on_us`; the
// confirms' `standing`); this module only puts them in order.

/** The keyword's type name. */
export const KEYWORD = "KEYWORD_CASUS_BELLI";

/** The row's lines under the relation, in order: the casus belli the human holds, the one held
 *  against it, the war's standing. Each `{text, keyword}`; `keyword`: the line names a casus
 *  belli (the keyword's chip goes beside it). Empty when nothing applies. */
export function rowLines(p) {
  const out = [];
  const cb = p?.casus_belli;
  if (cb?.ours?.text) out.push({ text: cb.ours.text, keyword: true });
  if (cb?.theirs?.text) out.push({ text: cb.theirs.text, keyword: true });
  if (p?.standing?.text) out.push({ text: p.standing.text, keyword: false });
  return out;
}

/** Splits `text` around the first occurrence of the keyword's name (`Casus belli`, matched
 *  without case): `[before, name as written, after]`, or null when it is not there. The chip
 *  stands in for the name. */
export function splitKeyword(text, name) {
  if (!text || !name) return null;
  const i = text.toLowerCase().indexOf(name.toLowerCase());
  if (i < 0) return null;
  return [text.slice(0, i), text.slice(i, i + name.length), text.slice(i + name.length)];
}

/** The war question's lines on the casus belli and the pacts (`declare_standing`), in order. */
export function questionLines(p) {
  return (p?.declare_standing ?? []).filter(Boolean);
}

/** A confirm's lines on the casus belli and the pacts (`standing` of `declare_war`, `raid_city`,
 *  `raid_pillage`, `raid_cap`), in order. */
export function confirmLines(confirm) {
  return (confirm?.standing ?? []).filter(Boolean);
}

/** The line under the leader's words when it declared a war of conquest on the human
 *  (`declared_on_us` of its brief entry), or null. */
export function declaredOnYou(brief) {
  return brief?.declared_on_us ?? null;
}
