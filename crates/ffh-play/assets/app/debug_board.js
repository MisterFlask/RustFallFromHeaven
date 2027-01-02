// The Debug menu's formation board: the two squads facing each other as on the battle screen
// (battle_stage.js), the attackers left, the defenders right, their fronts in the middle, the lanes
// across. A click on an empty cell adds a unit there; a click on a unit picks it, and the next one on a
// lit cell moves it; a drag moves it in one go. The moves' rules are debug_view.js's.

import { h, coarse } from "./dom.js";
import { dname, tidx } from "./state.js";
import { unitFigure } from "./isoui.js";
import { promotionIcon } from "./look.js";
import { LANES, SIDES, moved, placesOf } from "./debug_view.js";

const ROWS = ["Front", "Middle", "Rear"];
const TITLES = { attackers: "Attackers", defenders: "Defenders" };

/** The name of promotion `name` (a type name). */
export const promotionName = (name) => dname("PromotionType", tidx("PromotionType", name));

const career = (name) => /^PROMOTION_(ARCHETYPE|SPECIALTY|PRIMARY|SECONDARY)_/.test(name);

/** A unit's level and career in words, and its other promotions' seals. */
export function unitLine(u) {
  const words = [`Level ${u.level}`, ...u.promotions.filter(career).map(promotionName)];
  return [words.join(" · "), ...u.promotions.filter((p) => !career(p)).map((p) => promotionIcon(p, { u: 1, title: promotionName(p) }) ?? ` · ${promotionName(p)}`)];
}

/** The board over `state()` (`{attackers, defenders}`). `lists`: the Debug lists; `label(type)`: a
 *  unit's name; `change(sides)`: takes the new sides; `add(side, cell)`, `edit(side, i)`, `copy(side, i)`:
 *  what the page does then; `canCopy(side, i)`: why it cannot, or null. Returns `{el, draw(), pick(side, i),
 *  putDown(), setSummons([attackers', defenders'])}` (`[{type, cell}]`, where their bound summons stand). */
export function formationBoard({ lists, state, label, change, add, edit, copy, canCopy }) {
  const grid = h("div.debug-grid.sq-board");
  const bar = h("div.debug-picked");
  let picked = null;
  let summons = [[], []];
  const size = (type) => lists.units.find((u) => u.type === type).size;

  // The attackers' rear is the first column, the defenders' the last; the fourth is between the fronts.
  const column = (side, row) => (side === "attackers" ? 3 - row : 5 + row);
  const at = (side, cell, span = 1) => ({ gridColumn: String(column(side, Math.floor(cell / LANES))), gridRow: `${(cell % LANES) + 3} / span ${span}` });
  const where = (cell) => `${ROWS[Math.floor(cell / LANES)].toLowerCase()}, lane ${(cell % LANES) + 1}`;
  const target = (side, cell) => picked && moved(lists.units, state(), lists.places, { from: picked.side, i: picked.i }, { to: side, cell });

  const go = (side, cell) => {
    const to = target(side, cell);
    picked = null;
    if (to) change(to.sides);
    else draw();
  };
  const pick = (side, i) => {
    picked = side === null || (picked?.side === side && picked.i === i) ? null : { side, i };
    draw();
    if (!picked) return;
    grid.querySelector(".picked")?.focus({ preventScroll: true });
    bar.scrollIntoView({ block: "nearest" });
  };

  function draw() {
    const sides = state();
    if (picked && !sides[picked.side][picked.i]) picked = null;
    grid.classList.toggle("picking", !!picked);
    const nodes = [];
    for (const side of SIDES) {
      const used = placesOf(sides[side]);
      nodes.push(h("h5", { style: { gridColumn: side === "attackers" ? "1 / span 3" : "5 / span 3", gridRow: "1" } }, TITLES[side], h("span.dim", ` ${used}/${lists.places} places`)));
      ROWS.forEach((r, row) => nodes.push(h("div.debug-row-name", { style: { gridColumn: String(column(side, row)), gridRow: "2" } }, r)));
      const full = used >= lists.places;
      const taken = new Set(sides[side].flatMap((u) => Array.from({ length: size(u.type) }, (_, k) => u.cell + k)));
      const calls = summons[SIDES.indexOf(side)].filter((m) => !taken.has(m.cell));
      const called = new Set(calls.map((m) => m.cell));
      for (let cell = 0; cell < 9; cell++) {
        if (taken.has(cell)) continue;
        const lit = !!target(side, cell);
        const open = picked ? lit : !full;
        nodes.push(
          h(
            "div.sq-cell",
            {
              class: `${cell < LANES ? "front " : ""}${lit ? "target" : ""}`,
              style: at(side, cell),
              "data-side": side,
              "data-cell": cell,
              role: open ? "button" : null,
              tabIndex: open ? 0 : null,
              "aria-label": `${TITLES[side]}, ${where(cell)}: ${picked ? "move here" : "add a unit"}`,
              title: open && !picked ? "Add a unit here" : null,
            },
            open && !picked && !called.has(cell) ? h("span.debug-plus", { "aria-hidden": "true" }, "+") : null,
          ),
        );
      }
      sides[side].forEach((u, i) => {
        const on = picked?.side === side && picked.i === i;
        const type = tidx("UnitType", u.type);
        nodes.push(
          h(
            "div.sq-unit",
            {
              class: `${on ? "picked" : ""}${size(u.type) > 1 ? " large" : ""}`,
              style: at(side, u.cell, size(u.type)),
              "data-side": side,
              "data-cell": u.cell,
              "data-i": i,
              role: "button",
              tabIndex: 0,
              "aria-pressed": String(on),
              "aria-label": `${label(u.type)}, level ${u.level}, ${TITLES[side]}, ${where(u.cell)}`,
              title: label(u.type),
            },
            unitFigure(type, 0, size(u.type) > 1 ? 72 : 46, 62) ?? h("span.sq-abbr", label(u.type).slice(0, 2)),
            h("span.sq-lv", String(u.level)),
            h("span.debug-seals", u.promotions.slice(0, 2).map((p) => promotionIcon(p, { u: 1, title: promotionName(p) })), u.promotions.length > 2 ? h("span", `+${u.promotions.length - 2}`) : null),
          ),
        );
      });
      for (const m of calls) {
        const type = tidx("UnitType", m.type);
        nodes.push(h("div.sq-summon", { style: at(side, m.cell), title: `${dname("UnitType", type)} (bound summon)` }, unitFigure(type, 0, 40, 56)));
      }
    }
    grid.replaceChildren(h("div.debug-versus", { "aria-hidden": "true", style: { gridColumn: "4", gridRow: "3 / span 3" } }, "vs"), ...nodes);
    drawBar(sides);
  }

  function drawBar(sides) {
    const u = picked && sides[picked.side][picked.i];
    if (!u) {
      bar.replaceChildren(h("span.dim", coarse() ? "Tap an empty cell to add a unit there. Tap a unit to change or move it, or drag it." : "Click an empty cell to add a unit there. Click a unit to change or move it, or drag it."));
      return;
    }
    const { side, i } = picked;
    const no = canCopy(side, i);
    bar.replaceChildren(
      h("div.debug-picked-name", h("b", label(u.type)), h("span", unitLine(u))),
      h("button.debug-edit", { type: "button", onclick: () => edit(side, i) }, "Promotions…"),
      h("button.debug-copy", { type: "button", disabled: !!no, title: no ?? "Add another with the same promotions", onclick: () => copy(side, i) }, "Copy"),
      h(
        "button.debug-remove",
        {
          type: "button",
          onclick: () => {
            picked = null;
            change({ ...sides, [side]: sides[side].toSpliced(i, 1) });
          },
        },
        "Remove",
      ),
    );
  }

  // The pointer and the keys, as on the squad board (squads.js).
  let drag = null;
  let dragged = false;
  let aimed = null;
  const aim = (el) => {
    if (el === aimed) return;
    aimed?.classList.remove("aim");
    aimed = el;
    aimed?.classList.add("aim");
  };
  const under = (e) => {
    const el = document.elementsFromPoint(e.clientX, e.clientY).find((x) => grid.contains(x) && x.dataset.cell !== undefined);
    if (!el) return null;
    // (Over a large unit: the cell of it the pointer is on.)
    const box = el.getBoundingClientRect();
    const more = el.matches(".large") ? Math.min(1, Math.floor((2 * (e.clientY - box.top)) / box.height)) : 0;
    return { el, side: el.dataset.side, cell: Number(el.dataset.cell) + more };
  };
  grid.addEventListener("pointerdown", (e) => {
    const el = e.target.closest(".sq-unit");
    if (!el || e.button > 0) return;
    drag = { el, side: el.dataset.side, i: Number(el.dataset.i), x: e.clientX, y: e.clientY, ghost: null };
    grid.setPointerCapture?.(e.pointerId);
  });
  grid.addEventListener("pointermove", (e) => {
    if (drag && !drag.ghost && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6) {
      const fig = drag.el.querySelector(".figure");
      drag.ghost = h("div.sq-ghost", fig ? fig.cloneNode(true) : h("span.sq-abbr", "·"));
      document.body.append(drag.ghost);
      picked = { side: drag.side, i: drag.i };
      draw();
      grid.querySelector(".picked")?.classList.add("dragging");
    }
    if (drag?.ghost) Object.assign(drag.ghost.style, { left: `${e.clientX}px`, top: `${e.clientY}px` });
    if (!drag?.ghost) return;
    const to = under(e);
    aim(to && !to.el.matches(".picked") && target(to.side, to.cell) ? to.el : null);
  });
  const end = (e, cancel) => {
    const d = drag;
    drag = null;
    if (!d?.ghost) return;
    d.ghost.remove();
    aim(null);
    // (The click that ends a drag is not one.)
    dragged = true;
    setTimeout(() => (dragged = false), 0);
    const to = cancel ? null : under(e);
    if (to) go(to.side, to.cell);
    else pick(null);
  };
  grid.addEventListener("pointerup", (e) => end(e, false));
  grid.addEventListener("pointercancel", (e) => end(e, true));
  const act = (el) => {
    if (!el) return;
    const side = el.dataset.side;
    if (el.matches(".sq-unit")) pick(side, Number(el.dataset.i));
    else if (picked) go(side, Number(el.dataset.cell));
    else if (el.getAttribute("role") === "button") add(side, Number(el.dataset.cell));
  };
  // (The grid holds the pointer, so a click's target is the grid: the place clicked says what.)
  grid.addEventListener("click", (e) => {
    if (dragged) return;
    act(e.detail ? under(e)?.el : e.target.closest("[data-cell]"));
  });
  grid.addEventListener("keydown", (e) => {
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    act(e.target.closest("[data-cell]"));
  });

  return {
    el: h("div.debug-field", grid, bar),
    draw,
    pick: (side, i) => {
      picked = { side, i };
      draw();
    },
    /** Puts the picked unit down; whether there was one. */
    putDown: () => {
      const was = !!picked;
      if (was) pick(null);
      return was;
    },
    setSummons: (list) => {
      summons = list;
      // (A drag keeps its board.)
      if (!drag) draw();
    },
  };
}
