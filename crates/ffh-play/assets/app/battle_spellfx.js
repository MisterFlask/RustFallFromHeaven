// The battle screen's spells (docs/HUMAN.md, "The battle screens"): how a spell is cast, flies and
// lands, by its look (`e.fx`, the view's `spell_fx`: the damage type's element, else the sphere's).
//
// A damage spell is staged in three beats on the snap's timeline (battle_snap.js): a short
// **windup** before the contact frame (`WIND` ms at 1x: the field dims, a rune ring draws itself
// round the caster's feet, the caster lifts and raises its hands, its element gathers to them as an
// orb swells there, crackling, and collapses into a flare as the spell leaves; the owner's pick of
// 2026-12-09), the **flight** in the windup's last part (`FLY`: a fireball arcs,
// an ice lance flies straight, a skull weaves, a vine lashes out, a wave rolls along the ground,
// lightning forks only at the end, holy light and falling stars come from the sky), then the
// **impact** on each target through the held beat: an impact card (app/fx/spell_<fx>_back|front.png:
// fire, frost, lightning, death and holy, anim-sprint/lib/gemini_cards.py) when the battle has one,
// over drawn marks of the element (flames,
// ice shards, a bolt from above, rising souls, a pillar of light, thorns, a splash, a star).
//
// A charm or hex (a spell with no hit: `e.charm`, `e.charmed`) is cast with the same windup and
// lands on every unit it charmed at once: a ring that rises from the feet and motes that climb
// for a charm, a ring that closes down from above and motes that sink for a hex, the spell's icon
// over each, and the spell's name and effect over the group. The units keep a mark beside their
// HP bar for the rest of the battle (battle_stage.js `Stage.bar`).
//
// Everything here is drawn: the marks are pixel-snapped shapes on the hard layer (`g`, the snap's
// pixel layer) and soft light on the stage (`soft`). Pure helpers (styles, paths, the effect's
// words) are tested in node (assets/test/battle_spellfx.test.mjs).

/** ms of a spell's windup at 1x, from its start to its contact frame, and the flight's share of
 *  its end. */
export const WIND = 460;
export const FLY = 0.34;

/** The looks. `rgb` the light's colour, `light` a glow, `dark` the shadow's, `motes` the drift;
 *  `gather` how the windup draws its element in, `travel` how it flies, `impact` how it lands.
 *  The spheres without a damage spell are tones for their charms and hexes. */
export const FX = {
  fire: { rgb: "255, 140, 40", light: "#ffd27a", dark: "#7a1e08", motes: ["#ffd27a", "#ff9a2e", "#ff5a1e", "#fff2c0"], gather: "embers", travel: "arc", impact: "flames" },
  frost: { rgb: "150, 220, 255", light: "#dff6ff", dark: "#1d4f7a", motes: ["#ffffff", "#bfeaff", "#7fcfff"], gather: "crystals", travel: "lance", impact: "shards" },
  lightning: { rgb: "170, 205, 255", light: "#eef4ff", dark: "#28306a", motes: ["#ffffff", "#c8dcff", "#8fb0ff"], gather: "arcs", travel: "bolt", impact: "strike" },
  death: { rgb: "140, 235, 130", light: "#c9ffb8", dark: "#2a1238", motes: ["#9dff8a", "#5b2a6e", "#2a1238", "#c9ffb8"], gather: "smoke", travel: "wisp", impact: "souls" },
  holy: { rgb: "255, 228, 140", light: "#fff6cf", dark: "#7a5a12", motes: ["#fff6cf", "#ffe48c", "#ffc94a"], gather: "beam", travel: "ray", impact: "pillar" },
  nature: { rgb: "140, 225, 80", light: "#d9ffb0", dark: "#1f4a14", motes: ["#b6f06a", "#6fbf3a", "#e7f07a"], gather: "leaves", travel: "whip", impact: "thorns" },
  water: { rgb: "90, 170, 255", light: "#d6ecff", dark: "#123c74", motes: ["#ffffff", "#9fd0ff", "#4a90e0"], gather: "swirl", travel: "wave", impact: "splash" },
  arcane: { rgb: "205, 165, 255", light: "#f0e2ff", dark: "#3a1a6a", motes: ["#d8b8ff", "#f4eaff", "#a77cff"], gather: "runes", travel: "star", impact: "star" },
  starfall: { rgb: "215, 190, 255", light: "#fbf4ff", dark: "#2a1a5a", motes: ["#ffffff", "#e6d4ff", "#b18cff"], gather: "runes", travel: "fall", impact: "star" },
  // the tones of the charms' spheres
  body: { rgb: "255, 150, 110", light: "#ffd8c4", dark: "#6a2412", motes: ["#ffb08a", "#ffd8c4", "#ff7a50"], gather: "runes" },
  chaos: { rgb: "255, 110, 220", light: "#ffd0f4", dark: "#5a0f4a", motes: ["#ff8ae4", "#8affe6", "#fff38a", "#ffd0f4"], gather: "runes" },
  earth: { rgb: "200, 160, 100", light: "#f0dcb4", dark: "#4a3418", motes: ["#d9b98a", "#a3804d", "#f0dcb4"], gather: "runes" },
  enchantment: { rgb: "120, 200, 255", light: "#dff2ff", dark: "#1a3a6a", motes: ["#aee0ff", "#ffffff", "#6fb6ff"], gather: "runes" },
  entropy: { rgb: "170, 120, 210", light: "#e4ccff", dark: "#24102e", motes: ["#7a4a9a", "#3a1a48", "#b48ad8"], gather: "smoke" },
  law: { rgb: "255, 215, 110", light: "#fff2c4", dark: "#6a4a10", motes: ["#ffe08a", "#fff2c4", "#e0b040"], gather: "runes" },
  life: { rgb: "125, 255, 176", light: "#a8ffcc", dark: "#145a32", motes: ["#a8ffcc", "#e6fff0", "#7dffb0"], gather: "leaves" },
  metamagic: { rgb: "120, 240, 255", light: "#dcfcff", dark: "#124a5a", motes: ["#a8f4ff", "#ffffff", "#5adcf0"], gather: "runes" },
  mind: { rgb: "255, 150, 230", light: "#ffdaf6", dark: "#4a1440", motes: ["#ffb4ec", "#ffdaf6", "#d070c0"], gather: "runes" },
  shadow: { rgb: "150, 120, 220", light: "#d8ccff", dark: "#120c24", motes: ["#4a3a7a", "#1a1430", "#9a86d8"], gather: "smoke" },
  spirit: { rgb: "255, 245, 210", light: "#ffffff", dark: "#5a5030", motes: ["#ffffff", "#fff5d2", "#ffe9a0"], gather: "beam" },
};

/** The look of event `e`: its `fx`'s, else the magic bolt's (arcane). */
export const fxOf = (e) => FX[e?.fx] ?? FX.arcane;

/** Whether event `e` is a charm or hex (a spell with no hit and no heal). */
export const isCharm = (e) => !!e?.charm && !(e.hits?.length) && !e.heal;

/** What charm `c` (`{enemy, damage, taken, accuracy, evasion, crit, speed, skip}`) adds, in words:
 *  "+5 speed, +10 evasion" (percent for damage dealt and taken). */
export function charmEffect(c) {
  if (!c) return "";
  const parts = [];
  const sign = (v) => (v > 0 ? `+${v}` : `${v}`);
  if (c.damage) parts.push(`${sign(c.damage)}% damage dealt`);
  if (c.taken) parts.push(`${sign(c.taken)}% damage taken`);
  for (const k of ["accuracy", "evasion", "crit", "speed"]) if (c[k]) parts.push(`${sign(c[k])} ${k}`);
  if (c.skip > 0) parts.push(`skips ${c.skip} action${c.skip === 1 ? "" : "s"}`);
  return parts.length ? parts.join(", ") : "no effect";
}

/** The windup's progress `u` (0..1, `ph.u`) split: `g` the gather (0..1, then 1), `f` the flight
 *  (0 until its start, 0..1 through it). */
export function windOf(u) {
  const s = 1 - FLY;
  return { g: Math.min(1, u / s), f: u <= s ? 0 : Math.min(1, (u - s) / FLY) };
}

/** Where a spell leaves its caster: its raised hand, a little toward the enemy (`dir`), at feet
 *  `A`. */
export const handOf = (A, dir) => [A[0] + dir[0] * 28, A[1] - 52];

/** Point `k` (0..1) along the flight of `travel` from `a` to `b` (the torsos): an arc rises, a wisp
 *  weaves, a wave keeps to the ground, the rest fly straight. */
export function pathAt(travel, a, b, k) {
  const x = a[0] + (b[0] - a[0]) * k;
  let y = a[1] + (b[1] - a[1]) * k;
  if (travel === "arc") y -= 46 * 4 * k * (1 - k);
  else if (travel === "wisp") y += Math.sin(k * Math.PI * 3) * 14 * (1 - k);
  else if (travel === "wave") y = a[1] + 52 + (b[1] + 40 - (a[1] + 52)) * k;
  return [x, y];
}

/** The targets a flight goes to: all of them for a bolt (it forks), falling stars and holy rays
 *  (they come from the sky on each), a lance or a wave through the line to the farthest; else the
 *  first. `pts`: the struck's torsos, the first's first. */
export function flightTargets(travel, pts) {
  if (!pts.length) return [];
  if (travel === "bolt" || travel === "fall" || travel === "ray") return pts;
  if (travel === "lance" || travel === "wave") return [pts.reduce((a, p) => (Math.abs(p[0] - pts[0][0]) > Math.abs(a[0] - pts[0][0]) ? p : a), pts[0])];
  return [pts[0]];
}

// ---------------------------------------------------------------------------------------------
// Drawing

const TAU = Math.PI * 2;

/** A small seeded generator: the same spell draws the same marks every frame. */
function rnd(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const px = (v) => Math.round(v);

/** The rune ring the windup draws round the caster's feet (x, y) at its gather `w` (0..1), `t` ms
 *  in: a pool of light, then two dotted rings drawing themselves round from the front, and six runes
 *  riding the outer one once it is half drawn; at alpha `a` (it fades under the caster through the
 *  hold). Hard pixels on `g`, the light on `soft`. */
export function ring(g, soft, x, y, w, t, st, a = 1) {
  if (w <= 0 || a <= 0) return;
  soft.save();
  soft.globalAlpha = a;
  soft.globalCompositeOperation = "lighter";
  soft.translate(x, y);
  soft.scale(1, 0.36);
  const gr = soft.createRadialGradient(0, 0, 2, 0, 0, 64);
  gr.addColorStop(0, `rgba(${st.rgb}, ${0.55 * Math.min(1, w)})`);
  gr.addColorStop(1, `rgba(${st.rgb}, 0)`);
  soft.fillStyle = gr;
  soft.fillRect(-64, -64, 128, 128);
  soft.restore();
  g.save();
  g.globalAlpha = a;
  const dot = (dx, dy, col) => ((g.fillStyle = col), g.fillRect(px(x + dx) - 1, px(y + dy) - 1, 2, 2));
  const drawn = Math.min(1, w / 0.6) * TAU;
  for (const [rx, ry, col, step] of [[RING.rx, RING.ry, st.light, 0.035], [RING.rx - 8, RING.ry - 3, `rgba(${st.rgb}, 0.8)`, 0.05]]) {
    for (let a = 0; a < drawn; a += step) dot(Math.cos(Math.PI / 2 + a) * rx, Math.sin(Math.PI / 2 + a) * ry, col);
  }
  if (w > 0.3) {
    for (let i = 0; i < 6; i++) {
      const q = t / 260 + (i * TAU) / 6;
      const rx = Math.cos(q) * (RING.rx - 4);
      const ry = Math.sin(q) * (RING.ry - 1.5);
      dot(rx, ry - 2, "#ffffff");
      for (const o of [-2, 0, 2]) dot(rx + o, ry, st.light);
    }
  }
  g.restore();
}

/** The rune ring's radii (px): it rings a unit's cell. */
export const RING = { rx: 34, ry: 12 };

/** The orb that swells in the caster's hand `h` through the gather (`w` 0..1, from 0.3), crackling
 *  from halfway, and at the flight's start (`f`) collapses into a four-point flare, `t` ms in. A disc
 *  of the element's colours with an ink rim and a white core, on `g`; its light on `soft`. */
export function orb(g, soft, st, h, w, f, t, seed) {
  const c = f > 0 ? Math.min(1, f / 0.3) : 0;
  const r = f > 0 ? 10 * (1 - c) : w < 0.3 ? 0 : 2 + 8 * (1 - (1 - (w - 0.3) / 0.7) ** 2);
  soft.save();
  soft.globalCompositeOperation = "lighter";
  const rr = 26 + 30 * Math.min(1, w);
  const gr = soft.createRadialGradient(h[0], h[1], 1, h[0], h[1], rr);
  gr.addColorStop(0, `rgba(${st.rgb}, ${0.75 * Math.min(1, w) * (1 - 0.6 * c)})`);
  gr.addColorStop(1, `rgba(${st.rgb}, 0)`);
  soft.fillStyle = gr;
  soft.fillRect(h[0] - rr, h[1] - rr, 2 * rr, 2 * rr);
  soft.restore();
  g.save();
  const disc = (rad, col) => {
    const R2 = Math.round(rad);
    g.fillStyle = col;
    for (let y = -R2; y <= R2; y += 2) {
      const half = Math.round(Math.sqrt(Math.max(0, R2 * R2 - y * y)));
      g.fillRect(px(h[0] - half), px(h[1] + y), 2 * half || 2, 2);
    }
  };
  if (r >= 1) {
    disc(r + 2, "#0b0816");
    disc(r, st.motes[2] ?? st.light);
    disc(r * 0.7, st.light);
    disc(r * 0.35, "#ffffff");
  }
  // crackle off it, a new set every 40 ms
  if (w > 0.5 && f === 0) {
    const R = rnd(seed + Math.floor(t / 40) * 101);
    g.fillStyle = "#ffffff";
    for (let i = 0; i < 3; i++) {
      let [x, y] = h;
      let a = R() * TAU;
      for (let s = 0; s < 3; s++) {
        const nx = x + Math.cos(a) * (r + 5);
        const ny = y + Math.sin(a) * (r + 5);
        for (let k = 0; k <= 1; k += 0.15) g.fillRect(px(x + (nx - x) * k), px(y + (ny - y) * k), 2, 2);
        [x, y] = [nx, ny];
        a += (R() - 0.5) * 1.6;
      }
    }
  }
  // the flare: two crossed diamonds, white on an ink edge, growing as the orb collapses
  if (f > 0 && f < 0.6) {
    const s = 6 + 40 * c;
    const fw = Math.max(2, s * 0.14);
    g.globalAlpha = f < 0.4 ? 1 : 1 - (f - 0.4) / 0.2;
    g.translate(px(h[0]), px(h[1]));
    g.rotate(Math.PI / 4);
    const dia = (a, b) => (g.beginPath(), g.moveTo(a, 0), g.lineTo(0, b), g.lineTo(-a, 0), g.lineTo(0, -b), g.closePath());
    g.strokeStyle = "#0b0816";
    g.lineWidth = 2;
    for (const [a, b] of [[s, fw], [fw, s]]) (dia(a, b), g.stroke());
    g.fillStyle = "#ffffff";
    for (const [a, b] of [[s, fw], [fw, s]]) (dia(a, b), g.fill());
  }
  g.restore();
}

/** The windup's gather at progress `w` (0..1) round hand `h` over feet `A`, `t` ms into it. */
export function gather(g, soft, st, A, h, w, t, seed) {
  const R = rnd(seed);
  // the glow building in the hand
  soft.save();
  soft.globalAlpha = Math.min(1, w * 1.2);
  const rr = 6 + 16 * w;
  const gr = soft.createRadialGradient(h[0], h[1], 1, h[0], h[1], rr * 1.8);
  gr.addColorStop(0, "rgba(255, 255, 255, 0.95)");
  gr.addColorStop(0.35, `rgba(${st.rgb}, 0.75)`);
  gr.addColorStop(1, `rgba(${st.rgb}, 0)`);
  soft.fillStyle = gr;
  soft.fillRect(h[0] - rr * 2, h[1] - rr * 2, rr * 4, rr * 4);
  soft.restore();
  g.save();
  const kind = st.gather;
  if (kind === "beam" || kind === "ray") {
    // light from above onto the caster
    const bw = 10 + 8 * w;
    soft.save();
    soft.globalAlpha = 0.55 * w;
    const lg = soft.createLinearGradient(0, A[1] - 260, 0, A[1]);
    lg.addColorStop(0, `rgba(${st.rgb}, 0)`);
    lg.addColorStop(0.6, `rgba(${st.rgb}, 0.6)`);
    lg.addColorStop(1, "rgba(255, 255, 255, 0.8)");
    soft.fillStyle = lg;
    soft.fillRect(A[0] - bw, A[1] - 260, bw * 2, 262);
    soft.restore();
  }
  if (kind === "arcs") {
    // short forks crackling round the caster, new ones every 40 ms
    const F = rnd(seed + Math.floor(t / 40));
    g.strokeStyle = st.light;
    g.lineWidth = 1;
    for (let i = 0; i < 2 + Math.round(3 * w); i++) {
      const a0 = F() * TAU;
      jag(g, [h[0] + Math.cos(a0) * 26, h[1] + Math.sin(a0) * 22], h, 4, 6, F);
    }
  }
  // the element drawn in to the hand
  const n = kind === "beam" ? 6 : 12;
  for (let i = 0; i < n; i++) {
    const a0 = R() * TAU;
    const d0 = 34 + R() * 30;
    const lag = R() * 0.35;
    const k = Math.max(0, Math.min(1, (w - lag) / (1 - lag)));
    if (k <= 0 || k >= 1) continue;
    const spin = kind === "leaves" || kind === "swirl" ? 2.4 * k : 0;
    const d = d0 * (1 - k);
    let x = h[0] + Math.cos(a0 + spin) * d;
    let y = h[1] + Math.sin(a0 + spin) * d * 0.8;
    if (kind === "smoke") y += 16 * (1 - k);
    if (kind === "swirl") y = A[1] - 6 + Math.sin(a0 + spin) * 8 * (1 - k) - 62 * k;
    const col = st.motes[i % st.motes.length];
    g.globalAlpha = 0.4 + 0.6 * k;
    g.fillStyle = col;
    if (kind === "crystals") diamond(g, x, y, 3, 5, col);
    else if (kind === "leaves") {
      g.fillRect(px(x) - 2, px(y), 4, 2);
      g.fillRect(px(x) - 1, px(y) - 1, 2, 4);
    } else if (kind === "smoke") {
      g.globalAlpha = 0.5 * (1 - k * 0.5);
      g.fillRect(px(x) - 3, px(y) - 3, 6, 6);
    } else if (kind === "runes") rune(g, x, y, i, col);
    else g.fillRect(px(x) - 1, px(y) - 1, i % 3 === 0 ? 3 : 2, i % 3 === 0 ? 3 : 2);
  }
  g.restore();
}

/** A small rune (one of four marks) at (x, y). */
function rune(g, x, y, i, col) {
  const X = px(x);
  const Y = px(y);
  g.fillStyle = col;
  switch (i % 4) {
    case 0:
      g.fillRect(X - 2, Y, 5, 1), g.fillRect(X, Y - 2, 1, 5);
      break;
    case 1:
      g.fillRect(X - 2, Y - 2, 1, 5), g.fillRect(X - 2, Y - 2, 4, 1), g.fillRect(X - 2, Y, 3, 1);
      break;
    case 2:
      g.fillRect(X - 2, Y + 2, 5, 1), g.fillRect(X - 1, Y, 3, 1), g.fillRect(X, Y - 2, 1, 1);
      break;
    default:
      g.fillRect(X - 2, Y - 2, 1, 1), g.fillRect(X - 1, Y - 1, 1, 1), g.fillRect(X, Y, 1, 1), g.fillRect(X + 1, Y - 1, 1, 1), g.fillRect(X + 2, Y - 2, 1, 1);
  }
}

/** A diamond (a crystal, a shard) at (x, y), `w` wide and `h` tall, with a white edge. */
function diamond(g, x, y, w, h, col, ang = 0) {
  g.save();
  g.translate(px(x), px(y));
  if (ang) g.rotate(ang);
  g.beginPath();
  g.moveTo(0, -h);
  g.lineTo(w, 0);
  g.lineTo(0, h);
  g.lineTo(-w, 0);
  g.closePath();
  g.fillStyle = col;
  g.fill();
  g.strokeStyle = "rgba(255, 255, 255, 0.9)";
  g.lineWidth = 1;
  g.stroke();
  g.restore();
}

/** A jagged line from `a` to `b` in `n` segments, each knocked aside up to `amp` px. */
function jag(g, a, b, n, amp, R) {
  g.beginPath();
  g.moveTo(px(a[0]), px(a[1]));
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  const L = Math.hypot(dx, dy) || 1;
  const nx = -dy / L;
  const ny = dx / L;
  for (let i = 1; i < n; i++) {
    const k = i / n;
    const o = (R() - 0.5) * 2 * amp;
    g.lineTo(px(a[0] + dx * k + nx * o), px(a[1] + dy * k + ny * o));
  }
  g.lineTo(px(b[0]), px(b[1]));
  g.stroke();
}

/** A bolt from `a` to `b`: a wide halo, a light body and a white core, forking once. */
export function bolt(g, soft, st, a, b, alpha, R) {
  if (alpha <= 0) return;
  const segs = Math.max(5, Math.round(Math.hypot(b[0] - a[0], b[1] - a[1]) / 18));
  const S = R();
  const same = () => rnd(Math.floor(S * 1e9));
  soft.save();
  soft.globalAlpha = 0.5 * alpha;
  soft.strokeStyle = `rgba(${st.rgb}, 0.8)`;
  soft.lineWidth = 9;
  soft.lineCap = "round";
  jag(soft, a, b, segs, 12, same());
  soft.restore();
  g.save();
  g.globalAlpha = alpha;
  g.lineCap = "round";
  g.strokeStyle = st.light;
  g.lineWidth = 3;
  jag(g, a, b, segs, 12, same());
  g.strokeStyle = "#ffffff";
  g.lineWidth = 1;
  jag(g, a, b, segs, 12, same());
  // a fork off the middle
  const m = [a[0] + (b[0] - a[0]) * 0.55, a[1] + (b[1] - a[1]) * 0.55];
  g.strokeStyle = st.light;
  jag(g, m, [m[0] + (R() - 0.3) * 40, m[1] + 18 + R() * 20], 3, 5, R);
  g.restore();
}

/** A projectile of look `st` at `p` flying along `dir` (unit vector), `k` along its flight, `t` ms:
 *  the element's own picture `im` when there is one (drawn facing right, turned to `dir`), else
 *  drawn: a core, a tail and its trail of motes. */
export function projectile(g, soft, st, p, dir, k, t, im, seed) {
  const ang = Math.atan2(dir[1], dir[0]);
  const R = rnd(seed);
  // a soft light round it
  soft.save();
  soft.globalAlpha = 0.85;
  const gr = soft.createRadialGradient(p[0], p[1], 1, p[0], p[1], 26);
  gr.addColorStop(0, `rgba(${st.rgb}, 0.8)`);
  gr.addColorStop(1, `rgba(${st.rgb}, 0)`);
  soft.fillStyle = gr;
  soft.fillRect(p[0] - 30, p[1] - 30, 60, 60);
  soft.restore();
  // its trail: motes left behind along the way it came
  g.save();
  for (let i = 0; i < 10; i++) {
    const back = 6 + i * 5 + R() * 4;
    const off = (R() - 0.5) * 10;
    g.globalAlpha = 0.85 * (1 - i / 10);
    g.fillStyle = st.motes[i % st.motes.length];
    const sz = i < 3 ? 3 : 2;
    g.fillRect(px(p[0] - dir[0] * back - dir[1] * off) - 1, px(p[1] - dir[1] * back + dir[0] * off) - 1, sz, sz);
  }
  g.restore();
  if (im) {
    g.save();
    g.translate(px(p[0]), px(p[1]));
    g.rotate(ang);
    g.imageSmoothingEnabled = false;
    // its front at the point
    g.drawImage(im, -im.width + 6, -Math.round(im.height / 2));
    g.restore();
    return;
  }
  g.save();
  g.translate(px(p[0]), px(p[1]));
  g.rotate(ang);
  const travel = st.travel;
  if (travel === "lance") {
    // a long shard of ice
    g.fillStyle = st.dark;
    g.beginPath();
    g.moveTo(10, 0), g.lineTo(-4, -5), g.lineTo(-30, 0), g.lineTo(-4, 5), g.closePath();
    g.fill();
    g.fillStyle = st.light;
    g.beginPath();
    g.moveTo(9, 0), g.lineTo(-4, -3), g.lineTo(-26, 0), g.lineTo(-4, 1), g.closePath();
    g.fill();
    g.fillStyle = "#ffffff";
    g.fillRect(-2, -2, 8, 1);
  } else if (travel === "wisp") {
    // a pale skull, its eyes dark, its jaw open
    g.rotate(-ang);
    g.fillStyle = st.dark;
    g.fillRect(-7, -7, 14, 13);
    g.fillStyle = st.light;
    g.fillRect(-6, -6, 12, 9);
    g.fillRect(-4, 3, 8, 3);
    g.fillStyle = st.dark;
    g.fillRect(-4, -3, 3, 3);
    g.fillRect(1, -3, 3, 3);
    g.fillRect(-1, 1, 2, 2);
    g.fillStyle = `rgb(${st.rgb})`;
    g.fillRect(-3, -2, 1, 1);
    g.fillRect(2, -2, 1, 1);
  } else if (travel === "whip") {
    // the vine's barbed head
    g.fillStyle = st.dark;
    g.beginPath();
    g.moveTo(8, 0), g.lineTo(-6, -6), g.lineTo(-3, 0), g.lineTo(-6, 6), g.closePath();
    g.fill();
    g.fillStyle = `rgb(${st.rgb})`;
    g.fillRect(-4, -1, 9, 2);
  } else if (travel === "wave") {
    // a crest of water curling forward
    g.rotate(-ang);
    const f = dir[0] >= 0 ? 1 : -1;
    g.scale(f, 1);
    g.fillStyle = st.dark;
    g.beginPath();
    g.moveTo(-26, 10), g.quadraticCurveTo(-10, -22, 12, -14), g.quadraticCurveTo(2, -10, 4, 2), g.lineTo(10, 10), g.closePath();
    g.fill();
    g.fillStyle = `rgb(${st.rgb})`;
    g.beginPath();
    g.moveTo(-22, 10), g.quadraticCurveTo(-8, -16, 9, -12), g.quadraticCurveTo(0, -8, 2, 4), g.lineTo(6, 10), g.closePath();
    g.fill();
    g.fillStyle = "#ffffff";
    g.fillRect(-6, -17, 14, 2);
    g.fillRect(6, -14, 4, 3);
  } else if (travel === "star" || travel === "fall") {
    g.rotate(t / 90);
    diamond(g, 0, 0, 3, 9, st.light);
    diamond(g, 0, 0, 9, 3, st.light);
    g.fillStyle = "#ffffff";
    g.fillRect(-1, -1, 3, 3);
  } else {
    // a ball of the element: a white core in its colour, a tail behind
    g.scale(1.4, 1.4);
    g.fillStyle = `rgba(${st.rgb}, 0.9)`;
    g.beginPath();
    g.moveTo(-24, 0), g.lineTo(-4, -7), g.lineTo(-4, 7), g.closePath();
    g.fill();
    g.fillStyle = st.dark;
    g.beginPath();
    g.arc(0, 0, 8, 0, TAU);
    g.fill();
    g.fillStyle = `rgb(${st.rgb})`;
    g.beginPath();
    g.arc(0, 0, 7, 0, TAU);
    g.fill();
    g.fillStyle = st.light;
    g.beginPath();
    g.arc(1, -1, 4, 0, TAU);
    g.fill();
    g.fillStyle = "#ffffff";
    g.fillRect(0, -2, 3, 3);
  }
  g.restore();
}

/** The flight at `f` (0..1) of look `st` from hand `h` to the torsos `pts` (the struck's, the first
 *  first), along `dir`; `ims`: the element's pictures (`proj`). Light from the sky and falling stars
 *  come down on each target; a bolt forks out only at the end; the rest fly. */
export function flight(g, soft, st, h, pts, dir, f, t, ims, seed, top) {
  const R = rnd(seed);
  const travel = st.travel;
  const to = flightTargets(travel, pts);
  if (travel === "bolt") {
    // the air crackles, then the bolt is simply there for the last stretch
    if (f < 0.55) return;
    const fl = (Math.floor(t / 35) % 2 === 0 ? 1 : 0.65) * Math.min(1, (f - 0.55) / 0.15);
    let from = h;
    for (const p of to) {
      bolt(g, soft, st, from, p, fl, rnd(seed + Math.floor(t / 35) + p[0]));
      from = p;
    }
    return;
  }
  if (travel === "ray" || travel === "fall") {
    for (const [i, p] of to.entries()) {
      const k = Math.max(0, Math.min(1, (f - i * 0.08) / 0.85));
      if (k <= 0) continue;
      const y0 = top;
      const q = [p[0] + (travel === "fall" ? (1 - k) * 60 * (i % 2 ? -1 : 1) : 0), y0 + (p[1] - y0) * k];
      if (travel === "ray") {
        // a beam reaching down
        soft.save();
        soft.globalAlpha = 0.7;
        const lg = soft.createLinearGradient(0, y0, 0, q[1]);
        lg.addColorStop(0, `rgba(${st.rgb}, 0)`);
        lg.addColorStop(1, `rgba(${st.rgb}, 0.85)`);
        soft.fillStyle = lg;
        soft.fillRect(p[0] - 9, y0, 18, q[1] - y0);
        soft.restore();
        g.save();
        g.fillStyle = "#ffffff";
        g.globalAlpha = 0.9;
        g.fillRect(px(p[0]) - 1, px(y0), 3, px(q[1] - y0));
        g.restore();
      } else projectile(g, soft, st, q, [q[0] > p[0] ? -0.45 : 0.45, 0.9], k, t, null, seed + i);
    }
    return;
  }
  for (const [i, p] of to.entries()) {
    const k = Math.min(1, f);
    const q = pathAt(travel, h, p, k);
    const q2 = pathAt(travel, h, p, Math.min(1, k + 0.02));
    const L = Math.hypot(q2[0] - q[0], q2[1] - q[1]) || 1;
    const d = L > 0.01 ? [(q2[0] - q[0]) / L, (q2[1] - q[1]) / L] : dir;
    if (travel === "whip") {
      // the vine behind its head, thorns along it
      g.save();
      g.strokeStyle = st.dark;
      g.lineWidth = 4;
      g.beginPath();
      const steps = 14;
      for (let s = 0; s <= steps; s++) {
        const u = (k * s) / steps;
        const w = pathAt("arc", h, p, u);
        const y = w[1] + Math.sin(u * 9 + t / 60) * 6 * (1 - u);
        s ? g.lineTo(px(w[0]), px(y)) : g.moveTo(px(w[0]), px(y));
      }
      g.stroke();
      g.strokeStyle = `rgb(${st.rgb})`;
      g.lineWidth = 2;
      g.stroke();
      g.fillStyle = st.dark;
      for (let s = 1; s < steps; s += 2) {
        const u = (k * s) / steps;
        const w = pathAt("arc", h, p, u);
        g.fillRect(px(w[0]) - 1, px(w[1] + Math.sin(u * 9 + t / 60) * 6 * (1 - u)) - 4, 2, 3);
      }
      g.restore();
      projectile(g, soft, st, pathAt("arc", h, p, k), d, k, t, ims?.proj ?? null, seed + i);
    } else projectile(g, soft, st, q, d, k, t, ims?.proj ?? null, seed + i);
  }
}

/** The impact of look `st` on one target at feet (x, y), `t` ms after the contact frame, `a` its
 *  fade (1 through the hold), `big` the first target's (the splash's are smaller); `card` true when
 *  an impact card carries the blow (only the light and the motion are drawn then). */
export function impact(g, soft, st, x, y, t, a, big, card, seed, top) {
  if (a <= 0) return;
  const R = rnd(seed);
  const s = big ? 1 : 0.7;
  const kind = st.impact ?? "star";
  const open = Math.min(1, t / 90);
  // the light on the struck
  soft.save();
  soft.globalAlpha = a * Math.max(0.25, 1 - t / 500);
  const rr = (34 + 16 * open) * s;
  const gr = soft.createRadialGradient(x, y - 44, 2, x, y - 44, rr);
  gr.addColorStop(0, "rgba(255, 255, 255, 0.9)");
  gr.addColorStop(0.4, `rgba(${st.rgb}, 0.65)`);
  gr.addColorStop(1, `rgba(${st.rgb}, 0)`);
  soft.fillStyle = gr;
  soft.fillRect(x - rr, y - 44 - rr, rr * 2, rr * 2);
  soft.restore();
  if (card) return;
  g.save();
  g.globalAlpha = a;
  if (kind === "flames") {
    // tongues of flame licking up round the target, flickering
    for (let i = 0; i < 9; i++) {
      const ox = (R() - 0.5) * 56 * s;
      const h = (26 + R() * 40) * s * (0.6 + 0.4 * open) * (0.85 + 0.15 * Math.sin(t / 50 + i));
      const w = (6 + R() * 6) * s;
      const b = y + 2 - R() * 18 * s;
      flame(g, x + ox, b, w, h, i % 3 === 0 ? "#fff2a0" : i % 3 === 1 ? "#ffb02e" : "#ff5a1e");
    }
    // smoke rising off it
    for (let i = 0; i < 4; i++) {
      g.globalAlpha = a * 0.35 * Math.min(1, t / 200);
      g.fillStyle = "#3a302c";
      g.fillRect(px(x + (R() - 0.5) * 40 * s) - 4, px(y - 70 * s - t / 30 - R() * 20) - 4, 8, 8);
    }
  } else if (kind === "shards") {
    // ice spikes up out of the ground and shards flung out
    for (let i = 0; i < 6; i++) {
      const ox = (i - 2.5) * 10 * s;
      const h = (20 + R() * 26) * s * open;
      diamond(g, x + ox, y - h / 2, 3 + R() * 2, h / 2, i % 2 ? st.light : "#7fcfff", (R() - 0.5) * 0.5);
    }
    for (let i = 0; i < 8; i++) {
      const q = R() * TAU;
      const d = (16 + 40 * Math.min(1, t / 160)) * s;
      diamond(g, x + Math.cos(q) * d, y - 44 + Math.sin(q) * d * 0.7, 2, 4, "#ffffff", q);
    }
  } else if (kind === "strike") {
    // the bolt from the sky, flickering out
    const fl = t < 260 ? (Math.floor(t / 40) % 2 ? 0.7 : 1) : Math.max(0, 1 - (t - 260) / 200);
    bolt(g, soft, st, [x + (R() - 0.5) * 20, top], [x, y - 20], fl * a, rnd(seed + Math.floor(t / 40)));
    g.globalAlpha = a;
    g.strokeStyle = st.light;
    g.lineWidth = 2;
    g.beginPath();
    g.ellipse(px(x), px(y), 26 * s * open, 8 * s * open, 0, 0, TAU);
    g.stroke();
  } else if (kind === "souls") {
    // dark smoke round the target and pale souls rising out of it
    for (let i = 0; i < 7; i++) {
      g.globalAlpha = a * 0.6;
      g.fillStyle = i % 2 ? st.dark : "#4a2a5e";
      const q = (i / 7) * TAU + t / 600;
      g.fillRect(px(x + Math.cos(q) * 22 * s) - 5, px(y - 30 + Math.sin(q) * 10) - 5, 10, 10);
    }
    for (let i = 0; i < 3; i++) {
      const rise = (t / 1000) * 60 + i * 14;
      const sx = x + (i - 1) * 16 * s + Math.sin(t / 120 + i) * 4;
      const sy = y - 40 - rise;
      g.globalAlpha = a * Math.max(0, 1 - rise / 110);
      g.fillStyle = st.light;
      g.fillRect(px(sx) - 4, px(sy) - 4, 8, 7);
      g.fillRect(px(sx) - 2, px(sy) + 3, 4, 6);
      g.fillStyle = st.dark;
      g.fillRect(px(sx) - 3, px(sy) - 2, 2, 2);
      g.fillRect(px(sx) + 1, px(sy) - 2, 2, 2);
    }
  } else if (kind === "pillar") {
    // a column of light from the sky onto the target
    const w = (22 - 10 * Math.min(1, t / 400)) * s;
    soft.save();
    soft.globalAlpha = a * 0.75;
    const lg = soft.createLinearGradient(0, top, 0, y);
    lg.addColorStop(0, `rgba(${st.rgb}, 0.1)`);
    lg.addColorStop(1, "rgba(255, 255, 255, 0.9)");
    soft.fillStyle = lg;
    soft.fillRect(x - w, top, w * 2, y - top);
    soft.restore();
    g.fillStyle = "#ffffff";
    g.fillRect(px(x) - 2, px(top), 4, px(y - top));
    g.strokeStyle = st.light;
    g.lineWidth = 2;
    g.beginPath();
    g.ellipse(px(x), px(y), (30 + 20 * open) * s, (9 + 6 * open) * s, 0, 0, TAU);
    g.stroke();
    for (let i = 0; i < 6; i++) {
      g.fillStyle = st.motes[i % st.motes.length];
      g.fillRect(px(x + (R() - 0.5) * 50 * s), px(y - R() * 90 - t / 20), 2, 2);
    }
  } else if (kind === "thorns") {
    // brambles out of the ground round the feet
    for (let i = 0; i < 7; i++) {
      const ox = (i - 3) * 9 * s + (R() - 0.5) * 6;
      const h = (22 + R() * 30) * s * Math.min(1, t / 70);
      const lean = (R() - 0.5) * 0.6;
      g.save();
      g.translate(px(x + ox), px(y + 2));
      g.rotate(lean);
      g.fillStyle = st.dark;
      g.beginPath();
      g.moveTo(-4, 0), g.lineTo(0, -h), g.lineTo(4, 0), g.closePath();
      g.fill();
      g.fillStyle = `rgb(${st.rgb})`;
      g.beginPath();
      g.moveTo(-2, 0), g.lineTo(0, -h + 4), g.lineTo(1, 0), g.closePath();
      g.fill();
      g.fillStyle = st.dark;
      g.fillRect(2, -h * 0.5, 3, 1);
      g.fillRect(-4, -h * 0.3, 3, 1);
      g.restore();
    }
    // a cloud of spores drifting up
    for (let i = 0; i < 8; i++) {
      g.globalAlpha = a * 0.7;
      g.fillStyle = i % 2 ? "#e7f07a" : "#9ad04a";
      g.fillRect(px(x + (R() - 0.5) * 60 * s), px(y - 30 - R() * 40 - t / 25), 2, 2);
    }
  } else if (kind === "splash") {
    // the water crashing: drops flung out and up, falling back, a ring on the ground
    const tt = t / 1000;
    for (let i = 0; i < 14; i++) {
      const vx = (R() - 0.5) * 160 * s;
      const vy = -(90 + R() * 120) * s;
      const dx = vx * tt;
      const dy = vy * tt + 420 * tt * tt;
      if (dy > 10) continue;
      g.fillStyle = i % 3 ? `rgb(${st.rgb})` : "#ffffff";
      g.fillRect(px(x + dx) - 1, px(y - 30 + dy) - 1, i % 4 ? 2 : 3, i % 4 ? 3 : 4);
    }
    g.strokeStyle = st.light;
    g.lineWidth = 2;
    g.beginPath();
    g.ellipse(px(x), px(y), (20 + 34 * Math.min(1, t / 300)) * s, (6 + 9 * Math.min(1, t / 300)) * s, 0, 0, TAU);
    g.stroke();
  } else {
    // an eight-pointed star turning slowly
    const r = (18 + 10 * open) * s;
    g.save();
    g.translate(px(x), px(y - 46));
    g.rotate(t / 700);
    diamond(g, 0, 0, r * 0.18, r, st.light);
    diamond(g, 0, 0, r, r * 0.18, st.light);
    g.rotate(Math.PI / 4);
    diamond(g, 0, 0, r * 0.12, r * 0.6, `rgb(${st.rgb})`);
    diamond(g, 0, 0, r * 0.6, r * 0.12, `rgb(${st.rgb})`);
    g.restore();
  }
  g.restore();
}

/** A tongue of flame standing at (x, b), `w` wide and `h` tall. */
function flame(g, x, b, w, h, col) {
  g.fillStyle = col;
  g.beginPath();
  g.moveTo(px(x - w), px(b));
  g.quadraticCurveTo(px(x - w), px(b - h * 0.6), px(x), px(b - h));
  g.quadraticCurveTo(px(x + w * 0.4), px(b - h * 0.5), px(x + w), px(b));
  g.closePath();
  g.fill();
}

/** A charm (`hex` false) or hex landing on the unit at feet (x, y), `t` ms after the contact frame,
 *  `a` its fade: a charm's ring rises from the feet to the head and its motes climb, a hex's ring
 *  closes down from over the head and its motes sink; `icon` the spell's, over the head. */
export function charmMark(g, soft, st, x, y, t, a, hex, icon, seed) {
  if (a <= 0) return;
  const R = rnd(seed);
  const k = Math.min(1, t / 420);
  const e = 1 - (1 - k) * (1 - k);
  const ry = hex ? y - 96 + 92 * e : y - 4 - 84 * e;
  const rw = hex ? 30 - 10 * e : 22 + 6 * e;
  soft.save();
  soft.globalAlpha = a * 0.55;
  const gr = soft.createRadialGradient(x, y - 44, 2, x, y - 44, 54);
  gr.addColorStop(0, `rgba(${st.rgb}, 0.55)`);
  gr.addColorStop(1, `rgba(${st.rgb}, 0)`);
  soft.fillStyle = gr;
  soft.fillRect(x - 56, y - 100, 112, 112);
  soft.restore();
  // a column of light up through the unit (a charm), or a shadow pressing down on it (a hex),
  // brightest as it lands
  const flash = Math.max(0, 1 - t / 520);
  soft.save();
  soft.globalAlpha = a * (0.25 + 0.6 * flash);
  const cg = soft.createLinearGradient(0, y - 130, 0, y);
  cg.addColorStop(0, hex ? `rgba(${st.rgb}, 0.9)` : `rgba(${st.rgb}, 0)`);
  cg.addColorStop(1, hex ? `rgba(${st.rgb}, 0)` : `rgba(${st.rgb}, 0.9)`);
  soft.fillStyle = cg;
  // soft at its sides
  soft.filter = "blur(7px)";
  soft.fillRect(x - 18, y - 130, 36, 132);
  soft.filter = "none";
  soft.restore();
  // arrows climbing (a charm) or sinking (a hex) through the column
  g.save();
  for (let i = 0; i < 3; i++) {
    const run = ((t / 700 + i / 3) % 1) * 80;
    const ay = hex ? y - 110 + run : y - 20 - run;
    g.globalAlpha = a * Math.sin(((t / 700 + i / 3) % 1) * Math.PI) * 0.9;
    g.fillStyle = hex ? st.dark : st.light;
    const ax = px(x + (i - 1) * 16);
    for (let r = 0; r < 4; r++) g.fillRect(ax - r, px(ay) + (hex ? r : 3 - r), 1 + 2 * r, 1);
    g.fillRect(ax - 1, px(ay) + (hex ? -4 : 4), 3, 4);
  }
  g.restore();
  g.save();
  g.globalAlpha = a * (k < 1 ? 1 : Math.max(0.35, 1 - (t - 420) / 500));
  g.strokeStyle = hex ? st.dark : st.light;
  g.lineWidth = 3;
  g.beginPath();
  g.ellipse(px(x), px(ry), rw, rw * 0.32, 0, 0, TAU);
  g.stroke();
  g.strokeStyle = hex ? `rgb(${st.rgb})` : "#ffffff";
  g.lineWidth = 1;
  g.stroke();
  g.restore();
  // motes climbing or sinking round the unit
  g.save();
  for (let i = 0; i < 10; i++) {
    const ox = (R() - 0.5) * 44;
    const ph = R();
    const run = ((t / 900 + ph) % 1) * 90;
    const my = hex ? y - 100 + run : y - run;
    g.globalAlpha = a * Math.sin(((t / 900 + ph) % 1) * Math.PI);
    g.fillStyle = hex ? (i % 2 ? st.dark : `rgb(${st.rgb})`) : st.motes[i % st.motes.length];
    g.fillRect(px(x + ox), px(my), 3, i % 3 === 0 ? 5 : 3);
  }
  g.restore();
  // the spell's icon popping in over the head
  if (icon) {
    const pop = t < 140 ? 0.6 + 0.4 * (t / 140) + 0.25 * Math.sin((t / 140) * Math.PI) : 1;
    const S = Math.round(24 * pop);
    g.save();
    g.globalAlpha = a;
    g.imageSmoothingEnabled = false;
    g.fillStyle = "rgba(8, 6, 18, 0.85)";
    g.fillRect(px(x - S / 2) - 2, px(y - 150 - S / 2) - 2, S + 4, S + 4);
    g.strokeStyle = hex ? `rgb(${st.rgb})` : st.light;
    g.lineWidth = 1;
    g.strokeRect(px(x - S / 2) - 1.5, px(y - 150 - S / 2) - 1.5, S + 3, S + 3);
    g.drawImage(icon, px(x - S / 2), px(y - 150 - S / 2), S, S);
    g.restore();
  }
}
