// The title screen's Debug menu (docs/HUMAN.md, "The Debug menu"): a battle between any two squads,
// set up on a formation board (debug_board.js) from the unit glossary, with any levels and promotions
// (debug_units.js), watched on the battle screens (session op `debug_battle`; no game is needed, and a game being
// played is not touched), and a game that opens with chosen situations under way (`debug_game`).
// The lists come with the new-game lists (`S.setup.debug`).

import * as api from "./api.js";
import { S, emit } from "./state.js";
import { h, errorText, compactScreen } from "./dom.js";
import { openModal } from "./modals.js";
import { confirmLeave } from "./screens.js";
import { select } from "./units.js";
import { unitChoices, choicesFrom, averageRows, refusal, withUnit } from "./debug_view.js";
import { formationBoard } from "./debug_board.js";
import { openGlossary, openPromotions } from "./debug_units.js";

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
  const label = (type) => units.find((u) => u.type === type).label;
  const err = h("p.error", { role: "alert" });

  const change = (sides) => {
    Object.assign(choices, { attackers: sides.attackers, defenders: sides.defenders });
    keep(choices);
    board.draw();
    fightBtn.disabled = !choices.attackers.length || !choices.defenders.length;
    average();
  };
  const fresh = (type) => ({ type, level: 1, promotions: [], places: lists.units.find((u) => u.type === type).places });
  const refused = (side, u) => refusal(lists.units, choices[side], side, lists.places, u);
  const put = (side, u, cell) => change({ ...choices, [side]: withUnit(lists.units, choices[side], u, cell) });
  const adding = (side, cell = null) => ({
    label: `Add to ${side}`,
    refusal: (type) => refused(side, fresh(type)),
    run: (type) => {
      put(side, fresh(type), cell);
      return cell !== null;
    },
  });
  const board = formationBoard({
    lists,
    label,
    state: () => choices,
    change,
    add: (side, cell) => openGlossary({ units: side === "attackers" ? units.filter((u) => u.attacks) : units, adds: [adding(side, cell)] }),
    edit: (side, i) =>
      openPromotions({
        unit: choices[side][i],
        name: label(choices[side][i].type),
        side: side === "attackers" ? "Attackers" : "Defenders",
        maxLevel: lists.max_level,
        change: (u) => change({ ...choices, [side]: choices[side].with(i, { ...u, cell: choices[side][i].cell }) }),
      }),
    copy: (side, i) => put(side, choices[side][i], null),
    canCopy: (side, i) => refused(side, choices[side][i]),
  });
  const glossary = h("button#debug-glossary", { type: "button", onclick: () => openGlossary({ units, adds: [adding("defenders"), adding("attackers")] }) }, "Unit glossary");
  const battleOf = () => {
    const side = (list) => list.map(({ type, level, promotions, cell }) => ({ type, level, promotions, cell }));
    return { attackers: side(choices.attackers), defenders: side(choices.defenders), ground: choices.ground };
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
        const avg = (await api.session("debug_averages", { battle: battleOf() })).r;
        if (ask === asked) board.setSummons(avg.sides.map((s) => s.summons));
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
      const battle = { ...battleOf(), seed: Math.floor(Math.random() * 1e9) };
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

  board.draw();
  fightBtn.disabled = !choices.attackers.length || !choices.defenders.length;
  sync();
  average();
  const modal = openModal({
    title: "Debug",
    tag: "debug",
    wide: true,
    className: "debug-menu",
    body: [
      h("section", h("div.debug-title", h("h4", "Watch a battle"), glossary), board.el, h("div.debug-battle", h("label.field", h("span", "Defenders' tile"), ground), averages, fightBtn)),
      h("section", h("h4", "Start a game where…"), h("div.debug-checks", checks), h("div.debug-row", startBtn)),
      err,
    ],
    buttons: [{ label: "Close", value: null }],
    onEscape: () => board.putDown(),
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
