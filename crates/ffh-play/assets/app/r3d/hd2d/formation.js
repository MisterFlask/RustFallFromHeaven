// Footprints for crowded land stacks on the HD-2D map. The game has already
// chosen the figures (stackFigures). Keep movement, picks and selection with
// the sprite at the same index in that list.
import { clamp } from "../math.js";
import { KIND, RIVER_HALF, RIVER_WANDER } from "../world.js";

/** Keep occupied squad rows in order. Companions without a combat cell
 *  fill the shortest rank, with ties going to the front. */
function ranks(figs) {
  const rows = [[], [], []], loose = [];
  figs.forEach(({ u }, i) => {
    if (u.stand) rows[Math.floor(u.stand.cell / 3)].push(i);
    else loose.push(i);
  });
  const lines = rows.filter((r) => r.length);
  const count = figs.length <= 3 ? 1 : Math.max(2, Math.ceil(figs.length / 4));
  while (lines.length < count) lines.push([]);
  for (const i of loose) lines.reduce((a, b) => a.length <= b.length ? a : b).push(i);
  return lines;
}

/** Stagger the centres of successive ranks by half a lane. Different
 *  parities already do this. Re-centre the whole footprint after shifting. */
function stagger(figs, widths, scale, city, side) {
  const lines = ranks(figs);
  const spots = new Array(figs.length);
  let phase = -1;
  lines.forEach((line, row) => {
    const offset = (line.length - 1) / 2;
    const shift = offset % 1 === phase ? 0.5 : 0;
    phase = (offset + shift) % 1;
    line.forEach((i, lane) => {
      spots[i] = { ox: lane - offset + shift, row };
    });
  });
  const lo = Math.min(...spots.map((p) => p.ox)), hi = Math.max(...spots.map((p) => p.ox));
  // Base the spacing on the widest silhouette. Limit each figure by its
  // own ink width so a single wide chariot won't shrink the whole squad.
  const width = Math.max(...widths);
  const step = Math.min(0.78 / (hi - lo), clamp(width * scale * 0.9, 0.26, 0.345));
  const dz = lines.length === 3 ? 0.21 : city ? 0.255 : 0.3;
  const depth = (lines.length - 1) * dz;
  spots.forEach((p, i) => {
    const lane = (p.ox - (hi + lo) / 2) * side;
    p.ox = lane * step;
    p.oz = depth / 2 - p.row * dz - 0.006 * lane * lane;
    p.scale = Math.min(scale, step / (0.8 * widths[i])) * (p.row ? 0.91 : 1);
  });
  return spots;
}

/** A two-cell creature in front of a small escort can hide the entire
 *  second row. Keep its size and put the escort on the open flank, two
 *  abreast with a gap for the next archer. The leader still stands first. */
function flank(figs, leader, widths, scale, side) {
  const count = figs.length - 1;
  const gap = clamp(widths[leader] * scale * 0.54, 0.19, 0.24);
  const pairs = count === 4;
  let n = 0;
  return figs.map((_, i) => {
    if (i === leader) return { ox: side * gap, oz: pairs ? 0.13 : 0.1, scale, row: 0 };
    const row = Math.floor(n / 2);
    const lane = count - row * 2 === 1 ? 0 : n % 2 - 0.5;
    n++;
    const offset = pairs ? lane * 0.235 + (row - 0.5) * 0.1 : lane * 0.29;
    return {
      ox: -side * (0.205 + offset),
      oz: (pairs ? 0.095 - 0.32 * row : -0.19 * row) - lane * 0.055,
      row: row + 1,
      scale: scale * (count === 1 ? 1 : 0.83),
    };
  });
}

/** Try the whole group on dry ground, first sliding it back from the edge,
 *  then tightening the spacing on narrow banks. Moving the group together
 *  keeps its order and leaves the gaps intact. */
function footing(world, x, y, spots, cx, cz, span) {
  const hill = world.kind[world.index(x, y)] === KIND.HILLS;
  let best = Infinity, fit;
  // Prefer a short slide over reducing the spacing. A drop at one end
  // of a rank can bury its feet or put a rear head behind a front one.
  const consider = (ax, az, k) => {
    const cost = Math.abs(ax - cx) * 0.6 + Math.abs(az - cz) + (1 - k) * 0.8;
    if (cost >= best) return;
    let low = Infinity, high = -Infinity;
    for (const p of spots) {
      const mx = x + 0.5 + ax + p.ox * k, my = y + 0.5 - az - p.oz * k;
      if (world.riverCells.size && world.riverDist(mx, my) < RIVER_HALF + RIVER_WANDER) return;
      if (world.cliff > 0) {
        const h = world.heightAt(mx, my, false);
        if (h < 0.13 || world.shore < 0.012 || (hill ? world.scarp < 0.04 : world.scarp > 0)) return;
        low = Math.min(low, h);
        high = Math.max(high, h);
      }
    }
    const score = cost + 2 * Math.max(0, high - low - 0.10);
    if (score < best) {
      fit = [ax, az, k];
      best = score;
    }
  };
  for (const k of [1, 0.86, 0.72, 0.58, 0.44, 0.35]) {
    if (best <= (1 - k) * 0.8) break;
    const room = Math.min(0.17, 0.47 - k * span);
    for (const az of [cz, cz - 0.05, cz * 0.5, 0.08, 0, -0.06, -0.12]) {
      consider(cx, az, k);
      if (best === 0) return [cx, cz];
      consider(0, az, k);
      consider(-room, az, k);
      consider(room, az, k);
      // A pass between two hills can be narrower than the full slide.
      if (k < 0.8) {
        consider(-room / 2, az, k);
        consider(room / 2, az, k);
      }
    }
  }
  // A valley enclosed on all sides can have only a sliver of level land.
  // Try small shifts around its centre before drawing the ranks closer.
  for (let k = 0.28; !fit && k > 0.15; k *= 0.8) {
    for (const ax of [0, -0.04, 0.04]) for (const az of [0, -0.04, 0.04, 0.08]) consider(ax, az, k);
  }
  const [ax, az, k] = fit ?? [0, 0, 0.28];
  for (const p of spots) {
    p.ox *= k;
    p.oz *= k;
    p.scale *= Math.sqrt(k);
  }
  return [ax, az];
}

/** Absolute plot units for a garrison or a large field party. A city
 *  prefers the front of its own bank. A field party keeps its site's anchor. */
export function landFormation(world, figs, home, city, scale, px) {
  const { x, y } = figs[0].u;
  const side = city && home[0] < 0 ? -1 : 1;
  const widths = figs.map(({ art }) => px * (art.box ? art.box[2] - art.box[0] : art.w));
  const leader = figs.findIndex(({ u }) => u.stand?.large);
  const flankLeader = leader >= 0 && figs.length <= 5 &&
    Math.floor(figs[leader].u.stand.cell / 3) === Math.floor(figs[0].u.stand.cell / 3) &&
    !figs.some(({ u }, i) => i !== leader && u.stand?.large);
  const spots = flankLeader ? flank(figs, leader, widths, scale, side) : stagger(figs, widths, scale, city, side);
  const span = Math.max(...spots.map((p) => Math.abs(p.ox)));
  const depth = Math.max(...spots.map((p) => Math.abs(p.oz)));
  let cx = clamp(home[0], span - 0.47, 0.47 - span);
  let cz = Math.min(home[1], 0.45 - depth);
  if (city) {
    // The standard stands on the left. On a high crown it can hide a
    // figure along the lower lip, so favour the open side of the gate.
    const hill = world.kind[world.index(x, y)] === KIND.HILLS;
    cx = hill ? 0.055 : side * (flankLeader ? 0.016 : Math.min(0.085, 0.465 - span));
    cz = flankLeader ? 0.21 : Math.min(0.36, 0.445 - depth);
  }
  const spot = footing(world, x, y, spots, cx, cz, span);
  // Centre the marker on the actual front and back feet. A large leader
  // can stand much closer to the middle than the archers behind it.
  const front = Math.max(...spots.map((p) => p.oz)), back = Math.min(...spots.map((p) => p.oz));
  const mid = (front + back) / 2;
  spot[1] += mid;
  for (const p of spots) p.oz -= mid;
  return { spots, spot, side, halfDepth: (front - back) / 2 };
}
