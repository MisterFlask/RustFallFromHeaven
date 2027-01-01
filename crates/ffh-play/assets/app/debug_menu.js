// The title screen's Debug menu (docs/HUMAN.md, "The Debug menu"): a battle between any two squads,
// watched on the battle screens (session op `debug_battle`; no game is needed, and a game being
// played is not touched), and a game that opens with chosen situations under way (`debug_game`).
// The lists come with the new-game lists (`S.setup.debug`).

import * as api from "./api.js";
import { S, emit } from "./state.js";
import { h, errorText, compactScreen } from "./dom.js";
import { openModal } from "./modals.js";
import { confirmLeave } from "./screens.js";
import { select } from "./units.js";
import { unitRows, placesOf, unitChoices, choicesFrom, averageRows } from "./debug_view.js";

const KEY = "ffh.debug";

function load() {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "null");
  } catch {
    return null;
  }
}

function keep(c) {
  try {
    localStorage.setItem(KEY, JSON.stringify(c));
  } catch {
    /* private mode: kept for this visit only */
  }
}

let choices = null;

/** The Debug dialog. */
export function openDebugMenu() {
  const lists = S.setup?.debug;
  if (!lists) return null;
  choices ??= choicesFrom(load(), lists);
  const units = unitChoices(lists.units);
  const err = h("p.error", { role: "alert" });

  const side = (key, title, list) => {
    const rows = h("div.debug-units");
    const count = h("span.dim");
    const pick = h("select", { "aria-label": `Add a unit: ${title}` });
    const draw = () => {
      const types = choices[key];
      const used = placesOf(types, lists.units);
      const free = lists.places - used;
      count.textContent = ` ${used}/${lists.places} places`;
      rows.replaceChildren(
        ...unitRows(types).map(({ type, n }) => {
          const u = units.find((x) => x.type === type);
          return h(
            "div.debug-unit",
            h("span", n > 1 ? `${u.label} ×${n}` : u.label),
            h("button", { type: "button", title: `Remove one: ${u.label}`, "aria-label": `Remove one: ${u.label}`, onclick: () => change(types.toSpliced(types.lastIndexOf(type), 1)) }, "−"),
            h("button", { type: "button", title: `Add one: ${u.label}`, "aria-label": `Add one: ${u.label}`, disabled: u.places > free, onclick: () => change([...types, type]) }, "+"),
          );
        }),
      );
      pick.disabled = free < 1;
      pick.replaceChildren(h("option", { value: "" }, "Add a unit…"), ...list.map((u) => h("option", { value: u.type, disabled: u.places > free }, u.places > 1 ? `${u.label} (${u.places} places)` : u.label)));
      fightBtn.disabled = !choices.attackers.length || !choices.defenders.length;
    };
    const change = (types) => {
      choices[key] = types;
      keep(choices);
      draw();
      average();
    };
    pick.addEventListener("change", () => pick.value && change([...choices[key], pick.value]));
    return { el: h("div.debug-side", h("h5", title, count), rows, pick), draw };
  };

  // What battles between these squads come to, before one is watched: asked for anew when the
  // squads or the tile change (the last change's answer is the one shown).
  const averages = h("div.debug-averages", { "aria-live": "polite" });
  let asked = 0;
  let waiting = null;
  const average = () => {
    const ask = ++asked;
    clearTimeout(waiting);
    averages.classList.add("old");
    if (!choices.attackers.length || !choices.defenders.length) {
      averages.replaceChildren();
      return;
    }
    waiting = setTimeout(async () => {
      let shown;
      try {
        const battle = { attackers: choices.attackers, defenders: choices.defenders, ground: choices.ground };
        const avg = (await api.session("debug_averages", { battle })).r;
        shown = h(
          "table",
          h("caption", `Average of ${avg.runs} battles`),
          h("thead", h("tr", h("th"), h("th", { scope: "col" }, "Damage dealt"), h("th", { scope: "col" }, "Casualties"))),
          h("tbody", averageRows(avg).map(([side, ...cells]) => h("tr", h("th", { scope: "row" }, side), cells.map((c) => h("td", c))))),
        );
      } catch (e) {
        shown = h("p.error", errorText(e));
      }
      if (ask !== asked) return;
      averages.classList.remove("old");
      averages.replaceChildren(shown);
    }, 250);
  };

  const fight = async (m) => {
    err.textContent = "";
    try {
      const battle = { attackers: choices.attackers, defenders: choices.defenders, ground: choices.ground, seed: Math.floor(Math.random() * 1e9) };
      const { log } = (await api.session("debug_battle", { battle })).r;
      const { openBattleLog } = await import("./battle.js");
      m.close("battle");
      // Back to the two squads once the battle is closed.
      await openBattleLog(log, { onClose: () => openDebugMenu() });
    } catch (e) {
      err.textContent = errorText(e);
    }
  };
  const fightBtn = h("button#debug-fight.primary", { type: "button", onclick: () => modal.run(fight) }, "Watch battle");
  const attackers = side("attackers", "Attackers", units.filter((u) => u.attacks));
  const defenders = side("defenders", "Defenders", units);

  const ground = h("select#debug-ground", lists.grounds.map((g) => h("option", { value: g.type, selected: g.type === choices.ground }, g.name)));
  ground.addEventListener("change", () => {
    choices.ground = ground.value;
    keep(choices);
    average();
  });

  const seal = h("select#debug-seal", { "aria-label": "Which seal" }, lists.seals.map((s) => h("option", { value: s.type, selected: s.type === choices.seal }, `${s.name} (Armageddon ${s.threshold})`)));
  seal.addEventListener("change", () => {
    choices.seal = seal.value;
    keep(choices);
  });
  const checks = lists.situations.map((s) => {
    const box = h("input", { type: "checkbox", value: s.type, checked: choices.with.includes(s.type) });
    box.addEventListener("change", () => {
      choices.with = lists.situations.map((x) => x.type).filter((t) => (t === s.type ? box.checked : choices.with.includes(t)));
      keep(choices);
      sync();
    });
    return h("div.debug-check", h("label.check", box, ` ${s.name}`), s.type === "seal" ? seal : null);
  });
  const sync = () => {
    seal.disabled = !choices.with.includes("seal");
    startBtn.disabled = !choices.with.length;
  };
  const start = async (m) => {
    if (!(await confirmLeave())) return;
    err.textContent = "";
    startBtn.textContent = "Starting…";
    try {
      const scenario = { with: choices.with };
      if (choices.with.includes("seal")) scenario.seal = choices.seal;
      const reply = await api.session("debug_game", { scenario });
      m.close("started");
      emit("game-started", { situations: reply.r.situations });
    } catch (e) {
      err.textContent = errorText(e);
    } finally {
      startBtn.textContent = "Start game";
    }
  };
  const startBtn = h("button#debug-start.primary", { type: "button", onclick: () => modal.run(start) }, "Start game");

  attackers.draw();
  defenders.draw();
  sync();
  average();
  const modal = openModal({
    title: "Debug",
    tag: "debug",
    wide: true,
    className: "debug-menu",
    body: [
      h("section", h("h4", "Watch a battle"), h("div.debug-sides", attackers.el, defenders.el), h("div.debug-battle", h("label.field", h("span", "Defenders' tile"), ground), averages, fightBtn)),
      h("section", h("h4", "Start a game where…"), h("div.debug-checks", checks), h("div.debug-row", startBtn)),
      err,
    ],
    buttons: [{ label: "Close", value: null }],
  });
  return modal;
}

/** The list of a Debug game's situations beside the map (`[{what, text, x, y, units}]`; none: gone):
 *  each shows its place and selects the player's units there. Folded on a small screen, where it would cover the map. */
export function showSituations(list) {
  document.getElementById("debug-situations")?.remove();
  if (!list?.length) return;
  const show = (s) => {
    if (compactScreen()) el.open = false;
    if (s.units.length) select(s.units);
    emit("center", s.x, s.y);
  };
  const close = h("button", { type: "button", title: "Close this list", "aria-label": "Close this list", onclick: () => el.remove() }, "\u00d7");
  const el = h(
    "details#debug-situations",
    { open: !compactScreen() },
    h("summary", "Debug"),
    close,
    h("div.debug-places", list.map((s) => h("button.debug-place", { type: "button", title: "Show on the map", "data-what": s.what, onclick: () => show(s) }, s.text))),
  );
  // (In the map's box, under its tooltips.)
  document.getElementById("mapwrap").append(el);
}
