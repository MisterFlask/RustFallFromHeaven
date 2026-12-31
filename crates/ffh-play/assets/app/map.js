// The map (design §5.1 "Map"): a canvas, square tiles, north up, the map's wrap honoured.
//
// The HD-2D map (`r3d/hd2d/`, docs/HD2D.md), the default, and the isometric one (`iso.js`,
// docs/ISO.md), its fallback, draw it when they are on (`useR3d`, `useIso`); else the flat renderer
// below (the P5 one: flat colours, glyphs and labels, no sprites), for debugging (`?renderer=flat`
// or Options) and while another starts.
//
// Flat: the terrain (everything the `map` arrays hold: terrain, hills, peaks, features, rivers,
// roads, improvements, bonuses, borders, fog) is drawn into offscreen chunks of CHUNK x CHUNK
// plots per zoom level, redrawn only where the map changed; cities, units, the selection, the
// path preview and the interface-mode targets are drawn over them each frame. A minimap shows
// the whole map and the viewport.

import { S, tname, dname, info, me, isBarbarian, ORDER_KINDS, observing } from "./state.js";
import * as T from "./tiles.js";
import { stackHead, stackReady } from "./stacks.js";
import { drawnImprovement, manaSchool, manaColour, manaInk, MANA_SPHERES } from "./mana-art.js";
import { IsoMap, ISO_DEFAULT_ZOOM, drawRitualMark, RITUAL_CORE, RITUAL_RING } from "./iso.js";
import { starHit, plateHitAt, plateTip } from "./plates.js";
import { drawTradeFlat } from "./trade.js";
import { remindersNode } from "./keywords.js";
import { tipLayout, stackedLayout } from "./keyword_view.js";
import { seaPlot, stackWear, drawDark, drawEdges, drawWearPip, seasById, seaPlotNamed, drawSeaTint, drawSeaBorders, seaLabelSizes, drawSeaLabel, seaHitAt, drawHarbourMark, seaTipLines } from "./sea.js";
import { drawLanesFlat, outpostTag } from "./lanes.js";
import { drawMarksFlat } from "./marks.js";
import { plateTag } from "./raids.js";

const ZOOMS = [12, 16, 24, 32, 48, 64];
/** The smallest tile (CSS px) the battle markers are drawn and clicked at (`battleMarkerAt`). */
const BATTLE_MARKER_MIN_TS = 32;
/** A turn of the view (`turnBy`): how far its pictures swing, and for how long: the old one off (it
 *  slows as it goes: the new one may take a while), the new one in. */
const SWING_DEG = 13;
const SWING_OUT_MS = 520;
const SWING_IN_MS = 320;
/** Keyboard scrolling (W A S D, `scrollHold`): the speed is SCROLL_VIEWS of the view's short side a
 *  second, within [SCROLL_MIN, SCROLL_MAX] CSS px; the velocity eases with this time constant (s)
 *  and the view is at rest below SCROLL_REST px a second. A press scrolls as a hold of at least
 *  SCROLL_TAP_S would, and a frame moves the view by the time since the last one up to
 *  SCROLL_FRAME_MAX_S (a page whose frames come slowly scrolls at the same speed, down to 4 frames
 *  a second; after a longer stall, such as a hidden tab, it does not jump). */
const SCROLL_VIEWS = 0.8;
const SCROLL_MIN = 480;
const SCROLL_MAX = 1000;
const SCROLL_EASE_S = 0.07;
const SCROLL_REST = 8;
const SCROLL_TAP_S = 0.05;
const SCROLL_FRAME_MAX_S = 0.25;
/** How long after the game's map came the flat renderer draws only its backdrop while the page's
 *  HD-2D map starts (`holdBackdrop`): then the flat map, so the player can act (ms). */
const BACKDROP_MS = 10000;
/** The city screen's panels over the map (iso.css, `.city-overlay`): the CSS px they take at each
 *  side, above and below; the city is framed in what is left (`frameCity`). */
const CITY_FRAME = { side: 384, top: 250, bottom: 84 };
/** The terrain cache's budget in device pixels (least recently used chunks go first). */
const PIXEL_BUDGET = 32e6;
/** Activities drawn as asleep (a grey pip): fortified (C++ sleeps them), sleeping, healing,
 *  on sentry. */
const ASLEEP = ["ACTIVITY_SLEEP", "ACTIVITY_HEAL", "ACTIVITY_SENTRY"];
const FONT = "system-ui, 'DejaVu Sans', 'Segoe UI', sans-serif";

function withAlpha(hex, a) {
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
  if (!m) return hex;
  return `rgba(${parseInt(m[1], 16)},${parseInt(m[2], 16)},${parseInt(m[3], 16)},${a})`;
}

function darken(hex, f) {
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
  if (!m) return hex;
  const c = [1, 2, 3].map((i) => Math.round(parseInt(m[i], 16) * f));
  return `rgb(${c[0]},${c[1]},${c[2]})`;
}

/** The plot type indices (PlotType), from the data. */
let PLOT = null;
function plotTypes() {
  if (!PLOT) {
    const t = S.data?.tables?.PlotType ?? [];
    const at = (n, d) => {
      const i = t.findIndex((e) => e.type === n);
      return i < 0 ? d : i;
    };
    PLOT = { peak: at("PLOT_PEAK", 0), hills: at("PLOT_HILLS", 1), land: at("PLOT_LAND", 2), ocean: at("PLOT_OCEAN", 3) };
  }
  return PLOT;
}

export function ownerColor(p) {
  return T.playerColor(p, isBarbarian(p));
}

export class MapView {
  /** `wrap`: the element holding `canvas.map`, `canvas.minimap` and `.tooltip`; `handlers`:
   *  `click(x, y, ev)`, `rightClick(x, y, ev)`, `hereStep(x, y)`, `goes(x, y)`, `hover(x, y, ev)` (x null when off the map),
   *  `dblclick(x, y, ev)`, `heading(dir)` (the view turned), `battleClick(battle)`, `seaClick(sea)`. */
  constructor(wrap, handlers) {
    this.wrap = wrap;
    this.canvas = wrap.querySelector("canvas.map");
    this.mini = wrap.querySelector("canvas.minimap");
    this.tip = wrap.querySelector(".tooltip");
    this.tipSide = document.createElement("div");
    this.tipSide.className = "tip-side map-tip-side";
    this.tipSide.hidden = true;
    wrap.appendChild(this.tipSide);
    // (Set for the retired 2D art map, which read parts of its frame back; the isometric map has
    // been drawn and measured on it since.)
    this.ctx = this.canvas.getContext("2d", { willReadFrequently: true });
    this.h = handlers;
    this.cam = { cx: 0, cy: 0, ts: 32 };
    this.opening = null; // the first settler, also while the HD-2D renderer is starting
    this.vw = 1;
    this.vh = 1;
    this.dpr = 1;
    this.map = null;
    this.chunks = new Map();
    this.pixels = 0;
    this.clock = 0;
    this.miniImage = null;
    /** Overlays: `path` (path query reply), `targets` ([[x, y]] or "any"), `hover` ({x, y}),
     *  `sel` ({x, y}), `units` (selected unit ids), `waypoints` ([[x, y]] held while Shift is
     *  down), `reach` ({ plots, attacks }: where the selection goes this turn, the `reach` query;
     *  drawn by the HD-2D map only), `aiming` (a path to `hover` is asked for or shown), `plan` ({ x, y,
     *  open }: the battle on that plot, `hover`'s, has a plan to open; the HD-2D map's disc). */
    this.overlay = { path: null, plan: null, aiming: false, targets: null, hover: null, sel: null, units: [], waypoints: null, reach: null, city: null, events: [], flags: [] };
    /** The camera before a city screen framed its city (`cityOverlay`), to come back to. */
    this.cityCamera = null;
    /** CSS px of the view that floating panels cover at each side (the isometric interface sets
     *  them, isoui.js): `centerOn` puts a plot in the middle of the rest, `reveal` keeps it there. */
    this.insets = { top: 0, right: 0, bottom: 0, left: 0 };
    /** The map's layer (design §5.1 "Layers"): "terrain", "political" (owners' colours) or
     *  "yield" (the visible plots' food, production and commerce). */
    this.layer = "terrain";
    /** The isometric renderer (`IsoMap`, `?renderer=iso`) when it draws the map, else null. */
    this.iso = null;
    /** The 3D renderer (`r3d/map3d.js`, docs/R3D.md) in its HD-2D mode (`r3d/hd2d/`, the default
     *  map, docs/HD2D.md) when it draws the map, else null. Loaded on demand: the page never
     *  fetches it otherwise. (Its own mode, everything modelled, is the r3d lab's only.) */
    this.r3d = null;
    /** The error from the last failed `useR3d(true)`, so the caller can report why (e.g. a
     *  software WebGL2 renderer: `code === "software-webgl"`; shaders that did not compile in time:
     *  "slow-shaders"). Cleared on a successful start. */
    this.r3dError = null;
    /** While a 3D renderer starts (`useR3d`: its import, its shaders' compile): the promise of the
     *  start's end. */
    this.r3dLoading = null;
    /** Resolves once a map has been drawn (`request`): a 3D map's start waits for it, briefly,
     *  before its constructor's work (`useR3d`). */
    this.mapDrawn = new Promise((r) => (this.drewMap = r));
    /** The renderer last asked for (`ask`: "flat", "art", "iso" or "hd2d"; null before any)
     *  and a count of the asks: a 3D renderer whose start ends after an ask for another renderer
     *  gives way to it (`useR3d`). */
    this.want = { mode: null, gen: 0 };
    /** While the page's HD-2D map starts (main.js boot, `holdBackdrop`): the flat renderer draws only
     *  its backdrop -- its dark fill and the minimap -- not the flat map, so the HD-2D map is the
     *  first map the player sees. */
    this.backdrop = false;
    this.backdropTimer = 0;
    this.queued = false;
    /** An in-flight camera glide (`glideTo`): `{ sx, sy, dx, dy, t0, dur }`, else null. Direct
     *  manipulation (drag, zoom, pan) cancels it; `prefers-reduced-motion` skips it. */
    this.anim = null;
    this.animRaf = 0;
    /** Keyboard scrolling (`scrollHold`, W A S D held): the directions held, the seconds of
     *  scrolling the frames gave the directions pressed less than SCROLL_TAP_S of it ago
     *  (`fresh`), the directions released meanwhile (`letGo`: held until then), and the view's
     *  velocity in screen px a second, eased towards SCROLL_SPEED and back to rest. */
    this.scroll = { held: new Set(), fresh: new Map(), letGo: new Set(), vx: 0, vy: 0, t: 0, raf: 0 };
    /** One-shot combat flashes (`flashTile`): `{ x, y, kind, t0, dur }`, drawn by both renderers
     *  and self-expiring. */
    this.flashes = [];
    this.flashRaf = 0;
    /** Whether the last pointer on the map was a finger (taps instead of hover and right-click). */
    this.touch = false;
    /** Whether a game controller drives the map (gamepad.js: its cursor hovers plots; the
     *  tooltip is docked in `padDock`'s column, or kept off the cursor's plot without one). */
    this.pad = false;
    /** The controller's column for the tooltip (gamepad.js sets it; null when the mode is off):
     *  a function giving null or `{ left, width, top, under, bottom }` in `this.wrap`'s CSS px,
     *  the column at the right of a phone on its side: `top` under the top bar, `under` under
     *  the selection's card (`top` with nothing selected), `bottom` above End turn; `reminders`
     *  false keeps the keyword reminder boxes out. The tooltip
     *  is docked there rather than laid over the map by the cursor (`placeTip`). */
    this.padDock = null;
    this.listen();
    new ResizeObserver(() => this.resize()).observe(wrap);
    this.resize();
  }

  // ------------------------------------------------------------------------------------------
  // Input

  /** Mouse and pen: drag pans, a click selects, a right-click moves, the wheel zooms, hovering
   *  previews. Touch (no hover, no right button): one finger drags to pan; two pinch to zoom
   *  (through the renderer's steps) and pan; a tap shows the plot's preview (tooltip, path, odds)
   *  where the mouse would hover, then goes to the click handler with the pointer event, whose
   *  `pointerType` the handler reads (units.js: a second tap on a plot moves there). A long press
   *  (the browser's contextmenu) and the double tap do nothing on touch. `this.touch` says whether
   *  the last pointer was a finger. */
  listen() {
    const c = this.canvas;
    let down = null;
    /** The fingers on the map (pointer id -> client position), and the pinch while two are. */
    const fingers = new Map();
    let pinch = null;
    const two = () => [...fingers.values()].slice(0, 2);
    const span = ([a, b]) => Math.hypot(a.x - b.x, a.y - b.y);
    const mid = ([a, b]) => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
    c.addEventListener("pointerdown", (ev) => {
      this.touch = ev.pointerType === "touch";
      if (this.touch) {
        fingers.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
        c.setPointerCapture(ev.pointerId);
        if (fingers.size >= 2) {
          // A second finger: a pinch, not a drag or a tap.
          down = null;
          if (!pinch) {
            const f = two();
            this.cancelGlide();
            this.clearHover();
            pinch = { d0: Math.max(1, span(f)), ts0: this.cam.ts, ...mid(f) };
          }
          return;
        }
      }
      if (ev.button !== 0 && ev.button !== 1) return;
      down = { x: ev.clientX, y: ev.clientY, cx: this.cam.cx, cy: this.cam.cy, dragged: false, button: ev.button, id: ev.pointerId };
      c.setPointerCapture(ev.pointerId);
    });
    c.addEventListener("pointermove", (ev) => {
      if (fingers.has(ev.pointerId)) fingers.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
      if (pinch) {
        if (fingers.size < 2) return;
        const f = two();
        const m = mid(f);
        this.cam = this.clamped({ ...this.cam, ...this.panDelta(this.cam.cx, this.cam.cy, m.x - pinch.x, m.y - pinch.y) });
        pinch.x = m.x;
        pinch.y = m.y;
        const ts = T.pinchStep(this.zooms(), pinch.ts0, span(f) / pinch.d0, this.cam.ts);
        const r = c.getBoundingClientRect();
        if (ts !== this.cam.ts) this.zoomTo(ts, m.x - r.left, m.y - r.top);
        this.request();
        return;
      }
      if (ev.pointerType !== "touch") this.touch = false;
      if (down && ev.pointerId === down.id) {
        const dx = ev.clientX - down.x;
        const dy = ev.clientY - down.y;
        // A finger wobbles more than a mouse: a tap may move a little. A finger's pan drops the
        // tap's preview (and the move it offered).
        if (!down.dragged && Math.hypot(dx, dy) > (ev.pointerType === "touch" ? 10 : 5)) {
          down.dragged = true;
          if (ev.pointerType === "touch") this.clearHover();
        }
        if (down.dragged) {
          this.cancelGlide();
          this.cam = this.clamped({ ...this.cam, ...this.panDelta(down.cx, down.cy, dx, dy) });
          this.hideTip();
          this.request();
          return;
        }
      }
      if (ev.pointerType !== "touch") this.hoverAt(ev);
    });
    /** A finger left the map: the pinch ends with fewer than two, and the finger left drags on
     *  (its release is not a tap). */
    const lift = (ev) => {
      if (!fingers.delete(ev.pointerId) || !pinch || fingers.size >= 2) return;
      pinch = null;
      const [id, f] = [...fingers.entries()][0] ?? [];
      down = f ? { x: f.x, y: f.y, cx: this.cam.cx, cy: this.cam.cy, dragged: true, button: 0, id } : null;
    };
    c.addEventListener("pointerup", (ev) => {
      lift(ev);
      const d = down;
      if (d?.id !== ev.pointerId) return;
      down = null;
      if (d.dragged || ev.button !== 0) return;
      if (this.overlay.city) return this.cityClick(this.plotAt(ev, { ground: true }));
      // The battle plan's disc opens the plan (the plot itself is the attack's).
      const plan = this.planAt(ev);
      if (plan) return plan.open();
      const p = this.plotAt(ev);
      if (!p) return;
      // While a plot is being picked (an interface mode: units.js `setMode` sets the overlay's
      // targets), the click is the pick, whatever marker or sea name is drawn there.
      const picking = this.overlay.targets !== null;
      // A battle's marker (engagement combat) opens the battle, not the plot.
      const b = picking ? null : this.battleAt(ev);
      if (b && this.h.battleClick) return this.h.battleClick(b);
      // A sea's name or badge on the Sea layer opens the sea's panel (docs/NAVAL.md 10).
      const sea = picking ? null : this.seaAt(ev);
      if (sea !== null && this.h.seaClick) return this.h.seaClick(sea);
      // The ribbon of an enemy's capital held long enough opens the demand (docs/VASSALS.md, 7).
      const mark = picking ? null : this.plateAt(ev);
      if (mark?.due && this.h.demandClick) return this.h.demandClick(mark.city);
      // A tap on a plate's mark (a capital's star) shows its
      // tooltip, as a mouse's hover does, and nothing else.
      if (ev.pointerType === "touch" && this.plateAt(ev)) return this.hoverAt(ev);
      if (ev.pointerType === "touch") this.hoverAt(ev);
      this.h.click?.(p.x, p.y, ev);
    });
    c.addEventListener("pointercancel", (ev) => {
      lift(ev);
      if (down?.id === ev.pointerId) down = null;
    });
    c.addEventListener("contextmenu", (ev) => {
      ev.preventDefault();
      if (this.overlay.city || this.touch) return;
      // (On the battle plan's disc, its plot: the one the preview shows the order for.)
      const p = this.planAt(ev) ?? this.plotAt(ev);
      if (p) this.h.rightClick?.(p.x, p.y, ev);
    });
    c.addEventListener("dblclick", (ev) => {
      if (this.overlay.city || this.touch) return;
      const p = this.planAt(ev) ?? this.plotAt(ev);
      if (p) this.h.dblclick?.(p.x, p.y, ev);
    });
    // Safari's own pinch (its gesture events) would zoom the page instead of the map.
    c.addEventListener("gesturestart", (ev) => ev.preventDefault());
    // After a tap the browser sends the mouse's compatibility events, a leave among them: the
    // tap's preview stays (a finger has no hover to leave).
    c.addEventListener("mouseleave", () => this.touch || this.clearHover());
    // A tap outside the map (a button, a panel) is done with the tap's preview on it.
    document.addEventListener("pointerdown", (ev) => this.touch && ev.pointerType === "touch" && !this.wrap.contains(ev.target) && this.clearHover(), { capture: true });
    c.addEventListener(
      "wheel",
      (ev) => {
        ev.preventDefault();
        const r = c.getBoundingClientRect();
        this.zoom(ev.deltaY < 0 ? 1 : -1, ev.clientX - r.left, ev.clientY - r.top);
      },
      { passive: false },
    );
    const miniMove = (ev) => {
      if (!this.map) return;
      this.cancelGlide();
      // The canvas's content box (a frame may surround it).
      const r = this.mini.getBoundingClientRect();
      const w = this.mini.clientWidth || r.width;
      const hh = this.mini.clientHeight || r.height;
      const x = ((ev.clientX - r.left - this.mini.clientLeft) / w) * this.map.w;
      const y = this.map.h - ((ev.clientY - r.top - this.mini.clientTop) / hh) * this.map.h;
      this.cam = this.clamped({ ...this.cam, cx: x, cy: y });
      this.request();
    };
    let miniDown = false;
    this.mini.addEventListener("pointerdown", (ev) => {
      miniDown = true;
      this.mini.setPointerCapture(ev.pointerId);
      miniMove(ev);
    });
    this.mini.addEventListener("pointermove", (ev) => miniDown && miniMove(ev));
    this.mini.addEventListener("pointerup", () => (miniDown = false));
  }

  /** The plot under pointer event `ev`: a figure drawn there, else the ground (`ground`: the
   *  ground only). */
  plotAt(ev, { ground = false } = {}) {
    // (No map drawn under the backdrop: nothing to point at.)
    if (!this.map || this.backdropDrawn()) return null;
    const r = this.canvas.getBoundingClientRect();
    if (this.iso) return this.iso.screenToMap(ev.clientX - r.left, ev.clientY - r.top, { ground });
    if (this.r3d) return this.r3d.screenToMap(ev.clientX - r.left, ev.clientY - r.top);
    return T.screenToMap(this.cam, this.map, this.vw, this.vh, ev.clientX - r.left, ev.clientY - r.top);
  }

  /** The pointer left the map (or a tap's preview is done with): no hover outline, tooltip or
   *  preview. */
  clearHover() {
    this.overlay.hover = null;
    this.seaHover = null;
    this.plateHover = null;
    this.canvas?.classList.remove("on-plate");
    this.planHover(false);
    this.hideTip();
    this.h.hover?.(null, null, null);
    this.request();
  }

  /** The plot the resting pointer is on, hovered: the camera may have moved under a mouse since its
   *  last move (a finger's tap and a controller's cursor keep their plot). Null for none, and on a
   *  sea's mark, whose tooltip stays. */
  restingPlot() {
    const old = this.overlay.hover;
    if (!old || (this.seaHover ?? null) !== null) return null;
    if (this.touch || this.pad || !this.tipAt) return old;
    const r = this.wrap.getBoundingClientRect();
    const p = this.plotAt({ clientX: this.tipAt.x + r.left, clientY: this.tipAt.y + r.top });
    if (p?.x === old.x && p?.y === old.y) return old;
    this.overlay.hover = p ? { x: p.x, y: p.y } : null;
    this.request();
    return this.overlay.hover;
  }

  hoverAt(ev) {
    const city = this.overlay.city;
    const p = this.plotAt(ev, { ground: !!city });
    const r = this.wrap.getBoundingClientRect();
    this.tipAt = { x: ev.clientX - r.left, y: ev.clientY - r.top };
    if (city) {
      // The city screen: what a click on the plot does, nothing else (redrawn when the plot
      // pointed at changes, not on every move).
      const plot = this.cityPlot(p);
      const mark = plot ? p : null;
      if (mark?.x !== this.overlay.hover?.x || mark?.y !== this.overlay.hover?.y) {
        this.overlay.hover = mark;
        this.request();
      }
      if (plot) this.showTip(city.tipOf(plot));
      else this.hideTip();
      return;
    }
    // The battle plan's disc: its plot stays the one pointed at.
    if (this.planHover(!!this.planAt(ev))) return this.placeTip();
    // A mark on a city's plate (a capital's star): its tooltip.
    if (this.plateHoverAt(this.plateAt(ev))) return;
    // A sea's name or buoy on the HD-2D map's Sea layer: its tooltip and its outline.
    if (this.seaHoverAt(this.r3d ? this.seaAt(ev) : null)) return;
    const old = this.overlay.hover;
    if (p?.x === old?.x && p?.y === old?.y) {
      this.placeTip();
      return;
    }
    this.overlay.hover = p;
    this.request();
    this.h.hover?.(p?.x ?? null, p?.y ?? null, ev);
  }

  /** The controller's cursor is on plot (x, y) (gamepad.js): the hover a mouse there gives (the
   *  outline, the tooltip, the selection's path and odds), the tooltip placed by the plot. With
   *  `force` the hover is redone on the same plot (the selection changed: what A does there). */
  hoverPlot(x, y, { force = false } = {}) {
    const s = this.screenOf(x, y);
    if (!s) return;
    const c = this.canvas.getBoundingClientRect();
    const r = this.wrap.getBoundingClientRect();
    this.tipAt = { x: s.x + c.left - r.left, y: s.y + c.top - r.top };
    // The cursor on a sea's buoy (the HD-2D map's Sea layer): the sea's tooltip and outline.
    if (this.seaHoverAt(this.seaAtPlot(x, y))) return;
    const old = this.overlay.hover;
    if (!force && x === old?.x && y === old?.y) {
      this.placeTip();
      return;
    }
    this.overlay.hover = { x, y };
    this.request();
    this.h.hover?.(x, y, null);
  }

  // ------------------------------------------------------------------------------------------
  // The city screen's work area (city.js, with the isometric map's interface)

  /** Shows city screen overlay `o` ({ id, x, y, owner, plots, onPlot(plot), tipOf(plot) }: the
   *  `city` query's plots, what a click on one does and says) over the map, or ends it (`null`).
   *  A new city is framed (`frameCity`); the camera from before the screen comes back at the end. */
  cityOverlay(o) {
    if (!o) {
      if (!this.overlay.city) return;
      this.overlay.city = null;
      this.cityFrame = null;
      this.overlay.hover = null;
      this.hideTip();
      const back = this.cityCamera;
      this.cityCamera = null;
      if (back && this.map) {
        // The renderer may have changed meanwhile: its own zoom steps.
        if (this.zooms().includes(back.ts)) this.cam = { ...this.cam, ts: back.ts };
        this.glideTo(back.cx, back.cy);
      }
      this.request();
      return;
    }
    const fresh = this.overlay.city?.id !== o.id;
    this.overlay.city = o;
    if (fresh) {
      if (!this.cityCamera) this.cityCamera = { ...this.cam };
      // The selection's preview (its path, the pointer's shape) ends with the hover.
      this.clearHover();
      this.frameCity(o);
    } else {
      // The plot pointed at says what a click does now (a click just changed it).
      const plot = this.cityPlot(this.overlay.hover);
      if (plot && !this.tip.hidden) this.showTip(o.tipOf(plot));
    }
    this.request();
  }

  /** Marks plot `p` ({x, y}) of the city screen's city as pointed at (the screen's citizen under
   *  the pointer: citywork.js lights its plot), or none (null). */
  cityHover(p) {
    if (!this.overlay.city) return;
    this.overlay.hover = p ? { x: p.x, y: p.y } : null;
    this.request();
  }

  /** The city's plot at map plot `p` (x, y), or null. */
  cityPlot(p) {
    const o = this.overlay.city;
    if (!o || !p) return null;
    return o.plots.find((q) => q.x === p.x && q.y === p.y) ?? null;
  }

  cityClick(p) {
    const plot = this.cityPlot(p);
    if (plot) this.overlay.city.onPlot(plot);
  }

  /** Frames city overlay `o`'s plots: the largest zoom step that shows them all in the room the
   *  screen's panels leave (CITY_FRAME), their middle at that room's middle. */
  frameCity(o) {
    if (!this.map) return;
    // The plots' extent on screen, in tiles: north up for the square renderers; for the isometric
    // one a plot (dx, dy) from the city is (dx + dy) / 2 tiles right and (dx - dy) / 4 down.
    const ext = { x0: 0, x1: 0, y0: 0, y1: 0 };
    for (const p of o.plots) {
      let dx = p.x - o.x;
      if (this.map.wrap_x) dx = ((((dx + this.map.w / 2) % this.map.w) + this.map.w) % this.map.w) - this.map.w / 2;
      let dy = p.y - o.y;
      if (this.r3d) [dx, dy] = this.r3d.stepTo(dx, dy);
      const sx = this.iso ? (dx + dy) / 2 : dx;
      const sy = this.iso ? (dx - dy) / 4 : -dy;
      ext.x0 = Math.min(ext.x0, sx);
      ext.x1 = Math.max(ext.x1, sx);
      ext.y0 = Math.min(ext.y0, sy);
      ext.y1 = Math.max(ext.y1, sy);
    }
    const tw = ext.x1 - ext.x0 + 1;
    const th = ext.y1 - ext.y0 + (this.iso ? 0.5 : 1);
    // HD-2D panels follow the viewport. At tablet widths a fixed inset would leave
    // barely enough room for the citizen markers alone.
    this.cityFrame = o.frame?.() ?? CITY_FRAME;
    const { side, top, bottom } = this.cityFrame;
    const w = this.vw - 2 * side;
    const h = this.vh - top - bottom;
    const fits = (ts) => tw * ts <= w && th * ts <= h;
    const zs = this.zooms();
    const ts = zs.filter(fits).at(-1) ?? zs[0];
    // The view's centre from the city's, in tiles on screen (right, down): the plots' middle, less
    // the room's offset from the screen's middle (the panels above take more than those below).
    const u = (ext.x0 + ext.x1) / 2;
    const v = (ext.y0 + ext.y1) / 2 - (top - bottom) / 2 / ts;
    const [ox, oy] = this.iso ? [u + 2 * v, u - 2 * v] : this.r3d ? this.r3d.stepFrom(u, -v) : [u, -v];
    const cx = o.x + 0.5 + ox;
    const cy = o.y + 0.5 + oy;
    if (ts !== this.cam.ts) {
      this.cancelGlide();
      this.cam = this.clamped({ ...this.cam, ts, cx, cy });
      this.request();
    } else this.glideTo(cx, cy);
  }

  // ------------------------------------------------------------------------------------------
  // Camera

  resize() {
    const r = this.wrap.getBoundingClientRect();
    this.dpr = Math.min(window.devicePixelRatio || 1, 2);
    this.vw = Math.max(1, Math.round(r.width));
    this.vh = Math.max(1, Math.round(r.height));
    this.canvas.width = Math.round(this.vw * this.dpr);
    this.canvas.height = Math.round(this.vh * this.dpr);
    this.canvas.style.width = `${this.vw}px`;
    this.canvas.style.height = `${this.vh}px`;
    this.keepZoom();
    if (this.overlay.city?.frame) this.frameCity(this.overlay.city);
    this.fitMini();
    // The bitmap fills the canvas's content box (a frame may surround it).
    const mr = this.mini.getBoundingClientRect();
    this.mini.width = Math.max(1, Math.round((this.mini.clientWidth || mr.width) * this.dpr));
    this.mini.height = Math.max(1, Math.round((this.mini.clientHeight || mr.height) * this.dpr));
    this.request();
  }

  /** The minimap keeps the map's proportions: its height follows its width (its content box: a
   *  frame may surround it), which the interface may change (isoui.js moves it). */
  fitMini() {
    const map = this.map;
    if (!map || !this.mini.isConnected) return;
    const w = this.mini.clientWidth || this.mini.getBoundingClientRect().width || 220;
    const frame = Math.max(0, this.mini.offsetHeight - this.mini.clientHeight);
    this.mini.style.height = `${Math.round((w * map.h) / map.w) + frame}px`;
  }

  /** The zoom steps (tile sizes in CSS px) of the renderer in use. */
  zooms() {
    if (this.iso) return this.iso.zooms();
    if (this.r3d) return this.r3d.zooms();
    return ZOOMS;
  }

  zoom(step, sx = this.vw / 2, sy = this.vh / 2) {
    const zs = this.zooms();
    const i = zs.findIndex((z) => Math.abs(z - this.cam.ts) < 0.01);
    this.zoomTo(zs[Math.min(zs.length - 1, Math.max(0, (i < 0 ? 3 : i) + step))], sx, sy);
  }

  /** Zooms to tile size `ts`, keeping the map point under screen point (sx, sy) in place; the 3D
   *  renderer's perspective zooms about the centre. */
  zoomTo(ts, sx = this.vw / 2, sy = this.vh / 2) {
    if (ts === this.cam.ts) return;
    this.opening = null; // a manual zoom owns the camera from here
    this.cancelGlide();
    if (this.r3d) {
      this.cam = this.clamped({ ...this.cam, ts });
    } else if (this.iso) {
      // The isometric projection is linear about the centre: the point's offset from it, in map
      // units (minus the pan that drags the point to the centre), shrinks by the zoom's ratio.
      const off = this.iso.panDelta(0, 0, sx - this.vw / 2, sy - this.vh / 2);
      const k = 1 - this.cam.ts / ts;
      this.cam = this.clamped({ ...this.cam, cx: this.cam.cx - off.cx * k, cy: this.cam.cy - off.cy * k, ts });
    } else {
      this.cam = this.clamped(T.zoomAt(this.cam, this.vw, this.vh, ts, sx, sy));
    }
    this.hideTip();
    this.request();
  }

  /** Which way the view looks, in quarter turns clockwise from north (the HD-2D map only). */
  get heading() {
    return this.r3d?.heading ?? 0;
  }

  /** Turns the view by `quarters` clockwise, swinging: the picture so far swings off and fades over
   *  the new one swinging in. The map is dressed anew for the side it is seen from, which holds the
   *  page up a while: the pictures' swings are the compositor's, and run on meanwhile. */
  turnBy(quarters) {
    if (!this.r3d || !this.map) return;
    // (Pressed again before the turn was drawn: one turn, further.)
    const from = this.swing?.to ?? this.heading;
    const to = (((from + quarters) % 4) + 4) % 4;
    if (this.swing) {
      this.swing.to = to;
      return;
    }
    if (to === this.heading) return;
    if (this.reduceMotion() || document.hidden || !this.r3d.frames) return this.face(to);
    this.cancelGlide();
    this.hideTip();
    this.ghost?.remove();
    const old = this.r3d.canvas, ghost = document.createElement("canvas");
    ghost.width = old.width;
    ghost.height = old.height;
    ghost.className = "turn-ghost";
    const g = ghost.getContext("2d");
    g.drawImage(old, 0, 0);
    g.drawImage(this.canvas, 0, 0, ghost.width, ghost.height);
    this.canvas.after(ghost);
    this.ghost = ghost;
    // Turning right, the land goes left round the view: the picture turns the other way. (Scaled to
    // cover the screen's corners while it stands askew.)
    const side = quarters > 0 ? -1 : 1, rad = (SWING_DEG * Math.PI) / 180;
    const wide = Math.max(this.vw / this.vh, this.vh / this.vw);
    const askew = (s) => `rotate(${s * SWING_DEG}deg) scale(${Math.cos(rad) + Math.sin(rad) * wide})`;
    const level = "rotate(0deg) scale(1)";
    ghost.animate([{ transform: level }, { transform: askew(side) }], { duration: SWING_OUT_MS, easing: "cubic-bezier(0.3, 0, 0.3, 1)", fill: "forwards" });
    this.swing = { to };
    // Two frames on, the compositor has the swing.
    requestAnimationFrame(() => requestAnimationFrame(() => {
      const { to } = this.swing;
      this.swing = null;
      this.face(to);
      this.draw();
      this.r3d.drawNow();
      old.animate([{ transform: askew(-side) }, { transform: level }], { duration: SWING_IN_MS, easing: "cubic-bezier(0.1, 0.6, 0.3, 1)" });
      this.canvas.animate([{ opacity: 0 }, { opacity: 0, offset: 0.5 }, { opacity: 1 }], { duration: SWING_IN_MS });
      ghost.animate([{ opacity: 1 }, { opacity: 0 }], { duration: SWING_IN_MS * 0.55, easing: "ease-out", fill: "forwards" }).finished.then(() => {
        ghost.remove();
        if (this.ghost === ghost) this.ghost = null;
      }, () => {});
    }));
  }

  /** Turns the view to `heading` (any integer) about its centre, at once. */
  face(heading) {
    const dir = ((heading % 4) + 4) % 4;
    if (!this.r3d || !this.map || dir === this.heading) return;
    this.cancelGlide();
    // (Another plot comes under a resting mouse: the preview of the one before ends.)
    if (this.touch || this.pad) this.hideTip();
    else this.clearHover();
    this.r3d.face(dir);
    this.cam = this.clamped(this.cam);
    this.keepZoom();
    this.h.heading?.(dir);
    if (this.overlay.city) this.frameCity(this.overlay.city);
    this.request();
  }

  /** `cam` kept on the map (tiles.js clampCamera). In the 3D renderer the edge nearest the
   *  viewer (the south edge, or the north facing south) stays in the view's lower part, so what lies
   *  past it never fills the screen -- but not over a city screen, whose panels take that part. */
  clamped(cam, map = this.map) {
    const near = this.overlay.city ? 0 : this.r3d?.nearLimit?.(cam.ts) ?? 0;
    return T.clampCamera(cam, map ?? { w: 1, h: 1 }, this.heading === 0 ? near : 0, this.heading === 2 ? near : 0);
  }

  /** The camera centre after a drag of (dx, dy) screen pixels from (cx, cy), in the renderer's
   *  projection. */
  panDelta(cx, cy, dx, dy) {
    const alt = this.iso ?? this.r3d;
    return alt ? alt.panDelta(cx, cy, dx, dy) : { cx: cx - dx / this.cam.ts, cy: cy + dy / this.cam.ts };
  }

  /** Pans by (dx, dy) plots to the right and up on the screen. */
  pan(dx, dy) {
    if (!this.map) return;
    if (this.r3d) [dx, dy] = this.r3d.stepFrom(dx, dy);
    this.cancelGlide();
    this.cam = this.clamped({ ...this.cam, cx: this.cam.cx + dx, cy: this.cam.cy + dy });
    this.request();
  }

  /** Starts (`on`) or ends scrolling in `dir` ("up", "left", "down", "right"): while a direction
   *  is held the view glides that way on screen, in any renderer (diagonals at the same speed),
   *  easing in from rest and out to it after the last key is released. A key let go before the
   *  frames gave it SCROLL_TAP_S of scrolling (a tap, or a page whose frames come slowly) is
   *  held until they have, so every press moves the view. */
  scrollHold(dir, on) {
    const s = this.scroll;
    if (on) {
      s.held.add(dir);
      s.fresh.set(dir, 0);
      s.letGo.delete(dir);
      this.cancelGlide();
    } else if (s.raf && s.fresh.has(dir)) s.letGo.add(dir);
    else {
      s.held.delete(dir);
      s.fresh.delete(dir);
    }
    if (!s.raf && this.map && (s.held.size || s.vx || s.vy)) {
      s.t = performance.now();
      this.stepScroll();
    }
  }

  /** Lets go of every scroll key (the page lost the keyboard): the view eases to rest. */
  scrollRelease() {
    for (const d of [...this.scroll.held]) this.scrollHold(d, false);
  }

  /** The keyboard scroll speed, CSS px a second: most of the view's short side a second. */
  scrollSpeed() {
    return Math.max(SCROLL_MIN, Math.min(SCROLL_MAX, SCROLL_VIEWS * Math.min(this.vw, this.vh)));
  }

  stepScroll() {
    const s = this.scroll;
    s.raf = requestAnimationFrame(() => {
      s.raf = 0;
      const now = performance.now();
      const dt = Math.min(SCROLL_FRAME_MAX_S, Math.max(0, (now - s.t) / 1000));
      s.t = now;
      let tx = (s.held.has("right") ? 1 : 0) - (s.held.has("left") ? 1 : 0);
      let ty = (s.held.has("down") ? 1 : 0) - (s.held.has("up") ? 1 : 0);
      const n = Math.hypot(tx, ty) || 1;
      const v = this.scrollSpeed();
      tx = (tx / n) * v;
      ty = (ty / n) * v;
      const k = this.reduceMotion() ? 1 : 1 - Math.exp(-dt / SCROLL_EASE_S);
      s.vx += (tx - s.vx) * k;
      s.vy += (ty - s.vy) * k;
      if (!s.held.size && Math.hypot(s.vx, s.vy) < SCROLL_REST) {
        s.vx = s.vy = 0;
        return;
      }
      this.moveView(s.vx * dt, s.vy * dt);
      for (const [d, t] of s.fresh) {
        if (t + dt < SCROLL_TAP_S) s.fresh.set(d, t + dt);
        else s.fresh.delete(d);
      }
      for (const d of s.letGo) {
        if (s.fresh.has(d)) continue;
        s.held.delete(d);
        s.letGo.delete(d);
      }
      this.stepScroll();
    });
  }

  /** Moves the view (dx, dy) CSS px on screen, right and down, as a drag the other way would. */
  moveView(dx, dy) {
    if (!this.map) return;
    const alt = this.iso ?? this.r3d;
    const pan = alt ? alt.panDelta(this.cam.cx, this.cam.cy, -dx, -dy) : { cx: this.cam.cx + dx / this.cam.ts, cy: this.cam.cy - dy / this.cam.ts };
    this.cam = this.clamped({ ...this.cam, ...pan });
    this.hideTip();
    this.draw();
  }

  /** Whether the viewer asked for less motion; the glide then jumps instead. */
  reduceMotion() {
    return window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
  }

  cancelGlide() {
    if (this.animRaf) cancelAnimationFrame(this.animRaf);
    this.animRaf = 0;
    this.anim = null;
  }

  /** Eases the camera's centre to the plot centre (cx, cy) in map units: a glide across the page,
   *  the short way round a wrapping map. A tiny move, no map, or prefers-reduced-motion jumps. */
  glideTo(cx, cy) {
    if (!this.map) return;
    const end = this.clamped({ ...this.cam, cx, cy });
    let dx = end.cx - this.cam.cx;
    if (this.map.wrap_x) {
      dx = ((dx % this.map.w) + this.map.w) % this.map.w;
      if (dx > this.map.w / 2) dx -= this.map.w;
    }
    const dy = end.cy - this.cam.cy;
    const dist = Math.hypot(dx, dy);
    if (this.reduceMotion() || dist < 0.75) {
      this.cancelGlide();
      this.cam = end;
      this.hideTip();
      this.request();
      return;
    }
    this.hideTip();
    // The camera stays unwrapped through the glide (the renderer handles any centre); it is
    // normalised at the end. Longer hops take a little longer, capped so a cross-map jump is a
    // quick sweep, not a slog.
    // (A map cut open for its heading is cut anew before the glide rather than in the middle of it.)
    if (this.r3d?.syncCut(dx)) this.r3d.sync();
    this.anim = { sx: this.cam.cx, sy: this.cam.cy, dx, dy, t0: performance.now(), dur: Math.min(460, 170 + dist * 7) };
    if (!this.animRaf) this.stepGlide();
  }

  stepGlide() {
    this.animRaf = requestAnimationFrame(() => {
      this.animRaf = 0;
      const a = this.anim;
      if (!a) return;
      const t = Math.min(1, (performance.now() - a.t0) / a.dur);
      const e = 1 - Math.pow(1 - t, 3); // ease-out cubic
      this.cam = { ...this.cam, cx: a.sx + a.dx * e, cy: a.sy + a.dy * e };
      if (t >= 1) {
        this.anim = null;
        this.cam = this.clamped(this.cam);
      }
      this.draw();
      if (this.anim) this.stepGlide();
    });
  }

  /** A brief combat light on a tile (docs/ART.md 4.5: "the loser's rim flashes crimson"); `kind`
   *  is "hit" (a struck defender) or "death" (a unit lost). It fades on its own; both renderers
   *  draw it. prefers-reduced-motion shows nothing (stillness is kept). */
  flashTile(x, y, kind) {
    if (this.reduceMotion() || !this.map) return;
    this.flashes.push({ x, y, kind, t0: performance.now(), dur: kind === "death" ? 620 : 460 });
    if (this.flashes.length > 8) this.flashes.splice(0, this.flashes.length - 8);
    if (!this.flashRaf) this.stepFlash();
  }

  stepFlash() {
    this.flashRaf = requestAnimationFrame(() => {
      this.flashRaf = 0;
      const now = performance.now();
      this.flashes = this.flashes.filter((fl) => now - fl.t0 < fl.dur);
      this.draw();
      if (this.flashes.length) this.stepFlash();
    });
  }

  /** The combat flashes, in the flat renderer (CSS pixels). */
  drawFlashes(g) {
    if (!this.flashes.length) return;
    const ts = this.cam.ts;
    const now = performance.now();
    for (const fl of this.flashes) {
      const t = Math.min(1, (now - fl.t0) / fl.dur);
      const a = (1 - t) * (fl.kind === "death" ? 0.5 : 0.58);
      this.eachCopy(fl.x, fl.y, (sx, sy) => {
        const cx = sx + ts / 2;
        const cy = sy + ts / 2 - (fl.kind === "death" ? t * ts * 0.25 : 0);
        const r = ts * (fl.kind === "death" ? 0.3 + t * 0.22 : 0.46);
        const grd = g.createRadialGradient(cx, cy, 0, cx, cy, r);
        grd.addColorStop(0, `rgba(119,37,43,${a})`); // crimson (#77252b), ART.md's war/damage hue
        grd.addColorStop(1, "rgba(119,37,43,0)");
        g.fillStyle = grd;
        g.beginPath();
        g.arc(cx, cy, r, 0, Math.PI * 2);
        g.fill();
      });
    }
  }

  /** Centres on plot (x, y). By default the camera glides there (`glideTo`); `animate: false`
   *  jumps (a new game's first look, where there is nothing to glide from). */
  centerOn(x, y, { animate = true } = {}) {
    if (!this.map) return;
    const at = this.aimAt(x + 0.5, y + 0.5);
    if (animate) return this.glideTo(at.cx, at.cy);
    this.cancelGlide();
    this.cam = this.clamped({ ...this.cam, ...at });
    this.request();
  }

  /** The part of the view no floating panel covers (`insets`), in CSS px; the whole view when
   *  what is left would be too small to aim at. */
  clearRect() {
    const i = this.insets;
    const r = { x0: i.left, y0: i.top, x1: this.vw - i.right, y1: this.vh - i.bottom };
    return r.x1 - r.x0 < 160 || r.y1 - r.y0 < 120 ? { x0: 0, y0: 0, x1: this.vw, y1: this.vh } : r;
  }

  /** The camera centre that shows map point (px, py) in the middle of `clearRect`. */
  aimAt(px, py) {
    const r = this.clearRect();
    const dx = (r.x0 + r.x1) / 2 - this.vw / 2;
    const dy = (r.y0 + r.y1) / 2 - this.vh / 2;
    if (!dx && !dy) return { cx: px, cy: py };
    const alt = this.iso ?? this.r3d;
    return alt ? alt.panDelta(px, py, dx, dy) : { cx: px - dx / this.cam.ts, cy: py + dy / this.cam.ts };
  }

  /** The plot at the centre of the view (C++ `getLookAtPlot`), or null without a map. */
  center() {
    if (!this.map) return null;
    return { x: T.wrapCoord(Math.floor(this.cam.cx), this.map.w, true), y: Math.min(this.map.h - 1, Math.max(0, Math.floor(this.cam.cy))) };
  }

  /** Centres on (x, y) unless it is well inside the viewport's clear part (`clearRect`). */
  reveal(x, y) {
    const s = this.screenOf(x, y);
    const r = this.clearRect();
    const m = this.cam.ts * (r.x0 || r.y0 || r.x1 < this.vw || r.y1 < this.vh ? 1 : 2);
    if (!s || s.x < r.x0 + m || s.y < r.y0 + m || s.x > r.x1 - m || s.y > r.y1 - m) this.centerOn(x, y);
  }

  /** The place of plot (x, y) for a step by screen direction (the controller's cursor, pad.js
   *  `cursorStep`): as `screenOf`, without what turns a neighbour in the same row or column off
   *  the screen's axes (the HD-2D map's terrain height and perspective). Only the differences
   *  between two plots' places mean anything. */
  stepOf(x, y) {
    if (!this.map) return null;
    return this.r3d ? this.r3d.stepOf(x, y) : this.screenOf(x, y);
  }

  /** The centre of plot (x, y) on the canvas (CSS pixels), the copy nearest the centre. */
  screenOf(x, y) {
    if (!this.map) return null;
    if (this.iso) return this.iso.screenOf(x, y);
    if (this.r3d) return this.r3d.screenOf(x, y);
    const p = T.mapToScreen(this.cam, this.map, this.vw, this.vh, x, y);
    return { x: p.sx + this.cam.ts / 2, y: p.sy + this.cam.ts / 2, ts: this.cam.ts };
  }

  // ------------------------------------------------------------------------------------------
  // Data

  /** Switches to the isometric renderer (`?renderer=iso`, docs/ISO.md) or back to the flat one. */
  useIso(on) {
    if (!!on === !!this.iso) return;
    if (on) {
      this.iso = new IsoMap(this);
      this.snapZoom(ISO_DEFAULT_ZOOM);
    } else {
      this.iso.dispose?.();
      this.iso = null;
      this.snapZoom(); // the renderer drawn now has its own steps (the isometric reach 384)
    }
    this.chunks.clear();
    this.pixels = 0;
    this.miniImage = null;
    this.request();
  }

  /** The flat map held back while the page's HD-2D map starts (main.js boot, `on`) or not: the
   *  backdrop drawn instead (`backdrop`), until BACKDROP_MS after the game's map came (`setMap`) --
   *  then the flat map, so the player can act; the HD-2D map still takes over when it is ready. */
  holdBackdrop(on) {
    this.backdrop = on;
    clearTimeout(this.backdropTimer);
    if (on && this.map) this.backdropTimer = setTimeout(() => this.holdBackdrop(false), BACKDROP_MS);
    this.request();
  }

  /** Whether the backdrop is what is drawn (no other renderer draws the map). */
  backdropDrawn() {
    return this.backdrop && !this.r3d && !this.iso;
  }

  /** A renderer is asked for (main.js setRenderer, before it switches): a 3D renderer still
   *  starting that is not that one gives way to it when its start ends (`useR3d`). */
  ask(mode) {
    this.want = { mode, gen: this.want.gen + 1 };
  }

  /** Switches to the 3D renderer in `mode` ("hd2d", the HD-2D map, docs/HD2D.md; the r3d lab also
   *  draws its own mode, "3d", docs/R3D.md) or back. Its module is imported here, on first use;
   *  resolves to false when it cannot run (no WebGL2, a software one, or its shaders do not
   *  compile in time), leaving no renderer but the flat one (the caller picks: the isometric map).
   *  Resolves to true, the renderer disposed, when another renderer was asked for (`ask`) during
   *  its start: the one drawing then is the player's choice. */
  async useR3d(on, mode = "hd2d") {
    const asked = this.want.gen;
    const passed = () => this.want.gen !== asked && this.want.mode !== mode;
    // A 3D renderer still compiling its shaders is done (or has failed) first.
    if (this.r3dLoading) await this.r3dLoading.catch(() => {});
    // Another mode of the 3D renderer is drawing: it goes first.
    if (on && this.r3d && this.r3d.mode !== mode) await this.useR3d(false);
    if (!!on === !!this.r3d) return true;
    if (on) {
      let mod;
      let r3d = null;
      this.r3dError = null;
      // (The whole start, the import included: a second call waits for it, above.)
      let started;
      this.r3dLoading = new Promise((r) => (started = r));
      try {
        // The HD-2D mode (docs/HD2D.md) is the 3D renderer with its sprites and passes: its own
        // module, so the 3D renderer alone never loads it.
        performance.mark("r3d:import");
        if (mode === "hd2d") mod = await import("./r3d/hd2d/index.js");
        else mod = await import("./r3d/map3d.js");
        performance.mark("r3d:imported");
        // (The import, asked for early in the boot, ends before the game's interface and map have
        // drawn; the renderer's constructor -- its textures, its programs' links, which block where
        // the browser compiles no programs in parallel, then its warm-up -- would hold them up by
        // seconds there. So the map drawn first (2.5 s at most: no game, no map), and two frames
        // for it to show. The isometric map stays drawn -- and answers -- until the 3D map is
        // ready, below.)
        await Promise.race([this.mapDrawn, new Promise((r) => setTimeout(r, 2500))]);
        await new Promise((r) => {
          requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(r, 0)));
          setTimeout(r, 150);
        });
        r3d = new mod.Map3D(this);
        performance.mark("r3d:constructed");
        // Its programs compile in parallel where the browser can; the page stays live meanwhile,
        // and a compile that takes too long gives up (r3d/gl.js, whenCompiled).
        await r3d.ready();
        performance.mark("r3d:ready");
        // The player picked another renderer meanwhile (the isometric map is still up, so a switch
        // to it changed nothing then): that one stays.
        if (passed()) {
          r3d.dispose();
          this.request();
          return true;
        }
        this.r3d = r3d;
        if (this.iso) {
          this.iso.dispose?.();
          this.iso = null;
        }
      } catch (e) {
        // (A refusal with a reason -- a software WebGL2, shaders too slow -- is the HD-2D map's
        // fallback to the isometric one at work, not a fault.)
        (e.code ? console.warn : console.error)("3d map:", e);
        r3d?.dispose();
        this.r3dError = e;
        return false;
      } finally {
        this.r3dLoading = null;
        started();
      }
      this.gameZoom = mod.DEFAULT_ZOOM;
      this.snapZoom(this.gameZoom);
      this.r3d.ts = this.cam.ts;
      if (this.opening) this.frameOpening(this.opening);
    } else {
      this.r3d.dispose();
      this.r3d = null;
      this.ctx.setTransform(1, 0, 0, 1, 0, 0);
      this.ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
    }
    this.chunks.clear();
    this.pixels = 0;
    this.miniImage = null;
    this.request();
    return true;
  }

  /** Open near the first settler. The renderer and the initial view can arrive in either
   *  order. Set both zooms before aiming so the HUD offset uses the right scale. */
  frameOpening(unit) {
    this.opening = { x: unit.x, y: unit.y, group: unit.group };
    this.face(0);
    if (this.r3d?.mode === "hd2d") {
      const size = this.vw >= 1320 && this.vh >= 780 ? 220 : this.vw >= 1050 && this.vh >= 680 ? 168 : this.vw >= 900 && this.vh >= 600 ? 128 : this.gameZoom;
      this.snapZoom(size);
      this.r3d.ts = this.cam.ts;
    }
    // Aim above the party's feet so the standard clears the top of the view.
    const aim = this.r3d?.mode === "hd2d" ? this.r3d.openingAim(unit, S.view?.units ?? []) : unit;
    this.centerOn(aim.x, aim.y, { animate: false });
  }

  endOpening() {
    if (!this.opening) return;
    this.opening = null;
    if (this.r3d?.mode !== "hd2d") return;
    if (this.cityCamera) this.cityCamera.ts = this.gameZoom;
    else this.snapZoom(this.gameZoom);
    this.request();
  }

  /** The zoom moved to one of the renderer's steps when it is none (facing east or west the widest
   *  may not be). */
  keepZoom() {
    if (!this.r3d || !this.map || this.zooms().includes(this.cam.ts)) return;
    this.snapZoom();
    this.r3d.ts = this.cam.ts;
  }

  /** The zoom moved to the renderer's nearest step (or `ts` when given). */
  snapZoom(ts = null) {
    const zs = this.zooms();
    const want = ts ?? this.cam.ts;
    const next = zs.reduce((a, b) => (Math.abs(b - want) < Math.abs(a - want) ? b : a), zs[0]);
    this.cam = { ...this.cam, ts: next };
  }

  /** The renderer drawing the map: "hd2d" (or the r3d lab's "3d"), "iso" or "flat". */
  renderer() {
    return this.r3d ? this.r3d.mode ?? "3d" : this.iso ? "iso" : "flat";
  }

  /** A new map (the `map` reply, or the map a delta brought up to date): redraws the chunks
   *  that changed (`changed`: the tile indices a delta listed; else found by comparing). */
  setMap(map, changed = null) {
    const first = !this.map || this.map.w !== map.w || this.map.h !== map.h;
    const dirty = Array.isArray(changed) && !first ? T.chunksOfTiles(map, changed) : T.dirtyChunks(this.map, map);
    this.map = map;
    PLOT = null;
    if (dirty === "all") {
      this.chunks.clear();
      this.pixels = 0;
    } else {
      for (const [key, c] of [...this.chunks]) {
        if (dirty.has(key.slice(key.indexOf(":") + 1))) {
          this.pixels -= c.canvas.width * c.canvas.height;
          this.chunks.delete(key);
        }
      }
    }
    this.miniImage = null;
    if (first) {
      this.face(0);
      this.flashes = [];
      this.cam = this.clamped(this.cam, map);
      this.resize();
      // (The backdrop's wait runs from here: the map has come.)
      if (this.backdrop) this.holdBackdrop(true);
    }
    this.request();
    return first;
  }

  setOverlay(o) {
    Object.assign(this.overlay, o);
    if (o.plan === null) this.planHover(false);
    this.request();
  }

  /** The mouse pointer's shape over the map: `aim` "move", "attack" or "invalid" (what a right-click
   *  there does with the selection), null for the plain one (style.css). */
  setAim(aim) {
    if (aim) this.canvas.dataset.aim = aim;
    else delete this.canvas.dataset.aim;
  }

  /** Switches the map's layer (the terrain cache is kept per layer). */
  setLayer(layer) {
    if (!T.LAYERS.includes(layer) || layer === this.layer) return;
    this.layer = layer;
    this.request();
  }

  // ------------------------------------------------------------------------------------------
  // Drawing

  request() {
    // The 3D loop can run before this frame's overlay callback. Tell it about
    // the change now, so the callback does not queue a second copy of the map.
    this.r3d?.draw();
    if (this.queued) return;
    this.queued = true;
    requestAnimationFrame(() => {
      this.queued = false;
      this.draw(true);
      if (this.map && !this.r3d) this.drewMap();
    });
  }

  draw(requested = false) {
    if (this.r3d) {
      try {
        if (!requested) this.r3d.draw();
      } catch (e) {
        console.error("3d map:", e);
      }
      this.drawMarkers();
      this.drawMini();
      // The discs on the plot pointed at came or moved: the tooltip stays off them (`placeTip`).
      const box = this.r3d.pathEnd?.box.map(Math.round).join(",") ?? null;
      if (box !== this.pathBox) {
        this.pathBox = box;
        if (box) this.placeTip();
      }
      return;
    }
    if (this.iso) {
      try {
        this.iso.draw();
      } catch (e) {
        console.error("iso map:", e);
      }
      this.drawMarkers();
      this.drawMini();
      return;
    }
    const g = this.ctx;
    g.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    g.fillStyle = "#07080a";
    g.fillRect(0, 0, this.vw, this.vh);
    if (!this.map || this.backdrop) {
      this.drawMini();
      return;
    }
    this.drawTerrain(g);
    if (this.layer === "sea") this.drawSea(g);
    this.drawCities(g);
    this.drawUnits(g);
    this.seaHits = [];
    if (this.layer === "sea") this.drawSeaLabels(g);
    this.drawOverlays(g);
    this.drawFlashes(g);
    this.drawMarkers();
    this.drawMini();
  }

  drawTerrain(g) {
    const map = this.map;
    const ts = this.cam.ts;
    const ncx = Math.ceil(map.w / T.CHUNK);
    const ncy = Math.ceil(map.h / T.CHUNK);
    const left = this.cam.cx - this.vw / 2 / ts;
    const right = this.cam.cx + this.vw / 2 / ts;
    const k0 = map.wrap_x ? Math.floor(left / map.w) : 0;
    const k1 = map.wrap_x ? Math.floor(right / map.w) : 0;
    this.clock++;
    for (let k = k0; k <= k1; k++) {
      for (let cx = 0; cx < ncx; cx++) {
        const x0 = cx * T.CHUNK + k * map.w;
        const cw = Math.min(T.CHUNK, map.w - cx * T.CHUNK);
        if (x0 + cw < left || x0 > right) continue;
        for (let cy = 0; cy < ncy; cy++) {
          const ch = Math.min(T.CHUNK, map.h - cy * T.CHUNK);
          const top = T.columnToScreen(this.cam, this.vw, this.vh, x0, cy * T.CHUNK + ch - 1);
          if (top.sy > this.vh || top.sy + ch * ts < 0) continue;
          const c = this.chunk(cx, cy, cw, ch);
          g.drawImage(c.canvas, top.sx, top.sy, cw * ts, ch * ts);
        }
      }
    }
  }

  /** The Sea layer (sea.js; docs/NAVAL.md section 10) over the terrain: water out of your range
   *  darkened, the range's edge drawn. Drawn each frame from the map's `sea` array (the terrain's
   *  chunks stay those of the terrain layer). */
  drawSea(g) {
    const map = this.map;
    if (!map?.sea) return;
    const ts = this.cam.ts;
    const segs = [];
    const borders = [];
    const seas = seasById(S.view);
    const side = (sx, sy, dx, dy) =>
      dy === 1 ? [{ x: sx, y: sy }, { x: sx + ts, y: sy }] : dy === -1 ? [{ x: sx, y: sy + ts }, { x: sx + ts, y: sy + ts }] : dx === 1 ? [{ x: sx + ts, y: sy }, { x: sx + ts, y: sy + ts }] : [{ x: sx, y: sy }, { x: sx, y: sy + ts }];
    for (let y = 0; y < map.h; y++) {
      for (let x = 0; x < map.w; x++) {
        const s = seaPlot(map, x, y);
        // Named seas (phase 2): the tint by state and the borders between seas.
        const n = seaPlotNamed(map, seas, x, y);
        if (!s && !n) continue;
        this.eachCopy(x, y, (sx, sy) => {
          if (sx > this.vw || sx + ts < 0) return;
          const quad = [{ x: sx, y: sy }, { x: sx + ts, y: sy }, { x: sx + ts, y: sy + ts }, { x: sx, y: sy + ts }];
          if (s?.dark) drawDark(g, quad);
          if (n?.state) drawSeaTint(g, quad, n.state);
          for (const [dx, dy] of s?.edges ?? []) segs.push(side(sx, sy, dx, dy));
          for (const [dx, dy] of n?.borders ?? []) borders.push(side(sx, sy, dx, dy));
        });
      }
    }
    drawSeaBorders(g, borders, Math.max(1.5, ts / 14));
    drawEdges(g, segs, Math.max(1.5, ts / 16));
    drawLanesFlat(this, g, FONT); // outposts' lanes (lanes.js)
  }

  /** The seas' names and badges on the Sea layer (sea.js `drawSeaLabel`), over the units so they
   *  stay legible; each label's box is kept for a click (`seaHits`, `seaAt`). */
  drawSeaLabels(g) {
    const ts = this.cam.ts;
    const sizes = seaLabelSizes(ts);
    for (const sea of S.view?.seas ?? []) {
      this.eachCopy(sea.x, sea.y, (sx, sy) => {
        const x = sx + ts / 2;
        const y = sy + ts / 2;
        if (x < -200 || x > this.vw + 200 || y < -40 || y > this.vh + 40) return;
        this.seaHits.push(drawSeaLabel(g, sea, x, y, sizes));
      });
    }
  }

  /** Sea `id` (or null) is pointed at (the HD-2D map: its name or buoy, sealayer.js): its tooltip --
   *  the badge's text and the rules (sea.js seaTipLines) -- and its boundary outlined
   *  (`seaHover`, read by the renderer). Returns whether a sea took the hover. Leaving a sea's mark
   *  gives the plot under the pointer its own hover back. */
  seaHoverAt(id) {
    const same = id === (this.seaHover ?? null);
    if (!same) {
      this.seaHover = id;
      if (id === null) this.overlay.hover = null;
      this.request();
    }
    if (id === null) return false;
    if (same && !this.tip.hidden) {
      this.placeTip();
      return true;
    }
    const sea = S.view?.seas?.find((s) => s.id === id);
    if (!sea) return false;
    const lines = seaTipLines(sea, S.data?.defines?.sea_hold_percent ?? 200);
    const div = (cls, text) => Object.assign(document.createElement("div"), { className: cls, textContent: text });
    this.showTip([div("tip-title", lines[0]), div("tip-sea-badge", lines[1]), ...lines.slice(2).map((t) => div("dim", t))]);
    return true;
  }

  /** The sea whose buoy stands on plot (x, y) on the HD-2D map's Sea layer (sealayer.js
   *  `banners`), or null: what the controller's cursor reaches a sea by. */
  seaAtPlot(x, y) {
    if (this.layer !== "sea" || this.overlay.city || !this.r3d?.sea || !this.map) return null;
    for (const b of this.r3d.sea.banners ?? []) {
      const [bx, by] = this.r3d.plotFrom(Math.floor(b.x), Math.floor(b.y));
      if (T.wrapCoord(bx, this.map.w, this.map.wrap_x) === x && by === y) return b.id;
    }
    return null;
  }

  /** The mark of a city's plate under pointer event `ev` (`{kind, city}`, plates.js: a capital's
   *  star; any renderer, each records the boxes it drew), or null.
   *  A finger gets a few pixels of slack. */
  plateAt(ev) {
    if (this.overlay.city || this.backdropDrawn()) return null;
    const hits = this.r3d?.plateHits ?? this.iso?.plateHits ?? this.plateHits;
    if (!hits?.length) return null;
    const rc = this.canvas.getBoundingClientRect();
    return plateHitAt(hits, ev.clientX - rc.left, ev.clientY - rc.top, ev.pointerType === "touch" ? 6 : 1);
  }

  /** Plate mark `hit` (or null) is pointed at: its tooltip (plates.js `plateTip`). Returns whether a mark took the hover; leaving one gives the
   *  plot under the pointer its own hover back. */
  plateHoverAt(hit) {
    const key = hit ? `${hit.city}:${hit.kind}` : null;
    const same = key === (this.plateHover ?? null);
    if (!same) {
      this.plateHover = key;
      this.canvas.classList.toggle("on-plate", !!hit?.due);
      this.overlay.hover = null;
      // The plot's preview (its tooltip, path and odds, loaded a moment later) gives way.
      if (key !== null) {
        this.h.hover?.(null, null, null);
        this.request();
      }
    }
    if (!hit) return false;
    if (same && !this.tip.hidden) {
      this.placeTip();
      return true;
    }
    const nodes = plateTipNodes(hit);
    if (!nodes) return false;
    this.showTip(nodes);
    return true;
  }

  /** The sea whose name or badge is under pointer event `ev` on the Sea layer (any renderer), or
   *  null. */
  seaAt(ev) {
    if (this.layer !== "sea") return null;
    const hits = this.r3d?.seaHits ?? this.iso?.seaHits ?? this.seaHits;
    if (!hits?.length) return null;
    const rc = this.canvas.getBoundingClientRect();
    return seaHitAt(hits, ev.clientX - rc.left, ev.clientY - rc.top);
  }

  chunk(cx, cy, cw, ch) {
    const ts = this.cam.ts;
    // The Sea layer draws over the terrain's chunks (drawSea).
    const key = `${this.layer === "sea" || this.layer === "trade" ? "terrain" : this.layer}|${ts}@${this.dpr}:${cx},${cy}`;
    let c = this.chunks.get(key);
    if (!c) {
      const canvas = document.createElement("canvas");
      canvas.width = Math.round(cw * ts * this.dpr);
      canvas.height = Math.round(ch * ts * this.dpr);
      const g = canvas.getContext("2d");
      g.scale(this.dpr, this.dpr);
      for (let j = 0; j < ch; j++) {
        for (let i = 0; i < cw; i++) {
          this.drawPlot(g, cx * T.CHUNK + i, cy * T.CHUNK + j, i * ts, (ch - 1 - j) * ts, ts);
        }
      }
      c = { canvas, used: 0 };
      this.chunks.set(key, c);
      this.pixels += canvas.width * canvas.height;
      this.evict();
    }
    c.used = this.clock;
    return c;
  }

  evict() {
    if (this.pixels <= PIXEL_BUDGET) return;
    const old = [...this.chunks].filter(([, c]) => c.used < this.clock).sort((a, b) => a[1].used - b[1].used);
    for (const [key, c] of old) {
      if (this.pixels <= PIXEL_BUDGET * 0.75) break;
      this.chunks.delete(key);
      this.pixels -= c.canvas.width * c.canvas.height;
    }
  }

  /** One plot of the terrain cache at (px, py), `ts` pixels wide. */
  drawPlot(g, x, y, px, py, ts) {
    const m = this.map;
    const k = y * m.w + x;
    const vis = m.vis[k];
    if (vis === 0) {
      g.fillStyle = "#000";
      g.fillRect(px, py, ts, ts);
      return;
    }
    const P = plotTypes();
    const pt = m.plot_type[k];
    const terrain = tname("TerrainType", m.terrain[k]);
    const ice = m.sea_ice?.[k] === 1;
    g.fillStyle = pt === P.peak ? "#5d5955" : ice ? T.SEA_ICE_COLOR : T.terrainColor(terrain);
    g.fillRect(px, py, ts, ts);
    if (ts >= 24) {
      g.strokeStyle = "rgba(0,0,0,0.13)";
      g.lineWidth = 1;
      g.strokeRect(px + 0.5, py + 0.5, ts - 1, ts - 1);
    }
    const cx = px + ts / 2;
    const cy = py + ts / 2;
    // Hills: hatching; peaks: a mountain.
    if (pt === P.hills) {
      g.strokeStyle = "rgba(40,30,20,0.35)";
      g.lineWidth = Math.max(1, ts / 20);
      g.beginPath();
      for (let d = ts / 4; d < ts * 2; d += ts / 4) {
        g.moveTo(px + Math.max(0, d - ts), py + Math.min(ts, d));
        g.lineTo(px + Math.min(ts, d), py + Math.max(0, d - ts));
      }
      g.stroke();
    }
    // Features.
    const f = T.featureStyle(tname("FeatureType", m.feature[k]));
    if (f?.tint) {
      g.fillStyle = f.tint;
      g.fillRect(px, py, ts, ts);
    }
    if (f?.glyph && ts >= 12) {
      g.fillStyle = f.color ?? "#ddd";
      g.font = `${Math.round(ts * 0.5)}px ${FONT}`;
      g.textAlign = "center";
      g.textBaseline = "middle";
      g.fillText(f.glyph, cx - ts * 0.18, cy + ts * 0.08);
      if (ts >= 24) g.fillText(f.glyph, cx + ts * 0.2, cy - ts * 0.12);
    }
    if (pt === P.peak) {
      g.fillStyle = "#cfc9c0";
      g.beginPath();
      g.moveTo(cx, py + ts * 0.18);
      g.lineTo(px + ts * 0.85, py + ts * 0.82);
      g.lineTo(px + ts * 0.15, py + ts * 0.82);
      g.closePath();
      g.fill();
      g.fillStyle = "#f4f4f4";
      g.beginPath();
      g.moveTo(cx, py + ts * 0.18);
      g.lineTo(cx + ts * 0.12, py + ts * 0.4);
      g.lineTo(cx - ts * 0.12, py + ts * 0.4);
      g.closePath();
      g.fill();
    }
    // Rivers on the south and east edges.
    const r = T.riverEdges(m.river[k]);
    if (r.south || r.east) {
      g.strokeStyle = "#3d8fe0";
      g.lineWidth = Math.max(2, ts / 10);
      g.lineCap = "round";
      g.beginPath();
      if (r.south) {
        g.moveTo(px, py + ts);
        g.lineTo(px + ts, py + ts);
      }
      if (r.east) {
        g.moveTo(px + ts, py);
        g.lineTo(px + ts, py + ts);
      }
      g.stroke();
    }
    // Roads: lines toward the neighbours with a road.
    if (m.route[k] >= 0) {
      const rail = tname("RouteType", m.route[k]) === "ROUTE_RAILROAD";
      g.strokeStyle = rail ? "#2c2c2c" : "#8a6a3c";
      g.lineWidth = Math.max(1.5, ts / (rail ? 9 : 12));
      g.lineCap = "round";
      g.beginPath();
      let any = false;
      for (const [dx, dy] of T.DIRS8) {
        const n = T.plotIndex(m, x + dx, y + dy);
        if (n >= 0 && m.route[n] >= 0 && m.vis[n] > 0) {
          g.moveTo(cx, cy);
          g.lineTo(cx + (dx * ts) / 2, cy - (dy * ts) / 2);
          any = true;
        }
      }
      if (!any) {
        g.moveTo(cx - ts * 0.12, cy);
        g.lineTo(cx + ts * 0.12, cy);
      }
      g.stroke();
    }
    // Improvements (lairs and mana nodes marked), bonuses. A deposit whose mana counts (the
    // `mana_on` layer) is marked as its sphere's node.
    const imp = m.improvement[k];
    const shrine = imp < 0 ? drawnImprovement(null, m.bonus[k] >= 0 ? tname("BonusType", m.bonus[k]) : null, m.mana_on?.[k] === 1) : null;
    if ((imp >= 0 || shrine) && ts >= 12) {
      const type = shrine ?? tname("ImprovementType", imp) ?? "";
      const lair = !shrine && T.isLair(type, info("ImprovementType", imp));
      const goody = type === "IMPROVEMENT_GOODY_HUT";
      const mana = type.startsWith("IMPROVEMENT_MANA_");
      const label = goody ? "?" : lair ? "☠" : mana ? MANA_SPHERES[manaSchool(type)] ?? "✦" : T.abbrev(dname("ImprovementType", imp));
      const s = Math.max(8, ts * 0.38);
      g.fillStyle = goody ? "#e8c547" : lair ? "#5a1414" : mana ? manaColour(type) : "rgba(30,25,15,0.78)";
      g.fillRect(px + 2, py + ts - s - 2, s * (label.length > 1 ? 1.35 : 1), s);
      if (ts >= 20) {
        g.fillStyle = goody ? "#2a2000" : mana ? manaInk(type) : "#f2ead8";
        g.font = `${Math.round(s * 0.72)}px ${FONT}`;
        g.textAlign = "center";
        g.textBaseline = "middle";
        g.fillText(label, px + 2 + (s * (label.length > 1 ? 1.35 : 1)) / 2, py + ts - s / 2 - 1.5);
      }
    }
    const bonus = m.bonus[k];
    if (bonus >= 0 && ts >= 12) {
      const type = tname("BonusType", bonus) ?? "";
      const mana = type.startsWith("BONUS_MANA");
      const rad = Math.max(3.5, ts * 0.17);
      const bx = px + ts - rad - 2;
      const by = py + rad + 2;
      g.fillStyle = mana ? manaColour(type) : "#f0e2b6";
      g.strokeStyle = "rgba(0,0,0,0.6)";
      g.lineWidth = 1;
      g.beginPath();
      g.arc(bx, by, rad, 0, Math.PI * 2);
      g.fill();
      g.stroke();
      if (ts >= 32) {
        g.fillStyle = mana ? manaInk(type) : "#3a2a10";
        g.font = `bold ${Math.round(rad * 1.05)}px ${FONT}`;
        g.textAlign = "center";
        g.textBaseline = "middle";
        g.fillText(mana ? MANA_SPHERES[manaSchool(type)] ?? "Ma" : T.abbrev(dname("BonusType", bonus)), bx, by + 0.5);
      }
    }
    // Borders: a tint, and lines on the edges toward another owner.
    const owner = m.owner[k];
    if (owner >= 0) {
      const col = ownerColor(owner);
      g.fillStyle = withAlpha(col, 0.16);
      g.fillRect(px, py, ts, ts);
      g.strokeStyle = col;
      g.lineWidth = Math.max(1.5, ts / 14);
      g.lineCap = "butt";
      const inset = g.lineWidth / 2 + 0.5;
      g.beginPath();
      for (const [dx, dy] of [[0, 1], [1, 0], [0, -1], [-1, 0]]) {
        const n = T.plotIndex(m, x + dx, y + dy);
        if (n >= 0 && m.owner[n] === owner) continue;
        if (dy === 1) (g.moveTo(px, py + inset), g.lineTo(px + ts, py + inset));
        if (dy === -1) (g.moveTo(px, py + ts - inset), g.lineTo(px + ts, py + ts - inset));
        if (dx === 1) (g.moveTo(px + ts - inset, py), g.lineTo(px + ts - inset, py + ts));
        if (dx === -1) (g.moveTo(px + inset, py), g.lineTo(px + inset, py + ts));
      }
      g.stroke();
    }
    // The political layer: each owner's colour over its plots, unowned land grey.
    if (this.layer === "political") {
      if (owner >= 0) {
        g.fillStyle = withAlpha(ownerColor(owner), 0.62);
        g.fillRect(px, py, ts, ts);
      } else if (pt !== P.ocean) {
        g.fillStyle = "rgba(170,170,170,0.45)";
        g.fillRect(px, py, ts, ts);
      }
    }
    // The yield layer: the terrain darkened, the food, production and commerce of the plots in
    // sight (fogged plots show none: design §4.4).
    if (this.layer === "yield") {
      g.fillStyle = "rgba(0,0,0,0.5)";
      g.fillRect(px, py, ts, ts);
      const y = T.unpackYield(m.yield[k]);
      if (y && ts >= 16) {
        g.font = `bold ${Math.max(8, Math.round(ts * 0.3))}px ${FONT}`;
        g.textAlign = "center";
        g.textBaseline = "middle";
        y.forEach((v, j) => {
          if (v <= 0) return;
          g.fillStyle = T.YIELD_COLORS[j];
          g.fillText(String(v), px + ts * (0.22 + 0.28 * j), py + ts * (j === 1 ? 0.62 : 0.4));
        });
      }
    }
    if (vis === 1) {
      g.fillStyle = "rgba(0,0,0,0.42)";
      g.fillRect(px, py, ts, ts);
    }
  }

  /** Calls `f(sx, sy)` with the top-left corner of every copy of plot (x, y) in view. */
  eachCopy(x, y, f) {
    for (const ux of T.copiesOf(this.cam, this.map, this.vw, x)) {
      const p = T.columnToScreen(this.cam, this.vw, this.vh, ux, y);
      if (p.sy > this.vh || p.sy + this.cam.ts < 0) continue;
      f(p.sx, p.sy);
    }
  }

  drawCities(g) {
    const ts = this.cam.ts;
    const mine = me()?.player;
    // The boxes of the labels' marks (a capital's star), for their
    // tooltips (plates.js; `plateAt`).
    this.plateHits = [];
    for (const c of S.cities.values()) {
      this.eachCopy(c.x, c.y, (sx, sy) => {
        // A ritual under way: a violet ring on the plot and a beam above it, under the banner.
        if (c.ritual) drawRitualMark(g, sx + ts / 2, sy + ts / 2, ts * 0.56, ts * 0.56, ts * 0.9);
        const col = ownerColor(c.owner);
        const w = ts * 0.84;
        const hh = Math.max(10, ts * 0.42);
        const bx = sx + (ts - w) / 2;
        const by = sy + ts * 0.12;
        g.fillStyle = darken(col, 0.45);
        g.strokeStyle = col;
        g.lineWidth = 2;
        roundRect(g, bx, by, w, hh, 3);
        g.fill();
        g.stroke();
        g.fillStyle = "#fff";
        g.font = `bold ${Math.round(hh * 0.72)}px ${FONT}`;
        g.textAlign = "center";
        g.textBaseline = "middle";
        g.fillText(c.size === null || c.size === undefined ? "?" : String(c.size), sx + ts / 2, by + hh / 2 + 0.5);
        // Zoomed out (no label): the harbour mark at the banner's left.
        if (ts < 16) drawHarbourMark(g, c, bx, by + hh / 2, 5, 1);
        if (ts >= 16) {
          const label = `${c.capital ? "★ " : ""}${c.name}${outpostTag(c)}${plateTag(c)}`;
          g.font = `${ts >= 32 ? 12 : 10}px ${FONT}`;
          const tw = g.measureText(label).width + 8;
          g.fillStyle = "rgba(10,10,12,0.78)";
          roundRect(g, sx + ts / 2 - tw / 2, sy - 9, tw, 14, 6);
          g.fill();
          g.fillStyle = c.owner === mine ? "#ffe9a8" : col;
          g.fillText(label, sx + ts / 2, sy - 1.5);
          if (c.capital) {
            const sw = g.measureText("★").width;
            this.plateHits.push(starHit(c, sx + ts / 2 - tw / 2 + 4 + sw / 2, sy - 2, Math.max(5, sw / 2 + 1)));
          }
          // A blockaded harbour (docs/NAVAL.md 10): an anchor mark at the label's left end.
          drawHarbourMark(g, c, sx + ts / 2 - tw / 2 - 5, sy - 2, 7, 1);
          if (c.owner === mine && ts >= 32) {
            const prod = c.production ? `${dname(ORDER_KINDS[c.production.order], c.production.type)}${c.production.turns !== null ? ` ${c.production.turns}` : ""}` : c.idle ? "idle!" : "";
            if (prod) {
              g.font = `10px ${FONT}`;
              const pw = g.measureText(prod).width + 6;
              g.fillStyle = c.idle ? "rgba(140,20,20,0.85)" : "rgba(10,10,12,0.7)";
              roundRect(g, sx + ts / 2 - pw / 2, sy + ts - 1, pw, 12, 5);
              g.fill();
              g.fillStyle = "#e8e2d4";
              g.fillText(prod, sx + ts / 2, sy + ts + 5);
            }
          }
        }
      });
    }
  }

  drawUnits(g) {
    const ts = this.cam.ts;
    const mine = me()?.player;
    const sel = this.overlay.units ?? [];
    for (const units of S.unitsAt.values()) {
      const u0 = units[0];
      const top = stackHead(units, mine, sel, S.data);
      const city = this.map.city[T.plotIndex(this.map, u0.x, u0.y)] >= 0;
      this.eachCopy(u0.x, u0.y, (sx, sy) => {
        const s = city ? ts * 0.5 : ts * 0.7;
        const bx = city ? sx + 1 : sx + (ts - s) / 2;
        const by = city ? sy + ts - s - 1 : sy + (ts - s) / 2 + ts * 0.04;
        const col = ownerColor(top.owner);
        g.fillStyle = col;
        g.strokeStyle = sel.includes(top.id) ? "#fff7a0" : "rgba(0,0,0,0.85)";
        g.lineWidth = sel.includes(top.id) ? 2 : 1;
        roundRect(g, bx, by, s, s, Math.max(2, s / 6));
        g.fill();
        g.stroke();
        if (s >= 9) {
          g.fillStyle = "#101010";
          // The type's abbreviation; a label longer than two letters is set smaller.
          const label = T.abbrev(dname("UnitType", top.type));
          g.font = `bold ${Math.round(s * 0.42 * Math.min(1, 2.2 / Math.max(1, label.length)))}px ${FONT}`;
          g.textAlign = "center";
          g.textBaseline = "middle";
          g.fillText(label, bx + s / 2, by + s / 2 + 0.5);
        }
        // Health bar.
        if (top.hp < top.max_hp && s >= 10) {
          const f = Math.max(0, top.hp / top.max_hp);
          g.fillStyle = "#300";
          g.fillRect(bx + 2, by + s - 4, s - 4, 3);
          g.fillStyle = f > 0.6 ? "#4caf50" : f > 0.3 ? "#e0b030" : "#e04030";
          g.fillRect(bx + 2, by + s - 4, (s - 4) * f, 3);
        }
        // Moves pip (own units): green with moves left, red without, grey when asleep.
        if (top.owner === mine && s >= 10) {
          const r = Math.max(2, s / 9);
          const asleep = ASLEEP.includes(tname("ActivityType", top.activity));
          g.fillStyle = asleep ? "#9a9a9a" : stackReady(units, top, mine, sel) ? "#3fdc5a" : "#d03a2a";
          g.beginPath();
          g.arc(bx + r + 1.5, by + r + 1.5, r, 0, Math.PI * 2);
          g.fill();
        }
        // The Sea layer: a wear pip on a stack with a worn warship of yours (sea.js).
        const wear = this.layer === "sea" ? stackWear(units, mine) : 0;
        if (wear > 0 && s >= 10) drawWearPip(g, bx + s - Math.max(3, s / 7), by + s - Math.max(3, s / 7), Math.max(3, s / 7), wear, S.data?.defines?.sea_wear_max_percent ?? 50);
        // Count badge.
        if (units.length > 1 && s >= 10) {
          const t = String(units.length);
          g.font = `bold ${Math.max(9, Math.round(s * 0.3))}px ${FONT}`;
          const w = g.measureText(t).width + 5;
          g.fillStyle = "#f4f0e6";
          roundRect(g, bx + s - w + 3, by - 4, w, Math.max(11, s * 0.34), 4);
          g.fill();
          g.fillStyle = "#111";
          g.fillText(t, bx + s - w / 2 + 3, by - 4 + Math.max(11, s * 0.34) / 2 + 0.5);
        }
      });
    }
  }

  drawOverlays(g) {
    const ts = this.cam.ts;
    const o = this.overlay;
    const outline = (x, y, color, width, dash = []) => {
      this.eachCopy(x, y, (sx, sy) => {
        g.strokeStyle = color;
        g.lineWidth = width;
        g.setLineDash(dash);
        g.strokeRect(sx + width / 2, sy + width / 2, ts - width, ts - width);
        g.setLineDash([]);
      });
    };
    // The targets of an interface mode, each plot marked: a translucent fill and a solid frame.
    if (Array.isArray(o.targets)) {
      for (const [x, y] of o.targets) {
        this.eachCopy(x, y, (sx, sy) => {
          g.fillStyle = "rgba(79,227,255,0.28)";
          g.fillRect(sx + 2, sy + 2, ts - 4, ts - 4);
        });
        outline(x, y, "#9ff0ff", 2.5);
      }
    }
    if (o.sel) outline(o.sel.x, o.sel.y, "#ffe14d", 2.5);
    if (o.hover) outline(o.hover.x, o.hover.y, o.targets ? "#4fe3ff" : "rgba(255,255,255,0.7)", 1.5);
    // Waypoints not sent yet: numbered, in order.
    if (Array.isArray(o.waypoints)) {
      o.waypoints.forEach(([x, y], i) => {
        outline(x, y, "#ffe14d", 2, [3, 3]);
        this.eachCopy(x, y, (sx, sy) => {
          g.fillStyle = "#ffe14d";
          g.beginPath();
          g.arc(sx + ts / 2, sy + ts / 2, Math.max(6, ts * 0.18), 0, Math.PI * 2);
          g.fill();
          g.fillStyle = "#111";
          g.font = `bold ${Math.max(9, Math.round(ts * 0.22))}px ${FONT}`;
          g.textAlign = "center";
          g.textBaseline = "middle";
          g.fillText(String(i + 1), sx + ts / 2, sy + ts / 2 + 0.5);
        });
      });
    }
    // Trade routes on the Trade layer, and the Establish dialog's preview (trade.js).
    drawTradeFlat(this, g);
    drawMarksFlat(this, g, FONT); // area effects and tunnels (marks.js)
    const path = o.path;
    if (path?.ok && path.nodes?.length > 1) {
      // The path is drawn in one copy: from the selection's copy nearest the centre.
      const n0 = path.nodes[0];
      const start = T.mapToScreen(this.cam, this.map, this.vw, this.vh, n0.x, n0.y);
      let ux = start.sx;
      let prevX = n0.x;
      const pts = [{ sx: start.sx, sy: start.sy, n: n0 }];
      for (const n of path.nodes.slice(1)) {
        let dx = n.x - prevX;
        if (this.map.wrap_x) {
          if (dx > this.map.w / 2) dx -= this.map.w;
          if (dx < -this.map.w / 2) dx += this.map.w;
        }
        ux += dx * ts;
        prevX = n.x;
        pts.push({ sx: ux, sy: T.columnToScreen(this.cam, this.vw, this.vh, 0, n.y).sy, n });
      }
      const danger = path.attack ? "#ff4a3a" : path.declare_war_team !== null ? "#ff9d2e" : null;
      g.strokeStyle = "rgba(0,0,0,0.6)";
      g.lineWidth = 5;
      g.lineJoin = "round";
      g.beginPath();
      pts.forEach((p, i) => (i ? g.lineTo(p.sx + ts / 2, p.sy + ts / 2) : g.moveTo(p.sx + ts / 2, p.sy + ts / 2)));
      g.stroke();
      g.strokeStyle = danger ?? "#f5f1e0";
      g.lineWidth = 2.5;
      g.stroke();
      for (const m of T.pathTurnMarks(path.nodes)) {
        const p = pts[m.i];
        g.fillStyle = m.last ? (danger ?? "#ffe14d") : "#f5f1e0";
        g.beginPath();
        g.arc(p.sx + ts / 2, p.sy + ts / 2, Math.max(6, ts * 0.18), 0, Math.PI * 2);
        g.fill();
        g.fillStyle = "#111";
        g.font = `bold ${Math.max(9, Math.round(ts * 0.22))}px ${FONT}`;
        g.textAlign = "center";
        g.textBaseline = "middle";
        g.fillText(String(m.turn), p.sx + ts / 2, p.sy + ts / 2 + 0.5);
      }
    }
  }

  /** Where battle `b`'s marker is (CSS px), `{x, y, r}`: a disc inside its plot, toward the plot's
   *  top-right corner (the square of the flat, art and 3D renderers; the isometric renderer's
   *  diamond, half as tall, toward its upper-right edge), its radius a share of the tile. Null off
   *  screen, and below BATTLE_MARKER_MIN_TS px tiles, where a disc readable at a glance would cover
   *  the plot it marks (a click there selects the units instead) and its neighbours. */
  battleMarkerAt(b) {
    const s = this.screenOf(b.x, b.y);
    if (!s || s.ts < BATTLE_MARKER_MIN_TS || s.x < -40 || s.y < -40 || s.x > this.vw + 40 || s.y > this.vh + 40) return null;
    if (this.iso) return { x: s.x + s.ts * 0.15, y: s.y - s.ts * 0.075, r: Math.min(12, s.ts * 0.085) };
    return { x: s.x + s.ts * 0.3, y: s.y - s.ts * 0.3, r: Math.min(12, s.ts * 0.16) };
  }

  /** The battle marker under pointer event `ev` (`overlay.battles`), or null: a point on its disc
   *  (a little margin round it) that is on the battle's own plot (the ground under the pointer), so
   *  a click on a neighbouring plot never opens it. */
  battleAt(ev) {
    const list = this.overlay.battles;
    if (!list?.length || !this.map) return null;
    const rc = this.canvas.getBoundingClientRect();
    const px = ev.clientX - rc.left;
    const py = ev.clientY - rc.top;
    let ground;
    for (const b of list) {
      const m = this.battleMarkerAt(b);
      if (!m || (px - m.x) ** 2 + (py - m.y) ** 2 > (m.r + 2) ** 2) continue;
      ground ??= this.plotAt(ev, { ground: true });
      if (ground && ground.x === b.x && ground.y === b.y) return b;
    }
    return null;
  }

  /** The battle plan the HD-2D map offers (`overlay.plan`), or null: not while a plot is picked or
   *  waypoints are laid (a right-click with Shift then adds one), nor with a controller (its A is
   *  the plot's). */
  planOffer() {
    const o = this.overlay;
    return o.plan && o.targets === null && !o.waypoints && !o.city && !this.pad ? o.plan : null;
  }

  /** The battle plan whose disc is under pointer event `ev` (hud.js `drawPathDiscs`), or null: all of
   *  the disc, which is drawn over a hill before it, and a margin round it (wider for a finger) on
   *  the plan's own plot. */
  planAt(ev) {
    const m = this.r3d?.pathEnd?.plan;
    const plan = m ? this.planOffer() : null;
    if (!plan) return null;
    const rc = this.canvas.getBoundingClientRect();
    const d = Math.hypot(ev.clientX - rc.left - m.x, ev.clientY - rc.top - m.y);
    if (d <= m.r) return plan;
    if (d > m.r + (ev.pointerType === "touch" ? 6 : 2)) return null;
    const ground = this.plotAt(ev, { ground: true });
    return ground && ground.x === plan.x && ground.y === plan.y ? plan : null;
  }

  /** The battle plan's disc is pointed at, or not (`on`): it lights, and the pointer is a hand's.
   *  Returns `on`. */
  planHover(on) {
    if (on !== !!this.planHot) {
      this.planHot = on;
      this.canvas.classList.toggle("on-plan", on);
      this.request();
    }
    return on;
  }

  /** The battle whose marker is on plot (x, y) (`overlay.battles`, one a plot), or null: what a
   *  controller's stick click opens there (gamepad.js), drawn or not at this zoom. */
  battleOnPlot(x, y) {
    return this.overlay.battles?.find((b) => b.x === x && b.y === y) ?? null;
  }

  /** The battle markers (engagement combat, `overlay.battles`: the viewer's battles of this turn
   *  and the last): crossed swords on a disc at the plot's top-right corner, its rim gold for a
   *  battle won, azure for one held, crimson for one lost or repelled, grey for a draw. A click
   *  opens the battle (`battleAt`). */
  drawBattleMarkers(g) {
    const RIM = { won: "#ffd34d", held: "#6fb4ff", lost: "#e0453a", repelled: "#e0453a", draw: "#bbbbbb" };
    for (const b of this.overlay.battles ?? []) {
      const m = this.battleMarkerAt(b);
      if (!m) continue;
      const { x, y, r } = m;
      g.beginPath();
      g.arc(x, y, r, 0, Math.PI * 2);
      g.fillStyle = "rgba(20,16,12,0.85)";
      g.fill();
      g.lineWidth = 2;
      g.strokeStyle = RIM[b.kind] ?? RIM.draw;
      g.stroke();
      const k = r * 0.55;
      g.lineWidth = Math.max(1.5, r * 0.18);
      g.lineCap = "round";
      g.strokeStyle = "#f2ead8";
      g.beginPath();
      g.moveTo(x - k, y + k);
      g.lineTo(x + k, y - k);
      g.moveTo(x + k, y + k);
      g.lineTo(x - k, y - k);
      g.stroke();
      g.lineCap = "butt";
    }
  }

  /** The markers of the spectator mode over any renderer (CSS px, at `screenOf`): where this
   *  turn's combats and captures happened (`overlay.events`: crimson for a unit lost or killed,
   *  amber for a retreat, gold for a city taken or razed) and the flags of this game
   *  (`overlay.flags`, pennants with their number). */
  drawMarkers() {
    const o = this.overlay;
    if (!this.map || (!o.events?.length && !o.flags?.length && !o.battles?.length)) return;
    const g = this.ctx;
    g.save();
    g.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    this.drawBattleMarkers(g);
    const COLORS = { loss: "#e0453a", kill: "#e0453a", retreat: "#f0a830", city: "#ffd34d", event: "#d8d8d8" };
    for (const e of o.events ?? []) {
      const s = this.screenOf(e.x, e.y);
      if (!s || s.x < -40 || s.y < -40 || s.x > this.vw + 40 || s.y > this.vh + 40) continue;
      const r = Math.max(5, Math.min(16, s.ts * 0.22));
      const col = COLORS[e.kind] ?? COLORS.event;
      g.lineWidth = 4;
      g.strokeStyle = "rgba(0,0,0,0.6)";
      g.beginPath();
      if (e.kind === "city") g.rect(s.x - r, s.y - r, 2 * r, 2 * r);
      else g.arc(s.x, s.y, r, 0, Math.PI * 2);
      g.stroke();
      g.lineWidth = 2;
      g.strokeStyle = col;
      if (e.kind === "retreat") g.setLineDash([3, 3]);
      g.stroke();
      g.setLineDash([]);
      if (e.kind === "loss" || e.kind === "kill") {
        const k = r * 0.45;
        g.beginPath();
        g.moveTo(s.x - k, s.y - k);
        g.lineTo(s.x + k, s.y + k);
        g.moveTo(s.x + k, s.y - k);
        g.lineTo(s.x - k, s.y + k);
        g.stroke();
      }
    }
    for (const f of o.flags ?? []) {
      const s = this.screenOf(f.x, f.y);
      if (!s || s.x < -40 || s.y < -40 || s.x > this.vw + 40 || s.y > this.vh + 40) continue;
      const k = Math.max(7, Math.min(14, s.ts * 0.16));
      const x = s.x - s.ts * 0.28;
      const y = s.y - k * 1.6;
      g.lineWidth = 2;
      g.strokeStyle = "#111";
      g.beginPath();
      g.moveTo(x, y);
      g.lineTo(x, y + 2 * k);
      g.stroke();
      g.beginPath();
      g.moveTo(x, y);
      g.lineTo(x + 1.4 * k, y + 0.45 * k);
      g.lineTo(x, y + 0.9 * k);
      g.closePath();
      g.fillStyle = "#fff6d8";
      g.fill();
      g.lineWidth = 1;
      g.stroke();
      if (s.ts >= 40) {
        g.font = `bold ${Math.round(k * 0.9)}px system-ui, sans-serif`;
        g.textBaseline = "middle";
        g.lineWidth = 3;
        g.strokeStyle = "rgba(0,0,0,0.75)";
        g.strokeText(String(f.n), x + 1.6 * k, y + 0.45 * k);
        g.fillStyle = "#fff6d8";
        g.fillText(String(f.n), x + 1.6 * k, y + 0.45 * k);
      }
    }
    g.restore();
  }

  drawMini() {
    const c = this.mini;
    const g = c.getContext("2d");
    g.setTransform(1, 0, 0, 1, 0, 0);
    // The uncharted world: the cloud sea, as on the HD-2D map, so an early-game minimap reads as a
    // world still to be explored rather than as a black box.
    g.fillStyle = uncharted(g);
    g.fillRect(0, 0, c.width, c.height);
    // Recess the unfinished chart into the navy frame, leaving the surveyed
    // coast, the bright city marks and the camera rectangle at full contrast.
    if (this.r3d?.mode === "hd2d") {
      g.fillStyle = "rgba(2, 12, 30, 0.83)";
      g.fillRect(0, 0, c.width, c.height);
    }
    const map = this.map;
    if (!map) return;
    // The sea reddens with the Armageddon counter, as on the HD-2D map (its `doom`).
    const doom = Math.round((this.r3d?.doom?.().land ?? 0) * 20) / 20;
    if (this.miniDoom !== doom) {
      this.miniDoom = doom;
      this.miniImage = null;
    }
    if (!this.miniImage) {
      const img = new ImageData(map.w, map.h);
      const rgb = (css) => {
        const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(css) ?? /rgb\((\d+),(\d+),(\d+)\)/.exec(css);
        if (!m) return [128, 128, 128];
        return css.startsWith("rgb") ? [+m[1], +m[2], +m[3]] : [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)];
      };
      for (let y = 0; y < map.h; y++) {
        for (let x = 0; x < map.w; x++) {
          const k = y * map.w + x;
          const o = ((map.h - 1 - y) * map.w + x) * 4;
          let col = null;
          if (map.vis[k] > 0) {
            const terrain = tname("TerrainType", map.terrain[k]);
            const ice = map.sea_ice?.[k] === 1;
            col = rgb(ice ? T.SEA_ICE_COLOR : T.terrainColor(terrain));
            const blood = !ice && doom > 0 ? T.DOOM_SEA_COLORS[terrain] : null;
            if (blood) col = rgb(blood).map((v, i) => Math.round(col[i] + (v - col[i]) * doom));
            if (map.owner[k] >= 0) {
              const pc = rgb(ownerColor(map.owner[k]));
              col = col.map((v, i) => Math.round(v * 0.4 + pc[i] * 0.6));
            }
            if (map.city[k] >= 0) col = [255, 255, 255];
            if (map.vis[k] === 1) col = col.map((v) => Math.round(v * 0.6));
          }
          if (!col) continue; // unrevealed: transparent, the chart shows through
          img.data[o] = col[0];
          img.data[o + 1] = col[1];
          img.data[o + 2] = col[2];
          img.data[o + 3] = 255;
        }
      }
      const off = document.createElement("canvas");
      off.width = map.w;
      off.height = map.h;
      off.getContext("2d").putImageData(img, 0, 0);
      this.miniImage = off;
    }
    g.imageSmoothingEnabled = false;
    g.drawImage(this.miniImage, 0, 0, c.width, c.height);
    // The viewport.
    const sx = c.width / map.w;
    const sy = c.height / map.h;
    // A ritual under way (the view's `ritual`; its plot is visible to every player): a violet
    // ring and diamond at least 5 CSS px in radius, whatever the map's size.
    {
      const r = Math.max(5 * this.dpr, 1.5 * Math.max(1, Math.min(sx, sy)));
      for (const city of S.cities.values()) {
        if (!city.ritual) continue;
        const cy = (map.h - 1 - city.y + 0.5) * sy;
        for (const off of map.wrap_x ? [-c.width, 0, c.width] : [0]) drawMiniRitual(g, (city.x + 0.5) * sx + off, cy, r, this.dpr);
      }
    }
    // While watching the AI, the armies: every stack of 2 or more units, a dot in its owner's
    // colour sized by the stack (2-4, 5-9, 10 or more units), the flags as white ticks.
    if (S.spectating || observing()) {
      const unit = Math.max(1, Math.min(sx, sy));
      for (const us of S.unitsAt.values()) {
        if (us.length < 2) continue;
        const u0 = us[0];
        const r = unit * (us.length >= 10 ? 1.6 : us.length >= 5 ? 1.15 : 0.8) + 0.5;
        const cx = (u0.x + 0.5) * sx;
        const cy = (map.h - 1 - u0.y + 0.5) * sy;
        g.beginPath();
        g.arc(cx, cy, r + 0.8, 0, Math.PI * 2);
        g.fillStyle = "#000";
        g.fill();
        g.beginPath();
        g.arc(cx, cy, r, 0, Math.PI * 2);
        g.fillStyle = ownerColor(u0.owner);
        g.fill();
      }
      g.fillStyle = "#fff";
      for (const f of this.overlay.flags ?? []) g.fillRect((f.x + 0.5) * sx - 1, (map.h - 1 - f.y) * sy - 2, 2, Math.max(4, sy * 1.5));
    }
    const ts = this.cam.ts;
    // (The minimap stays north up: a view turned a quarter is as wide as it is high there.)
    const [across, down] = this.heading % 2 ? [this.vh, this.vw] : [this.vw, this.vh];
    const w = (across / ts) * sx;
    const hh = (down / ts) * sy;
    const x = (this.cam.cx - across / 2 / ts) * sx;
    const y = (map.h - this.cam.cy - down / 2 / ts) * sy;
    g.strokeStyle = "#fff";
    g.lineWidth = Math.max(1, this.dpr);
    for (const off of map.wrap_x ? [-c.width, 0, c.width] : [0]) g.strokeRect(x + off, y, w, hh);
  }

  // ------------------------------------------------------------------------------------------
  // Tooltip

  /** Shows `nodes` in the tooltip near the mouse; any `.tip-reminders` leave the box for
   *  `this.tipSide`, beside the tooltip on a wide window and below it on a narrow one. */
  showTip(nodes) {
    if (!nodes || (Array.isArray(nodes) && nodes.length === 0)) return this.hideTip();
    const frag = document.createDocumentFragment();
    for (const n of Array.isArray(nodes) ? nodes : [nodes]) {
      if (n) frag.appendChild(n);
    }
    const reminders = [...frag.querySelectorAll(".tip-reminders")];
    for (const r of reminders) r.remove();
    this.tip.replaceChildren(frag);
    this.tipSide.replaceChildren(...reminders);
    this.tipSide.hidden = !reminders.length;
    this.tip.hidden = !this.tip.firstChild;
    if (this.tip.hidden && this.tipSide.hidden) return this.hideTip();
    this.placeTip();
  }

  placeTip() {
    if ((this.tip.hidden && this.tipSide.hidden) || !this.tipAt) return;
    // A tooltip docked a moment ago measures at its natural size again.
    this.tip.classList.remove("docked", "cut");
    this.tip.style.width = "";
    this.tip.style.maxHeight = "";
    this.tipSide.classList.remove("no-room");
    const dock = this.pad && !this.overlay.city ? this.padDock?.() : null;
    if (dock) {
      this.placeDockedTip(dock);
      return;
    }
    const r = this.wrap.getBoundingClientRect();
    const s = this.tipSide && !this.tipSide.hidden ? this.tipSide : null;
    const vw = r.width;
    const stacked = stackedLayout(window.innerWidth);
    if (s) {
      s.classList.toggle("stacked", stacked);
      s.style.width = stacked && !this.tip.hidden ? `${this.tip.offsetWidth}px` : "";
    }
    const tw = this.tip.hidden ? 0 : this.tip.offsetWidth;
    const th = this.tip.hidden ? 0 : this.tip.offsetHeight;
    const sw = s ? s.offsetWidth : 0;
    const sh = s ? s.offsetHeight : 0;
    // The city screen's panels cover the sides (CITY_FRAME) and the floating top bar covers the
    // top (`this.insets.top`): map tooltips and their side cards stay clear of both.
    const lo = this.cityFrame?.side ?? 4;
    const hi = vw - lo;
    const topLo = Math.max(4, (this.insets?.top ?? 0) + 4);
    const off = this.r3d?.pathEnd?.box ?? null;
    if (this.touch || this.pad) {
      const gap = tw && sw ? 6 : 0;
      const W = stacked ? Math.max(tw, sw) : tw + gap + sw;
      let H = stacked ? th + gap + sh : Math.max(th, sh);
      // Above or below the discs of the path there too, which a finger taps: with no room for all
      // of it, without its reminder boxes, and cut at the bottom (its button is near its top:
      // units.js `showTip`).
      const room = off && this.touch ? Math.max(off[1] - 6 - topLo, r.height - 4 - (off[3] + 6)) : Infinity;
      if (H > room && tw) {
        this.tipSide.classList.add("no-room");
        H = Math.min(th, room);
        if (th > room) {
          this.tip.classList.add("cut");
          this.tip.style.maxHeight = `${room}px`;
        }
      }
      let x = Math.min(this.tipAt.x - W / 2, hi - W);
      let y = Math.min(this.tipAt.y - 28, off ? off[1] - 6 : Infinity) - H;
      if (y < topLo) y = Math.min(Math.max(this.tipAt.y + 36, off ? off[3] + 6 : 0), Math.max(topLo, r.height - H - 4));
      x = Math.max(lo, x);
      y = Math.max(topLo, y);
      // The controller's cursor stays in view: a tooltip over its plot (when there was no room
      // above or below) moves beside it, right or else left, if it fits there.
      const at = this.tipAt;
      const m = 28;
      if (this.pad && x < at.x + m && x + W > at.x - m && y < at.y + m && y + H > at.y - m) {
        if (at.x + 36 + W <= hi) x = at.x + 36;
        else if (at.x - 36 - W >= lo) x = at.x - 36 - W;
      }
      this.tip.style.left = `${x}px`;
      this.tip.style.top = `${y}px`;
      if (s) {
        s.style.left = `${stacked ? x : x + tw + gap}px`;
        s.style.top = `${stacked ? y + th + gap : y}px`;
      }
      return;
    }
    const layout = (x) =>
      tipLayout({
        x: x - lo,
        y: this.tipAt.y - topLo,
        vw: hi - lo + 4,
        vh: Math.max(120, r.height - topLo),
        main: { w: tw, h: th },
        side: s ? { w: sw, h: sh } : null,
        pad: 16,
      });
    let at = layout(this.tipAt.x);
    // The discs at the path's end, on the plot pointed at, stay clear: the tooltip starts to the
    // right of them, or ends to their left, or with room for neither goes below or above them.
    if (off) {
      const right = layout(Math.max(this.tipAt.x, off[2] - 10));
      if (right.main.left + lo > this.tipAt.x) at = right;
      else {
        // (Moved, not laid out anew from there: it could then find room rightwards, over the discs.)
        const W = Math.max(at.main.left + tw, at.side ? at.side.left + sw : 0) - at.main.left;
        const H = Math.max(at.main.top + th, at.side ? at.side.top + sh : 0) - at.main.top;
        let left = off[0] - 6 - W, top = at.main.top + topLo;
        if (left < lo) {
          left = Math.max(lo, Math.min(this.tipAt.x + 16, hi - W));
          if (off[3] + 6 + H <= r.height - 4) top = Math.max(top, off[3] + 6);
          else if (off[1] - 6 - H >= topLo) top = off[1] - 6 - H;
        }
        const dx = left - lo - at.main.left, dy = top - topLo - at.main.top;
        for (const b of [at.main, at.side]) if (b) (b.left += dx), (b.top += dy);
      }
    }
    this.tip.style.left = `${Math.max(lo, at.main.left + lo)}px`;
    this.tip.style.top = `${Math.max(topLo, at.main.top + topLo)}px`;
    if (s && at.side) {
      s.style.left = `${Math.max(lo, at.side.left + lo)}px`;
      s.style.top = `${Math.max(topLo, at.side.top + topLo)}px`;
    }
  }

  /** The tooltip docked in the controller's column `d` (`padDock`): the column's width, under
   *  the selection's card when it fits above End turn, else as low as it fits (up over the card
   *  rather than down over End turn); the reminder boxes under it when they fit too, else not
   *  shown (`no-room`). */
  placeDockedTip(d) {
    const s = this.tipSide.hidden ? null : this.tipSide;
    let y = d.under;
    let th = 0;
    if (!this.tip.hidden) {
      this.tip.classList.add("docked");
      this.tip.style.width = `${d.width}px`;
      this.tip.style.maxHeight = `${Math.max(0, d.bottom - d.top)}px`;
      th = this.tip.offsetHeight;
      // Longer than the column: its end fades out (iso.css).
      this.tip.classList.toggle("cut", this.tip.scrollHeight > this.tip.clientHeight + 1);
      y = d.under + th <= d.bottom ? d.under : Math.max(d.top, d.bottom - th);
      this.tip.style.left = `${d.left}px`;
      this.tip.style.top = `${y}px`;
    }
    if (s) {
      s.classList.add("stacked");
      s.style.width = `${d.width}px`;
      const sy = th ? y + th + 6 : y;
      // (`reminders: false`: the column is not showing them now, whatever the room.)
      const room = d.reminders !== false && sy + s.offsetHeight <= d.bottom;
      s.classList.toggle("no-room", !room);
      if (room) {
        s.style.left = `${d.left}px`;
        s.style.top = `${sy}px`;
      }
    }
  }

  hideTip() {
    this.tip.hidden = true;
    if (this.tipSide) this.tipSide.hidden = true;
  }
}

/** The tooltip of plate mark `hit` (`{kind, city}`, plates.js): its title, its lines in their
 *  colours and its keywords' reminders; null when it says nothing. */
function plateTipNodes(hit) {
  const city = S.cities.get(hit.city);
  if (!city) return null;
  const mine = me()?.player ?? null;
  // A capital's owner's civilization.
  const owner = city.owner === mine ? me() : S.players.get(city.owner);
  const wonderName = city.wonder !== null && city.wonder !== undefined ? dname("TechType", city.wonder) : null;
  const wonderTier = city.wonder_band ? ["I", "II", "III"][Math.min(2, Math.max(0, city.wonder_band - 1))] : null;
  const wonderInfo = city.wonder !== null && city.wonder !== undefined ? S.data?.tables?.TechType?.[city.wonder] : null;
  const wonderHelp = wonderInfo?.help ? wonderInfo.help.replace(/\[[^\]]*\]/g, " ").replace(/\s+/g, " ").trim() : null;
  const tip = plateTip(hit.kind, city, {
    civ: owner?.civ !== null && owner?.civ !== undefined ? dname("CivilizationType", owner.civ) : null,
    wonderName,
    wonderTier,
    wonderHelp,
  });
  if (!tip) return null;
  const div = (cls, text, colour) => {
    const e = Object.assign(document.createElement("div"), { className: cls, textContent: text });
    if (colour) e.style.color = colour;
    return e;
  };
  const tables = S.data?.tables ?? {};
  const reminders = tip.reminders
    .map((r) => {
      const k = (tables.KeywordType ?? []).find((x) => x.type === r.keyword);
      return k?.reminder ? { key: k.type, name: k.name, text: k.reminder } : null;
    })
    .filter(Boolean);
  return [div("tip-title", tip.title), ...tip.lines.map((l) => div("tip-plate", l.text, l.colour)), remindersNode(reminders)].filter(Boolean);
}

/** The minimap's mark of a ritual under way at (`cx`, `cy`): a dark halo, a deep violet ring of
 *  radius `r` and a light violet diamond inside it; `dpr` the line unit. */
function drawMiniRitual(g, cx, cy, r, dpr) {
  g.save();
  g.beginPath();
  g.arc(cx, cy, r + 1.5 * dpr, 0, Math.PI * 2);
  g.fillStyle = "rgba(8,4,18,0.7)";
  g.fill();
  g.beginPath();
  g.arc(cx, cy, r, 0, Math.PI * 2);
  g.strokeStyle = RITUAL_RING;
  g.lineWidth = Math.max(1.5, 2 * dpr);
  g.stroke();
  const d = r * 0.6;
  g.beginPath();
  g.moveTo(cx, cy - d);
  g.lineTo(cx + d, cy);
  g.lineTo(cx, cy + d);
  g.lineTo(cx - d, cy);
  g.closePath();
  g.fillStyle = RITUAL_CORE;
  g.fill();
  g.strokeStyle = "#12061e";
  g.lineWidth = Math.max(1, dpr);
  g.stroke();
  g.restore();
}

/** The minimap's background (the unrevealed world): the HD-2D map's cloud sea (r3d/map3d.js
 *  CLOUD), its violet-grey body softly mottled toward its puffs and hollows -- a tile of value noise
 *  on a lattice that wraps, so the pattern repeats without a seam. */
let unchartedPattern = null;
function uncharted(g) {
  if (unchartedPattern) return unchartedPattern;
  // (Broad and low in contrast: at 8 px a cell the tile's repeat read as a pattern of dots.)
  const N = 160, L = 5;
  const t = document.createElement("canvas");
  t.width = N;
  t.height = N;
  const tg = t.getContext("2d");
  const img = tg.createImageData(N, N);
  const hash = (x, y, P = L) => {
    let h = (((x % P) + P) % P) * 374761393 + (((y % P) + P) % P) * 668265263 + P * 97;
    h = Math.imul(h ^ (h >>> 13), 1274126177);
    return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
  };
  const sm = (f) => f * f * (3 - 2 * f);
  const noise = (u, v, P = L) => {
    const x = Math.floor(u), y = Math.floor(v), fx = sm(u - x), fy = sm(v - y);
    const a = hash(x, y, P) + (hash(x + 1, y, P) - hash(x, y, P)) * fx;
    const b = hash(x, y + 1, P) + (hash(x + 1, y + 1, P) - hash(x, y + 1, P)) * fx;
    return a + (b - a) * fy;
  };
  const lo = [0x5a, 0x52, 0x60], mid = [0x70, 0x67, 0x76], hi = [0x8c, 0x83, 0x91];
  for (let y = 0; y < N; y++) {
    for (let x = 0; x < N; x++) {
      const u = (x / N) * L, v = (y / N) * L;
      // (The finer octave on a lattice of its own period: the tile still wraps.)
      const n = noise(u, v) * 0.65 + noise(u * 2, v * 2, L * 2) * 0.35;
      const k = Math.max(-1, Math.min(1, (n - 0.5) * 1.9));
      const to = k > 0 ? hi : lo;
      const o = (y * N + x) * 4;
      for (let c = 0; c < 3; c++) img.data[o + c] = Math.round(mid[c] + (to[c] - mid[c]) * Math.abs(k));
      img.data[o + 3] = 255;
    }
  }
  tg.putImageData(img, 0, 0);
  unchartedPattern = g.createPattern(t, "repeat") ?? "#706776";
  return unchartedPattern;
}

function roundRect(g, x, y, w, h, r) {
  g.beginPath();
  g.moveTo(x + r, y);
  g.arcTo(x + w, y, x + w, y + h, r);
  g.arcTo(x + w, y + h, x, y + h, r);
  g.arcTo(x, y + h, x, y, r);
  g.arcTo(x, y, x + w, y, r);
  g.closePath();
}
