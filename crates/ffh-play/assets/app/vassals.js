// Forming a vassal of your own cities (docs/VASSALS.md, section 4): reached from the Cities list.
// The picker lists your cities with a checkbox each (the capital disabled, with its reason); every
// change asks the `form_vassal` query again, whose lines it shows as they come (the count of
// cities chosen, the ruler, the effect, and the first failing reason in red above the button,
// which is then disabled). Forming asks first (it cannot be undone), then sends `form_vassal`.
// The client does no arithmetic and writes no rules text of its own.

import * as api from "./api.js";
import { h, errorText } from "./dom.js";
import { openModal, ask } from "./modals.js";
import { run } from "./commands.js";

/** The Form a vassal picker; resolves when it closes. */
export async function openFormVassal() {
  const chosen = new Set();
  const m = openModal({ title: "Form a vassal", body: [h("p.dim", "…")], tag: "form-vassal", buttons: [{ label: "Close", value: null }] });
  const load = async () => {
    let r;
    try {
      r = await api.query("form_vassal", { cities: [...chosen] });
    } catch (e) {
      return m.setBody(h("p.warn", errorText(e)));
    }
    if (m.closed) return;
    const rows = r.cities.map((c) =>
      h(
        "label.vassal-city",
        { title: c.disabled ?? "", "data-city": c.id },
        h("input", {
          type: "checkbox",
          checked: c.chosen,
          disabled: !!c.disabled,
          onchange: (e) => {
            if (e.target.checked) chosen.add(c.id);
            else chosen.delete(c.id);
            load();
          },
        }),
        ` ${c.capital ? "★ " : ""}${c.name}`,
        c.disabled ? h("span.dim", ` · ${c.disabled}`) : null,
      ),
    );
    m.setBody(
      h("div.vassal-cities", rows),
      h("p.vassal-chosen", r.chosen_line),
      r.ruler ? h("p.vassal-ruler", r.ruler) : null,
      h("p.vassal-effect", r.effect),
      r.refusal ? h("p.warn.vassal-refusal", r.refusal) : null,
    );
    m.setButtons([
      { label: r.button, primary: true, disabled: !!r.refusal, onClick: () => confirmForm(r, [...chosen], m) },
      { label: "Close", value: null },
    ]);
  };
  load();
  return m.done;
}

/** Asks before forming (it cannot be undone), then forms the vassal and closes the picker. */
async function confirmForm(r, cities, m) {
  const yes = await ask("Form a vassal", r.confirm, [
    { label: r.button, value: true, primary: true },
    { label: "Cancel", value: null },
  ], { tag: "form-vassal-confirm" });
  if (!yes) return;
  await run({ c: "form_vassal", cities });
  m.close(true);
}
