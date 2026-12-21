// The rivers' water as a mesh (docs/R3D.md §5.2, docs/HD2D.md §5f): a ribbon along each river's line
// (world.js `rivers`), and at a mouth where the land ends in a face, the water going over it: a lip
// that follows the rim of the land, a sheet thrown clear of the rock, and the churned pool at its
// foot. Pure: the vertices go to the GPU in scene.js, and the water shader (shaders.js WATER_FS)
// paints them.

import { SEA, RIVER_HALF, RIVER_WANDER } from "./world.js";
import { lerp } from "./math.js";

/** What part of a river a vertex belongs to (its aExtra.z), beside 0 on land and 1 where a ribbon
 *  runs out over the sea (the shader leaves the sea there): the falling sheet, from SHEET at the lip
 *  to SHEET + SHEET_SPAN at its foot; the pool, from POOL at the foot to POOL + 1 at its rim. The
 *  shader reads the same numbers. */
export const SHEET = 2, SHEET_SPAN = 0.4, POOL = 3;
/** Half the ribbon's width: the widest the water's edge may wander, and a pixel or two more. */
const HALF = RIVER_HALF + RIVER_WANDER + 0.02;
/** A mouth falls when the river's water stands this high over the sea at the shore. */
const FALL_MIN = 0.06;
/** How far a sheet is thrown out from the lip (plots, and more by its drop), and how far the pool
 *  reaches past its foot. */
const THROW = 0.07, THROW_DROP = 0.35, POOL_REACH = 0.34;
/** Strips across a river at its mouth, and the rows down its sheet and out over its pool. */
const LANES = 10, SHEET_ROWS = 7, POOL_ROWS = 4;

/** A river's water surface over the point (mx, my) of its line (the ribbon lies flat across the
 *  channel there): a little under the banks, never under the sea's. */
export function riverLevel(world, mx, my) {
  return Math.max(SEA + 0.004, world.heightAt(mx, my) + 0.045);
}

/** A river line (world.rivers) resampled to an even spacing, downstream (the lower end) last. */
export function riverPoints(world, line) {
  const pts = [];
  for (let k = 0; k + 1 < line.length; k++) {
    const a = line[k], b = line[k + 1];
    const n = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / 0.08));
    for (let s = 0; s < n; s++) pts.push([a[0] + ((b[0] - a[0]) * s) / n, a[1] + ((b[1] - a[1]) * s) / n]);
  }
  pts.push(line[line.length - 1]);
  if (pts.length >= 2 && world.heightAt(pts[0][0], pts[0][1]) < world.heightAt(pts[pts.length - 1][0], pts[pts.length - 1][1])) pts.reverse();
  return pts;
}

/** How steeply a river's water runs at each point of its line (height a plot, over about a sixth of
 *  a plot each way), reaching a little up to the lip of a drop and carried about half a plot on past
 *  its foot, fading: the water shader turns a steep stretch to white water, churned on in the pool
 *  below it (the ribbon's aExtra.w). On level land it stays under about 0.2. `lv`: the water's level
 *  at each point (riverLevel), downstream last; `along`: each point's distance down the line. */
export function riverFall(lv, along) {
  const N = lv.length;
  const drop = lv.map((_, k) => {
    const a = Math.max(0, k - 2), b = Math.min(N - 1, k + 2);
    return b > a ? Math.abs(lv[a] - lv[b]) / Math.max(1e-6, along[b] - along[a]) : 0;
  });
  return drop.map((_, k) => {
    let f = 0;
    for (let j = Math.max(0, k - 6); j <= Math.min(N - 1, k + 2); j++) f = Math.max(f, drop[j] * (j > k ? 1 : 1 - (k - j) / 7));
    return f;
  });
}

/** Foot of each cascade. Use the same resampled heights as the ribbon.
 *  A stretch of rapids gets a single plume, at its lowest point. */
export function cascadeFeet(pts, levels, fall) {
  const feet = [];
  for (let k = 0; k < fall.length; k++) {
    if (fall[k] < 0.55) continue;
    let low = k, peak = levels[k];
    while (k + 1 < fall.length && fall[k + 1] >= 0.36) {
      k++;
      if (levels[k] < levels[low]) low = k;
      peak = Math.max(peak, levels[k]);
    }
    if (peak - levels[low] < 0.14) continue;
    const [x, y] = pts[low];
    feet.push({ x, y: Math.max(SEA, levels[low]), z: -y });
  }
  return feet;
}

/** Every river's water: {data, cascades}. `data`: per vertex (three a triangle) its position, then
 *  aExtra = across the channel (1 at the water's mean edge, RIVER_HALF), the distance downstream,
 *  the part of the river (0 on land, 1 over the sea, SHEET.., POOL..), how steeply it runs
 *  (`riverFall`); aFlow = how the river bends (radians a plot, + to the left looking downstream), how
 *  far past its end (in RIVER_HALFs, as across). `cascades`: where spray rises, [{x, y, z}]. */
export function riverMesh(world) {
  const out = { data: [], cascades: [] };
  for (const line of world.rivers) {
    const pts = riverPoints(world, line);
    if (pts.length < 2) continue;
    // A river with the sea at both its ends runs both ways from its middle.
    if (seaEnd(world, pts) < pts.length && seaEnd(world, pts.slice().reverse()) < pts.length) {
      const mid = pts.length >> 1;
      ribbon(world, pts.slice(mid), out, { source: false });
      ribbon(world, pts.slice(0, mid + 1).reverse(), out, { source: false, side: -1 });
    } else ribbon(world, pts, out);
  }
  return out;
}

/** The first point of the stretch over the sea a river ends in (its length: it ends on land). */
function seaEnd(world, pts) {
  let k = pts.length;
  while (k > 0 && world.shoreAt(pts[k - 1][0], pts[k - 1][1]) <= SEA) k--;
  return k;
}

/** One river's water, downstream along `pts`, into `out`: a ribbon a little under the banks and a
 *  little wider than the water (the shader draws its wandering edge), capped at its source and its
 *  end; where it reaches the shore on high ground, a fall in place of the end. `source`: whether it
 *  begins here (a cap); `side` -1 counts across from the other bank (the half of a river that runs
 *  the other way, so the two halves' patterns meet). */
function ribbon(world, pts, out, { source = true, side = 1 } = {}) {
  const N = pts.length;
  if (N < 2) return;
  // Tangents, the distance downstream, and the bend: the heading's change a plot, averaged over
  // about a third of a plot each way (white water gathers on the outside of a whole bend).
  const tan = pts.map((p, k) => {
    const a = pts[Math.max(0, k - 1)], b = pts[Math.min(N - 1, k + 1)];
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
    return [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
  });
  const along = [0];
  for (let k = 1; k < N; k++) along.push(along[k - 1] + Math.hypot(pts[k][0] - pts[k - 1][0], pts[k][1] - pts[k - 1][1]));
  const turn = tan.map((t, k) => {
    if (k === 0 || k === N - 1) return 0;
    const a = tan[k - 1], b = tan[k + 1];
    return Math.atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]) / Math.max(1e-6, along[k + 1] - along[k - 1]);
  });
  const bend = turn.map((_, k) => {
    let s = 0, n = 0;
    for (let j = Math.max(0, k - 4); j <= Math.min(N - 1, k + 4); j++, n++) s += turn[j];
    return (side * s) / n;
  });
  const lv = pts.map((p) => riverLevel(world, p[0], p[1]));
  const wet = seaEnd(world, pts);
  const falls = world.cliff > 0 && wet > 0 && wet < N && lv[wet - 1] > SEA + FALL_MIN;
  // Up to its lip a falling river keeps its height.
  if (falls) lv.fill(lv[wet - 1], wet);
  const fall = riverFall(lv, along);
  if (world.cliff > 0) out.cascades.push(...cascadeFeet(pts, lv, fall));

  // A vertex, and a strip of quads between two rows of them.
  const vertex = (p, u, s, part, f, b, past) => ({ p, u, s, part, f, b, past });
  const put = (q) => out.data.push(q.p[0], q.p[1], q.p[2], q.u * side, q.s, q.part, q.f, q.b, q.past);
  const strip = (r0, r1) => {
    for (let j = 0; j + 1 < r0.length; j++) for (const q of [r0[j], r1[j], r0[j + 1], r0[j + 1], r1[j], r1[j + 1]]) put(q);
  };
  // 1 where the ribbon runs out over the sea: the ground under it, uncut by the channel, below the
  // sea's level.
  const sea = (mx, my) => (world.heightAt(mx, my, false) < SEA - 0.005 ? 1 : 0);
  const U = HALF / RIVER_HALF;
  const row = (p, t, y, s, b, past, f) => [-1, 1].map((e) => {
    const mx = p[0] - e * -t[1] * HALF, my = p[1] - e * t[0] * HALF;
    return vertex([mx, y, -my], e * U, s, sea(mx, my), f, b, past / RIVER_HALF);
  });
  // A cap past an end (the shader rounds it). It sits a hair lower, more the further out: where it
  // overlaps another river's water (a confluence), the ribbon nearest its own line is the one drawn.
  const CAPS = 4;
  const cap = (k, dir, j) => {
    const d = (HALF * j) / CAPS;
    return row([pts[k][0] + tan[k][0] * d * dir, pts[k][1] + tan[k][1] * d * dir], tan[k], lv[k] - 0.002 - 0.01 * d, along[k] + d * dir, 0, d, fall[k]);
  };
  const rows = [];
  if (source) for (let j = CAPS; j > 0; j--) rows.push(cap(0, -1, j));
  const lanes = falls ? mouthLanes(world, pts, tan, wet) : null;
  const last = falls ? Math.max(0, Math.floor(Math.min(...lanes.map((l) => l.k))) - 1) : N - 1;
  for (let k = 0; k <= last; k++) rows.push(row(pts[k], tan[k], lv[k], along[k], bend[k], 0, fall[k]));
  if (!falls) for (let j = 1; j <= CAPS; j++) rows.push(cap(N - 1, 1, j));
  for (let k = 0; k + 1 < rows.length; k++) strip(rows[k], rows[k + 1]);
  if (!falls) return;

  // The mouth: from the last whole row on, each strip across the river runs to its own place on
  // the shore, so the lip follows the rim of the land.
  const at = (a, k) => {
    const i = Math.min(N - 2, Math.floor(k));
    return lerp(a[i], a[i + 1], k - i);
  };
  const top = lv[wet - 1];
  const reach = [];
  const RUN = 5;
  for (let g = 0; g <= RUN; g++) {
    reach.push(lanes.map((l) => {
      const k = lerp(last, l.k, g / RUN);
      const [mx, my] = laneAt(pts, tan, k, l.u);
      return vertex([mx, at(lv, k), -my], l.u, at(along, k), 0, Math.max(at(fall, k), 0.34 * (g / RUN) ** 3), at(bend, k), 0);
    }));
  }
  // The sheet: over the lip level, then falling free, clear of the rock.
  const drop = top - SEA;
  const sheet = [], pool = [];
  for (let g = 0; g <= SHEET_ROWS; g++) {
    const t = g / SHEET_ROWS;
    sheet.push(lanes.map((l) => {
      const far = THROW + THROW_DROP * drop;
      const s = at(along, l.k) + Math.hypot(far, drop) * t;
      return vertex([l.x + l.ox * far * t, top - drop * t * t + 0.004 * (1 - t), -(l.y + l.oy * far * t)], l.u, s, SHEET + SHEET_SPAN * t, 1, 0, 0);
    }));
  }
  // The pool: churned water from just behind the sheet's foot, spreading out over the sea.
  for (let g = 0; g <= POOL_ROWS; g++) {
    const t = g / POOL_ROWS;
    pool.push(lanes.map((l) => {
      const far = (THROW + THROW_DROP * drop) * 0.6 + POOL_REACH * t;
      const wide = (l.u / U) * 0.12 * t;
      const mx = l.x + l.ox * far + l.oy * wide, my = l.y + l.oy * far - l.ox * wide;
      return vertex([mx, SEA + 0.004, -my], l.u, at(along, l.k) + far, POOL + t, 1, 0, 0);
    }));
  }
  for (const part of [reach, pool, sheet]) for (let g = 0; g + 1 < part.length; g++) strip(part[g], part[g + 1]);
  for (const j of [2, LANES / 2, LANES - 2]) {
    const [x, , z] = sheet[SHEET_ROWS][j].p;
    out.cascades.push({ x, y: SEA, z });
  }
}

/** The point `u` across (RIVER_HALFs, + to the right) a river at place `k` along its points (between
 *  two of them), on the map. */
function laneAt(pts, tan, k, u) {
  const i = Math.min(pts.length - 2, Math.floor(k)), f = k - i;
  const tx = lerp(tan[i][0], tan[i + 1][0], f), ty = lerp(tan[i][1], tan[i + 1][1], f);
  const o = u * RIVER_HALF;
  return [lerp(pts[i][0], pts[i + 1][0], f) + ty * o, lerp(pts[i][1], pts[i + 1][1], f) - tx * o];
}

/** The strips across a river at its mouth: where each leaves the land, [{u, k, x, y, ox, oy}] --
 *  across, its place along the river's points, on the map, and the way its water is thrown (partly
 *  the way the river runs, partly straight out from the shore). `wet`: the first point over the
 *  sea. */
function mouthLanes(world, pts, tan, wet) {
  const U = HALF / RIVER_HALF;
  const dry = (k, u) => {
    const [mx, my] = laneAt(pts, tan, k, u);
    return world.shoreAt(mx, my) > SEA;
  };
  const lanes = [];
  for (let j = 0; j <= LANES; j++) {
    const u = lerp(-U, U, j / LANES);
    // The shore on the way down this strip, from land about half a plot up the river.
    let k = Math.max(0, wet - 7);
    while (k > 0 && k > wet - 11 && !dry(k, u)) k--;
    while (k < pts.length - 1 && dry(k + 0.5, u)) k += 0.5;
    let a = k, b = Math.min(pts.length - 1, k + 0.5);
    for (let it = 0; it < 6; it++) {
      const m = (a + b) / 2;
      if (dry(m, u)) a = m;
      else b = m;
    }
    lanes.push({ u, k: b });
  }
  // No strip far behind the next (a slip of shore that turns up the bank would tear the lip).
  for (let j = 1; j <= LANES; j++) lanes[j].k = Math.max(lanes[j].k, lanes[j - 1].k - 1.4);
  for (let j = LANES - 1; j >= 0; j--) lanes[j].k = Math.max(lanes[j].k, lanes[j + 1].k - 1.4);
  const e = 0.05;
  for (const l of lanes) {
    [l.x, l.y] = laneAt(pts, tan, l.k, l.u);
    const gx = world.shoreAt(l.x - e, l.y) - world.shoreAt(l.x + e, l.y), gy = world.shoreAt(l.x, l.y - e) - world.shoreAt(l.x, l.y + e);
    const g = Math.hypot(gx, gy) || 1;
    const t = tan[Math.min(pts.length - 1, Math.round(l.k))];
    l.out = [gx / g + t[0], gy / g + t[1]];
  }
  lanes.forEach((l, j) => {
    let ox = 0, oy = 0;
    for (const o of [lanes[j - 1] ?? l, l, lanes[j + 1] ?? l]) ox += o.out[0], oy += o.out[1];
    const d = Math.hypot(ox, oy) || 1;
    [l.ox, l.oy] = [ox / d, oy / d];
  });
  return lanes;
}
