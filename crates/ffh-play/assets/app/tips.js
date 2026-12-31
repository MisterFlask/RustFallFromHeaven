// Rich tooltips: a help text in Civ4 markup (what a tech, a building, a unit, ... does) in a
// floating box while the pointer is over an element or it has the keyboard focus, in place of the
// browser's plain `title` tooltip, so that the help keeps its icons, colours and line breaks. One
// box serves the page; it follows the pointer and stays inside the window. A tip shown without a
// pointer (the focus, a tap) goes beside its element, not over it. `h(tag, {tip}, ..)` (dom.js)
// attaches one.
//
// A tip's reminder text (keywords.js `remindersNode`: its keywords' rules, docs/PLAY_DESIGN.md
// "Keywords and reminder text") is never drawn in the box: it goes to a second box of its own
// (`.tip-side`), beside the tooltip on a wide window and below it on a narrow one
// (keyword_view.js `tipLayout`).

import { render as markup, plain } from "./markup.js";
import { tipLayout, anchoredLayout, stackedLayout } from "./keyword_view.js";

let box = null;
let side = null;
/** The element whose tip is shown, and the content maker of each element with a tip. */
let owner = null;
const tips = new WeakMap();

function ensureBox() {
  if (box?.isConnected) return box;
  box = document.createElement("div");
  box.className = "tooltip richtip";
  box.hidden = true;
  box.setAttribute("role", "tooltip");
  document.body.appendChild(box);
  return box;
}

function ensureSide() {
  if (side?.isConnected) return side;
  side = document.createElement("div");
  side.className = "tip-side";
  side.hidden = true;
  document.body.appendChild(side);
  return side;
}

/** The content of a tip: a markup string, a Node, or an array of them (null entries skipped). */
function content(c) {
  const v = typeof c === "function" ? c() : c;
  const frag = document.createDocumentFragment();
  for (const part of [v].flat(Infinity)) {
    if (part === null || part === undefined || part === false || part === "") continue;
    frag.appendChild(part instanceof Node ? part : markup(String(part)));
  }
  return frag;
}

/** The sizes of the box and of its reminder boxes as shown now, for the layouts of keyword_view.js.
 *  A tip from inside a `[data-tip-clear]` box (a build of the city's list, whose queue shows where
 *  it would go) has the room at that box's left for its window, where it fits there. */
function measure() {
  const edge = owner?.closest("[data-tip-clear]")?.getBoundingClientRect().left;
  for (const below of edge ? [false, true] : []) {
    const m = measureIn(edge, below);
    const w = below ? m.main.w : m.main.w + (m.side ? m.side.w + 6 : 0);
    const h = below ? m.main.h + (m.side ? m.side.h + 6 : 0) : m.main.h;
    if (m.main.w && w + 8 <= edge && h + 8 <= m.vh) return m;
  }
  return measureIn(window.innerWidth);
}

/** `measure` for a window `vw` wide, the reminder boxes below the tooltip or beside it. */
function measureIn(vw, below = stackedLayout(vw)) {
  const b = ensureBox();
  const s = side && !side.hidden ? side : null;
  if (s) {
    s.classList.toggle("stacked", below);
    // Below the tooltip, the boxes take its width.
    s.style.width = below && !b.hidden ? `${b.offsetWidth}px` : "";
  }
  const main = b.hidden ? { w: 0, h: 0 } : { w: b.offsetWidth, h: b.offsetHeight };
  // Beside it in a narrow window, they take what room is left.
  if (s && !below && main.w) {
    const room = vw - main.w - 14;
    if (room >= 180 && room < s.offsetWidth) s.style.width = `${room}px`;
  }
  return { b, s, vw, below, vh: window.innerHeight, main, side: s ? { w: s.offsetWidth, h: s.offsetHeight } : null };
}

function apply({ b, s }, at) {
  b.style.left = `${at.main.left}px`;
  b.style.top = `${at.main.top}px`;
  if (s && at.side) {
    s.style.left = `${at.side.left}px`;
    s.style.top = `${at.side.top}px`;
  }
}

/** Places the box (and its reminder boxes) near (x, y) (a pointer position), inside the window. */
function placeAt(x, y) {
  const m = measure();
  apply(m, tipLayout({ x: Math.min(x, m.vw), y, vw: m.vw, vh: m.vh, main: m.main, side: m.side, below: m.below }));
}

/** Places the box (and its reminder boxes) beside element `el` without covering it
 *  (keyword_view.js `anchoredLayout`). Where there is no room for that, the controller's mode
 *  leaves the tip hidden unless `force` (X shows it: the detail of one choice does not hide the
 *  choices around it); a forced tip, and any tip outside the mode, goes where `tipLayout` puts it
 *  at the element's corner. Returns whether the tip is placed. */
function placeBy(el, force) {
  const b = ensureBox();
  // Measured at the window's corner: a box near the right edge would be measured squeezed.
  b.style.left = "0px";
  b.style.top = "0px";
  if (side) {
    side.style.left = "0px";
    side.style.top = "0px";
  }
  const m = measure();
  const r = el.getBoundingClientRect();
  const at = anchoredLayout({ rect: r, vw: m.vw, vh: m.vh, main: m.main, side: m.side, below: m.below });
  if (!at.fits && !force && document.body.classList.contains("pad-mode")) return false;
  apply(m, at);
  return true;
}

function show(el, x, y, force = false) {
  const make = tips.get(el);
  if (!make) return;
  const b = ensureBox();
  owner = el;
  const frag = content(make);
  // The reminder text leaves the box for the side boxes.
  const reminders = [...frag.querySelectorAll(".tip-reminders")];
  for (const r of reminders) r.remove();
  b.replaceChildren(frag);
  const s = ensureSide();
  s.replaceChildren(...reminders);
  s.hidden = !reminders.length;
  b.hidden = !b.firstChild;
  if (b.hidden && s.hidden) return hide();
  if (x === undefined) {
    if (!placeBy(el, force)) hide();
  } else placeAt(x, y);
}

/** Shows `el`'s tip beside it (a tap on a touch screen, where no pointer hovers). `force` shows it
 *  even where it cannot go without covering `el` (the controller's X). */
export function showTip(el, { force = false } = {}) {
  show(el, undefined, undefined, force);
}

/** Whether `el` has a tip attached. */
export function hasTip(el) {
  return !!el && tips.has(el);
}

/** The element whose tip is showing, or null. */
export function tipOwner() {
  return owner && ((box && !box.hidden) || (side && !side.hidden)) ? owner : null;
}

/** Hides the tip (of `el` only, when given). */
export function hide(el) {
  if (el && el !== owner) return;
  owner = null;
  if (box) box.hidden = true;
  if (side) side.hidden = true;
}

/** Attaches tip `c` (a markup string, a Node, an array of them, or a function making one when the
 *  tip shows) to `el`; returns `el`. The plain text also becomes the element's accessible
 *  description. A falsy `c` attaches nothing. */
export function tip(el, c) {
  if (!c) return el;
  const first = !tips.has(el);
  tips.set(el, c);
  if (typeof c === "string") el.setAttribute("aria-description", plain(c).slice(0, 500));
  if (!first) return el;
  el.addEventListener("mouseenter", (ev) => show(el, ev.clientX, ev.clientY));
  el.addEventListener("mousemove", (ev) => owner === el && placeAt(ev.clientX, ev.clientY));
  el.addEventListener("mouseleave", (ev) => {
    hide(el);
    // Back over an element whose tip holds this one (a keyword chip in a build's button): its tip.
    for (let up = el.parentElement; up; up = up.parentElement) {
      if (tips.has(up)) {
        if (up.contains(ev.relatedTarget)) show(up, ev.clientX, ev.clientY);
        break;
      }
    }
  });
  el.addEventListener("focus", () => show(el));
  el.addEventListener("blur", () => hide(el));
  el.addEventListener("mousedown", () => hide(el));
  return el;
}

// A tip whose element went away (a dialog redrawn under the pointer) does not stay up.
if (typeof document !== "undefined") {
  document.addEventListener("mousemove", () => owner && !owner.isConnected && hide(), { passive: true });
  document.addEventListener("keydown", (ev) => ev.key === "Escape" && hide(), true);
  window.addEventListener?.("blur", () => hide());
}
