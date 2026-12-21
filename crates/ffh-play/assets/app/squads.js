// Squads (docs/ENGAGEMENTS.md, "Squads"): the squad board and what the strip and the battle plan
// say of squads. A squad is a grid of 3 rows (front, middle, rear) by 3 lanes holding up to 5
// places (a large unit fills two cells side by side and counts 2); one battle is one squad
// against one squad. The board shows the squads of a plot (the `group` query's `squads`) or of an
// army (the Military screen's): drag a unit to a cell (an empty one: it moves; a unit there: the two
// swap), to another squad, or to "New squad" (`squad_move`); on a touch screen tap the unit, then
// the cell. A squad is Auto (arranged by the rules) until a unit is moved in or out of it; Auto
// gives it back to the rules (`squad_auto`), Auto-sort deals the units of the ticked squads into as
// few squads as hold them (`squad_sort`). Every change is the server's: the board sends the
// command and redraws from the reply it is given.
//
// Words: a squad is 1 to 5 soldiers who battle together; a group moves together and is made of
// squads the player can arrange; an army (Military State) is a group whose squads the game forms
// at each battle (`dealt`). An army's soldiers have no grid here, so where a hero stands with an
// army its soldiers are listed beside the hero's grid, to be chosen as companions.

import { h, coarse } from "./dom.js";
import { dname } from "./state.js";
import { run } from "./commands.js";
import { unitFigure } from "./isoui.js";
import { promotionBadge, readyToPromote } from "./promotions.js";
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
      h("li", "A group moves together and is made of squads you can arrange. Moving a unit by hand fixes its position. Auto lets the game arrange that squad again."),
      h("li", "An army (Military State) is a group whose squads the game forms at each battle. You cannot arrange them."),
      h("li", "A hero's squad is always arranged by hand. Choose a soldier on the same tile, then an empty cell in the hero’s grid. A companion from an army stays in the hero's squad until you release them."),
      h("li", "A city's guards form its guard squad. The game arranges it, and no other unit joins it."),
      h("li", "Under Military State the unit strip lists whole armies, groups, garrisons and heroes. Choose one to give it orders. Use Roster to select individual units."),
      h("li", "New units join a squad of their group with space in their preferred row or form a new squad. Only you can add a companion to a hero's squad."),
      h("li", "Auto-sort packs units from the checked squads into as few squads as possible, placing the strongest front-line units first, and switches them back to Auto."),
      h("li", "! marks a unit standing outside the row where it has the most actions."),
      h("li", "Under Military State the battle plan opens with the army, group or hero you selected when it can attack. Otherwise your strongest squad goes first."),
      h("li", "Among the squads that have fought the fewest battles this turn, the one with the best matchup against the attacker defends."),
      h("li", "To inspect another player’s squads, choose their tile and open Squads… in the tile panel. Hover over a unit for its card."),
      h("li", "Open the squad board from the unit panel. Drag a unit to a slot, or tap the unit and then its destination. Within a squad you can swap two units of the same size."),
      h("li", "A gold arrow marks a promotion. Choose it to promote only that soldier. Promote on the unit card does the same. Next eligible takes you to another ready soldier."),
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
export function squadBoard(squads, { unitOf, changed, readOnly = false, army = false, recruits = [], picked = null }) {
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
  const redraw = (next = null) => {
    const board = squadBoard(squads, { unitOf, changed, army, recruits, picked: next });
    const restore = root.contains(document.activeElement);
    root.replaceWith(board);
    if (restore && next != null) board.querySelector(`.sq-unit[data-unit="${next}"]`)?.focus({ preventScroll: true });
  };
  const done = () => changed?.();
  const move = (unit, squad, cell) => send({ c: "squad_move", unit, squad, cell }, done);
  // A drop on Release follows the same rules as the button. In particular a drag
  // must never release a whole entourage by taking away its only hero.
  const canRelease = (unit) => unit != null && heroes.some((s) => s.cells.includes(unit) &&
    s.cells.some((id) => id != null && id !== unit && unitOf(id)?.hero));
  const toNew = (unit) => {
    if (!workspace || canRelease(unit) || free.some((s) => s.cells.includes(unit))) return move(unit, null, null);
    redraw();
  };
  const unitName = (unit) => unit?.name ?? (unit ? dname("UnitType", unit.type) : "Hero");

  const card = (s) => {
    const leader = s.hero != null ? unitOf(s.hero) : null;
    const lead = workspace && s.hero != null;
    const attach = picked != null && !s.cells.includes(picked);
    const cells = [];
    for (let c = 0; c < 9; c++) {
      const row = Math.floor(c / LANES);
      cells.push(
        h("div.sq-cell", {
          "data-squad": s.id,
          "data-cell": c,
          tabIndex: picked != null && s.cells[c] == null ? 0 : undefined,
          role: picked != null && s.cells[c] == null ? "button" : undefined,
          class: [row === 0 ? "front" : "", picked !== null && s.cells[c] == null ? "target" : ""].filter(Boolean).join(" "),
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
            "aria-label": `${name}, ${ROWS[row].toLowerCase()}, lane ${(c % LANES) + 1}${badge ? ", promotion ready" : ""}`,
            class: [span > 1 ? "large" : "", off ? "off" : "", picked === id ? "picked" : "", badge ? "can-promote" : ""].filter(Boolean).join(" "),
            style: pos,
            // The card with the board's squad and cell (the card's row plan and its line for a
            // unit outside its best row read them).
            tip: () => unitTip({ ...u, squad: { id: s.id, num: s.num, cell: c, auto: s.auto, hero: s.hero } }, lead
              ? (u.hero ? "Move the hero within the grid." : "Choose a cell to reposition this companion or release them from duty.")
              : coarse() ? "Tap it, then tap a cell: it moves there (onto a unit: they swap)." : "Drag it to a cell (onto a unit: they swap), to another squad or to New squad."),
          },
          u.type !== null ? unitFigure(u.type, u.owner, span > 1 ? 40 : 30, undefined, u.look) ?? h("span.sq-abbr", name.slice(0, 2)) : h("span.sq-abbr", "?"),
          u.level !== undefined ? h("span.sq-lv", String(u.level)) : null,
          off ? h("span.sq-off", { "aria-hidden": "true" }, "!") : null,
        ),
      );
      if (badge) {
        Object.assign(badge.style, pos);
        tokens.push(badge);
      }
    });
    tokens.push(...summonTokens(s, unitOf));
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
      !leader && bodies.size > 1 ? h("div.sq-body.dim", s.body) : null,
      h("div.sq-grid", labels, cells, tokens),
      lead ? h("button.small.sq-attach", {
        disabled: !attach || s.places >= s.max_places, onclick: () => move(picked, s.id, null),
        title: "Assign the selected soldier to a free cell in their preferred row when possible.",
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
    const pickedUnit = picked != null ? unitOf(picked) : null;
    const release = canRelease(picked);
    const split = pickedUnit?.hero && release;
    const hint = pickedUnit
      ? `${unitName(pickedUnit)} selected. Choose a cell${release ? (split ? " or separate the heroes" : " or release this companion") : ""}.`
      : "Choose a soldier and an empty cell, or drag them into place. Select a companion to move or release them.";
    const token = (u) => h(
      "div.sq-unit.sq-candidate",
      {
        "data-unit": u.id,
        tabIndex: 0, role: "button", "aria-label": `${unitName(u)}, level ${u.level ?? 1}`,
        "aria-pressed": String(picked === u.id), class: picked === u.id ? "picked" : "",
        tip: () => unitTip(u, "Choose this soldier to serve with a hero."),
      },
      unitFigure(u.type, u.owner, 34, 34, u.look) ?? h("span.sq-abbr", unitName(u).slice(0, 2)),
      u.level != null ? h("span.sq-lv", String(u.level)) : null,
      u.max_hp ? h("span.chip-hp", h("span", { style: { width: `${Math.round(100 * u.hp / u.max_hp)}%` } })) : null,
    );
    root.append(
      h("p.sq-instructions", { "aria-live": "polite" }, hint),
      h("div.hero-workspace",
        h("div.sq-list", heroes.map(card),
          h("button.sq-return", {
            "data-new": 1, "aria-disabled": String(!release), class: release ? "target" : "",
            onclick: () => release && toNew(picked),
            title: "Release a companion back to ordinary duty, or drag them here.",
          }, split ? "Separate heroes" : "Release companion"),
        ),
        h("div.sq-soldiers",
          h("h4", "Army soldiers"),
          recruits.length ? recruits.map((group) => h("section.sq-recruits",
            h("div.sq-origin", group.label, h("span.dim", ` · ${group.units.length}`)),
            h("div.sq-choices", group.units.map((u) => {
              const badge = promotionBadge(u, changed);
              return badge ? h("span.promotion-tile", token(u), badge) : token(u);
            })),
          )) : h("p.dim", free.length ? "Choose a soldier from the squads below." : "No other soldiers here can join a hero."),
          h("p.dim.small", "Companions fight with their hero. Release them to return them to their army or garrison."),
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
      h("span.dim.small.sq-hint", coarse() ? "Tap a unit, then a cell." : "Drag a unit to a cell or a squad."),
    ) : null,
    rest.length || guardCards.length ? h("div.sq-list", rest.map(card), guardCards,
      rest.length ? h("div.sq-new", { "data-new": 1, class: picked !== null ? "target" : "" }, "New squad") : null) : null,
  );
  wire(root, { list, move, toNew, redraw, picked });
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
export function readOnlyGrid(s, unitOf, chip = null) {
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
    const pos = { gridRow: String(row + 1), gridColumn: `${(c % LANES) + 2} / span ${span}` };
    if (chip) {
      const tile = chip(u);
      const button = tile.querySelector(".unit-chip") ?? tile;
      Object.assign(tile.style, pos);
      button.setAttribute("aria-label", `${name}, ${ROWS[row].toLowerCase()}, lane ${(c % LANES) + 1}.${readyToPromote(u) ? " Promotion ready." : ""} Open unit card.`);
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
          class: span > 1 ? "large" : "",
          style: pos,
          tip: () => unitTip({ ...u, squad: { id: s.id, num: s.num, cell: c, auto: s.auto, hero: s.hero, dealt: s.dealt } }, null),
        },
        u.type !== null ? unitFigure(u.type, u.owner, span > 1 ? 40 : 30, undefined, u.look) ?? h("span.sq-abbr", name.slice(0, 2)) : h("span.sq-abbr", "?"),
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
  const label = (s) => {
    const hero = s.hero != null ? unitOf(s.hero) : null;
    if (hero) return hero.name ?? dname("UnitType", hero.type);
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
          bodies.size > 1 && s.hero == null && !s.dealt ? h("div.sq-body.dim", s.body) : null,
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
function wire(root, { list, move, toNew, redraw, picked }) {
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
    if (picked !== null && picked !== d.id && d.el.hasAttribute("data-cell")) {
      const p = picked;
      picked = null;
      drop(p, d.el);
      return;
    }
    redraw(picked === d.id ? null : d.id);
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
    if (e.key !== "Enter" && e.key !== " ") return;
    const tk = e.target.closest(".sq-unit:not(.ro)");
    if (picked != null && e.target.closest("[data-cell]") && Number(tk?.dataset.unit) !== picked) {
      e.preventDefault();
      drop(picked, e.target);
    } else if (tk) {
      e.preventDefault();
      const id = Number(tk.dataset.unit);
      redraw(picked === id ? null : id);
    }
  });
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
