// An ambush played out (docs/ENGAGEMENTS.md, "Ambush"; the log's `Ambush` event, the first of its
// battle): the enemy stands as the attack plan showed it, the ambusher is lit and named under
// "Ambush!" while the rest of the field dims, the two units it hits are marked, and they trade
// places. battle_watch.js runs it on the replay's clock; this file holds its times and its drawing.

import { FRAME_W } from "./battle_stage.js";
import { ease } from "./battle_snap.js";

/** The moment's times (ms at 1x, from its start): the ambusher's lunge, the pair marked, the swap
 *  (the event's contact frame) and how long the pair takes to cross, the next event. */
export const AMBUSH = { strike: 150, mark: 650, swap: 1200, cross: 650, end: 2300 };

/** The ambusher's and the banner's gold; the marked pair's red. */
export const LIT = "#ffd36a";
export const MARKED = "#ff5a48";

const FADE = 200;
/** How far aside each of the pair steps as they cross, world px. */
const BOW = 26;
const FONT = "Vollkorn, Georgia, serif";
const clamp = (x) => Math.max(0, Math.min(1, x));

/** The moment `t` ms after its start: how far the field is dimmed (`dim`, 0..1), and how far the
 *  arrows between the pair are drawn (`marks`, 0..1) and how solid they are (`arrows`: they fade as
 *  the two cross). */
export function ambushAt(t) {
  const out = clamp((AMBUSH.end - t) / FADE);
  return { dim: Math.min(clamp(t / FADE), out), marks: clamp((t - AMBUSH.mark) / 350), arrows: 1 - clamp((t - AMBUSH.swap) / AMBUSH.cross) };
}

/** How far the ambusher has lunged at the enemy `t` ms into the moment, world px. */
export const lunge = (t) => 22 * Math.sin(Math.PI * clamp((t - AMBUSH.strike) / 420));

/** Where a unit that trades places stands `t` ms after the swap: from `a` to `b` ([x, y]), passing
 *  the other on its right (`way` 1) or its left (-1). */
export function crossing(a, b, t, way) {
  const k = ease.inOut(clamp(t / AMBUSH.cross));
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const len = Math.hypot(dx, dy) || 1;
  const off = way * BOW * Math.sin(Math.PI * k);
  return [a[0] + dx * k - (dy / len) * off, a[1] + dy * k + (dx / len) * off];
}

/** Draws the moment `m` (`ambushAt`) over the field: the arrows between the pair's first places
 *  `pair` ([[x, y], [x, y]]), and the banner with what ambushed (`by`). */
export function drawAmbush(stage, m, pair, by) {
  const g = stage.g;
  g.save();
  stage.base();
  if (m.marks > 0 && m.arrows > 0) {
    g.globalAlpha = m.arrows;
    arrow(g, pair[0], pair[1], m.marks);
    arrow(g, pair[1], pair[0], m.marks);
  }
  banner(g, stage.n || 1, m.dim, by);
  g.restore();
}

/** An arrow along the way a unit at `a` takes to `b`, drawn as far as `k`. */
function arrow(g, a, b, k) {
  // (clear of both units' rings)
  const pts = [];
  for (let i = 0; i <= 20; i++) {
    const u = 0.16 + 0.68 * k * (i / 20);
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const len = Math.hypot(dx, dy) || 1;
    const off = BOW * Math.sin(Math.PI * u);
    pts.push([a[0] + dx * u - (dy / len) * off, a[1] + dy * u + (dx / len) * off]);
  }
  const [x, y] = pts[20];
  const ang = Math.atan2(y - pts[17][1], x - pts[17][0]);
  g.save();
  g.lineCap = "round";
  g.lineJoin = "round";
  for (const [col, w] of [["rgba(8, 6, 18, 0.9)", 9], [MARKED, 5]]) {
    g.strokeStyle = g.fillStyle = col;
    g.lineWidth = w;
    g.beginPath();
    pts.forEach(([px, py], i) => (i ? g.lineTo(px, py) : g.moveTo(px, py)));
    for (const s of [-1, 1]) {
      g.moveTo(x, y);
      g.lineTo(x - 13 * Math.cos(ang + s * 0.6), y - 13 * Math.sin(ang + s * 0.6));
    }
    g.stroke();
  }
  g.restore();
}

/** "Ambush!" and what it is by, on a plaque at the top of the field (in frame coordinates, like the
 *  attacks' names). */
function banner(g, n, k, by) {
  g.setTransform(n, 0, 0, n, 0, 0);
  g.globalAlpha = k;
  g.font = `700 24px ${FONT}`;
  const w = Math.max(210, Math.ceil(g.measureText(by).width) + 60);
  const hh = 40;
  g.translate(FRAME_W / 2, 122);
  const pop = 1.3 - 0.3 * ease.outBack(k);
  g.scale(pop, pop);
  g.beginPath();
  g.moveTo(-w / 2 - 20, 0);
  g.lineTo(-w / 2, -hh);
  g.lineTo(w / 2, -hh);
  g.lineTo(w / 2 + 20, 0);
  g.lineTo(w / 2, hh);
  g.lineTo(-w / 2, hh);
  g.closePath();
  g.fillStyle = "rgba(58, 12, 22, 0.95)";
  g.fill();
  g.lineWidth = 3;
  g.strokeStyle = "#d9ae4f";
  g.stroke();
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.lineJoin = "round";
  g.lineWidth = 5;
  g.strokeStyle = "rgba(8, 6, 18, 0.95)";
  for (const [text, y, size, col] of [["Ambush!", -14, 36, LIT], [by, 21, 24, "#ffffff"]]) {
    g.font = `700 ${size}px ${FONT}`;
    g.strokeText(text, 0, y);
    g.fillStyle = col;
    g.fillText(text, 0, y);
  }
}
