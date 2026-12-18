// Squads (docs/ENGAGEMENTS.md, "Squads"): the squad board and what the strip and the battle plan
// say of squads. A squad is a grid of 3 rows (front, middle, rear) by 3 lanes holding up to 5
// places (a large unit fills two cells side by side and counts 2); one battle is one squad
// against one squad. The board shows the squads of a plot (the `group` query's `squads`) or of an
// army (the Armies screen's): drag a unit to a cell (an empty one: it moves; a unit there: the two
// swap), to another squad, or to "New squad" (`squad_move`); on a touch screen tap the unit, then
// the cell. A squad is Auto (arranged by the rules) until a unit is moved in or out of it; Auto
// gives it back to the rules (`squad_auto`), Auto-sort deals the units of the ticked squads into as
// few squads as hold them (`squad_sort`). Every change is the server's: the board sends the
// command and redraws from the reply it is given.
//
// A commissioned army's squad (docs/MUSTER.md, section 7; a squad's `dealt`) is formed at each
// battle: the board shows it read only, with no tick, no Auto and no drag or drop.

import { h, coarse } from "./dom.js";
import { dname } from "./state.js";
import { run } from "./commands.js";
import { unitFigure } from "./isoui.js";
import { addHelp } from "./help.js";

addHelp({
  id: "squads",
  group: "Playing",
  order: 6,
  title: "Squads",
  body: () => [
    h(
      "ul",
      h("li", "One battle is one squad against one squad. A squad is a grid of 3 rows (front, middle, rear) by 3 lanes and holds up to 5 places. A large unit fills two cells side by side and counts 2."),
      h("li", "An army's units belong to its squads, and a garrison's to the garrison's squads. Independent units (heroes, mages, scouts) can join any of your squads on the same tile."),
      h("li", "A city's guards form its guard squad. The game arranges it, and no other unit joins it."),
      h("li", "Auto: the game arranges the squad automatically. Moving a unit manually switches it to Hand-set so units keep their slots; clicking Auto restores automatic layout."),
      h("li", "New units join the first squad with space and a free slot in their preferred row, or form a new squad."),
      h("li", "Auto-sort packs units from the checked squads into as few squads as possible, placing the strongest front-line units first, and switches them back to Auto."),
      h("li", "! marks a unit standing outside the row where it has the most actions."),
      h("li", "Attacking: the battle plan lists eligible squads and selects the strongest by default."),
      h("li", "Defending: among the squads that have fought the fewest battles this turn, the one with the best matchup against the attacker defends."),
      h("li", "Another player's stack: click its tile, then Squads… in the tile panel to inspect its squads (hover any unit for its card)."),
      h("li", "Unit panel: Squads… opens the tile's squad board. Armies screen [F5]: opens each army's board. Drag a unit to a slot (drop onto a same-size unit to swap), another squad, or New squad. On touch screens, tap the unit, then tap the destination slot."),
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

/** The tooltip of a unit on the board, `(u, hint)`: units.js sets the unit card (unit_card.js),
 *  with `hint` what a drag or a tap does. */
let unitTip = (u, hint) => [dname("UnitType", u.type), h("div.tip-hint", hint)];

export function setSquadUnitTip(f) {
  unitTip = f;
}

/** The ticked squads (ids), kept while their board is redrawn. */
const ticked = new Set();
/** The unit picked by a tap (touch: the next tap on a cell moves it there), or null. */
let picked = null;

/** Sends a squad command, then `done()` (the caller re-reads the squads). */
async function send(c, done) {
  picked = null;
  await run(c);
  await done?.();
}

/** The squad board for `squads` (a `squads` listing), with `unitOf(id)` the view's unit and
 *  `changed()` called after each command (it re-reads the squads and redraws). `bodies`: show
 *  each squad's body (an army's name, a garrison, Loose) when the squads are of several.
 *  `readOnly`: another player's squads (the plot panel's Squads…): the grid and the unit cards,
 *  no ticks, no Auto, no moves. */
export function squadBoard(squads, { unitOf, changed, readOnly = false }) {
  // (Read-only, a squad the owner's next sync creates is shown too: it has no id yet.)
  if (readOnly) return readOnlyBoard(squads ?? [], unitOf);
  const all_ = (squads ?? []).filter((s) => s.id !== null && s.id !== undefined);
  // A city's guard squad (docs/SIEGES.md) is shown read-only: its guards take no orders, and
  // no other unit joins it.
  const guarded = all_.filter((s) => s.kind === "guard");
  const list = all_.filter((s) => s.kind !== "guard");
  for (const id of [...ticked]) if (!list.some((s) => s.id === id)) ticked.delete(id);
  if (picked !== null && !list.some((s) => s.cells.includes(picked))) picked = null;
  const bodies = new Set(list.map((s) => `${s.kind}:${s.army ?? s.city ?? ""}`));
  const root = h("div.sq-board", { "data-squads": list.length });
  const redraw = () => root.replaceWith(squadBoard(squads, { unitOf, changed }));
  const done = () => changed?.();
  const move = (unit, squad, cell) => send({ c: "squad_move", unit, squad, cell }, done);

  const card = (s) => {
    // A commissioned army's squad: dealt at each battle, read only.
    if (s.dealt) {
      return h(
        "div.sq-card.dealt",
        { "data-squad": s.id },
        h("div.sq-head", h("span.sq-name", squadName(s)), h("span.sq-badge.dealt", { title: "A commissioned army's squads are formed at each battle." }, "Next battle"), h("span.sq-count", { title: "Places: a large unit counts 2." }, `${s.places}/${s.max_places ?? 5}`)),
        bodies.size > 1 ? h("div.sq-body.dim", s.body) : null,
        readOnlyGrid(s, unitOf),
        (s.reserve ?? 0) > 0 ? h("div.sq-foot.dim.small", `+${s.reserve} in reserve · dealt fresh at each battle`) : null,
      );
    }
    const cells = [];
    for (let c = 0; c < 9; c++) {
      const row = Math.floor(c / LANES);
      cells.push(
        h("div.sq-cell", {
          "data-squad": s.id,
          "data-cell": c,
          class: [row === 0 ? "front" : "", picked !== null && !s.cells[c] ? "target" : ""].filter(Boolean).join(" "),
          style: { gridRow: String(row + 1), gridColumn: String((c % LANES) + 2) },
          "aria-label": `${ROWS[row]}, lane ${(c % LANES) + 1}`,
        }),
      );
    }
    // The units, each once (a large unit over its two cells).
    const seen = new Set();
    const tokens = [];
    s.cells.forEach((id, c) => {
      if (id === null || id === undefined || seen.has(id)) return;
      seen.add(id);
      const u = unitOf(id) ?? { id, type: null };
      const row = Math.floor(c / LANES);
      const span = s.cells[c + 1] === id && (c % LANES) < LANES - 1 ? 2 : 1;
      const off = offRowText(u, row);
      const name = u.name ?? (u.type !== null ? dname("UnitType", u.type) : `#${id}`);
      tokens.push(
        h(
          "div.sq-unit",
          {
            "data-unit": id,
            "data-squad": s.id,
            "data-cell": c,
            tabindex: 0,
            role: "button",
            "aria-label": `${name}, ${ROWS[row].toLowerCase()}, lane ${(c % LANES) + 1}`,
            class: [span > 1 ? "large" : "", off ? "off" : "", picked === id ? "picked" : ""].filter(Boolean).join(" "),
            style: { gridRow: String(row + 1), gridColumn: `${(c % LANES) + 2} / span ${span}` },
            // The card with the board's squad and cell (the card's row plan and its line for a
            // unit outside its best row read them).
            tip: () => unitTip({ ...u, squad: { id: s.id, num: s.num, cell: c, auto: s.auto } }, coarse() ? "Tap it, then tap a cell: it moves there (onto a unit: they swap)." : "Drag it to a cell (onto a unit: they swap), to another squad or to New squad."),
          },
          u.type !== null ? unitFigure(u.type, u.owner, span > 1 ? 40 : 30) ?? h("span.sq-abbr", name.slice(0, 2)) : h("span.sq-abbr", "?"),
          u.level !== undefined ? h("span.sq-lv", String(u.level)) : null,
          off ? h("span.sq-off", { "aria-hidden": "true" }, "!") : null,
        ),
      );
    });
    tokens.push(...summonTokens(s, unitOf));
    const labels = ROWS.map((r, i) => h("div.sq-rlab", { style: { gridRow: String(i + 1), gridColumn: "1" } }, r));
    return h(
      `div.sq-card${ticked.has(s.id) ? ".sel" : ""}`,
      { "data-squad": s.id },
      h(
        "div.sq-head",
        h(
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
        h(`span.sq-badge.${s.auto ? "auto" : "hand"}`, { title: s.auto ? "Arranged by the rules." : "Arranged by hand." }, s.auto ? "Auto" : "Hand-set"),
        h("span.sq-count", { title: "Places: a large unit counts 2." }, `${s.places}/${s.max_places ?? 5}`),
      ),
      bodies.size > 1 ? h("div.sq-body.dim", s.body) : null,
      h("div.sq-grid", labels, cells, tokens),
      s.auto ? null : h("div.sq-foot", h("button.small.sq-auto", { "data-squad": s.id, title: "The rules arrange this squad again.", onclick: () => send({ c: "squad_auto", squad: s.id }, done) }, "Auto")),
    );
  };

  const free = list.filter((s) => !s.dealt);
  const all = free.length > 0 && free.every((s) => ticked.has(s.id));
  const n = free.filter((s) => ticked.has(s.id)).length;
  const guardCards = guarded.map((s) => guardCard(s, unitOf));
  if (!free.length) {
    root.append(h("div.sq-list", list.map(card), guardCards));
    return root;
  }
  root.append(
    h(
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
      h("span.dim.small.sq-hint", coarse() ? "Tap a unit, then a cell." : "Drag a unit to a cell or a squad."),
    ),
    h("div.sq-list", list.map(card), guardCards, h("div.sq-new", { "data-new": 1, class: picked !== null ? "target" : "" }, "New squad")),
  );
  wire(root, { list, move, toNew: (unit) => send({ c: "squad_move", unit, squad: null, cell: null }, done), redraw });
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
    const by = caster ? caster.name ?? dname("UnitType", caster.type) : "its caster";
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
function readOnlyGrid(s, unitOf) {
  const cells = [];
  for (let c = 0; c < 9; c++) {
    const row = Math.floor(c / LANES);
    cells.push(h("div.sq-cell", { class: row === 0 ? "front" : "", style: { gridRow: String(row + 1), gridColumn: String((c % LANES) + 2) }, "aria-label": `${ROWS[row]}, lane ${(c % LANES) + 1}` }));
  }
  const seen = new Set();
  const tokens = [];
  s.cells.forEach((id, c) => {
    if (id === null || id === undefined || seen.has(id)) return;
    seen.add(id);
    const u = unitOf(id) ?? { id, type: null };
    const row = Math.floor(c / LANES);
    const span = s.cells[c + 1] === id && (c % LANES) < LANES - 1 ? 2 : 1;
    const name = u.name ?? (u.type !== null ? dname("UnitType", u.type) : `#${id}`);
    tokens.push(
      h(
        "div.sq-unit.ro",
        {
          "data-unit": id,
          "data-squad": s.id,
          "data-cell": c,
          tabindex: 0,
          "aria-label": `${name}${u.level !== undefined ? `, level ${u.level}` : ""}, ${ROWS[row].toLowerCase()}, lane ${(c % LANES) + 1}`,
          class: span > 1 ? "large" : "",
          style: { gridRow: String(row + 1), gridColumn: `${(c % LANES) + 2} / span ${span}` },
          tip: () => unitTip({ ...u, squad: { id: s.id, num: s.num, cell: c, auto: s.auto } }, null),
        },
        u.type !== null ? unitFigure(u.type, u.owner, span > 1 ? 40 : 30) ?? h("span.sq-abbr", name.slice(0, 2)) : h("span.sq-abbr", "?"),
        u.level !== undefined ? h("span.sq-lv", String(u.level)) : null,
      ),
    );
  });
  const labels = ROWS.map((r, i) => h("div.sq-rlab", { style: { gridRow: String(i + 1), gridColumn: "1" } }, r));
  tokens.push(...summonTokens(s, unitOf));
  return h("div.sq-grid", labels, cells, tokens);
}

/** A city's guard squad on the board (docs/SIEGES.md): read-only (no tick, no Auto, no drag), its
 *  body (`Vallus guards`) always shown. */
function guardCard(s, unitOf) {
  return h(
    "div.sq-card.guard",
    { "data-guard-squad": s.id },
    h("div.sq-head", h("span.sq-name", squadName(s)), h("span.sq-count", { title: "Places: a large unit counts 2." }, `${s.places}/${s.max_places ?? 5}`)),
    h("div.sq-body.dim", s.body),
    readOnlyGrid(s, unitOf),
  );
}

/** The read-only board: each squad's name, its body when the squads are of several, its places
 *  and its grid. */
function readOnlyBoard(list, unitOf) {
  const bodies = new Set(list.map((s) => `${s.kind}:${s.army ?? s.city ?? ""}`));
  return h(
    "div.sq-board.ro",
    { "data-squads": list.length },
    h(
      "div.sq-list",
      list.map((s) =>
        h(
          "div.sq-card",
          { "data-squad": s.id },
          h("div.sq-head", h("span.sq-name", squadName(s)), h("span.sq-count", { title: "Places: a large unit counts 2." }, `${s.places}/${s.max_places ?? 5}`)),
          bodies.size > 1 ? h("div.sq-body.dim", s.body) : null,
          readOnlyGrid(s, unitOf),
        ),
      ),
    ),
  );
}

/** The squad and cell a drop on `el` means: `{squad, cell}`, `{fresh: true}` (New squad), or
 *  null. A drop on a large unit's second cell aims at its first. */
function dropOf(el, list) {
  if (!el) return null;
  if (el.closest(".sq-card.guard")) return null;
  if (el.closest("[data-new]")) return { fresh: true };
  // (A commissioned army's squad takes no drop.)
  if (el.closest(".sq-card.dealt")) return null;
  const t = el.closest("[data-cell]");
  if (!t) return null;
  const squad = Number(t.dataset.squad);
  let cell = Number(t.dataset.cell);
  const s = list.find((x) => x.id === squad);
  const id = s?.cells[cell];
  if (id !== null && id !== undefined && cell % LANES > 0 && s.cells[cell - 1] === id) cell -= 1;
  return { squad, cell };
}

/** The pointer: a press that moves more than 6 px drags the unit (a ghost under the pointer, the
 *  cell under it lit); a press that does not is a tap (pick the unit; with one picked, a tap on a
 *  cell or a unit moves it there). */
function wire(root, { list, move, toNew, redraw }) {
  let drag = null;
  let over = null;
  const light = (el) => {
    const t = el ? el.closest("[data-cell]") ?? el.closest("[data-new]") : null;
    if (t === over) return;
    over?.classList.remove("drop");
    over = t;
    over?.classList.add("drop");
  };
  const drop = (d, target) => {
    const at = dropOf(target, list);
    if (!at) return redraw();
    if (at.fresh) return toNew(d);
    const from = list.find((s) => s.cells.includes(d));
    if (from && from.id === at.squad && from.cells.indexOf(d) === at.cell) return redraw();
    return move(d, at.squad, at.cell);
  };
  root.addEventListener("pointerdown", (e) => {
    const tk = e.target.closest(".sq-unit");
    if (!tk || tk.classList.contains("ro") || e.button > 0) return;
    drag = { id: Number(tk.dataset.unit), x: e.clientX, y: e.clientY, on: false, ghost: null, el: tk };
    tk.setPointerCapture?.(e.pointerId);
  });
  root.addEventListener("pointermove", (e) => {
    if (!drag) return;
    if (!drag.on && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6) {
      drag.on = true;
      const fig = drag.el.querySelector(".figure");
      const g = h("div.sq-ghost", fig ? fig.cloneNode(true) : h("span.sq-abbr", "·"));
      document.body.append(g);
      drag.ghost = g;
      drag.el.classList.add("dragging");
    }
    if (drag.on) {
      drag.ghost.style.left = `${e.clientX}px`;
      drag.ghost.style.top = `${e.clientY}px`;
      light(document.elementFromPoint(e.clientX, e.clientY));
    }
  });
  const end = (e, cancel) => {
    if (!drag) return;
    const d = drag;
    drag = null;
    over?.classList.remove("drop");
    over = null;
    d.ghost?.remove();
    d.el.classList.remove("dragging");
    if (cancel) return;
    if (d.on) {
      picked = null;
      drop(d.id, document.elementFromPoint(e.clientX, e.clientY));
      return;
    }
    // A tap on a unit: with another one picked, the picked one goes to this one's cell (a swap).
    if (picked !== null && picked !== d.id) {
      const p = picked;
      picked = null;
      drop(p, d.el);
      return;
    }
    picked = picked === d.id ? null : d.id;
    redraw();
  };
  root.addEventListener("pointerup", (e) => end(e, false));
  root.addEventListener("pointercancel", (e) => end(e, true));
  root.addEventListener("click", (e) => {
    if (picked === null || e.target.closest(".sq-unit") || e.target.closest("button,input,label")) return;
    const target = e.target.closest("[data-cell]") ?? e.target.closest("[data-new]");
    const p = picked;
    picked = null;
    if (target) drop(p, target);
    else redraw();
  });
  root.addEventListener("keydown", (e) => {
    const tk = e.target.closest(".sq-unit");
    if (tk && !tk.classList.contains("ro") && (e.key === "Enter" || e.key === " ")) {
      e.preventDefault();
      const id = Number(tk.dataset.unit);
      picked = picked === id ? null : id;
      redraw();
    }
  });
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
