// Squads (docs/ENGAGEMENTS.md, "Squads"): the squad board and what the strip and the battle plan
// say of squads. A squad is a grid of 3 rows (front, middle, rear) by 3 lanes holding up to 5
// places (a large unit fills two cells side by side and counts 2); one battle is one squad
// against one squad. The board shows the squads of a plot (the `group` query's `squads`) or of an
// army (the Military screen's). A unit is picked up by a drag, a click, a tap, Enter or a
// controller's A, all to one state (`squadBoard`'s `pick`): every cell it may go to lights, on every
// squad, with its actions in that row as pips; the rest dims (`moveTargets`: what `squad_move`
// accepts). It goes to an empty cell, trades places with a unit, or starts a new squad. A squad is
// Auto (arranged by the rules) until a unit is moved in or out of it; Auto gives it back to the
// rules (`squad_auto`), Auto-sort deals the units of the ticked squads into as few squads as hold
// them (`squad_sort`). Every change is the server's: the board sends the command and redraws from
// the reply it is given.
//
// Words: a squad is 1 to 5 soldiers who battle together; a group moves together and is made of
// squads the player can arrange; an army (Military State) is a group whose squads the game forms
// at each battle (`dealt`). An army's soldiers have no grid here, so where a hero stands with an
// army its soldiers are listed beside the hero's grid, to be chosen as companions.

import { h, setText } from "./dom.js";
import { S, dname, info, unitLabel } from "./state.js";
import { run } from "./commands.js";
import { unitFigure } from "./isoui.js";
import { promotionBadge, readyToPromote } from "./promotions.js";
import { addHelp } from "./help.js";
import { hide as hideTip } from "./tips.js";
import { squadPairs, guardMarks, guardLines, guardPairs, squadUnits, cellsAfter, shieldEl } from "./bodyguard.js";

addHelp({
  id: "squads",
  group: "Playing",
  order: 6,
  title: "Squads",
  body: () => [
    h(
      "ul",
      h("li", "One battle is one squad against one squad. A squad is a grid of 3 rows (front, middle, rear) by 3 lanes and holds up to 5 places. A large unit fills two cells side by side and counts 2."),
      h("li", "A group moves together and is made of squads you can arrange. Moving a unit by hand fixes its position. Auto lets the game arrange that squad again."),
      h("li", "An army (Military State) is a group whose squads the game forms at each battle. You cannot arrange them."),
      h("li", "A hero's squad is always arranged by hand. Its companions come from the same tile. A companion from an army stays in the hero's squad until you release them."),
      h("li", "A city's guards form its guard squad. The game arranges it, and no other unit joins it."),
      h("li", "Under Military State the unit strip lists whole armies, groups, garrisons and heroes. Choose one to give it orders. Use Roster to select individual units."),
      h("li", "New units join a squad of their group with space in their preferred row or form a new squad. Only you can add a companion to a hero's squad."),
      h("li", "Auto-sort packs units from the checked squads into as few squads as possible, placing the strongest front-line units first, and switches them back to Auto."),
      h("li", "Under Military State the battle plan opens with the army, group or hero you selected when it can attack. Otherwise your strongest squad goes first."),
      h("li", "Among the squads that have fought the fewest battles this turn, the one with the best matchup against the attacker defends."),
      h("li", "Squads… in the tile panel shows another player’s squads."),
      h("li", "Two units of the same size can trade places."),
      h("li", "A shield between two units: the front one is a Bodyguard and takes, once per battle, a hit that would kill the one behind it. While you move a unit, a shield marks the cells where it would be guarded or would guard."),
      h("li", "A promotion goes to one unit, not to its whole squad."),
    ),
  ],
});

export const ROWS = ["Front", "Middle", "Rear"];
const LANES = 3;
const ROMAN = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "XIII", "XIV", "XV", "XVI", "XVII", "XVIII", "XIX", "XX"];

/** A squad's number as its numeral: 2 -> "II". */
export const roman = (n) => ROMAN[n - 1] ?? String(n);

/** "Squad II" for a squad `{num}` (a unit's `squad` or a listing's entry). */
export const squadName = (s) => `Squad ${roman(s?.num ?? 0)}`;

const ACT = { Strike: ["strike", "strikes"], Charge: ["charge", "charges"], Stab: ["stab", "stabs"], Shoot: ["shot", "shots"], Spell: ["spell", "spells"], Bombard: ["bombard", "bombards"], Heal: ["heal", "heals"] };

/** One row's actions as words: "2 strikes", or "no action". */
function rowWords(a) {
  const k = typeof a?.kind === "string" ? a.kind[0].toUpperCase() + a.kind.slice(1).toLowerCase() : "";
  return a?.n && ACT[k] ? `${a.n} ${ACT[k][a.n > 1 ? 1 : 0]}` : "no action";
}

/** The row (0 front, 1 middle, 2 rear) where unit `u` (a view unit: `engage_actions`) has the most
 *  actions (ties: the first), or null without them. */
export function bestRow(u) {
  const acts = u?.engage_actions;
  if (!Array.isArray(acts) || acts.length !== 3) return null;
  let best = 0;
  acts.forEach((a, r) => {
    if ((a?.n ?? 0) > (acts[best]?.n ?? 0)) best = r;
  });
  return best;
}

/** Why unit `u` standing in `row` is outside its best row ("Rear: 1 strike. Best: Front, 2
 *  strikes."), or null when it is not. */
export function offRowText(u, row) {
  const best = bestRow(u);
  const acts = u?.engage_actions;
  if (best === null || (acts[row]?.n ?? 0) >= (acts[best]?.n ?? 0)) return null;
  return `${ROWS[row]}: ${rowWords(acts[row])}. Best: ${ROWS[best]}, ${rowWords(acts[best])}.`;
}

/** Whether unit `u` belongs to an army (Military State): the game forms its squads. */
const inArmy = (u) => u.army != null && !!(S.view?.armies ?? []).find((a) => a.id === u.army)?.commissioned;

/** The body a unit or a squad belongs to, as a key: its army or group, its garrison, or "loose". */
const unitBody = (u) => (u?.army != null ? `army:${u.army}` : u?.garrison != null ? `garrison:${u.garrison}` : "loose");
const squadBody = (s) => (s.kind === "loose" ? "loose" : `${s.kind}:${s.army ?? s.city}`);

/** The places unit `u` (of `size` cells) takes in a squad of `cap`: its bound summons' too (the
 *  rules' `unit_squad_place_cost`). */
function placeCost(u, size, cap) {
  const m = u?.summon;
  const each = m ? 1 + Number(!!info("UnitType", m.type)?.battle?.engage_large) : 0;
  return Math.min(size + each * (m?.n ?? 0), Math.max(cap, size));
}

/**
 * Where `squad_move` lets unit `id` go (the rules' `squad_move_plan`), over `squads` (the whole
 * listing, an army's and the guards' too): `cells`, per squad id its 9 cells, each null or
 * `{cell, size, swap}`: the cell to send (a large unit's first: the pointer may be on its second),
 * the cells it fills and the unit it trades places with (null: none); `fresh`, whether it may start
 * a squad of its own: `{cell}`, the cell to send, or null where it may not; `release`, whether it may
 * leave a hero's lead (sent with neither squad nor cell). `army(u)`: whether the game forms `u`'s
 * squads.
 */
export function moveTargets(squads, id, unitOf, army = inArmy) {
  const out = { cells: new Map(), fresh: null, release: false };
  const u = unitOf(id);
  if (!u || u.guard) return out;
  const from = squads.find((s) => s.cells.includes(id)) ?? null;
  const dealt = !!from?.dealt || army(u);
  const sizeIn = (s, x) => s.cells.filter((y) => y === x).length;
  const size = from ? sizeIn(from, id) : u.engage_large ? 2 : 1;
  const accepts = (s, x) => unitBody(x) === "loose" || unitBody(x) === squadBody(s);
  const at = (s, cell) => {
    if ((cell % LANES) + size > LANES) return null;
    const same = s === from;
    const there = [...new Set(s.cells.slice(cell, cell + size))].filter((x) => x != null && x !== id);
    const cap = s.max_places ?? 5;
    const cost = placeCost(u, size, cap);
    if (!there.length) return same || s.places + cost <= cap ? { cell, size, swap: null } : null;
    const [o] = there;
    if (there.length > 1 || sizeIn(s, o) !== size || s.cells.indexOf(o) !== cell) return null;
    if (!same) {
      // Another squad's unit trades places only between two ordinary squads that may each hold both.
      if (!from || from.hero != null || s.hero != null || !accepts(s, u) || !accepts(from, unitOf(o))) return null;
      const other = placeCost(unitOf(o), size, cap);
      if (s.places - other + cost > cap || from.places - cost + other > cap) return null;
    }
    return { cell, size, swap: o };
  };
  for (const s of squads) {
    if (s.id == null || s.dealt || s.kind === "guard") continue;
    // An army's soldier joins only a hero; no unit but an army's or a garrison's changes its body.
    if (s.hero == null && (dealt || (!accepts(s, u) && (s.kind === "loose" || !u.army_unit)))) continue;
    out.cells.set(s.id, s.cells.map((x, c) => (x === id ? null : at(s, c) ?? (size > 1 && c % LANES ? at(s, c - 1) : null))));
  }
  const others = from ? from.cells.filter((x) => x != null && x !== id) : [];
  const led = from?.hero != null;
  // Without a cell the rules release a companion to its army, garrison or old squads; with one it
  // starts a squad of its own (in the row the rules prefer for it), but never an army's soldier.
  if (others.length && (!dealt || (led && u.hero))) {
    out.fresh = { cell: led && !u.hero ? (u.engage_row_order?.[0] ?? bestRow(u) ?? 0) * LANES + (size > 1 ? 0 : 1) : null };
  }
  out.release = led && others.some((x) => unitOf(x)?.hero);
  return out;
}

/** What unit `id` would be to a bodyguard once moved to `t` in squad `s` (`moveTargets`): "guarded",
 *  "guards" an ally, or null. */
export function guardAt(s, id, t, unitOf) {
  const units = squadUnits({ ...s, cells: cellsAfter(s.cells, id, t), summons: (s.summons ?? []).filter((m) => m.caster !== id) }, unitOf);
  const pairs = guardPairs(units);
  return pairs.some((p) => p.ally === id) ? "guarded" : pairs.some((p) => p.guard === id) ? "guards" : null;
}

/** The name of a squad's unit in a pair (a summon's id is `summon:<cell>`). */
const pairName = (s, unitOf) => (id) => {
  const m = typeof id === "string" ? (s.summons ?? []).find((x) => `summon:${x.cell}` === id) : null;
  const u = m ? null : unitOf(id);
  return m ? dname("UnitType", m.type) : u ? unitLabel(u) : `#${id}`;
};

/** The tooltip of a unit on the board: units.js sets the unit card (unit_card.js). */
let unitTip = (u) => unitLabel(u);

export function setSquadUnitTip(f) {
  unitTip = f;
}

/** The ticked squads (ids), kept while their board is redrawn. */
const ticked = new Set();

/** Per board, what puts its picked unit down (`wire`). */
const downs = new WeakMap();

/** Puts down the unit picked up on a board inside `el` (a dialog's `onEscape`: a controller's B, or
 *  Escape with the focus off the board); whether there was one. */
export function putDown(el) {
  const board = el.querySelector(".sq-board.picking");
  if (!board) return false;
  downs.get(board)?.();
  return true;
}

/** Sends a squad command, then `done()` (the caller re-reads the squads). */
async function send(c, done) {
  await run(c);
  await done?.();
}

/** The squad board for `squads` (a `squads` listing), with `unitOf(id)` the view's unit and
 *  `changed()` called after each command (it re-reads the squads and redraws). `bodies`: show
 *  each squad's body (a group's name, a garrison, Loose) when the squads are of several.
 *  `army`: an army stands here. Its squads are the game's, so with a hero here its soldiers are
 *  `recruits` (`[{label, units}]`), listed beside the heroes' grids.
 *  `readOnly`: another player's squads (the plot panel's Squads…): the grid and the unit cards,
 *  no ticks, no Auto, no moves. */
export function squadBoard(squads, { unitOf, changed, readOnly = false, army = false, recruits = [] }) {
  if (readOnly) return readOnlyBoard(squads ?? [], unitOf);
  const all_ = (squads ?? []).filter((s) => s.id != null && !s.dealt);
  const guarded = all_.filter((s) => s.kind === "guard");
  const list = all_.filter((s) => s.kind !== "guard");
  const free = list.filter((s) => s.hero == null);
  const heroes = list.filter((s) => s.hero != null);
  for (const id of [...ticked]) if (!free.some((s) => s.id === id)) ticked.delete(id);
  // The heroes' grids apart, with the army's soldiers beside them.
  const workspace = army && heroes.length > 0;
  const bodies = new Set(list.map((s) => `${s.kind}:${s.army ?? s.city ?? ""}`));
  const root = h("div.sq-board", { "data-squads": list.length, class: workspace ? "hero-board" : "" });
  const redraw = () => root.replaceWith(squadBoard(squads, { unitOf, changed, army, recruits }));
  const done = () => changed?.();
  const unitName = (unit) => unit ? unitLabel(unit) : "Hero";
  // The unit picked up (an id; null: none) and where it may go (`moveTargets`). Picking changes the
  // board in place, so a drag keeps its pointer and the keys their focus.
  let held = null;
  let open = null;
  const names = new WeakMap();
  const say = h("div.sq-say", { "aria-live": "polite" });
  const leave = workspace ? h("button.sq-return", { disabled: true, onclick: () => go({ unit: held, squad: null, cell: null }) }) : null;
  const nameLeave = (id) => {
    const hero = !!unitOf(id)?.hero;
    setText(leave, hero ? "Separate heroes" : "Release companion");
    leave.title = hero ? "The hero leads a squad of their own." : "The companion returns to their army or garrison.";
  };
  if (leave) nameLeave(null);
  const go = ({ unit, squad, cell }) => {
    pick(null);
    return send({ c: "squad_move", unit, squad, cell }, done);
  };
  const pick = (id) => {
    if (id === held) return;
    // (The card would cover the cells; it shows no more until the unit is put down.)
    hideTip();
    held = id;
    open = id === null ? null : moveTargets(squads, id, unitOf);
    const acts = id === null ? null : unitOf(id)?.engage_actions;
    let lit = 0;
    root.classList.toggle("picking", id !== null);
    // `el` lit or not: a lit one that is no control of its own becomes one, named with `what`.
    const light = (el, on, what = null) => {
      el.classList.toggle("target", on);
      if (el.tagName === "BUTTON") el.disabled = !on;
      else if (!el.matches(".sq-unit")) {
        if (on) el.tabIndex = 0;
        else el.removeAttribute("tabindex");
        if (on) el.setAttribute("role", "button");
        else el.removeAttribute("role");
      }
      if (el.dataset.cell !== undefined) {
        if (!names.has(el)) names.set(el, el.getAttribute("aria-label"));
        el.setAttribute("aria-label", what ? `${names.get(el)}: ${what}` : names.get(el));
      }
    };
    for (const el of root.querySelectorAll(".sq-grid > [data-cell]:not(.ro)")) {
      const cell = Number(el.dataset.cell);
      const t = open?.cells.get(Number(el.dataset.squad))?.[cell] ?? null;
      const token = el.matches(".sq-unit");
      // (A cell under a unit is that unit's to light.)
      const on = !!t && token === (t.swap !== null);
      const row = acts?.[Math.floor(cell / LANES)];
      const guard = on ? guardAt(squads.find((s) => s.id === Number(el.dataset.squad)), id, t, unitOf) : null;
      light(el, on, on ? `${token ? "trade places, " : ""}${rowWords(row)}${guard ? `, ${guard === "guards" ? "guards an ally" : guard}` : ""}` : null);
      el.querySelectorAll(":scope > :is(.sq-pips, .sq-swap, .sq-guarded)").forEach((x) => x.remove());
      if (!on) continue;
      lit++;
      if (token) el.append(h("span.sq-swap", { "aria-hidden": "true" }, "⇄"));
      if (guard) el.append(shieldEl("sq-guarded"));
      if (acts) el.append(h("span.sq-pips", { "aria-hidden": "true" }, row?.n ? Array.from({ length: row.n }, () => h("i")) : "–"));
    }
    for (const el of root.querySelectorAll(".sq-unit:not(.ro)")) {
      el.classList.toggle("picked", Number(el.dataset.unit) === id);
      el.setAttribute("aria-pressed", String(Number(el.dataset.unit) === id));
    }
    const release = !!open?.release;
    const fresh = root.querySelector(".sq-new");
    // (A hero leaves a grid only to another hero's lead, never its companions with none.)
    if (fresh) light(fresh, !!open?.fresh && (release || !workspace || free.some((s) => s.cells.includes(id))));
    if (leave) {
      nameLeave(id);
      light(leave, release);
    }
    for (const el of root.querySelectorAll(".sq-attach")) {
      const s = heroes.find((x) => x.id === Number(el.dataset.attach));
      light(el, !s.cells.includes(id) && !!open?.cells.get(s.id)?.some((t) => t && t.swap === null));
    }
    say.textContent = id === null ? "" : `${unitName(unitOf(id))} picked up. ${lit} ${lit === 1 ? "cell" : "cells"} open.`;
  };
  /** Where the picked unit goes from element `el`, or from the point (x, y) under the pointer:
   *  `{key, els (what it lights), to (`go`'s)}`, or null where it may not. */
  const targetAt = (el, x, y) => {
    const under = x === undefined ? [el] : document.elementsFromPoint(x, y);
    const find = (sel) => under.map((e) => e.closest(sel)).find((e) => e && root.contains(e));
    const button = find(".sq-new.target, .sq-return.target, .sq-attach.target");
    if (button) {
      const squad = button.dataset.attach === undefined ? null : Number(button.dataset.attach);
      return { key: button, els: [button], to: { unit: held, squad, cell: button.matches(".sq-new") ? open.fresh.cell : null } };
    }
    const at = find(".sq-cell[data-cell]") ?? find(".sq-unit[data-cell]:not(.ro)");
    const t = at && open?.cells.get(Number(at.dataset.squad))?.[Number(at.dataset.cell)];
    if (!t) return null;
    const squad = Number(at.dataset.squad);
    const els = [...root.querySelectorAll(`[data-squad="${squad}"][data-cell]`)].filter((e) =>
      (e.matches(".sq-cell") ? Number(e.dataset.cell) >= t.cell && Number(e.dataset.cell) < t.cell + t.size : Number(e.dataset.unit) === t.swap));
    return { key: `${squad}:${t.cell}`, els, to: { unit: held, squad, cell: t.cell } };
  };

  const card = (s) => {
    const leader = s.hero != null ? unitOf(s.hero) : null;
    const lead = workspace && s.hero != null;
    const cells = [];
    for (let c = 0; c < 9; c++) {
      const row = Math.floor(c / LANES);
      cells.push(
        h("div.sq-cell", {
          "data-squad": s.id,
          "data-cell": c,
          class: row === 0 ? "front" : "",
          style: { gridRow: String(row + 1), gridColumn: String((c % LANES) + 2) },
          "aria-label": `${ROWS[row]}, lane ${(c % LANES) + 1}`,
        }),
      );
    }
    // The units, each once (a large unit over its two cells).
    const seen = new Set();
    const tokens = [];
    const pairs = squadPairs(s, unitOf);
    const said = (id) => guardLines(pairs, id, pairName(s, unitOf));
    s.cells.forEach((id, c) => {
      if (id === null || id === undefined || seen.has(id)) return;
      seen.add(id);
      const u = unitOf(id) ?? { id, type: null };
      const row = Math.floor(c / LANES);
      const span = s.cells[c + 1] === id && (c % LANES) < LANES - 1 ? 2 : 1;
      const off = offRowText(u, row);
      const name = u.type !== null ? unitLabel(u) : `#${id}`;
      const pos = { gridRow: String(row + 1), gridColumn: `${(c % LANES) + 2} / span ${span}` };
      const badge = promotionBadge(u, changed);
      tokens.push(
        h(
          "div.sq-unit",
          {
            "data-unit": id,
            "data-squad": s.id,
            "data-cell": c,
            tabIndex: 0,
            role: "button",
            "aria-pressed": "false",
            "aria-label": `${name}, ${ROWS[row].toLowerCase()}, lane ${(c % LANES) + 1}${badge ? ", promotion ready" : ""}${off ? `. ${off}` : ""}`,
            "aria-description": said(id).join(" ") || null,
            class: span > 1 ? "large" : "",
            style: pos,
            // The card with the board's squad and cell (the card's row plan and its line for a
            // unit outside its best row read them).
            tip: () => held === null && unitTip({ ...u, squad: { id: s.id, num: s.num, cell: c, auto: s.auto, hero: s.hero, guard: said(id) } }),
          },
          u.type !== null ? unitFigure(u.type, u.owner, span > 1 ? 40 : 30, undefined, u.look) ?? h("span.sq-abbr", name.slice(0, 2)) : h("span.sq-abbr", "?"),
          u.level !== undefined ? h("span.sq-lv", String(u.level)) : null,
          off ? h(`span.sq-off.${bestRow(u) < row ? "up" : "down"}`, { "aria-hidden": "true" }) : null,
        ),
      );
      if (badge) {
        Object.assign(badge.style, pos);
        tokens.push(badge);
      }
    });
    tokens.push(...summonTokens(s, unitOf), ...guardMarks(pairs));
    const labels = ROWS.map((r, i) => h("div.sq-rlab", { style: { gridRow: String(i + 1), gridColumn: "1" } }, r));
    return h(
      `div.sq-card${ticked.has(s.id) ? ".sel" : ""}`,
      { "data-squad": s.id },
      h(
        "div.sq-head",
        leader ? h("span.sq-name.hero-name", unitName(leader)) : h(
          "label.sq-name",
          h("input", {
            type: "checkbox",
            checked: ticked.has(s.id),
            "aria-label": `Select ${squadName(s)}`,
            onchange: (ev) => {
              if (ev.target.checked) ticked.add(s.id);
              else ticked.delete(s.id);
              redraw();
            },
          }),
          squadName(s),
        ),
        leader ? null : h(`span.sq-badge.${s.auto ? "auto" : "hand"}`, { title: s.auto ? "Arranged by the rules." : "Arranged by hand." }, s.auto ? "Auto" : "Hand-set"),
        h("span.sq-count", { title: "Places: a large unit counts 2." }, `${s.places}/${s.max_places ?? 5}`),
      ),
      !leader && bodies.size > 1 ? h("div.sq-body", s.body) : null,
      h("div.sq-grid", labels, cells, tokens),
      lead ? h("button.small.sq-attach", {
        "data-attach": s.id, disabled: true, onclick: () => go({ unit: held, squad: s.id, cell: null }),
        title: "To a free cell, in their preferred row when it has one.",
      }, s.places >= s.max_places ? "Squad full" : "Assign here")
        : leader || s.auto ? null : h("div.sq-foot", h("button.small.sq-auto", { "data-squad": s.id, title: "The rules arrange this squad again.", onclick: () => send({ c: "squad_auto", squad: s.id }, done) }, "Auto")),
    );
  };

  const guardCards = guarded.map((s) => guardCard(s, unitOf));
  if (!list.length) {
    root.append(army ? h("p.dim", "An army's squads are formed at each battle.") : null, h("div.sq-list", guardCards));
    return root;
  }
  if (workspace) {
    const token = (u) => h(
      "div.sq-unit.sq-candidate",
      {
        "data-unit": u.id,
        tabIndex: 0, role: "button", "aria-label": `${unitName(u)}, level ${u.level ?? 1}`,
        "aria-pressed": "false",
        tip: () => held === null && unitTip(u),
      },
      unitFigure(u.type, u.owner, 34, 34, u.look) ?? h("span.sq-abbr", unitName(u).slice(0, 2)),
      u.level != null ? h("span.sq-lv", String(u.level)) : null,
      u.max_hp ? h("span.chip-hp", h("span", { style: { width: `${Math.round(100 * u.hp / u.max_hp)}%` } })) : null,
    );
    const none = recruits.length || free.length ? null : h("p.dim", "No other soldiers here can join a hero.");
    root.append(
      h("div.hero-workspace",
        h("div.sq-list", heroes.map(card),
          leave,
        ),
        h("div.sq-soldiers",
          recruits.length || none ? h("h4", "Army soldiers") : null,
          none ?? recruits.map((group) => h("section.sq-recruits",
            h("div.sq-origin", group.label, h("span.dim", ` · ${group.units.length}`)),
            h("div.sq-choices", group.units.map((u) => {
              const badge = promotionBadge(u, changed);
              return badge ? h("span.promotion-tile", token(u), badge) : token(u);
            })),
          )),
          h("p.dim.small", "Companions fight with their hero."),
        ),
      ),
    );
  }
  const all = free.length > 0 && free.every((s) => ticked.has(s.id));
  const n = free.filter((s) => ticked.has(s.id)).length;
  const rest = workspace ? free : list;
  root.append(
    free.length ? h(
      "div.sq-bar",
      h("button.small.sq-all", { onclick: () => (all ? ticked.clear() : free.forEach((s) => ticked.add(s.id)), redraw()), disabled: free.length < 2 }, all ? "Select none" : "Select all"),
      h(
        "button.small.sq-sort",
        {
          disabled: n < 2,
          title: "The units of the ticked squads in as few squads as hold them, front units first, each squad Auto.",
          onclick: () => {
            const ids = free.filter((s) => ticked.has(s.id)).map((s) => s.id);
            ticked.clear();
            send({ c: "squad_sort", squads: ids }, done);
          },
        },
        n >= 2 ? `Auto-sort ${n} squads` : "Auto-sort",
      ),
    ) : null,
    rest.length || guardCards.length ? h("div.sq-list", rest.map(card), guardCards,
      rest.length ? h("div.sq-new", "New squad") : null) : null,
  );
  root.append(say);
  downs.set(root, wire(root, { pick, go, targetAt, held: () => held }));
  return root;
}

/** The bound summons of squad `s`'s casters (docs/ENGAGEMENTS.md, "Summons"; the view's
 *  `summons`) as tokens in their cells: marked, not dragged (they go where their caster goes). */
function summonTokens(s, unitOf) {
  return (s.summons ?? []).map((m) => {
    const row = Math.floor(m.cell / LANES);
    const span = m.large ? 2 : 1;
    const caster = unitOf(m.caster);
    const name = dname("UnitType", m.type);
    const by = caster ? unitLabel(caster) : "its caster";
    return h(
      "div.sq-summon",
      {
        "aria-label": `${name}, bound summon of ${by}, ${ROWS[row].toLowerCase()}, lane ${(m.cell % LANES) + 1}`,
        title: `Bound summon of ${by}: it joins each of its caster's battles here.`,
        class: span > 1 ? "large" : "",
        style: { gridRow: String(row + 1), gridColumn: `${(m.cell % LANES) + 2} / span ${span}` },
      },
      unitFigure(m.type, caster?.owner ?? null, span > 1 ? 40 : 30) ?? h("span.sq-abbr", name.slice(0, 2)),
      h("span.sq-lv", "S"),
    );
  });
}

/** The cells and units of squad `s` on its grid (the read-only board's): each unit once (a large
 *  unit over its two cells), its level on it, its card as its tooltip. */
export function readOnlyGrid(s, unitOf, chip = null) {
  const cells = [];
  for (let c = 0; c < 9; c++) {
    const row = Math.floor(c / LANES);
    cells.push(h("div.sq-cell", { class: row === 0 ? "front" : "", style: { gridRow: String(row + 1), gridColumn: String((c % LANES) + 2) }, "aria-label": `${ROWS[row]}, lane ${(c % LANES) + 1}` }));
  }
  const seen = new Set();
  const tokens = [];
  const pairs = squadPairs(s, unitOf);
  const said = (id) => guardLines(pairs, id, pairName(s, unitOf));
  s.cells.forEach((id, c) => {
    if (id === null || id === undefined || seen.has(id)) return;
    seen.add(id);
    const u = unitOf(id) ?? { id, type: null };
    const row = Math.floor(c / LANES);
    const span = s.cells[c + 1] === id && (c % LANES) < LANES - 1 ? 2 : 1;
    const name = u.type !== null ? unitLabel(u) : `#${id}`;
    const pos = { gridRow: String(row + 1), gridColumn: `${(c % LANES) + 2} / span ${span}` };
    if (chip) {
      const tile = chip(u);
      const button = tile.querySelector(".unit-chip") ?? tile;
      Object.assign(tile.style, pos);
      button.setAttribute("aria-label", `${name}, ${ROWS[row].toLowerCase()}, lane ${(c % LANES) + 1}.${readyToPromote(u) ? " Promotion ready." : ""} Open unit card.`);
      if (said(id).length) button.setAttribute("aria-description", said(id).join(" "));
      button.classList.toggle("hero", id === s.hero);
      tokens.push(tile);
      return;
    }
    tokens.push(
      h(
        "div.sq-unit.ro",
        {
          "data-unit": id,
          "data-squad": s.id,
          "data-cell": c,
          tabIndex: 0,
          "aria-label": `${name}${u.level !== undefined ? `, level ${u.level}` : ""}, ${ROWS[row].toLowerCase()}, lane ${(c % LANES) + 1}`,
          "aria-description": said(id).join(" ") || null,
          class: span > 1 ? "large" : "",
          style: pos,
          tip: () => unitTip({ ...u, squad: { id: s.id, num: s.num, cell: c, auto: s.auto, hero: s.hero, dealt: s.dealt, guard: said(id) } }),
        },
        u.type !== null ? unitFigure(u.type, u.owner, span > 1 ? 40 : 30, undefined, u.look) ?? h("span.sq-abbr", name.slice(0, 2)) : h("span.sq-abbr", "?"),
        u.level !== undefined ? h("span.sq-lv", String(u.level)) : null,
      ),
    );
  });
  const labels = ROWS.map((r, i) => h("div.sq-rlab", { style: { gridRow: String(i + 1), gridColumn: "1" } }, r));
  tokens.push(...summonTokens(s, unitOf), ...guardMarks(pairs));
  return h("div.sq-grid", labels, cells, tokens);
}

/** A city's guard squad on the board (docs/SIEGES.md): read-only (no tick, no Auto, no drag), its
 *  body (`Vallus guards`) always shown. */
function guardCard(s, unitOf) {
  return h(
    "div.sq-card.guard",
    { "data-guard-squad": s.id },
    h("div.sq-head", h("span.sq-name", squadName(s)), h("span.sq-count", { title: "Places: a large unit counts 2." }, `${s.places}/${s.max_places ?? 5}`)),
    h("div.sq-body", s.body),
    readOnlyGrid(s, unitOf),
  );
}

/** The read-only board: each squad's name, its body when the squads are of several, its places
 *  and its grid. */
function readOnlyBoard(list, unitOf) {
  const bodies = new Set(list.map((s) => `${s.kind}:${s.army ?? s.city ?? ""}`));
  const label = (s) => {
    const hero = s.hero != null ? unitOf(s.hero) : null;
    if (hero) return unitLabel(hero);
    if (s.dealt) return s.body;
    return squadName(s);
  };
  return h(
    "div.sq-board.ro",
    { "data-squads": list.length },
    h(
      "div.sq-list",
      list.map((s) =>
        h(
          "div.sq-card",
          { "data-squad": s.id },
          h("div.sq-head", h("span.sq-name", label(s)), h("span.sq-count", { title: "A large unit takes two places." }, `${s.places}/${s.max_places ?? 5}`)),
          bodies.size > 1 && s.hero == null && !s.dealt ? h("div.sq-body", s.body) : null,
          readOnlyGrid(s, unitOf),
        ),
      ),
    ),
  );
}

/** The pointer and the keys: a press that moves more than 6 px picks its unit up and carries it (a
 *  ghost under the pointer) to where it is let go; a click, a tap, Enter or Space picks a unit up,
 *  and the next one puts it down. `targetAt(el, x, y)` answers where the picked unit would go.
 *  Returns what puts the picked unit back where it was. */
function wire(root, { pick, go, targetAt, held }) {
  let drag = null;
  let dragged = false;
  let over = null;
  const aim = (t) => {
    if (t?.key === over?.key) return;
    over?.els.forEach((el) => el.classList.remove("aim"));
    over = t;
    over?.els.forEach((el) => el.classList.add("aim"));
  };
  const drop = (t) => {
    aim(null);
    if (t) go(t.to);
    else pick(null);
  };
  /** A click, a tap or a key on `el`: the picked unit goes there, else `el`'s unit is picked. */
  const act = (el, x, y) => {
    const t = held() === null ? null : targetAt(el, x, y);
    if (t) return drop(t);
    const id = Number(el.closest(".sq-unit:not(.ro)")?.dataset.unit ?? NaN);
    aim(null);
    pick(Number.isNaN(id) || id === held() ? null : id);
  };
  root.addEventListener("pointerdown", (e) => {
    const tk = e.target.closest(".sq-unit");
    if (!tk || tk.classList.contains("ro") || e.button > 0) return;
    drag = { id: Number(tk.dataset.unit), x: e.clientX, y: e.clientY, on: false, ghost: null, el: tk };
    tk.setPointerCapture?.(e.pointerId);
  });
  root.addEventListener("pointermove", (e) => {
    if (drag && !drag.on && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6) {
      drag.on = true;
      const fig = drag.el.querySelector(".figure");
      drag.ghost = h("div.sq-ghost", fig ? fig.cloneNode(true) : h("span.sq-abbr", "·"));
      document.body.append(drag.ghost);
      drag.el.classList.add("dragging");
      pick(drag.id);
    }
    if (drag?.on) {
      drag.ghost.style.left = `${e.clientX}px`;
      drag.ghost.style.top = `${e.clientY}px`;
    }
    if (held() !== null) aim(targetAt(null, e.clientX, e.clientY));
  });
  root.addEventListener("pointerleave", () => aim(null));
  root.addEventListener("focusin", (e) => held() !== null && aim(targetAt(e.target)));
  const end = (e, cancel) => {
    if (!drag) return;
    const d = drag;
    drag = null;
    if (!d.on) return;
    d.ghost.remove();
    d.el.classList.remove("dragging");
    // (The click that ends a drag is not one.)
    dragged = true;
    setTimeout(() => (dragged = false), 0);
    drop(cancel ? null : targetAt(null, e.clientX, e.clientY));
  };
  root.addEventListener("pointerup", (e) => end(e, false));
  root.addEventListener("pointercancel", (e) => end(e, true));
  root.addEventListener("click", (e) => {
    if (dragged || e.target.closest("button,input,label")) return;
    // (A controller's A clicks with no pointer: `detail` 0.)
    if (e.detail) act(e.target, e.clientX, e.clientY);
    else act(e.target);
  });
  root.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && held() !== null) {
      e.stopPropagation();
      drop(null);
      return;
    }
    if ((e.key !== "Enter" && e.key !== " ") || e.target.closest("button,input,label")) return;
    e.preventDefault();
    act(e.target);
  });
  return () => drop(null);
}

/**
 * The Military State strip shows commands on this tile. A soldier retains its parent army
 * or garrison while assigned to a hero. Give its one portrait to the hero, before looking
 * at the parent. The squad an army fields now plays no part in this grouping.
 */
export function commandGroups(units) {
  const groups = new Map();
  for (const u of units) {
    const hero = u.squad?.hero ?? (u.hero ? u.id : null);
    let kind, id;
    if (hero != null) [kind, id] = ["hero", hero];
    else if (u.guard) [kind, id] = ["guards", 0];
    else if (u.army != null) [kind, id] = ["army", u.army];
    else if (u.garrison != null) [kind, id] = ["garrison", u.garrison];
    else if (u.transport != null) [kind, id] = ["cargo", u.transport];
    else [kind, id] = ["type", u.type];
    const key = kind + ":" + id;
    if (!groups.has(key)) groups.set(key, { key, kind, id, lead: u, units: [] });
    const g = groups.get(key);
    g.units.push(u);
    if (kind === "hero" ? u.id === id : (u.force ?? 0) > (g.lead.force ?? 0)) g.lead = u;
  }
  for (const g of groups.values()) {
    // A hero leads a selection even if one of the escorts arrived first.
    if (g.kind === "hero") g.units.sort((a, b) => Number(b.id === g.id) - Number(a.id === g.id));
  }
  return [...groups.values()];
}

/** Preserve a whole-command selection through assignment or release. Leave a
 *  deliberate partial selection from the roster alone. */
export function selectedCommand(groups, selected) {
  const ids = new Set(selected);
  return groups.find((g) => g.units.length === ids.size && g.units.every((u) => ids.has(u.id)));
}

/** A command's group reply can arrive before the map refresh. Rebuild the unit
 *  assignments from that same reply, so the grid, recruits and selection agree.
 *  Iterate the tile to include the soldiers with no assigned cell. */
export function boardUnits(units, squads) {
  const placements = new Map();
  for (const s of squads ?? []) {
    s.cells.forEach((id, cell) => {
      if (id == null || placements.has(id)) return;
      const { id: squad, num, hero, auto, dealt } = s;
      placements.set(id, { id: squad, num, hero, cell, auto, dealt });
    });
  }
  return units.map((u) => ({ ...u, squad: placements.get(u.id) ?? null }));
}

/** A soldier in the pool is eligible even when no battle formation lists its id. */
export function escortCandidates(units) {
  return units.filter((u) => u.can_escort && !u.hero && !u.guard && u.squad?.hero == null);
}

/** A movement group may still include a soldier assigned to a hero. A map click
 *  selects the army's regulars or the complete hero squad. Keep the clicked group's
 *  first unit at the front so Next can advance through the group cycle. */
export function groupSelection(ids, tile, military) {
  const members = new Set(ids);
  const here = tile.filter((u) => members.has(u.id));
  const attached = here.filter((u) => u.squad?.hero != null);
  if (!attached.length) return ids;
  const hero = attached[0].squad.hero;
  if (attached.length === ids.length && attached.every((u) => u.squad.hero === hero)) {
    const extra = tile.filter((u) => u.squad?.hero === hero && !members.has(u.id));
    return [...ids, ...extra.map((u) => u.id)];
  }
  // Respect a deliberate mixed movement group. Detach escorts from a parent
  // army or garrison when that group has no hero of its own.
  if (military && attached.length < ids.length && !attached.some((u) => u.hero)) {
    const serving = new Set(attached.map((u) => u.id));
    return ids.filter((id) => !serving.has(id));
  }
  return ids;
}

/** Click selects a command. Ctrl/Cmd toggles it without discarding other selections. */
export function commandSelection(selected, units, toggle) {
  const ids = units.map((u) => u.id);
  if (!toggle) return ids;
  const all = new Set(selected);
  const remove = ids.every((id) => all.has(id));
  for (const id of ids) {
    if (remove) all.delete(id);
    else all.add(id);
  }
  return [...all];
}

/** The units of the selection card's strip or gallery (units.js) grouped by squad: `[{squad, units}]` in the order of `squads` (the
 *  `group` query's listing), then a group of the units in no listed squad (`squad` null). */
export function stripGroups(units, squads) {
  const out = [];
  const placed = new Set();
  for (const s of squads ?? []) {
    const ids = new Set(s.cells.filter((x) => x !== null && x !== undefined));
    const us = units.filter((u) => ids.has(u.id));
    if (!us.length) continue;
    us.forEach((u) => placed.add(u.id));
    out.push({ squad: s, units: us });
  }
  const rest = units.filter((u) => !placed.has(u.id));
  if (rest.length) out.push({ squad: null, units: rest });
  return out;
}
