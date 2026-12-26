// Keywords and reminder text (docs/PLAY_DESIGN.md, "Keywords and reminder text"; docs/HUMAN.md):
// the pure helpers of the reminder boxes and the keyword chips (keywords.js), tested in
// test/keywords.test.mjs. The server decides which reminders an entity has (`reminders: [{key,
// name, text, with}]` beside its rules text); this module only lays them out.

/** The chips of an entry: one per reminder, in the server's order (`{key, name}`). */
export function chipsOf(reminders) {
  return (reminders ?? []).map((r) => ({ key: r.key, name: r.name }));
}

/** The reminders a chip of keyword `key` shows: its own, then those it implies (`with`), in the
 *  server's order; `[]` for a key the list does not hold. */
export function remindersFor(reminders, key) {
  const list = reminders ?? [];
  const own = list.find((r) => r.key === key);
  if (!own) return [];
  const keys = own.with?.length ? own.with : [key];
  return keys.map((k) => list.find((r) => r.key === k)).filter(Boolean);
}

/** Whether the reminder boxes go below the tooltip (a narrow window) rather than beside it. */
export function stackedLayout(vw) {
  return vw < 600;
}

/** Where a tooltip (`main`, `{w, h}`; 0 x 0 when it has nothing but reminders) and its reminder
 *  boxes (`side`, `{w, h}`, or null) go near the pointer (`x`, `y`) in a `vw` x `vh` window: beside
 *  it at the right on a wide window, below it on a narrow one (`stacked`), the whole kept inside
 *  the window (`below`: below it on any). Returns `{main: {left, top}, side: {left, top} | null, stacked}`. */
export function tipLayout({ x, y, vw, vh, main, side = null, pad = 14, gap = 6, margin = 4, below = stackedLayout(vw) }) {
  const mw = main?.w ?? 0;
  const mh = main?.h ?? 0;
  const has = !!side && side.w > 0 && side.h > 0;
  const stacked = has && below;
  const sw = has ? side.w : 0;
  const sh = has ? side.h : 0;
  const g = mw && mh && has ? gap : 0;
  const W = stacked ? Math.max(mw, sw) : mw + g + sw;
  const H = stacked ? mh + g + sh : Math.max(mh, sh);
  let left = x + pad;
  let top = y + pad;
  if (left + W > vw - margin) left = Math.max(margin, x - pad - W);
  if (top + H > vh - margin) top = Math.max(margin, y - pad - H);
  return {
    main: { left, top },
    side: has ? (stacked ? { left, top: top + mh + g } : { left: left + mw + g, top }) : null,
    stacked,
  };
}

/** Where a tooltip (`main`) and its reminder boxes (`side`) go beside element box `rect`
 *  ({left, top, right, bottom}) without covering it, kept inside the window: below it, else above
 *  it, else to its right, else to its left (the first that fits). Returns `tipLayout`'s shape plus
 *  `fits`; when none fits, `fits` is false and the place is `tipLayout`'s at the element's
 *  bottom-left corner. The block is the one `tipLayout` places: the reminder boxes beside the
 *  tooltip, or under it on a narrow window. */
export function anchoredLayout({ rect, vw, vh, main, side = null, gap = 6, margin = 4, below = stackedLayout(vw) }) {
  const mw = main?.w ?? 0;
  const mh = main?.h ?? 0;
  const has = !!side && side.w > 0 && side.h > 0;
  const stacked = has && below;
  const sw = has ? side.w : 0;
  const sh = has ? side.h : 0;
  const g = mw && mh && has ? gap : 0;
  const W = stacked ? Math.max(mw, sw) : mw + g + sw;
  const H = stacked ? mh + g + sh : Math.max(mh, sh);
  // A coordinate moved so that a block of size `size` from it stays inside [margin, end - margin].
  const clamp = (v, size, end) => Math.max(margin, Math.min(v, end - margin - size));
  const wide = W <= vw - 2 * margin;
  const tall = H <= vh - 2 * margin;
  const tries = [
    // Below, then above: the block's left at the element's, moved to stay inside the window.
    { left: clamp(rect.left, W, vw), top: rect.bottom + gap, ok: (p) => wide && p.top + H <= vh - margin },
    { left: clamp(rect.left, W, vw), top: rect.top - gap - H, ok: (p) => wide && p.top >= margin },
    // Right, then left: the block's top at the element's, moved likewise.
    { left: rect.right + gap, top: clamp(rect.top, H, vh), ok: (p) => tall && p.left + W <= vw - margin },
    { left: rect.left - gap - W, top: clamp(rect.top, H, vh), ok: (p) => tall && p.left >= margin },
  ];
  const at = tries.find((p) => p.ok(p));
  if (!at) return { ...tipLayout({ x: rect.left, y: rect.bottom, vw, vh, main, side, gap, margin, below }), fits: false };
  const { left, top } = at;
  return {
    main: { left, top },
    side: has ? (stacked ? { left, top: top + mh + g } : { left: left + mw + g, top }) : null,
    stacked,
    fits: true,
  };
}
