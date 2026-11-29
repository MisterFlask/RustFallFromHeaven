// The blocking decisions (modals.js `showDecision`): the pure helpers of what a decision's option
// shows under its label, kept free of the DOM for the node tests.

/** The notes under a decision option's label, in order: why it is refused (red), then the first
 *  line of its effect. `[{warn, text}]`. */
export function optionNotes(o) {
  const out = [];
  if (o?.reason) out.push({ warn: true, text: o.reason });
  if (o?.help) out.push({ warn: false, text: o.help.split("[NEWLINE]")[0] });
  return out;
}
