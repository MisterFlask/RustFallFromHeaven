// Held cities (docs/VASSALS.md, 5.9): the pure helpers of what the page says of a city held for
// a vassal (the view's `held`: `{label, text, passes, reminders}`) and of a decision option's
// notes (its refusal first, then its effect). Kept free of the DOM for the node tests.

/** The one line of a held city: `Held for a Bannor vassal. Passes when the war with the Bannor
 *  ends.` ("" when not held). */
export function heldLine(held) {
  return held ? `${held.text}. ${held.passes}` : "";
}

/** The notes under a decision option's label, in order: why it is refused (red), then the first
 *  line of its effect. `[{warn, text}]`. */
export function optionNotes(o) {
  const out = [];
  if (o?.reason) out.push({ warn: true, text: o.reason });
  if (o?.help) out.push({ warn: false, text: o.help.split("[NEWLINE]")[0] });
  return out;
}
