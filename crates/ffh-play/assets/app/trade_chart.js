// The Trade screen's map (trade_map.js; docs/HUMAN.md, "Trade"): its geometry. The part of the world
// it shows, the coasts and borders traced from the tiles and rounded, the routes' curves (side by
// side where they share a road) and where each label stands. Pure: no DOM and no state, so the node
// tests read it.

const mod = (a, n) => ((a % n) + n) % n;

/** The column a wrapping map is cut at so that the columns `xs` stand together: the one after their
 *  widest gap. 0 on a map that does not wrap. */
export function seamColumn(xs, map) {
  if (!map?.wrap_x || !xs.length) return 0;
  const s = [...new Set(xs.map((x) => mod(x, map.w)))].sort((a, b) => a - b);
  let best = s[0];
  let gap = s[0] + map.w - s.at(-1);
  for (let i = 1; i < s.length; i++) {
    if (s[i] - s[i - 1] > gap) {
      gap = s[i] - s[i - 1];
      best = s[i];
    }
  }
  return best;
}

/**
 * The part of the map that holds every tile of `points` (`[[x, y]]`) in a picture `W` by `H` px:
 * `{x0, y0, w, h, s, wrap, col(x), at(x, y)}`, in tiles (`x0`, `y0` the left and lower edge) with `s`
 * px a tile, `wrap` the columns round the world. `pad` tiles of margin, at least `min` tiles across the wider side. `col` is a map column's
 * place in the frame, `at` a tile's centre in px.
 */
export function frameOf(points, map, W, H, { pad = 2.5, min = 20 } = {}) {
  const cut = seamColumn(points.map((p) => p[0]), map);
  const near = (x) => (map.wrap_x ? mod(x - cut, map.w) + cut : x);
  const us = points.map((p) => near(p[0]));
  const ys = points.map((p) => p[1]);
  let [l, r, b, t] = points.length ? [Math.min(...us) - pad, Math.max(...us) + 1 + pad, Math.min(...ys) - pad, Math.max(...ys) + 1 + pad] : [0, map.w, 0, map.h];
  const s = Math.min(W / (r - l), H / (t - b), Math.max(W, H) / min);
  const [w, h] = [W / s, H / s];
  l = (l + r - w) / 2;
  b = (b + t - h) / 2;
  // Kept on the map where it has an edge; centred on a map smaller than the picture.
  const keep = (lo, size, n) => (size >= n ? (n - size) / 2 : Math.min(Math.max(lo, 0), n - size));
  if (!map.wrap_x) l = keep(l, w, map.w);
  b = keep(b, h, map.h);
  const col = (x) => {
    const u = near(x);
    return map.wrap_x && u >= l + w ? u - map.w : u;
  };
  return { x0: l, y0: b, w, h, s, wrap: map.wrap_x ? map.w : Infinity, col, at: (x, y) => ({ x: (col(x) + 0.5 - l) * s, y: (b + h - y - 0.5) * s }) };
}

/** The outlines of the cells of a `cols` by `rows` grid where `inside(i, j)`: closed loops of grid
 *  corners `[[i, j], ...]`, one a unit step from the next, the cells on their left. Two cells that
 *  touch only at a corner have an outline each. */
export function outlines(cols, rows, inside) {
  const is = (i, j) => i >= 0 && j >= 0 && i < cols && j < rows && !!inside(i, j);
  const from = new Map();
  const key = (x, y) => y * (cols + 1) + x;
  const edge = (x, y, dx, dy) => {
    const k = key(x, y);
    if (!from.has(k)) from.set(k, []);
    from.get(k).push({ x, y, dx, dy });
  };
  for (let j = 0; j < rows; j++) {
    for (let i = 0; i < cols; i++) {
      if (!is(i, j)) continue;
      if (!is(i, j - 1)) edge(i, j, 1, 0);
      if (!is(i + 1, j)) edge(i + 1, j, 0, 1);
      if (!is(i, j + 1)) edge(i + 1, j + 1, -1, 0);
      if (!is(i - 1, j)) edge(i, j + 1, 0, -1);
    }
  }
  const loops = [];
  for (const list of from.values()) {
    while (list.length) {
      const loop = [];
      let e = list.pop();
      while (e) {
        loop.push([e.x, e.y]);
        const next = from.get(key(e.x + e.dx, e.y + e.dy)) ?? [];
        // At a corner two cells share, the turn that stays round the same cell.
        const turn = next.findIndex((n) => n.dx === -e.dy && n.dy === e.dx);
        e = next.splice(turn < 0 ? 0 : turn, 1)[0];
      }
      loops.push(loop);
    }
  }
  return loops;
}

/** The tiles of the straight line from (ax, ay) to (bx, by), the short way round a wrapping map. */
export function straight([ax, ay], [bx, by], map) {
  let dx = bx - ax;
  if (map?.wrap_x && Math.abs(dx) > map.w / 2) dx -= Math.sign(dx) * map.w;
  const n = Math.max(1, Math.abs(dx), Math.abs(by - ay));
  return Array.from({ length: n + 1 }, (_, i) => {
    const x = Math.round(ax + (dx * i) / n);
    return [map?.wrap_x ? mod(x, map.w) : x, Math.round(ay + ((by - ay) * i) / n)];
  });
}

/** A steady number in [0, 1) for a tile or a corner: the hand of the drawing, the same each time. */
export function jitter(x, y, k = 0) {
  let n = Math.imul(x | 0, 374761393) ^ Math.imul(y | 0, 668265263) ^ Math.imul(k + 1, 1274126177);
  n = Math.imul(n ^ (n >>> 13), 1103515245);
  return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
}

/** Round the corners of a line `[{x, y}]` (Chaikin's), its ends where they were. */
export function rounded(pts, times = 2) {
  let p = pts;
  for (let n = 0; n < times && p.length > 2; n++) {
    const out = [p[0]];
    for (let i = 0; i + 1 < p.length; i++) {
      const [a, b] = [p[i], p[i + 1]];
      if (i > 0) out.push({ x: a.x * 0.75 + b.x * 0.25, y: a.y * 0.75 + b.y * 0.25 });
      if (i + 2 < p.length) out.push({ x: a.x * 0.25 + b.x * 0.75, y: a.y * 0.25 + b.y * 0.75 });
    }
    out.push(p.at(-1));
    p = out;
  }
  return p;
}

/**
 * The routes' lines in px: `routes` `[{id, segments: [[[x, y], ...]]}]` -> `Map(id -> [[{x, y}]])`.
 * Where several routes run over one tile they stand `gap` px apart. A segment that leaves the
 * frame's cut (a route round the whole world) is broken there.
 */
export function routeLines(routes, frame, gap = 5) {
  const on = new Map();
  const key = ([x, y]) => `${x},${y}`;
  for (const r of routes) {
    for (const k of new Set(r.segments.flat().map(key))) {
      if (!on.has(k)) on.set(k, []);
      on.get(k).push(r.id);
    }
  }
  // Each route's way over its tiles: on a shared road all take their side from the first's, so that
  // their lines keep apart round its bends, whichever way each runs.
  const ways = new Map();
  const wayAt = (l, i) => {
    const [a, b] = [l[Math.max(0, i - 1)], l[Math.min(l.length - 1, i + 1)]];
    const len = Math.hypot(b.x - a.x, b.y - a.y) || 1;
    return [-(b.y - a.y) / len, (b.x - a.x) / len];
  };
  const broken = new Map();
  const out = new Map();
  for (const r of routes) {
    const lines = [];
    for (const seg of r.segments) {
      let run = [];
      for (const t of seg) {
        const p = { ...frame.at(t[0], t[1]), t };
        const last = run.at(-1);
        if (last && Math.abs(p.x - last.x) > (frame.wrap / 2) * frame.s) {
          lines.push(run);
          run = [];
        }
        run.push(p);
      }
      lines.push(run);
    }
    broken.set(r.id, lines.filter((l) => l.length > 1));
    ways.set(r.id, new Map(broken.get(r.id).flatMap((l) => l.map((p, i) => [key(p.t), wayAt(l, i)]))));
  }
  for (const r of routes) {
    out.set(
      r.id,
      broken.get(r.id).map((l) =>
        l.map((p, i) => {
          const share = on.get(key(p.t));
          if (share.length < 2) return { x: p.x, y: p.y };
          let [nx, ny] = wayAt(l, i);
          const lead = ways.get(share[0]).get(key(p.t)) ?? [nx, ny];
          if (nx * lead[0] + ny * lead[1] < 0) [nx, ny] = [-nx, -ny];
          const off = (share.indexOf(r.id) - (share.length - 1) / 2) * gap;
          return { x: p.x + nx * off, y: p.y + ny * off };
        }),
      ),
    );
  }
  return out;
}

/** The point at fraction `f` of the length of `lines` (`[[{x, y}]]`), or null for none. */
export function along(lines, f) {
  const steps = lines.flatMap((l) => l.slice(1).map((p, i) => [l[i], p, Math.hypot(p.x - l[i].x, p.y - l[i].y)]));
  let left = steps.reduce((t, s) => t + s[2], 0) * f;
  for (const [a, b, d] of steps) {
    if (left <= d && d > 0) return { x: a.x + ((b.x - a.x) * left) / d, y: a.y + ((b.y - a.y) * left) / d };
    left -= d;
  }
  return steps.length ? { x: steps.at(-1)[1].x, y: steps.at(-1)[1].y } : null;
}

const overlap = (a, b) => Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));

/**
 * Where the labels stand. `items` in order of importance: `{w, h, spots: [{x, y}], optional}`, the
 * spots the label's centre, best first. `taken` the boxes already there (`{x, y, w, h}`), `W` by `H`
 * the picture. Each label takes its first free spot, else the one that covers least; an `optional`
 * one with no free spot is left out. Returns each item's box, or null.
 */
export function placeLabels(items, taken, W, H, margin = 2) {
  const boxes = [...taken];
  return items.map((it) => {
    let best = null;
    let cost = Infinity;
    for (const c of it.spots) {
      const x = Math.min(Math.max(c.x - it.w / 2, margin), Math.max(margin, W - it.w - margin));
      const y = Math.min(Math.max(c.y - it.h / 2, margin), Math.max(margin, H - it.h - margin));
      const box = { x, y, w: it.w, h: it.h };
      const over = boxes.reduce((t, b) => t + overlap(box, b), 0);
      if (over < cost) [best, cost] = [box, over];
      if (!over) break;
    }
    if (!best || (it.optional && cost > 0)) return null;
    boxes.push(best);
    return best;
  });
}
