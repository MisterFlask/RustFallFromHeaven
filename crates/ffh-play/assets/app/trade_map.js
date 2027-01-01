// The Trade screen's map (trade.js `openTradeScreen`; docs/HUMAN.md, "Trade"): a chart of the land
// your trade crosses, drawn from the tiles you have revealed (coasts, terrain, peaks, hills, woods
// and borders) with the routes on it. Each route is a line along its path with a tag of its pay (a
// button: it picks the route, as its line does), its cities named, and its caravans where they are.
//
// The ground is a canvas, drawn again only when the map or the size changes; the lines are SVG and
// the tags elements over it. The geometry is trade_chart.js (tested).

import { S, tname, me, isBarbarian } from "./state.js";
import { h } from "./dom.js";
import * as T from "./tiles.js";
import { isoSkin, isoIconFor, unitFigure } from "./isoui.js";
import { OWN_COLOR } from "./linedraw.js";
import { payText, routeTone } from "./trade_view.js";
import { frameOf, outlines, straight, jitter, rounded, routeLines, along, placeLabels } from "./trade_chart.js";

const SVG = "http://www.w3.org/2000/svg";

function svg(tag, attrs, ...children) {
  const el = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) if (v !== null && v !== undefined) el.setAttribute(k, v);
  el.append(...children);
  return el;
}

const rgb = (css) => {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(css);
  if (m) return m.slice(1).map((v) => parseInt(v, 16));
  return (/(\d+)\D+(\d+)\D+(\d+)/.exec(css) ?? [0, 128, 128, 128]).slice(1, 4).map(Number);
};
const mix = (a, b, k) => a.map((v, i) => v + (b[i] - v) * k);
const colorOf = (owner) => T.playerColor(owner, isBarbarian(owner));
const dark = (css) => rgb(css).reduce((t, v, i) => t + v * [0.3, 0.59, 0.11][i], 0) < 120;

// ---------------------------------------------------------------------------------------------
// The ground

const WOODS = { FEATURE_FOREST: "#2f5a34", FEATURE_FOREST_ANCIENT: "#234a2c", FEATURE_FOREST_NEW: "#4f7a3c", FEATURE_JUNGLE: "#2c5c2c", FEATURE_FOREST_BURNT: "#4a3a2c" };
const WATER = new Set(["TERRAIN_COAST", "TERRAIN_OCEAN", "TERRAIN_SHALLOWS"]);
/** The paper's tint: every land colour leans to it, so that the lines and tags stand out. */
const PAPER = [146, 126, 88];

/** Draws the ground of `frame` on `canvas` (`W` by `H` CSS px at `dpr`). */
function drawGround(canvas, map, frame, W, H, dpr) {
  canvas.width = Math.round(W * dpr);
  canvas.height = Math.round(H * dpr);
  const g = canvas.getContext("2d");
  g.scale(dpr, dpr);
  const { s } = frame;
  // The cells of the picture and two beyond its edges: the outlines close out of sight.
  const i0 = Math.floor(frame.x0) - 2;
  const j1 = Math.ceil(frame.y0 + frame.h) + 1;
  const cols = Math.ceil(frame.w) + 5;
  const rows = Math.ceil(frame.h) + 5;
  const index = (i, j) => {
    const x = map.wrap_x ? (((i0 + i) % map.w) + map.w) % map.w : i0 + i;
    const y = j1 - j;
    return x < 0 || x >= map.w || y < 0 || y >= map.h ? -1 : y * map.w + x;
  };
  const cells = [];
  for (let j = 0; j < rows; j++) {
    for (let i = 0; i < cols; i++) {
      const k = index(i, j);
      if (k < 0 || !map.vis[k]) {
        cells.push(null);
        continue;
      }
      const terrain = tname("TerrainType", map.terrain[k]);
      const plot = tname("PlotType", map.plot_type[k]);
      cells.push({ land: plot !== "PLOT_OCEAN" && !WATER.has(terrain), plot, terrain, feature: tname("FeatureType", map.feature[k]), owner: map.owner[k] });
    }
  }
  const at = (i, j) => (i < 0 || j < 0 || i >= cols || j >= rows ? null : cells[j * cols + i]);
  const ox = (i0 - frame.x0) * s;
  const oy = (frame.y0 + frame.h - (j1 + 1)) * s;
  // A closed curve through the middles of the outline's steps; its corners lean a little.
  const shape = (inside) => {
    const p = new Path2D();
    for (const loop of outlines(cols, rows, inside)) {
      const v = loop.map(([a, b]) => [ox + (a + (jitter(a + i0, j1 - b, 1) - 0.5) * 0.42) * s, oy + (b + (jitter(a + i0, j1 - b, 2) - 0.5) * 0.42) * s]);
      const half = (a, b) => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      p.moveTo(...half(v.at(-1), v[0]));
      v.forEach((c, n) => p.quadraticCurveTo(...c, ...half(c, v[(n + 1) % v.length])));
      p.closePath();
    }
    return p;
  };
  // The colours of the cells where `take`, spread over the picture without the tiles' edges; a cell
  // left out takes its neighbours' colour, so that no edge darkens.
  const wash = (take, color) => {
    const c = document.createElement("canvas");
    c.width = cols;
    c.height = rows;
    const cg = c.getContext("2d");
    const img = cg.createImageData(cols, rows);
    const cs = cells.map((x) => (x && take(x) ? color(x) : null));
    for (let j = 0; j < rows; j++) {
      for (let i = 0; i < cols; i++) {
        let v = cs[j * cols + i];
        if (!v) {
          const near = [];
          for (let b = Math.max(0, j - 1); b <= Math.min(rows - 1, j + 1); b++) for (let a = Math.max(0, i - 1); a <= Math.min(cols - 1, i + 1); a++) if (cs[b * cols + a]) near.push(cs[b * cols + a]);
          if (!near.length) continue;
          v = [0, 1, 2].map((n) => near.reduce((t, q) => t + q[n], 0) / near.length);
        }
        img.data.set([...v.map(Math.round), 255], (j * cols + i) * 4);
      }
    }
    cg.putImageData(img, 0, 0);
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = "high";
    g.drawImage(c, ox, oy, cols * s, rows * s);
  };

  g.fillStyle = "#0b1120";
  g.fillRect(0, 0, W, H);
  const known = shape((i, j) => !!at(i, j));
  const land = shape((i, j) => !!at(i, j)?.land);
  g.save();
  g.clip(known, "evenodd");
  wash((c) => !c.land, (c) => mix(rgb(T.terrainColor(c.terrain)), [18, 38, 62], 0.55));
  // The water-lines round the coasts.
  g.lineJoin = "round";
  for (const [w, a] of [[1.3, 0.07], [0.8, 0.09], [0.36, 0.14]]) {
    g.lineWidth = Math.min(w * s, w * 26);
    g.strokeStyle = `rgba(170, 214, 232, ${a})`;
    g.stroke(land);
  }
  g.save();
  g.clip(land, "evenodd");
  wash((c) => c.land, (c) => mix(rgb(T.terrainColor(c.terrain)), PAPER, 0.42).map((v) => v * 0.8));
  // The borders: a band of the owner's colour inside them.
  for (const owner of new Set(cells.filter((c) => c?.land && c.owner >= 0).map((c) => c.owner))) {
    const realm = shape((i, j) => at(i, j)?.land && at(i, j).owner === owner);
    g.save();
    g.clip(realm, "evenodd");
    const c = colorOf(owner);
    g.globalAlpha = 0.14;
    g.fillStyle = c;
    g.fill(realm, "evenodd");
    g.globalAlpha = 0.8;
    g.lineWidth = Math.max(3, Math.min(5, s * 0.3));
    g.strokeStyle = c;
    g.stroke(realm);
    g.restore();
  }
  g.restore();
  g.lineWidth = Math.max(1, Math.min(1.8, s * 0.08));
  g.strokeStyle = "#0a0d16";
  g.stroke(land);
  // Peaks, hills and woods.
  const r = Math.max(s, 7);
  for (let j = 0; j < rows; j++) {
    for (let i = 0; i < cols; i++) {
      const c = at(i, j);
      if (!c?.land) continue;
      const x = ox + (i + 0.5 + (jitter(i + i0, j1 - j, 3) - 0.5) * 0.2) * s;
      const y = oy + (j + 0.5 + (jitter(i + i0, j1 - j, 4) - 0.5) * 0.2) * s;
      if (c.plot === "PLOT_PEAK") peak(g, x, y, r);
      else if (WOODS[c.feature]) {
        for (let n = 0; n < (s < 12 ? 1 : 3); n++) tree(g, x + (jitter(i + i0, j1 - j, 5 + n) - 0.5) * 0.7 * s, y + (n - 1) * 0.24 * s, r * 0.2, WOODS[c.feature]);
      } else if (c.plot === "PLOT_HILLS") hill(g, x, y, r);
    }
  }
  g.restore();
  // The edge of the known world, and the paper's shade toward the frame.
  g.strokeStyle = "rgba(217, 178, 92, 0.22)";
  g.lineWidth = 1;
  g.stroke(known);
  const shade = g.createRadialGradient(W / 2, H / 2, Math.min(W, H) * 0.45, W / 2, H / 2, Math.hypot(W, H) * 0.55);
  shade.addColorStop(0, "rgba(6, 9, 18, 0)");
  shade.addColorStop(1, "rgba(6, 9, 18, 0.5)");
  g.fillStyle = shade;
  g.fillRect(0, 0, W, H);
}

function peak(g, x, y, r) {
  const [w, t, b] = [r * 0.46, y - r * 0.42, y + r * 0.34];
  const half = (side, color) => {
    g.beginPath();
    g.moveTo(x, t);
    g.lineTo(x + side * w, b);
    g.lineTo(x + side * w * 0.1, b);
    g.closePath();
    g.fillStyle = color;
    g.fill();
  };
  half(-1, "#b9b1a2");
  half(1, "#5d5750");
  g.beginPath();
  g.moveTo(x - w, b);
  g.lineTo(x, t);
  g.lineTo(x + w, b);
  g.strokeStyle = "rgba(20, 16, 14, 0.75)";
  g.lineWidth = Math.max(0.8, r * 0.05);
  g.stroke();
}

function hill(g, x, y, r) {
  g.beginPath();
  g.arc(x, y + r * 0.2, r * 0.26, Math.PI * 1.08, Math.PI * 1.92);
  g.strokeStyle = "rgba(36, 26, 16, 0.55)";
  g.lineWidth = Math.max(0.9, r * 0.06);
  g.stroke();
}

function tree(g, x, y, r, color) {
  g.beginPath();
  g.arc(x, y, r, 0, Math.PI * 2);
  g.fillStyle = color;
  g.fill();
  g.strokeStyle = "rgba(10, 20, 12, 0.6)";
  g.lineWidth = Math.max(0.6, r * 0.22);
  g.stroke();
}

// ---------------------------------------------------------------------------------------------
// The map

/** The routes the map shows, of the view's `trade`: yours, then others' into your cities. */
export function chartRoutes(trade) {
  return [...(trade?.routes ?? []).map((r) => ({ ...r, mine: true })), ...(trade?.into ?? []).map((r) => ({ ...r, mine: false }))];
}

/** A route's line colour: yours the interface's vellum, another's its owner's, a dark one lightened
 *  to show on the map and on the panel. */
export function routeColor(r) {
  if (r.mine) return OWN_COLOR;
  const c = colorOf(r.owner);
  return dark(c) ? `rgb(${mix(rgb(c), [255, 255, 255], 0.45).map(Math.round).join(", ")})` : c;
}

/**
 * The map: `{el, update(selected)}`. `onPick(id)` when a route's line or tag is chosen; `update`
 * draws the view's trade with route `selected` raised.
 */
export function tradeMap(onPick) {
  const ground = h("canvas", { "aria-hidden": "true" });
  const lines = svg("svg", { class: "tm-lines", "aria-hidden": "true" });
  const marks = h("div.tm-marks");
  const el = h("div.trade-map", { role: "group", "aria-label": "Trade routes" }, ground, lines, marks);
  let selected = null;
  let drawn = "";

  const draw = () => {
    const [W, H] = [el.clientWidth, el.clientHeight];
    const map = S.map;
    if (!W || !H || !map) return;
    const routes = chartRoutes(S.view?.trade).map((r) => ({ ...r, segments: pathOf(r, map) }));
    const mine = me()?.player;
    const cities = [...S.cities.values()];
    const ends = new Set(routes.flatMap((r) => [r.origin, r.destination]).filter((c) => c.id !== null).map((c) => c.id));
    const points = [...routes.flatMap((r) => r.segments.flat()), ...cities.filter((c) => (routes.length ? ends.has(c.id) : c.owner === mine)).map((c) => [c.x, c.y])];
    const frame = frameOf(points, map, W, H);
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    const key = [map.map_rev, S.view?.turn, W, H, dpr, frame.x0, frame.y0, frame.s].join();
    if (key !== drawn) {
      drawGround(ground, map, frame, W, H, dpr);
      drawn = key;
    }
    el.classList.toggle("small", Math.min(W, H) < 420);
    const inside = (p) => p.x > -8 && p.y > -8 && p.x < W + 8 && p.y < H + 8;

    // The lines, the chosen route's last (on top).
    const curves = routeLines(routes, frame);
    const order = [...routes].sort((a, b) => (a.id === selected) - (b.id === selected));
    lines.setAttribute("viewBox", `0 0 ${W} ${H}`);
    lines.replaceChildren(
      ...order.map((r) => {
        const d = curves.get(r.id).map((l) => `M${rounded(l).map((p) => `${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join("L")}`).join("");
        const g = svg("g", { class: `tm-route ${toneOf(r)}${r.id === selected ? " on" : ""}`, style: `--route: ${routeColor(r)}` }, ...["glow", "case", "line", "hit"].map((c) => svg("path", { class: c, d })));
        g.addEventListener("click", () => onPick(r.id));
        return g;
      }),
    );

    // The marks: cities, caravans, then the labels where there is room.
    const focus = document.activeElement?.closest?.(".tm-pay")?.dataset.route ?? null;
    marks.replaceChildren();
    const taken = [];
    const put = (node, x, y) => {
      node.style.left = `${Math.round(x)}px`;
      node.style.top = `${Math.round(y)}px`;
      marks.append(node);
      return node;
    };
    const labels = [];
    for (const c of cities.sort((a, b) => ends.has(b.id) - ends.has(a.id) || (b.owner === mine) - (a.owner === mine))) {
      const p = frame.at(c.x, c.y);
      if (!inside(p)) continue;
      const end = ends.has(c.id);
      const color = colorOf(c.owner);
      put(h(`span.tm-city${end ? ".end" : ""}${dark(color) ? ".dark" : ""}`, { style: { backgroundColor: color } }, end ? String(c.size ?? "") : ""), p.x, p.y);
      const d = end ? 24 : 10;
      taken.push({ x: p.x - d / 2, y: p.y - d / 2, w: d, h: d });
      const node = h(`span.tm-name${end ? ".end" : ""}`, c.name);
      labels.push({ node, end, p, d });
    }
    // The caravans on a tile stand side by side, over the city where there is one.
    const carts = new Map();
    for (const r of routes) {
      for (const c of caravansOf(r)) {
        const k = `${c.x},${c.y}`;
        if (!carts.has(k)) carts.set(k, []);
        carts.get(k).push({ r, unit: c.unit, x: c.x, y: c.y });
      }
    }
    const small = frame.s < 16;
    const cart = small ? 20 : 26;
    for (const list of carts.values()) {
      const p = frame.at(list[0].x, list[0].y);
      if (!inside(p)) continue;
      const up = cities.some((c) => c.x === list[0].x && c.y === list[0].y) ? cart / 2 + 14 : 0;
      list.forEach((c, n) => {
        const u = S.units.get(c.unit);
        const fig = isoSkin() && u ? unitFigure(u.art ?? u.type, u.owner, cart - 7, cart - 4) : null;
        const x = p.x + (n - (list.length - 1) / 2) * (cart + 1);
        put(h(`span.tm-caravan${small ? ".small" : ""}${c.r.id === selected ? ".on" : ""}`, { style: { borderColor: routeColor(c.r) }, "aria-hidden": "true" }, fig), x, p.y - up);
        taken.push({ x: x - cart / 2, y: p.y - up - cart / 2, w: cart, h: cart });
      });
    }
    // (In the routes' order, whichever is picked: a tag stays where it is when it is chosen.)
    const tags = routes.map((r) => ({ r, node: tag(r) }));
    for (const t of tags) marks.append(t.node);
    for (const l of labels) marks.append(l.node);
    const size = (n) => ({ w: n.offsetWidth, h: n.offsetHeight });
    const beside = ({ p, d, node }) => {
      const { w, h: t } = size(node);
      const [dx, dy] = [d / 2 + w / 2 + 3, d / 2 + t / 2 + 1];
      return [[0, dy], [dx, 0], [-dx, 0], [0, -dy], [dx * 0.8, dy], [-dx * 0.8, dy]].map(([a, b]) => ({ x: p.x + a, y: p.y + b }));
    };
    const spots = (r) => {
      const on = curves.get(r.id);
      const list = [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74, 0.18, 0.82].map((f) => along(on, f)).filter(Boolean);
      if (!list.length) {
        const c = [r.destination, r.origin].find((e) => e.x !== null);
        return c ? [frame.at(c.x, c.y)].map((p) => ({ x: p.x, y: p.y - 30 })) : [{ x: W / 2, y: H / 2 }];
      }
      // On the line; where that is crowded, just off it.
      return [...list, ...[24, 46].flatMap((d) => list.flatMap((p) => [{ x: p.x, y: p.y - d }, { x: p.x, y: p.y + d }]))];
    };
    const named = labels.filter((l) => l.end);
    const others = labels.filter((l) => !l.end);
    const items = [
      ...named.map((l) => ({ node: l.node, ...size(l.node), spots: beside(l) })),
      ...tags.map((t) => ({ node: t.node, ...size(t.node), spots: spots(t.r) })),
      ...others.map((l) => ({ node: l.node, ...size(l.node), spots: beside(l), optional: true })),
    ];
    placeLabels(items, taken, W, H).forEach((b, i) => {
      if (!b) return items[i].node.remove();
      items[i].node.style.left = `${Math.round(b.x)}px`;
      items[i].node.style.top = `${Math.round(b.y)}px`;
    });
    if (focus !== null) marks.querySelector(`.tm-pay[data-route="${focus}"]`)?.focus({ preventScroll: true });
  };

  const tag = (r) => {
    const lost = (r.caravans ?? []).filter((c) => c.state === "lost").length;
    const what = r.open ? `${payText(r.pay_x100)} per turn` : "Closed";
    const name = (r.title ?? r.text).replace(/\.$/, "");
    return h(
      `button.tm-pay.${toneOf(r)}${r.id === selected ? ".on" : ""}`,
      { type: "button", "data-route": r.id, "aria-pressed": String(r.id === selected), "aria-label": `${name}: ${what}${lost ? `, ${lost} caravan${lost > 1 ? "s" : ""} lost` : ""}`, title: name, style: { borderColor: r.open ? routeColor(r) : "" }, onclick: () => onPick(r.id) },
      r.open ? [isoSkin() ? isoIconFor("icon8/commerce") : null, payText(r.pay_x100)] : "Closed",
      r.open && lost ? h("span.tm-lost", `${lost} lost`) : null,
    );
  };

  new ResizeObserver(draw).observe(el);
  return {
    el,
    update(id) {
      selected = id;
      draw();
    },
  };
}

/** A route's tone on the map: as its card's (trade_view.js), another's "into" while open. */
function toneOf(r) {
  return r.mine || !r.open ? routeTone(r) : "into";
}

/** A route's path over the tiles you have revealed, else the straight line between its cities. */
function pathOf(r, map) {
  if (r.segments?.length) return r.segments;
  const ends = [r.origin, r.destination].filter((c) => c.x !== null && c.x !== undefined);
  return ends.length === 2 ? [straight([ends[0].x, ends[0].y], [ends[1].x, ends[1].y], map)] : [];
}

/** A route's caravans on the map: yours from the view, another's the ones you see. */
function caravansOf(r) {
  if (r.mine) return (r.caravans ?? []).filter((c) => c.unit !== null && c.x !== null);
  return [...S.units.values()].filter((u) => u.caravan?.route === r.id).map((u) => ({ unit: u.id, x: u.x, y: u.y }));
}
