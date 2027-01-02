// The Debug menu's two unit dialogs: the unit glossary (every unit that fights on land, its battle
// numbers and its card) and a unit's level and promotions. The numbers and what a unit can have are the
// server's (the data's `battle` sheets, the session op `debug_unit`).

import * as api from "./api.js";
import { h, errorText } from "./dom.js";
import { S, info, dname, tidx } from "./state.js";
import { openModal } from "./modals.js";
import { render as markup } from "./markup.js";
import { unitFigure } from "./isoui.js";
import { promotionIcon } from "./look.js";
import { unitTypeCard } from "./unit_card.js";
import { engageStats } from "./engagements.js";
import { effectsOf } from "./infotips.js";
import { glossaryRows } from "./debug_view.js";
import { promotionName } from "./debug_board.js";

const COLUMNS = [
  ["label", "Unit"],
  ["combat", "Type"],
  ["tier", "Tier"],
  ["hp", "HP"],
  ["attack", "ATK"],
  ["defense", "DEF"],
  ["magic", "MAG"],
  ["magic_defense", "MDEF"],
  ["speed", "SPD"],
];

/** The glossary of `units` (the lists' units with their `label`), the unit `type` shown first.
 *  `adds`: what it can do with the unit shown, `[{label, refusal(type), run(type)}]` (`run` answers
 *  whether the glossary closes). */
export function openGlossary({ units, type = null, adds }) {
  const rows = units.map((u) => {
    const i = tidx("UnitType", u.type);
    const t = info("UnitType", i);
    const stats = Object.fromEntries((engageStats({ type: i, ...t.battle }) ?? []).map((s) => [s.key, s.off ? null : Number(s.value)]));
    return { ...u, i, stats, tier: t.tier || null, combat: t.unit_combat >= 0 && t.unit_combat != null ? dname("UnitCombatType", t.unit_combat).replace(/ Units$/, "") : null, el: null };
  });
  const sort = { by: "label", down: false };
  let shown = null;
  let sub = null;
  const narrow = matchMedia("(max-width: 700px)");

  const body = h("tbody");
  const list = h("div.debug-list");
  const card = h("div.debug-card");
  const count = h("span.dim", { "aria-live": "polite" });
  const buttons = () => adds.map((a, n) => {
    const no = shown ? a.refusal(shown.type) : "No unit is chosen.";
    return {
      label: a.label,
      primary: n === adds.length - 1,
      disabled: !!no,
      title: no ?? "",
      onClick: () => {
        if (a.run(shown.type)) modal.close("added");
        sub?.close(null);
        sync();
      },
    };
  });
  const back = { label: "Back", value: null };
  const sync = () => !modal.closed && modal.setButtons([back, ...(narrow.matches ? [] : buttons())]);
  const show = (r, open) => {
    shown?.el.classList.remove("on");
    shown = r;
    r.el.classList.add("on");
    card.replaceChildren(unitTypeCard(r.i)[0]);
    card.scrollTop = 0;
    if (!modal) return;
    sync();
    // (No room beside the list: the card in a dialog of its own.)
    if (open && narrow.matches) sub = openModal({ title: r.label, tag: "debug-unit-card", className: "debug-menu", body: [h("div.debug-card", unitTypeCard(r.i)[0])], buttons: [back, ...buttons()] });
  };
  // The figures come as their rows come into view.
  const seen = new IntersectionObserver(
    (es) =>
      es.filter((e) => e.isIntersecting).forEach((e) => {
        seen.unobserve(e.target);
        const r = rows.find((x) => x.el === e.target);
        r.el.querySelector(".debug-fig").replaceChildren(unitFigure(r.i, 0, 28, 30) ?? "");
      }),
    { root: list, rootMargin: "200px" },
  );
  for (const r of rows) {
    const cells = COLUMNS.slice(1).map(([key]) => h(`td.c-${key}`, String((key in r ? r[key] : r.stats[key]) ?? "—")));
    r.el = h("tr", { tabIndex: 0, "data-unit": r.type, onclick: () => show(r, true) }, h("td.c-label", h("div.debug-name", h("span.debug-fig"), h("span", r.label))), cells);
    seen.observe(r.el);
  }
  body.addEventListener("keydown", (e) => {
    const tr = e.target.closest("tr");
    const to = e.key === "ArrowDown" ? tr.nextElementSibling : e.key === "ArrowUp" ? tr.previousElementSibling : e.key === "Enter" || e.key === " " ? tr : null;
    if (!to) return;
    e.preventDefault();
    e.stopPropagation();
    to.focus();
    show(rows.find((r) => r.el === to), to === tr);
  });

  const sortBy = (key) => {
    // Names and types from A, numbers from the greatest.
    const down = !["label", "combat"].includes(key);
    Object.assign(sort, sort.by === key ? { down: !sort.down } : { by: key, down });
    fill();
  };
  const heads = COLUMNS.map(([key, text]) =>
    h(
      `th.c-${key}`,
      { scope: "col" },
      h("span", { role: "button", tabIndex: 0, onclick: () => sortBy(key), onkeydown: (e) => ["Enter", " "].includes(e.key) && (e.preventDefault(), sortBy(key)) }, text),
    ),
  );
  const search = h("input", { type: "search", placeholder: "Search by name", "aria-label": "Search by name", oninput: () => fill() });
  const choice = (label, values, name) => h("select", { "aria-label": label, onchange: () => fill() }, h("option", { value: "" }, label), values.map((v) => h("option", { value: v }, name(v))));
  const combats = choice("All types", [...new Set(rows.map((r) => r.combat).filter(Boolean))].sort(), (v) => v);
  const tiers = choice("All tiers", [...new Set(rows.map((r) => r.tier).filter(Boolean))].sort((a, b) => a - b), (v) => `Tier ${v}`);
  const fill = () => {
    const found = glossaryRows(rows, { search: search.value, combat: combats.value || null, tier: Number(tiers.value) || null, ...sort });
    body.replaceChildren(...found.map((r) => r.el));
    count.textContent = `${found.length} unit${found.length === 1 ? "" : "s"}`;
    heads.forEach((th, n) => {
      const on = COLUMNS[n][0] === sort.by;
      if (on) th.setAttribute("aria-sort", sort.down ? "descending" : "ascending");
      else th.removeAttribute("aria-sort");
    });
    if (found.length && !found.includes(shown)) show(found[0], false);
  };
  let modal = null;
  fill();
  const first = rows.find((r) => r.type === type);
  if (first) show(first, false);
  list.append(h("table", h("thead", h("tr", heads)), body));
  modal = openModal({
    title: "Units",
    tag: "debug-glossary",
    wide: true,
    className: "debug-menu debug-wide",
    body: [h("div.debug-tools", search, combats, tiers, count), h("div.debug-glossary", list, card)],
  });
  sync();
  const resized = () => sync();
  narrow.addEventListener("change", resized);
  modal.done.then(() => {
    seen.disconnect();
    narrow.removeEventListener("change", resized);
  });
  first?.el.scrollIntoView({ block: "center" });
  if (!matchMedia("(pointer: coarse)").matches) search.focus({ preventScroll: true });
  return modal;
}

/** What a unit of type `type` can have and its numbers with `level` and `promotions` (`debug_unit`). */
export async function describeUnit({ type, level, promotions }) {
  return (await api.session("debug_unit", { unit: { type, level, promotions } })).r;
}

/** The level and promotions of `unit` (`{type, level, promotions, places}`), `name` its name, `side`
 *  its side's. `change(unit)` takes each change as it is made. */
export function openPromotions({ unit, name, side, maxLevel, change }) {
  const i = tidx("UnitType", unit.type);
  const t = info("UnitType", i);
  let u = unit;
  let told = null;
  let asked = 0;
  const err = h("p.error", { role: "alert" });
  const stats = h("tbody");
  const notes = h("div.debug-notes");
  const choices = h("div.debug-choices");
  const has = (p) => u.promotions.includes(p);

  const set = (next) => {
    u = { ...u, ...next };
    change(u);
    ask();
  };
  const ask = async () => {
    const mine = ++asked;
    try {
      const r = await describeUnit(u);
      if (mine !== asked) return;
      const first = !told;
      told = r;
      err.textContent = "";
      if (r.places !== u.places) {
        u = { ...u, places: r.places };
        change(u);
      }
      if (first) build();
    } catch (e) {
      if (mine !== asked) return;
      err.textContent = errorText(e);
    }
    draw();
  };

  const level = h("input", { type: "number", min: 1, max: maxLevel, value: u.level, "aria-label": "Level" });
  const toLevel = (n) => {
    const v = Math.min(maxLevel, Math.max(1, Math.round(n) || 1));
    level.value = v;
    if (v !== u.level) set({ level: v });
  };
  level.addEventListener("change", () => toLevel(Number(level.value)));
  const step = (by, text, label) => h("button", { type: "button", "aria-label": label, onclick: () => toLevel(u.level + by) }, text);

  let draws = [];
  const draw = () => {
    if (!told) return;
    const now = engageStats({ type: i, ...told.battle }) ?? [];
    const was = engageStats({ type: i, ...told.base }) ?? [];
    stats.replaceChildren(
      ...now.map((s, n) => {
        const by = Number(s.value) - Number(was[n].value);
        const changed = s.value !== was[n].value;
        return h("tr", h("th", { scope: "row" }, s.label), h("td.was", changed ? was[n].value : ""), h(`td${changed ? (by < 0 ? ".down" : ".up") : ""}`, s.value));
      }),
    );
    const own = told.held.filter((p) => !has(p) && !t.free_promotions.includes(tidx("PromotionType", p)));
    const lost = u.promotions.filter((p) => !told.held.includes(p));
    const line = (label, ps) => (ps.length ? h("div", h("b", `${label}: `), ps.map(promotionName).join(", ")) : null);
    notes.replaceChildren(
      ...[
        told.role ? line("Role", [told.role]) : null,
        line("Starts with", t.free_promotions.map((p) => info("PromotionType", p).type).filter((p) => p !== told.role)),
        line("Also gains", own),
        line("Not gained (the unit is immune)", lost),
        told.places > 1 ? h("div", h("b", "Places in a squad: "), String(told.places)) : null,
      ].filter(Boolean),
    );
    draws.forEach((f) => f());
  };

  /** One career slot: a button for each choice and None, and what the one chosen does. */
  const slot = (title, list, other) => {
    if (!list.length) return null;
    const names = list.map((x) => x.p);
    const does = h("div.debug-does");
    const sphere = (from, p) => from.find((x) => x.p === p)?.sphere;
    const taken = () => u.promotions.map((p) => sphere(other, p)).filter(Boolean);
    const choose = (p) => set({ promotions: [...(p ? [p] : []), ...u.promotions.filter((x) => !names.includes(x))] });
    const chips = [null, ...names].map((p) => h("button.debug-chip", { type: "button", "data-promotion": p, onclick: () => choose(p) }, p ? promotionIcon(p, { u: 1 }) : null, p ? promotionName(p).replace(/ · Secondary$/, "") : "None"));
    draws.push(() => {
      const on = names.find(has) ?? null;
      chips.forEach((c, n) => {
        const p = n ? names[n - 1] : null;
        c.classList.toggle("on", p === on);
        c.setAttribute("aria-pressed", String(p === on));
        c.disabled = p !== null && p !== on && taken().includes(sphere(list, p));
      });
      does.replaceChildren(on ? markup(effectsOf("PromotionType", tidx("PromotionType", on)).replace(/^(Primary|Secondary) \w+\[NEWLINE\]/, "")) : "");
    });
    return h("section", h("h5", title), h("div.debug-chips", chips), does);
  };

  /** Every other promotion, a line each: those its type can come to have, or all. */
  const others = () => {
    const made = told.others
      .map(({ p, fits }) => {
        const n = tidx("PromotionType", p);
        const box = h("input", { type: "checkbox", onchange: () => set({ promotions: box.checked ? [...u.promotions, p] : u.promotions.filter((x) => x !== p) }) });
        const text = effectsOf("PromotionType", n);
        return { p, fits, box, words: `${dname("PromotionType", n)} ${text.replace(/\[[^\]]*\]/g, " ")}`.toLowerCase(), name: dname("PromotionType", n), el: h("label.debug-promotion", { "data-promotion": p }, box, promotionIcon(p, { u: 1 }) ?? h("span"), h("b", dname("PromotionType", n)), h("small", markup(text))) };
      })
      .sort((a, b) => has(b.p) - has(a.p) || a.name.localeCompare(b.name));
    const chosen = h("span.dim");
    const search = h("input", { type: "search", placeholder: "Search by name or effect", "aria-label": "Search by name or effect", oninput: () => fill() });
    const all = h("input", { type: "checkbox", onchange: () => fill() });
    const list = h("div.debug-promotions");
    const fill = () => {
      const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
      const found = made.filter((x) => (all.checked || x.fits || has(x.p)) && words.every((w) => x.words.includes(w)));
      list.replaceChildren(...(found.length ? found.map((x) => x.el) : [h("p.dim", "No promotion matches.")]));
    };
    draws.push(() => {
      for (const x of made) {
        x.box.checked = has(x.p);
        x.el.classList.toggle("on", has(x.p));
      }
      const n = made.filter((x) => has(x.p)).length;
      chosen.textContent = n ? ` ${n} chosen` : "";
    });
    fill();
    return h("section", h("h5", "Other promotions", chosen), h("div.debug-tools", search, h("label.check", all, ` Show all, even ones this unit can't get`)), list);
  };

  const build = () => {
    draws = [];
    const caster = told.caster;
    const grows = told.role || told.primary.length;
    const hint = h("span.dim");
    draws.push(() => (hint.textContent = !grows ? "A level does not change this unit's stats." : !told.role && !told.primary.some((x) => has(x.p)) ? `A level changes its stats only with ${caster ? "a sphere" : "an archetype"}.` : ""));
    choices.replaceChildren(
      ...[
        h("section.debug-level", h("h5", "Level"), h("span.debug-step", step(-1, "−", "One level less"), level, step(1, "+", "One level more")), hint),
        slot(caster ? "First sphere" : "Archetype", told.primary, told.secondary),
        slot(caster ? "Second sphere" : "Specialty", told.secondary, told.primary),
        others(),
      ].filter(Boolean),
    );
  };

  const modal = openModal({
    title: `${name} · ${side}`,
    tag: "debug-promotions",
    wide: true,
    className: "debug-menu debug-wide",
    body: [
      err,
      h(
        "div.debug-editor",
        h("div.debug-numbers", h("div.debug-who", unitFigure(i, 0, 64, 72), h("span.dim", [t.tier ? `Tier ${t.tier}` : null, t.unit_combat >= 0 && t.unit_combat != null ? dname("UnitCombatType", t.unit_combat) : null].filter(Boolean).join(" · "))), h("table", stats), notes),
        choices,
      ),
    ],
    buttons: [
      {
        label: "Clear promotions",
        onClick: () => {
          level.value = 1;
          set({ level: 1, promotions: [] });
        },
      },
      { label: "Done", value: null, primary: true },
    ],
  });
  ask();
  return modal;
}
