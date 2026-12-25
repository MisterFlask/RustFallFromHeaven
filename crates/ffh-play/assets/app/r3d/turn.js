// The map's heading: which way the camera of the 3D renderer (and so the HD-2D map) looks, in
// quarter turns clockwise from north (0 north, 1 east, 2 south, 3 west; docs/HD2D.md section 9).
//
// The renderer's world is built to be seen from one side: the towns' paintings, the garrisons at
// their gates, the woods thinned in front of what stands behind them, the hills' faces and the sun
// all take the camera to look along +y. So the camera does not turn: the renderer is given the map
// turned the other way, and dresses it for the side it is now seen from. This module is the whole
// boundary. Outside r3d/ every coordinate is the game's; inside, every one is turned:
//
// - `TS` stands for the client's state `S` in the renderer's modules, `turnedView(view)` for the
//   MapView: the same objects with their places turned (at heading 0, the very same objects);
// - Map3D turns what it is asked (`plotTo`, `pointTo`) and what it answers (`plotFrom`, `stepFrom`).
//
// A map that wraps east-west would wrap north-south once turned a quarter, which the renderer does
// not draw. Facing east or west it is cut open instead, along a column out of view (`cut`), and cut
// again before the view reaches it (Map3D.syncCut); no zoom shows more than the world (Map3D.zooms).
//
// The land is the game's, whichever side it is seen from and wherever it is cut: its noise, its
// rivers' courses and what is rolled for a plot go by the game's plots (`turned`, world.js setFrame).

import { S } from "../state.js";

/** The heading in force. `w`, `h`: the size of the game's map; `cut`: the game's column (facing
 *  east; counted from the east edge facing west) at the turned map's near edge. */
export const turn = { dir: 0, cut: 0, w: 1, h: 1 };

/** What was turned under the heading in force, by what it was turned from. */
let memo = new WeakMap();

/** Sets the heading and the cut for a map of `map`'s size; true when either changed. */
export function setTurn(dir, cut, map) {
  const c = dir % 2 && map.wrap_x ? mod(Math.round(cut), map.w) : 0;
  if (turn.dir === dir && turn.cut === c && turn.w === map.w && turn.h === map.h) return false;
  Object.assign(turn, { dir, cut: c, w: map.w, h: map.h });
  memo = new WeakMap();
  return true;
}

const mod = (v, n) => ((v % n) + n) % n;

/** Plot (x, y) of the game's map on the turned one. */
export function plotTo(x, y) {
  const { dir, cut, w, h } = turn;
  if (dir === 1) return [h - 1 - y, cut ? mod(x - cut, w) : x];
  if (dir === 2) return [w - 1 - x, h - 1 - y];
  if (dir === 3) return [y, cut ? mod(w - 1 - x - cut, w) : w - 1 - x];
  return [x, y];
}

/** The game's plot at (x, y) of the turned map. */
export function plotFrom(x, y) {
  const { dir, cut, w, h } = turn;
  if (dir === 1) return [cut ? mod(y + cut, w) : y, h - 1 - x];
  if (dir === 2) return [w - 1 - x, h - 1 - y];
  if (dir === 3) return [cut ? mod(w - 1 - y - cut, w) : w - 1 - y, x];
  return [x, y];
}

/** Map point (x, y) (a plot covers [x, x + 1)) on the turned map. */
export function pointTo(x, y) {
  const { dir, cut, w, h } = turn;
  // (With a cut the map wraps: a camera past the seam is on the map.)
  const wraps = cut !== 0 || S.map?.wrap_x;
  if (dir === 1) return [h - y, wraps ? mod(x - cut, w) : x];
  if (dir === 2) return [w - x, h - y];
  if (dir === 3) return [y, wraps ? mod(w - x - cut, w) : w - x];
  return [x, y];
}

/** The game's step for a step (dx, dy) on the turned map (dx to the view's right, dy away). */
export function stepFrom(dx, dy, dir = turn.dir) {
  if (dir === 1) return [dy, -dx];
  if (dir === 2) return [-dx, -dy];
  if (dir === 3) return [-dy, dx];
  return [dx, dy];
}

/** The step on the turned map for the game's step (dx, dy). */
export const stepTo = (dx, dy, dir = turn.dir) => stepFrom(dx, dy, (4 - dir) % 4);

/** The heading as the shaders' uniforms (shaders.js uFace, uAlong): the game's column at a turned
 *  point is its place along the game's rows by a sign and an offset. */
export function heading() {
  const { dir, cut } = turn;
  // (The map's own width: `turn` has none before the first turn.)
  const w = S.map?.w ?? turn.w;
  const off = [0, cut, w, w - cut][dir];
  return { uFace: dir, uAlong: [dir > 1 ? -1 : 1, off, w, S.map?.wrap_x ? 1 : 0] };
}

/** `f(o)`, once for each object `o` while the heading holds. */
function once(o, f) {
  if (!o || typeof o !== "object") return o;
  let t = memo.get(o);
  if (!t) memo.set(o, (t = f(o)));
  return t;
}

/** A thing with a place (`x`, `y`: a plot), turned. */
const placed = (o) => once(o, () => {
  if (typeof o.x !== "number" || typeof o.y !== "number") return o;
  const [x, y] = plotTo(o.x, o.y);
  return { ...o, x, y };
});
const pairs = (list) => (Array.isArray(list) ? list.map(([x, y]) => plotTo(x, y)) : list);
/** Lists of plots, each a line across the map (trade routes, lanes). */
export const turnedLines = (lines) => (turn.dir && lines ? lines.map(pairs) : lines);

/** The `map` reply turned: its layers a value a plot, its rivers on the turned plots' own south
 *  (bit 1) and east (bit 2) edges. `cut_y`: the map goes on over its north edge (it was cut).
 *  `turned`: the game's map, each plot's index on it, the heading and the cut, for the world's
 *  shape and its rolls, which belong to the game's plots (world.js). */
export function turnedMap(map) {
  if (!turn.dir || !map) return map;
  return once(map, () => {
    const { w, h } = map;
    const n = w * h;
    const tw = turn.dir % 2 ? h : w, th = turn.dir % 2 ? w : h;
    const from = new Int32Array(n);
    for (let y = 0; y < th; y++) {
      for (let x = 0; x < tw; x++) {
        const [gx, gy] = plotFrom(x, y);
        from[y * tw + x] = gy * w + gx;
      }
    }
    const out = { ...map, w: tw, h: th, turned: { game: map, from, dir: turn.dir, cut: turn.cut } };
    if (turn.dir % 2) Object.assign(out, { wrap_x: !!map.wrap_y, wrap_y: false, cut_y: !!map.wrap_x });
    for (const [k, v] of Object.entries(map)) {
      if ((!Array.isArray(v) && !ArrayBuffer.isView(v)) || v.length !== n) continue;
      const t = ArrayBuffer.isView(v) ? new v.constructor(n) : new Array(n);
      for (let i = 0; i < n; i++) t[i] = v[from[i]];
      out[k] = t;
    }
    if (map.river) out.river = turnedRivers(map, from);
    return out;
  });
}

/** Each plot of the turned map's river bits: an edge of a turned plot is another edge of the game's
 *  plot, and a plot's north and west edges are kept by its neighbours. */
function turnedRivers(map, from) {
  const { w, h, river } = map;
  const bit = (x, y, b) => {
    if (map.wrap_x) x = mod(x, w);
    if (map.wrap_y) y = mod(y, h);
    if (x < 0 || y < 0 || x >= w || y >= h) return false;
    const r = river[y * w + x];
    return r > 0 && (r & b) !== 0;
  };
  const edge = {
    south: (x, y) => bit(x, y, 1),
    east: (x, y) => bit(x, y, 2),
    north: (x, y) => bit(x, y + 1, 1),
    west: (x, y) => bit(x - 1, y, 2),
  };
  // The game's edges at the bottom and the right of the view.
  const [near, right] = [null, ["west", "south"], ["north", "west"], ["east", "north"]][turn.dir];
  return Array.from(from, (i) => {
    const x = i % w, y = (i - x) / w;
    const v = (edge[near](x, y) ? 1 : 0) | (edge[right](x, y) ? 2 : 0);
    return v || Math.min(0, river[i]);
  });
}

const turnedList = (list) => once(list, () => list.map(placed));

function turnedGameView(view) {
  if (!turn.dir || !view) return view;
  return once(view, () => {
    const out = { ...view };
    for (const k of ["units", "cities", "seas", "delves"]) if (Array.isArray(view[k])) out[k] = turnedList(view[k]);
    if (Array.isArray(view.area_effects)) out.area_effects = view.area_effects.map((e) => ({ ...placed(e), plots: pairs(e.plots) }));
    if (Array.isArray(view.outpost_lanes)) out.outpost_lanes = view.outpost_lanes.map((l) => ({ ...l, segments: turnedLines(l.segments), cut_segments: turnedLines(l.cut_segments), cut: placed(l.cut) }));
    return out;
  });
}

const byId = (m) => once(m, () => new Map([...m].map(([id, o]) => [id, placed(o)])));

/** The client's state as the renderer sees it. */
export const TS = {
  get map() {
    return turnedMap(S.map);
  },
  get view() {
    return turnedGameView(S.view);
  },
  get units() {
    return turn.dir ? byId(S.units) : S.units;
  },
  get cities() {
    return turn.dir ? byId(S.cities) : S.cities;
  },
  get unitsAt() {
    if (!turn.dir) return S.unitsAt;
    return once(S.unitsAt, () => new Map([...S.unitsAt.values()].map((us) => [plotTo(us[0].x, us[0].y).join(","), us.map(placed)])));
  },
  get sel() {
    return turn.dir ? placed(S.sel) : S.sel;
  },
  get data() {
    return S.data;
  },
  get players() {
    return S.players;
  },
  get groups() {
    return S.groups;
  },
};

/** The units on plot (x, y) of the turned map (state.js `unitsAt`). */
export function unitsAt(x, y) {
  return TS.unitsAt.get(`${x},${y}`) ?? [];
}

function turnedOverlay(o) {
  const out = { ...o };
  // (Changed in place by the MapView: turned at each reading, their contents once.)
  for (const k of ["hover", "sel", "plan"]) if (o[k]) out[k] = { ...o[k], ...at(o[k]) };
  if (Array.isArray(o.targets)) out.targets = pairs(o.targets);
  if (Array.isArray(o.waypoints)) out.waypoints = pairs(o.waypoints);
  if (o.reach) out.reach = once(o.reach, (r) => ({ ...r, ...at(r), plots: pairs(r.plots), attacks: pairs(r.attacks) }));
  if (o.path?.nodes) out.path = once(o.path, (p) => ({ ...p, nodes: p.nodes.map((n) => ({ ...n, ...at(n) })) }));
  if (o.city?.plots) out.city = once(o.city, (c) => ({ ...c, plots: c.plots.map((p) => ({ ...p, ...at(p) })) }));
  return out;
}

function at(o) {
  if (typeof o.x !== "number") return {};
  const [x, y] = plotTo(o.x, o.y);
  return { x, y };
}

/** The MapView as the renderer sees it: its map, camera, overlay and opening camp turned; the rest,
 *  and what is set or called on it, its own. */
export function turnedView(view) {
  const bound = new Map();
  return new Proxy(view, {
    get(v, k) {
      const x = v[k];
      if (typeof x === "function") {
        let f = bound.get(k);
        if (f?.of !== x) bound.set(k, (f = { of: x, call: x.bind(v) }));
        return f.call;
      }
      if (!turn.dir || !x) return x;
      if (k === "map") return turnedMap(x);
      if (k === "overlay") return turnedOverlay(x);
      if (k === "opening") return placed(x);
      if (k === "cam") {
        const [cx, cy] = pointTo(x.cx, x.cy);
        return { ...x, cx, cy };
      }
      return x;
    },
    set(v, k, x) {
      v[k] = x;
      return true;
    },
  });
}
