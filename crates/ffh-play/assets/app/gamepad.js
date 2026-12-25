// A game controller on a phone (docs/HUMAN.md, "A controller on a phone"): the W3C Gamepad API,
// standard mapping only, on a device whose main pointer is a finger (`pointer: coarse`). Nothing
// here runs on a computer (a fine pointer) or on a phone without a controller: the poll starts when
// the browser reports a pad, and the controller's mode starts at its first input there. A finger
// on the screen or a key on a keyboard ends the mode (the last input wins); the pad's next input
// starts it again.
//
// A controller turns the page to landscape (orient.js, `setControllerLandscape`, whatever the
// Options' Screen choice) from the mode's start until no pad is connected: a finger ending the
// mode leaves it on its side, so a tap is not turned under the finger.
//
// In the mode the map has a cursor (a plot, moved by the left stick or the D-pad by screen
// direction, with the mouse's hover there: outline, tooltip, path and odds), and every other
// layer -- the battle screens, the dialogs, the title screen, the folded menu, the interface
// around the map (Y) -- has a focus moved between its buttons by direction. The buttons go through
// the client's own paths: the map's click and right-click handlers, the page's key handler (synthetic
// Escape, Tab, Space, C), and clicks on the interface's buttons. pad.js holds the pure parts.
//
// The focused button's tooltip shows beside it; one with no room beside it waits for X, which
// shows or hides it (tips.js), so the detail of one choice does not cover the choices.
//
// A legend at the bottom of the screen says what A, B, X and Y do now (in a dialog, at the
// dialog's bottom-left corner: the body's class `pad-over`). While the cursor is on the
// map the selection's card folds to its name (its orders are reached with Y), and on a phone on its
// side the map's tooltip docks in the card's column (`tipDock`, read by map.js as `padDock`).
//
// What the player is doing (pad.js `activity`: surveying the map, commanding units, picking a
// plot) is the body's classes `pad-command` and `pad-target`: on a phone on its side the parts of
// the screen that say nothing about moving a unit leave while units are selected (iso.css).

import { readPad, anyInput, standard, Edges, BTN, cursorStep, focusStep, shownIn, activity, prompts } from "./pad.js";
import { S, on } from "./state.js";
import * as units from "./units.js";
import { coarse } from "./dom.js";
import { hasTip, tipOwner, showTip, hide as hideTip } from "./tips.js";
import { updateInsets } from "./isoui.js";
import { titleShown } from "./title.js";
import { setControllerLandscape } from "./orient.js";

const P = {
  view: null,
  /** The mode is on (the body's `pad-mode` class, MapView's `pad`). */
  active: false,
  raf: 0,
  edges: new Edges(),
  /** The map cursor's plot, {x, y}. */
  cursor: null,
  /** The interface around the map has the focus (Y; B gives it back to the map). */
  hud: false,
  /** The layer the controller acts on now: {kind, root} (`scopeNow`). */
  scope: null,
  /** The focused element in a layer, and where it was (a re-render replaces it: the nearest
   *  element to that place takes the focus). */
  focus: null,
  focusRect: null,
  /** performance.now() of the pad's last input, and of the last frame. */
  lastInput: -1e9,
  lastFrame: 0,
  /** The camera the cursor was placed under (MapView replaces `cam` on every change). */
  cam: null,
  /** The right stick panned in the last frame. */
  panning: false,
  cursorEl: null,
  /** The element a layer entered next takes the focus on (the menu's first button, `openMenu`). */
  want: null,
  /** A dialog's focus was put on a fallback (no content choice was there yet) and the player has
   *  not moved it: a content choice drawn later takes it (`runLayer`). */
  auto: false,
  /** The button legend (`div.pad-legend`), and what it shows now (a key string: it is rebuilt only
   *  when that changes). */
  legendEl: null,
  legendKey: "",
  /** What the player is doing (pad.js `activity`), shown by the body's classes. */
  act: null,
};

/** The focusable elements of a layer (a list's row that a click opens counts: the cities', the
 *  seas'). */
const FOCUSABLE = "button:not([disabled]), a[href], input:not([disabled]):not([type=hidden]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1']), tr.clickable";
/** What a layer around the map leaves out: the layers above it, and the map itself. */
const NOT_HUD = "#modals, #title-screen, #battle, #toasts, canvas";
/** A layer's content choices, where its focus starts before its own focus or its dismissals: the
 *  first researchable tech of the tech tree, the first build of the build prompt (not of the city
 *  screen: a city opened to be looked at must not change its production on the first A), a list's
 *  first row. `[data-pad-first]` marks the start on other screens. */
const CHOICE = "[data-pad-first], button.tech.can-now, .build-prompt button.build, tr.clickable";
/** A phone on its side (iso.css): the card is a column at the right, above End turn. */
const SIDEWAYS = "(max-height: 520px) and (min-width: 761px)";

/** Whether the controller's mode is on. */
export function padActive() {
  return P.active;
}

/** Starts listening for controllers (main.js boot). `view`: the MapView. */
export function initGamepad(view) {
  P.view = view;
  if (typeof navigator === "undefined" || !navigator.getGamepads) return;
  window.addEventListener("gamepadconnected", () => poll());
  // A finger, a mouse or a key (a real one: not the synthetic keys sent below) ends the mode. A
  // key that comes with the pad's own input (a browser passing a pad's D-pad on as arrows) does
  // not.
  const leave = (ev) => P.active && ev.isTrusted && performance.now() - P.lastInput > 400 && stop();
  window.addEventListener("pointerdown", leave, { capture: true });
  window.addEventListener("keydown", leave, { capture: true });
  // The selection changed: the cursor goes to the new selection's plot, or stays where it is; the
  // hover runs again either way, since its tooltip and path depend on what is selected.
  on("selection", () => {
    if (!P.active || P.scope?.kind !== "map") return;
    const at = S.sel ? { x: S.sel.x, y: S.sel.y } : P.cursor;
    if (at) setCursor(at, { reveal: false, force: true });
  });
  // A pad already known to the page (its button was pressed before this script ran).
  poll();
}

function pads() {
  try {
    return [...(navigator.getGamepads() ?? [])].filter(standard);
  } catch {
    return [];
  }
}

/** Runs the poll while a standard pad is connected and the device's main pointer is a finger. */
function poll() {
  if (P.raf || !coarse() || !pads().length) return;
  P.lastFrame = performance.now();
  P.raf = requestAnimationFrame(frame);
}

function frame(now) {
  P.raf = 0;
  const list = pads();
  if (!list.length) {
    if (P.active) stop();
    setControllerLandscape(false);
    return;
  }
  const dt = Math.min(0.1, Math.max(0, (now - P.lastFrame) / 1000));
  P.lastFrame = now;
  // The pad with input this frame (two pads: either drives).
  const states = list.map(readPad);
  const s = states.find(anyInput) ?? states[0];
  if (anyInput(s)) P.lastInput = now;
  if (!P.active) {
    // The first input starts the mode and does nothing else.
    if (anyInput(s) && coarse()) start();
    P.edges.step(s, now);
  } else {
    const e = P.edges.step(s, now);
    try {
      run(s, e, dt);
      updateLegend();
    } catch (err) {
      console.warn("gamepad:", err);
    }
  }
  P.raf = requestAnimationFrame(frame);
}

function start() {
  P.active = true;
  P.view.pad = true;
  P.scope = null;
  P.view.padDock = tipDock;
  document.body.classList.add("pad-mode");
  setControllerLandscape(true);
}

function stop() {
  P.active = false;
  P.view.pad = false;
  P.hud = false;
  P.view.padDock = null;
  document.body.classList.remove("pad-mode", "pad-map", "pad-command", "pad-target", "pad-over");
  P.act = null;
  updateInsets();
  setFocus(null);
  if (P.scope?.kind === "map") P.view.clearHover();
  P.scope = null;
  showCursor(false);
  updateLegend();
}

/** Where the map's tooltip docks while the controller drives the map, or null (it floats by the
 *  cursor): on a phone on its side, in the right-hand column under the folded card and above End
 *  turn. In `P.view.wrap`'s coordinates (CSS px from its top-left): `left` and `width` the column,
 *  `top` under the top bar, `under` under the card, `bottom` above End turn. `reminders`: the
 *  tooltip's keyword reminder boxes show while the player looks around the map, not while units
 *  are moved or a plot is picked. */
function tipDock() {
  if (!P.active || P.scope?.kind !== "map") return null;
  if (!document.documentElement.classList.contains("iso") || !matchMedia(SIDEWAYS).matches) return null;
  const w = P.view.wrap.getBoundingClientRect();
  // getClientRects: a fixed element has no offsetParent even when shown.
  const shown = (el) => (el && el.getClientRects().length ? el.getBoundingClientRect() : null);
  const side = shown(document.getElementById("side"));
  const bar = shown(document.getElementById("top"));
  const end = shown(document.getElementById("end-turn"));
  const top = (bar ? bar.bottom - w.top : 0) + 4;
  return {
    left: side ? side.left - w.left : w.width - 4 - 340,
    width: side ? side.width : 340,
    top,
    under: side ? side.bottom - w.top + 6 : top,
    bottom: end ? end.top - w.top - 6 : w.height - 4,
    reminders: P.act === "survey",
  };
}

// ---------------------------------------------------------------------------------------------
// Layers

/** The layer the controller acts on: the battle screens, the top dialog, the title screen, the
 *  folded menu, the interface (after Y), else the map. */
function scopeNow() {
  const battle = document.getElementById("battle");
  if (battle) return { kind: "battle", root: battle };
  const tops = document.querySelectorAll("#modals > .backdrop:not(.under) > .modal");
  if (tops.length) return { kind: "modal", root: tops[tops.length - 1] };
  if (titleShown()) return { kind: "title", root: document.getElementById("title-screen") };
  if (document.body.classList.contains("menu-open")) return { kind: "menu", root: document.getElementById("menu") };
  if (P.hud) return { kind: "hud", root: document.body };
  return { kind: "map", root: null };
}

function run(s, e, dt) {
  const sc = scopeNow();
  if (sc.kind !== P.scope?.kind || sc.root !== P.scope?.root) enterScope(sc);
  else setActivity(sc.kind);
  if (sc.kind === "map") return runMap(s, e, dt);
  runLayer(sc, s, e, dt);
}

/** What the player is doing in a layer of kind `kind` (pad.js `activity`) to the body's classes:
 *  `pad-command` while units are commanded or a plot is picked, `pad-target` in the pick. A change
 *  moves the panels, so the map's clear part, the cursor's ring and the docked tooltip are placed
 *  again, now and once more on the next frame (the top bar's height reaches the panels under it
 *  through isoui.js's ResizeObserver, after this frame's layout). */
function setActivity(kind) {
  const act = activity({ kind, sel: !!S.sel, pick: !!units.currentMode(), last: P.act });
  if (act === P.act) return;
  P.act = act;
  const cl = document.body.classList;
  cl.toggle("pad-command", act === "command" || act === "target");
  cl.toggle("pad-target", act === "target");
  relayout();
  requestAnimationFrame(() => P.active && relayout());
}

function relayout() {
  updateInsets();
  placeCursor();
  if (P.scope?.kind === "map") P.view.placeTip();
}

function enterScope(sc) {
  const was = P.scope;
  P.scope = sc;
  // The screen shows what the player is doing before a layer looks for its first button (the
  // menu's buttons are in the top bar, which commanding units hides).
  setActivity(sc.kind);
  // The card folds while the cursor is on the map (its orders need Y), and unfolds before a layer
  // looks for its first button.
  const map = sc.kind === "map";
  document.body.classList.toggle("pad-map", map);
  // In a dialog the legend sits at its bottom-left corner, above it (style.css).
  document.body.classList.toggle("pad-over", sc.kind === "modal");
  if (map) {
    const side = document.getElementById("side");
    if (side) side.scrollTop = 0;
  }
  if (was?.kind === "map") {
    P.view.clearHover();
    showCursor(false);
  }
  if (map) {
    setFocus(null);
    if (document.activeElement instanceof HTMLElement && document.activeElement !== document.body) document.activeElement.blur();
    const sel = S.sel ? { x: S.sel.x, y: S.sel.y } : null;
    const at = P.cursor ?? sel;
    // A cursor left out of view (the map was panned by a finger meanwhile) comes to its centre.
    setCursor(at && cursorInView(at) ? at : P.view.center(), { reveal: false });
    P.auto = false;
    return;
  }
  // A layer: the button asked for; on the interface, the card's first order; a content choice;
  // what the layer focused itself; its primary button; else its first button. Not a dismissal
  // (a close cross) while there is anything else: B already dismisses.
  const els = focusables(sc);
  const act = document.activeElement;
  const want = P.want;
  P.want = null;
  const dismissal = (el) => el.matches(".close");
  const hud = sc.kind === "hud";
  const first =
    (want && els.includes(want) && want) ||
    (hud && els.find((el) => el.matches("#unit-panel button.action"))) ||
    (hud && els.find((el) => el.closest("#unit-panel") && !dismissal(el))) ||
    (hud && els.find((el) => el.id === "end-turn")) ||
    els.find((el) => el.matches(CHOICE)) ||
    (act && els.includes(act) && !dismissal(act) && act) ||
    els.find((el) => el.matches(".primary")) ||
    els.find((el) => !dismissal(el)) ||
    els[0] ||
    null;
  setFocus(first);
  // A dialog drawn in two steps (the tech tree waits for its query) has no content choice yet.
  P.auto = sc.kind === "modal" && !(want && first === want) && !first?.matches(CHOICE);
}

// ---------------------------------------------------------------------------------------------
// The map

function runMap(s, e, dt) {
  const v = P.view;
  if (!v.map) return;
  if (!P.cursor) setCursor(v.center(), { reveal: false });
  if (e.dir && P.cursor) {
    // By the plots' places for a step, not where they are drawn: a hill stands higher on the
    // HD-2D map's screen and its columns lean with the perspective, which would turn a step off
    // its row or column.
    const next = cursorStep(P.cursor, e.dir, v.map, (x, y) => v.stepOf(x, y));
    if (next) setCursor(next);
  }
  if (s.pan) {
    const speed = v.scrollSpeed() * 1.25;
    v.moveView(s.pan.x * speed * dt, s.pan.y * speed * dt);
    P.panning = true;
  } else if (P.panning) {
    // The view panned away from the cursor: the cursor comes to the view's centre.
    P.panning = false;
    if (!P.cursor || !cursorInView(P.cursor)) {
      const c = v.center();
      if (c) setCursor(c, { reveal: false });
    }
  }
  for (const b of e.down) {
    switch (b) {
      case BTN.a:
        if (P.cursor) act(P.cursor.x, P.cursor.y);
        break;
      case BTN.b:
        key("Escape");
        break;
      case BTN.x:
        key(" ", { code: "Space" });
        break;
      case BTN.y:
        P.hud = true;
        break;
      case BTN.lb:
        key("Tab", { code: "Tab", shiftKey: true });
        break;
      case BTN.rb:
        key("Tab", { code: "Tab" });
        break;
      case BTN.lt:
      case BTN.rt: {
        const at = P.cursor && v.screenOf(P.cursor.x, P.cursor.y);
        v.zoom(b === BTN.rt ? 1 : -1, at?.x ?? v.vw / 2, at?.y ?? v.vh / 2);
        break;
      }
      case BTN.start:
        endTurn();
        break;
      case BTN.back:
        openMenu();
        break;
      case BTN.ls:
      case BTN.rs: {
        // On a plot with a battle's marker: the battle (a mouse clicks the marker itself).
        const battle = battleHere();
        if (battle) {
          v.h.battleClick(battle);
          break;
        }
        if (S.sel) setCursor({ x: S.sel.x, y: S.sel.y });
        key("c", { code: "KeyC" });
        break;
      }
    }
  }
  // The camera moved (a glide, a zoom, the stick): the cursor and the tooltip follow the plot.
  if (v.cam !== P.cam) {
    P.cam = v.cam;
    placeCursor();
  }
}

/** The battle whose marker is on the cursor's plot (a stick's click opens it), or null: none
 *  there, or a plot pick is on. */
function battleHere() {
  if (!P.cursor || !P.view.h.battleClick || units.currentMode()) return null;
  return P.view.battleOnPlot(P.cursor.x, P.cursor.y);
}

/** A at plot (x, y): in a plot pick, picks it; where it is the selection's move (the map's
 *  `goes` handler, units.js `goes`: units selected that can move, on our turn, on any plot but
 *  their own), the right-click's move (or attack: its preview was the cursor's hover), onto units
 *  or a city of ours as onto any other plot unless the preview found no path to them (B deselects
 *  first to select what is there); else the click (select the units there; on the selection's
 *  plot its next group and, after the last, our city there: units.js `click`; open our city; show
 *  the plot). Keep in step with pad.js `prompts`. */
function act(x, y) {
  const h = P.view.h;
  const ev = { pointerType: "pad" };
  if (units.currentMode()) return h.click?.(x, y, ev);
  // A sea's buoy on the HD-2D map's Sea layer, with nothing selected: the sea's panel.
  const sea = S.sel ? null : P.view.seaAtPlot?.(x, y);
  if (sea !== null && sea !== undefined && h.seaClick) return h.seaClick(sea);
  if (h.goes?.(x, y)) return h.rightClick?.(x, y, ev);
  h.click?.(x, y, ev);
}

/** The cursor to plot `p`: `reveal` brings it into view, `force` runs the hover again even on the
 *  plot it is on (the selection changed what the hover shows). */
/** Whether plot `p` shows in the part of the view the panels leave clear. */
function cursorInView(p) {
  const at = P.view.screenOf(p.x, p.y);
  const r = P.view.clearRect();
  return !!at && at.x >= r.x0 && at.y >= r.y0 && at.x <= r.x1 && at.y <= r.y1;
}

function setCursor(p, { reveal = true, force = false } = {}) {
  if (!p) return;
  P.cursor = { x: p.x, y: p.y };
  if (reveal) P.view.reveal(p.x, p.y);
  P.view.hoverPlot(p.x, p.y, { force });
  placeCursor();
}

/** The cursor's ring over the plot (the map's own hover outline is drawn by its renderer). */
function placeCursor() {
  const v = P.view;
  const s = P.cursor && P.scope?.kind === "map" ? v.screenOf(P.cursor.x, P.cursor.y) : null;
  if (!s) return showCursor(false);
  if (!P.cursorEl) {
    P.cursorEl = document.createElement("div");
    P.cursorEl.className = "pad-cursor";
    P.cursorEl.setAttribute("aria-hidden", "true");
    v.wrap.appendChild(P.cursorEl);
  }
  const c = v.canvas.getBoundingClientRect();
  const r = v.wrap.getBoundingClientRect();
  const size = Math.round(Math.max(28, Math.min(120, (s.ts ?? 48) * 0.8)));
  const el = P.cursorEl;
  el.style.width = el.style.height = `${size}px`;
  el.style.transform = `translate(${Math.round(s.x + c.left - r.left - size / 2)}px, ${Math.round(s.y + c.top - r.top - size / 2)}px)`;
  showCursor(true);
  // The tooltip stays by the plot.
  if (!v.tip.hidden) v.hoverPlot(P.cursor.x, P.cursor.y);
}

function showCursor(on) {
  if (P.cursorEl) P.cursorEl.hidden = !on;
}

// ---------------------------------------------------------------------------------------------
// Layers: the focus between buttons

function runLayer(sc, s, e, dt) {
  // The focused element went (a re-render, a closed section): the one nearest its place.
  if (!P.focus || !P.focus.isConnected || !focusables(sc).includes(P.focus)) {
    const els = focusables(sc);
    setFocus(P.focusRect ? nearest(els, P.focusRect) : (els.find((el) => el.matches(".primary")) ?? els[0] ?? null));
  }
  // The dialog's choices arrived after it opened: the first takes the focus, unless the player
  // has moved it since.
  if (e.dir || e.down.length) P.auto = false;
  if (P.auto) {
    const choice = sc.root.querySelector(CHOICE) && focusables(sc).find((el) => el.matches(CHOICE));
    if (choice) {
      P.auto = false;
      setFocus(choice);
    }
  }
  if (e.dir) moveFocus(sc, e.dir);
  if (s.pan) scrollBy(sc, s.pan, dt);
  for (const b of e.down) {
    switch (b) {
      case BTN.a:
        press(sc);
        break;
      case BTN.b:
        if (sc.kind === "hud") P.hud = false;
        else if (document.activeElement instanceof HTMLInputElement || document.activeElement instanceof HTMLTextAreaElement) document.activeElement.blur();
        else key("Escape");
        break;
      case BTN.back:
        if (sc.kind === "menu") key("Escape");
        else if (sc.kind === "hud") openMenu();
        break;
      case BTN.x:
        toggleTip(P.focus);
        break;
      case BTN.start:
        if (sc.kind === "hud") endTurn();
        break;
    }
  }
}

/** X on a focused element with a tooltip: hides it while it shows, else shows it even where it
 *  covers the element (a tooltip that would cover it waits for X: tips.js `placeBy`). */
function toggleTip(el) {
  if (!el || !hasTip(el)) return;
  if (tipOwner() === el) hideTip(el);
  else showTip(el, { force: true });
}

/** What X does to the focused element's tooltip, for the legend: "show", "hide", or null (none). */
function details() {
  if (!P.focus || !hasTip(P.focus)) return null;
  return tipOwner() === P.focus ? "hide" : "show";
}

/** The layer's focusable elements that can be seen, or scrolled to. */
function focusables(sc) {
  const all = [...sc.root.querySelectorAll(FOCUSABLE)];
  const off = (r) => r.right <= 0 || r.bottom <= 0 || r.left >= innerWidth || r.top >= innerHeight;
  return all.filter((el) => {
    if (sc.kind === "hud" && el.closest(NOT_HUD)) return false;
    if (el.closest("[hidden], [inert]")) return false;
    if (el.checkVisibility && !el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return false;
    const r = el.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) return false;
    // The interface around the map: what is on screen, and what a list on screen scrolls to (the
    // card's orders below its fold).
    if (sc.kind === "hud" && off(r) && !scrollers(el, null).some((n) => !off(n.getBoundingClientRect()))) return false;
    return true;
  });
}

function nearest(els, at) {
  const cx = (at.left + at.right) / 2;
  const cy = (at.top + at.bottom) / 2;
  let best = null;
  let bd = Infinity;
  for (const el of els) {
    const r = el.getBoundingClientRect();
    const d = Math.hypot((r.left + r.right) / 2 - cx, (r.top + r.bottom) / 2 - cy);
    if (d < bd) {
      bd = d;
      best = el;
    }
  }
  return best;
}

function setFocus(el) {
  if (P.focus && P.focus !== el) {
    P.focus.classList.remove("pad-focus");
    // Its tooltip goes with the focus (its blur hides it too, but a text field taking the focus
    // here is not focused, so nothing blurs).
    hideTip(P.focus);
  }
  P.focus = el;
  if (!el) return;
  el.classList.add("pad-focus");
  // Scrolled only when part of it is hidden in a list, and then to the list's middle, so the
  // buttons around it show too. Before the focus: the focus places its tooltip by where it is.
  const r = rectOf(el);
  if (!scrollers(el, null).every((n) => within(r, clipOf(n, el)))) el.scrollIntoView?.({ block: "center", inline: "center" });
  // (A text field takes the focus only on A: on a phone the focus brings the keyboard up.)
  const text = (el instanceof HTMLInputElement && !["button", "submit", "checkbox", "radio", "range", "color", "file"].includes(el.type)) || el instanceof HTMLTextAreaElement;
  if (!text) el.focus({ preventScroll: true });
  P.focusRect = rectOf(el);
}

function rectOf(el) {
  const r = el.getBoundingClientRect();
  return { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
}

function within(r, c) {
  return r.left >= c.left - 0.5 && r.top >= c.top - 0.5 && r.right <= c.right + 0.5 && r.bottom <= c.bottom + 0.5;
}

/** A scroll container's visible box (inside its borders: the panels' frames are wide), without the
 *  strip at its top that a sticky head keeps from its descendant `el`, when given. */
function clipOf(n, el = null) {
  const r = n.getBoundingClientRect();
  const left = r.left + n.clientLeft;
  const top = r.top + n.clientTop;
  return { left, top: top + (el ? headRoom(el) : 0), right: left + n.clientWidth, bottom: top + n.clientHeight };
}

/** The height a sticky head over `el`'s list covers (its `scroll-margin-top`: advisors.css
 *  `.queue-head`), 0 without one or in the head itself. */
function headRoom(el) {
  return parseFloat(getComputedStyle(el).scrollMarginTop) || 0;
}

/** A direction moves the focus inside the list the focused element is in first: the nearest
 *  button that way in that list, else the list scrolls on if it can, else the same one level out
 *  (an outer list, then the whole layer). So a button fixed outside a list (End turn, a dialog's
 *  own buttons) is reached only past the list's end. A candidate in another list counts only where
 *  that list shows it; in the whole interface, only on screen. */
function moveFocus(sc, dir) {
  const els = focusables(sc).filter((el) => el !== P.focus);
  if (!P.focus) return setFocus(els[0] ?? null);
  const root = sc.root === document.body ? null : sc.root;
  const levels = [...scrollers(P.focus, root), root];
  const from = rectOf(P.focus);
  const screen = { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
  const chains = new Map(els.map((el) => [el, scrollers(el, root)]));
  for (const box of levels) {
    const last = box === root;
    const cands = [];
    const rects = [];
    for (const el of els) {
      if (box && !box.contains(el)) continue;
      const r = rectOf(el);
      // Shown by every list between it and this level (this level's own clip is scrolled away).
      const chain = chains.get(el);
      const k = box ? chain.indexOf(box) : chain.length;
      if (!chain.slice(0, k < 0 ? chain.length : k).every((n) => shownIn(r, clipOf(n)))) continue;
      if (last && sc.kind === "hud" && !shownIn(r, screen)) continue;
      cands.push(el);
      rects.push(r);
    }
    // Below a list's sticky head: what the head covers comes before the head's own buttons.
    let i = -1;
    if (box && headRoom(P.focus)) i = focusStep(from, dir, rects.map((r, k) => (headRoom(cands[k]) ? r : from)));
    if (i < 0) i = focusStep(from, dir, rects);
    if (i >= 0) return setFocus(cands[i]);
    // Nothing that way in this list: it scrolls on, if it can (the focused element's tooltip,
    // placed by where it was, goes).
    if (box && scrollOn(box, dir)) return hideTip(P.focus);
  }
}

/** Scrolls `box` 60% of its size in direction `dir` along the axes it can still scroll that way;
 *  false when it cannot. */
function scrollOn(box, dir) {
  const st = getComputedStyle(box);
  const room = (over, pos, max, d) => d !== 0 && /(auto|scroll)/.test(over) && (d > 0 ? pos < max - 1 : pos > 0);
  const x = room(st.overflowX, box.scrollLeft, box.scrollWidth - box.clientWidth, dir.x);
  const y = room(st.overflowY, box.scrollTop, box.scrollHeight - box.clientHeight, dir.y);
  if (!x && !y) return false;
  box.scrollBy({ left: x ? dir.x * box.clientWidth * 0.6 : 0, top: y ? dir.y * box.clientHeight * 0.6 : 0 });
  return true;
}

/** Whether `n` scrolls: its overflow is auto or scroll on an axis its content overflows. */
function scrolls(n) {
  const st = getComputedStyle(n);
  return (/(auto|scroll)/.test(st.overflowY) && n.scrollHeight > n.clientHeight + 1) || (/(auto|scroll)/.test(st.overflowX) && n.scrollWidth > n.clientWidth + 1);
}

/** The scroll containers holding `el`, innermost first, inside `root` (null: the page). */
function scrollers(el, root) {
  const out = [];
  for (let n = el?.parentElement; n && n !== root && n !== document.body && n !== document.documentElement; n = n.parentElement) {
    if (scrolls(n)) out.push(n);
  }
  return out;
}

function scrollBy(sc, pan, dt) {
  const root = sc.root !== document.body ? sc.root : null;
  const box = scrollers(P.focus, root)[0] ?? root;
  if (!box) return;
  const speed = 900;
  box.scrollBy(pan.x * speed * dt, pan.y * speed * dt);
  // The focused element's tooltip was placed by where it was.
  if (P.focus) hideTip(P.focus);
}

// ---------------------------------------------------------------------------------------------
// The button legend

/** Shows what the buttons do now (pad.js `prompts`), rebuilt only when that changes. */
function updateLegend() {
  const kind = P.active ? P.scope?.kind : null;
  let list = [];
  if (kind) {
    const map = kind === "map";
    const pick = map && !!units.currentMode();
    const sel = !!S.sel;
    // On the selection's own plot: what A does there next (truthy: "city", "next" or "same").
    const here = map && sel && !!P.cursor && S.sel.x === P.cursor.x && S.sel.y === P.cursor.y && (P.view.h.hereStep?.(P.cursor.x, P.cursor.y) ?? "same");
    const go = map && !!P.cursor && !!P.view.h.goes?.(P.cursor.x, P.cursor.y);
    list = prompts({ kind, pick, sel, here, go, battle: map && !!battleHere(), details: map ? null : details() });
  }
  const inset = P.view?.insets?.bottom ?? 0;
  const k = list.length ? `${inset}|${list.map((p) => p.join(":")).join("|")}` : "";
  if (k === P.legendKey && P.legendEl) return;
  P.legendKey = k;
  if (!P.legendEl) {
    if (!list.length) return;
    P.legendEl = document.createElement("div");
    P.legendEl.className = "pad-legend";
    P.legendEl.setAttribute("aria-hidden", "true");
    document.body.appendChild(P.legendEl);
  }
  const el = P.legendEl;
  el.hidden = !list.length;
  // While units are commanded the map's clear part ends at the legend (isoui.js `updateInsets`).
  if (document.body.classList.contains("pad-command")) queueMicrotask(updateInsets);
  if (!list.length) return;
  el.style.setProperty("--pad-inset-bottom", `${inset}px`);
  el.replaceChildren(
    ...list.map(([keys, label]) => {
      const p = document.createElement("span");
      p.className = "pad-prompt";
      for (const key of keys.split(" ")) {
        const kbd = document.createElement("kbd");
        kbd.className = `pad-key pad-key-${key.toLowerCase()}`;
        kbd.textContent = key;
        p.appendChild(kbd);
      }
      const t = document.createElement("span");
      t.textContent = label;
      p.appendChild(t);
      return p;
    }),
  );
}

function press(sc) {
  const el = P.focus;
  if (!el) return;
  if (el instanceof HTMLSelectElement) {
    try {
      el.focus();
      el.showPicker?.();
    } catch {
      /* no picker from script here: the focus at least */
    }
    return;
  }
  if ((el instanceof HTMLInputElement && !["button", "submit", "checkbox", "radio", "range", "color", "file"].includes(el.type)) || el instanceof HTMLTextAreaElement) {
    el.focus();
    return;
  }
  // An order or a unit on the selection's card goes back to the map (its next unit, its plot pick);
  // a portrait opens that unit's card in a dialog (the dialog takes the focus), and closing it
  // comes back to the selection's card.
  const card = sc.kind === "hud" && !!el.closest("#unit-panel");
  const portrait = card && el.matches(".unit-chip.portrait, .iso-portrait");
  el.click();
  if (card && !(portrait && document.querySelector("#modals .backdrop"))) P.hud = false;
}

// ---------------------------------------------------------------------------------------------
// The page's own controls

/** A key press for the page's key handler (main.js `onKey`, and the battle screens' while they
 *  are open). */
function key(k, { code = k, shiftKey = false } = {}) {
  document.dispatchEvent(new KeyboardEvent("keydown", { key: k, code, shiftKey, bubbles: true, cancelable: true }));
}

function endTurn() {
  const b = document.getElementById("end-turn");
  if (b && !b.disabled) b.click();
}

/** The menu: the folded menu's ☰ (a phone), else the interface's focus on the menu's buttons. The
 *  ☰ is told by its own computed display, not by its box: while units are commanded the top bar
 *  holding it is hidden (iso.css), and opening the menu shows the bar again. */
function openMenu() {
  const b = document.getElementById("btn-menu");
  if (b && getComputedStyle(b).display !== "none") {
    P.hud = false;
    b.click();
    return;
  }
  const first = document.querySelector("#menu button:not([disabled]):not([hidden])");
  if (P.hud && P.scope?.kind === "hud") return first && setFocus(first);
  P.hud = true;
  P.want = first;
}
