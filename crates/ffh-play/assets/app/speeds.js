// The resources that speed a build up, as chips: each resource's icon and its percent, lit when it
// is connected, marked when it is in the player's borders and not connected yet, dim otherwise
// (docs/START.md, "The first turns"). The server's rows: `{bonus, percent, state}`, `state` one of
// `connected`, `borders`, `none` (view/speeds.rs).

import { dname } from "./state.js";
import { h, typeIconOf } from "./dom.js";

/** The words of a row for resource `name`: its tooltip. Pure (tested). */
export function speedText(name, { percent, state }) {
  const rule = `${percent > 0 ? "+" : ""}${percent}% production with ${name}.`;
  if (state === "connected") return `${rule} Connected.`;
  if (state === "borders") return `${rule} In your borders, not connected.`;
  return `${rule} Not connected.`;
}

/** The chips of `rows`, or null when there are none. */
export function speedChips(rows) {
  if (!rows?.length) return null;
  return h(
    "span.speed-chips",
    rows.map((r) => {
      const name = dname("BonusType", r.bonus);
      const text = speedText(name, r);
      const mark = r.state === "connected" ? "✓" : r.state === "borders" ? "!" : null;
      return h(
        `span.speed-chip.${r.state}`,
        { "data-bonus": r.bonus, "aria-label": text, tip: text },
        typeIconOf("bonus", r.bonus, 16) ?? h("span", name),
        `${r.percent > 0 ? "+" : ""}${r.percent}%`,
        mark ? h("b.speed-mark", { "aria-hidden": "true" }, mark) : null,
      );
    }),
  );
}
