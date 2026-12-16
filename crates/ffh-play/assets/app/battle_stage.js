// The battle stage (the formation-battle prototype's battlefield): the two lines side by side on
// a field of M7 tiles at 1x, the attacker's block of three ranks on the left facing right, the
// defender's on the right facing left, the lanes as rows, a no-man's-land between the fronts; the
// ground round the field dimmed, with its scenery (each side's wood round a forest or jungle, the
// city behind its defenders). The same stage serves the plan, the battle and the report. Drawing is
// a function of a scene description (figures, effects), so the screens own their state. Canvas and
// DOM; the geometry is the battle overlay's 1280 x 800 frame (battle.js centres it).
//
// Art: the M7 sprites (`app/iso`, docs/ISO.md) and, for the units that have them, the anim-sprint
// sets (`app/anim/<unit>_<idle|strike|flinch|death>.png`: strips of 160 x 128 frames, the feet
// at (80, 126); anim-sprint/ANIMATING_UNITS.md). Pixel art is drawn at 1x, but for the watch
// screen's breathing (a squash of 2% at most) and its snap (battle_snap.js: a lean, up to 8% larger).
// Key poses (`app/pose/<unit>_<attack|hit>.png`: one 160 x 128 frame each, the feet at (80, 126)) give
// a unit without the strips the one frame its snap holds; impact cards (`app/fx/<card>_<back|front>.png`)
// are what a ranged blow does where it lands (anim-sprint/ANIMATING_UNITS.md, "Impact cards and key
// poses"; made by anim-sprint/lib/impact_cards.py). A unit without a death strip falls in a white
// flash, breaks up into blocks blown away from the enemy and leaves its remains on the ground.

import { h } from "./dom.js";
import { SPRITES } from "./iso/sprites.js";
import { unitSpriteKeys, ISO_TABLES } from "./iso.js";
import { tyName, tyIdx, ROWS, groundTags, sideIdentity } from "./battle_log.js";
import { KEY_POSES } from "./key_poses.js";
import { FX } from "./battle_spellfx.js";
import { civDye, dyeFor } from "./r3d/hd2d/civdye.js";
import { bannerIn, ownerColor, darken, rgbOf, BANNER_FOOT, sideBadge } from "./banner.js";
import { CIV_DYES } from "./r3d/hd2d/civdye.js";

export const FRAME_W = 1280;
export const FRAME_H = 800;

const spriteUrl = (key) => new URL(`./iso/${key}.png`, import.meta.url).href;
const animUrl = (unit, anim) => new URL(`./anim/${unit}_${anim}.png`, import.meta.url).href;
const poseUrl = (unit, pose) => new URL(`./pose/${unit}_${pose}.png`, import.meta.url).href;
const fxUrl = (card, layer) => new URL(`./fx/${card}_${layer}.png`, import.meta.url).href;

/** The anim-sprint sets the client ships (their timings are the sets' manifests'), by the short
 *  name of the M7 sprite they animate; `left`: the set faces lower-left. The strips the screens
 *  draw (the sets' walk strips are not: nobody walks on the battlefield). */
const ANIM_SETS = { axeman: {}, champion: { left: true }, phalanx: {}, swordsman: {}, warrior: {} };
export const ANIMS = {
  idle: [250, 250, 250, 250],
  strike: [100, 120, 160, 50, 120, 120, 100, 100],
  flinch: [80, 120, 120, 120],
  death: [80, 120, 140, 200, 80, 80, 80, 400],
};
// The key poses the client ships (key_poses.js, written with them): by the short name of the M7
// sprite, `attack` (held while it strikes, shoots, bombards or casts, when it has no strips) and
// `hit` (held while it is struck).
/** The impact cards the client ships (each a `back` layer, drawn behind the target, and a `front`). */
export const IMPACT_CARDS = ["rubble", "hawk", "arrows", "javelin", "cannonshot", "sling", "musket", "ram"];
/** The spell looks (battle_spellfx.js `FX`) with an impact card of their own in app/fx
 *  (`spell_<fx>_back|front.png`, anim-sprint/lib/gemini_cards.py), and those with a projectile
 *  (`spell_<fx>_proj.png`, anim-sprint/lib/spell_fx.py). The others are drawn. */
export const SPELL_CARDS = ["fire", "frost", "lightning", "death", "holy", "nature", "water", "arcane", "starfall"];
export const SPELL_PROJS = [];
/** Units whose every blow lands as their own impact card, by unit type: the ranger's hawk strikes
 *  for him, the battering ram's head drives into its target (each stays on its cell, as a shooter does). */
const UNIT_CARDS = { UNIT_RANGER: "hawk", UNIT_BATTERING_RAM: "ram" };
/** The cards units' shots and bombards land as, by unit type (anim-sprint/lib/gemini_cards.py): the bows'
 *  and crossbows' arrows, the javelin thrower's javelins, the
 *  slingers' stones, the arquebus's ball, the cannons' shot. Their other actions (a
 *  horse archer's charge) are staged as usual; a bombard without one lands as the rubble. */
const RANGED_CARDS = {
  ...Object.fromEntries(
    ["ARCHER", "ARCHER_SCORPION_CLAN", "LONGBOWMAN", "FIREBOW", "CROSSBOWMAN", "FLURRY", "MARKSMAN", "ARTHENDAIN", "FROSTLING_ARCHER", "HORSE_ARCHER", "CAMEL_ARCHER", "CENTAUR_ARCHER", "FYRDWELL", "LIZARDMAN_RANGER"].map((u) => [`UNIT_${u}`, "arrows"]),
  ),
  UNIT_JAVELIN_THROWER: "javelin",
  UNIT_CANNON: "cannonshot",
  UNIT_DWARVEN_CANNON: "cannonshot",
  UNIT_SLINGER: "sling",
  UNIT_DWARVEN_SLINGER: "sling",
  UNIT_FAWN: "sling",
  UNIT_ARQUEBUS: "musket",
  UNIT_TEUTORIX: "musket",
};
/** ms from the start of the strike strip to its blow (the frame the hit lands on). */
export const STRIKE_HIT = 430;
const ANIM_FRAME = { w: 160, h: 128, ax: 80, ay: 126 };
/** M7 unit sprites that face lower-left (the rest face lower-right), from the anim-sprint roster's
 *  facings (anim-sprint/roster_classified.json on the anim-all branch). */
const FACES_LEFT = new Set(["auric", "auric_ascended", "azer", "balseraphs_adept", "barbarian_axeman", "barnaxus", "berserker", "bloodpet", "chalid", "champion", "circle_of_urd", "clockwork_golem", "crusader", "demagog", "dwarven_soldier_runes", "flesh_golem", "harlequin", "high_priest_of_the_veil", "hill_giant", "illians_settler", "kraken", "lich", "lightbringer", "lucian", "monk", "myconid", "ogre_embers", "priest_of_kilmorph", "priest_of_leaves", "priest_of_the_veil", "revelers", "sheaim_mage", "valkyrie", "workboat"]);

export const COLORS = {
  you: "#8fb6ff",
  them: "#ff9a86",
  gold: "#f6c650",
  goldLt: "#ffe58c",
  cyan: "#4fe3ff",
  azure: ["#4a74d8", "#17368a"],
  gules: ["#d4433b", "#8a1c1c"],
};

/** A colour's lightness for the eye, 0-1. */
const lightness = ([r, g, b]) => (0.299 * r + 0.587 * g + 0.114 * b) / 255;
/** How far apart two colours look (RGB, weighted for the eye; 0-~3). */
const apart = ([r1, g1, b1], [r2, g2, b2]) => Math.hypot(2 * (r1 - r2), 4 * (g1 - g2), 3 * (b1 - b2)) / 255;
/** Below this lightness a ring or a flag sinks into the ground's shade. */
const MIN_LIGHT = 0.17;
/** Two sides closer than this would be told apart by their figures' faces only. */
const MIN_APART = 1.2;

/** A side's candidate colours, best first: its civilization's dye (what its figures wear, civdye.js:
 *  its main colour, then its second), then its player's colour (the map's borders), then its Azure or
 *  Gules. The civilization shown is the one the figures show (`shown_civ`: a disguise holds). */
function colorChoices(s, ally) {
  const civ = civShort(s?.shown_civ ?? s?.civ);
  const p = s?.player;
  return [
    ...(civ && Object.hasOwn(CIV_DYES, civ) ? CIV_DYES[civ] : []),
    ...(p === null || p === undefined ? [] : [ownerColor(p)]),
    ...(ally ? COLORS.azure : COLORS.gules),
  ];
}

/** Each side's colours for its rings, its outline, its bars, its standard and its flag: the colour
 *  its figures wear (its civilization's dye) and that colour darkened, so an army is known by its
 *  coats. A colour too dark to read on the ground is skipped, and the second side takes its next
 *  choice where its first would be hard to tell from the first side's (two red civilizations, or one
 *  civilization's civil war). */
export function sideColors(sides, me) {
  const pick = (side, avoid) =>
    colorChoices(sides?.[side], side === me).find((c) => {
      const rgb = rgbOf(c);
      return lightness(rgb) >= MIN_LIGHT && (!avoid || apart(rgb, avoid) >= MIN_APART);
    }) ?? (side === me ? COLORS.azure[0] : COLORS.gules[0]);
  const c0 = pick(0, null);
  const c1 = pick(1, rgbOf(c0));
  return [c0, c1].map((c) => [c, darken(c, 0.5)]);
}

// ---------------------------------------------------------------------------------------------
// The camera: which part of the field the frame shows, and how large. World point (cx, cy) is
// drawn at frame point (fx, fy), `z` frame px an art px. The plan and the report see the whole
// field at 1x (`CAM_1X`); the battle is watched closer (`watchCam`), at a scale the canvas's
// supersampling turns into whole device pixels (battle.js `fit`), so the pixel art stays sharp.

export const CAM_1X = Object.freeze({ z: 1, cx: 640, cy: 400, fx: 640, fy: 400 });

/** How close the battle is watched: 3 device px an art px under the usual supersampling of 2. A
 *  battle at a city is watched at `WATCH_ZOOM_CITY` (4 device px an art px at 3), so the city
 *  behind the defenders stays in the frame. */
export const WATCH_ZOOM = 1.5;
export const WATCH_ZOOM_CITY = 4 / 3;

/** The frame's band the watched field is fitted into: under the top panels, over the ticker. */
export const WATCH_BAND = { top: 92, bottom: 688 };

/** The watch screen's camera for geometry `G`: the field (its top lane's heads to its bottom edge)
 *  centred in `WATCH_BAND`, at `WATCH_ZOOM`; at a city (`city`) at `WATCH_ZOOM_CITY`, moved
 *  toward the city. */
export function watchCam(G, city = false) {
  const top = G.y0 - 116;
  const bottom = G.y0 + (G.L - 0.5) * G.pitch + 10;
  return { z: city ? WATCH_ZOOM_CITY : WATCH_ZOOM, cx: G.cx + (city ? 60 : 0), cy: (top + bottom) / 2, fx: FRAME_W / 2, fy: (WATCH_BAND.top + WATCH_BAND.bottom) / 2 };
}

/** The canvas's supersampling for zoom `z` on a screen of `px` device px a frame px: a whole
 *  number of canvas pixels an art pixel (`n * z` whole), at least `px` where that stays at most
 *  4 (else the browser scales the rest up). */
export function superOf(z, px) {
  const den = Math.abs(z * 3 - Math.round(z * 3)) < 1e-6 && !Number.isInteger(z * 2) ? 3 : Number.isInteger(z) ? 1 : 2;
  const cap = den === 1 ? 3 : den === 2 ? 4 : 3;
  let n = den;
  while (n < px - 0.01 && n + den <= cap) n += den;
  return n;
}

/** The camera `u` (0..1) of the way from `a` to `b`. */
export function camLerp(a, b, u) {
  const m = (k) => a[k] + (b[k] - a[k]) * u;
  return { z: m("z"), cx: m("cx"), cy: m("cy"), fx: m("fx"), fy: m("fy") };
}

/** World point `p` as a frame point under camera `cam`. */
export const camToFrame = (cam, [x, y]) => [cam.fx + (x - cam.cx) * cam.z, cam.fy + (y - cam.cy) * cam.z];

/** Frame point `p` as a world point under camera `cam`. */
export const camToWorld = (cam, [x, y]) => [cam.cx + (x - cam.fx) / cam.z, cam.cy + (y - cam.fy) / cam.z];

// ---------------------------------------------------------------------------------------------
// Images

const IMG = new Map();
const PENDING = new Map();

/** Picture ids for the silhouette caches: an image's URL, a dyed canvas's key. */
const SRC = new WeakMap();
const srcOf = (im) => im.src ?? SRC.get(im);

/** Image `key` from `url`, dyed in civilization `dye`'s colours (civdye.js) when given. */
function loadImage(key, url, dye = null) {
  if (IMG.has(key)) return Promise.resolve(IMG.get(key));
  if (PENDING.has(key)) return PENDING.get(key);
  const p = new Promise((resolve) => {
    const im = new Image();
    im.onload = () => {
      const out = dye ? dyedImage(im, dye) : im;
      if (dye) SRC.set(out, key);
      IMG.set(key, out);
      resolve(out);
    };
    im.onerror = () => {
      console.warn("battle: missing art", url);
      IMG.set(key, null);
      resolve(null);
    };
    im.src = url;
  });
  PENDING.set(key, p);
  return p;
}

const sprite = (key) => (SPRITES[key] ? loadImage(key, spriteUrl(key)) : Promise.resolve(null));

/** `im` on a canvas, dyed in civilization `civ`'s colours. */
function dyedImage(im, civ) {
  const c = document.createElement("canvas");
  c.width = im.width;
  c.height = im.height;
  const g = c.getContext("2d", { willReadFrequently: true });
  g.drawImage(im, 0, 0);
  const d = g.getImageData(0, 0, c.width, c.height);
  civDye(d.data, civ);
  g.putImageData(d, 0, 0);
  return c;
}

/** An image key of figure `fig`'s art (`id`), its dye's variant when the figure is dyed. */
const dyedKey = (fig, id) => (fig.dye ? `${id}~${fig.dye}` : id);

/** Figure `fig`'s sprite, dyed when it is. */
const figSprite = (fig) => (SPRITES[fig.key] ? loadImage(dyedKey(fig, fig.key), spriteUrl(fig.key), fig.dye) : Promise.resolve(null));

/** The civilization's short name (`calabim`) of a side's `civ` (index or type name). */
function civShort(civ) {
  const n = tyName("CivilizationType", civ);
  return n ? n.replace(/^CIVILIZATION_/, "").toLowerCase() : null;
}

const FIGS = new WeakMap();

/** A fighter's art: its M7 sprite key, its civilization's dye (civdye.js) or null, its anim-sprint
 *  set (or null) and its facing. */
export function figOf(f, sides) {
  let fig = FIGS.get(f);
  if (fig) return fig;
  const civ = civShort(sides?.[f.side]?.shown_civ ?? sides?.[f.side]?.civ);
  const t = tyIdx("UnitType", f.unit_type);
  const keys = t >= 0 ? unitSpriteKeys(t, civ) : [];
  const own = tyName("UnitType", f.unit_type);
  if (own) keys.unshift(`unit_${own.replace(/^UNIT_/, "").toLowerCase()}`);
  const key = keys.find((k) => SPRITES[k]) ?? "unit_swordsman";
  const short = key.replace(/^unit_/, "");
  fig = { key, dye: dyeFor(key, civ), anim: ANIM_SETS[short] ? short : null, short, poses: new Set(KEY_POSES[short] ?? []), card: (own && UNIT_CARDS[own]) || null, shot: (own && RANGED_CARDS[own]) || null, left: FACES_LEFT.has(short) };
  FIGS.set(f, fig);
  return fig;
}

/** Whether fighter `f` has an animation set (it strikes, flinches and dies with its frames). */
export const animated = (sides) => (f) => !!figOf(f, sides).anim;

/** Fighter `f`'s key poses: a Set of "attack" and "hit" (empty: none). */
export const keyPoses = (sides) => (f) => figOf(f, sides).poses;

/** Fighter `f`'s own impact card (its blows land as it, from its cell), or null. */
export const unitCard = (sides) => (f) => figOf(f, sides).card;

/** The card fighter `f`'s shots and bombards land as (`RANGED_CARDS`), or null. */
export const unitShot = (sides) => (f) => figOf(f, sides).shot;

const DRY = /PLAINS|DESERT|BURNING_SANDS|BROKEN_LANDS|FIELDS_OF_PERDITION|CRATER/;
const COLD = /TUNDRA|SNOW/;

function tileKey(terrain) {
  const k = ISO_TABLES.TERRAIN_TILE[tyName("TerrainType", terrain)] ?? "tile_grass";
  return SPRITES[k] ? k : "tile_grass";
}

function hillsKey(terrain) {
  const n = tyName("TerrainType", terrain) ?? "";
  const k = COLD.test(n) ? "ovl_hills_snow" : DRY.test(n) ? "ovl_hills_dry" : "ovl_hills";
  return SPRITES[k] ? k : "ovl_hills";
}

function featureKey(feature) {
  const n = tyName("FeatureType", feature);
  return (n && ISO_TABLES.FEATURE_SPRITES[n]?.find((k) => SPRITES[k])) || null;
}

function cityKey(plot, sides) {
  const c = plot.city;
  const civ = civShort(sides?.find((s) => s.player === c.owner)?.civ ?? sides?.[1]?.civ);
  return ISO_TABLES.citySprites(c.size ?? 4, civ).find((k) => SPRITES[k]) ?? "bld_city";
}

/** Loads the art a battle needs: the board's tiles, overlays and scenery, every fighter's sprite
 *  and the animation strips the screens draw. */
export function loadArt({ fighters, plot, from, sides }) {
  const jobs = [];
  for (const p of [plot, from]) {
    if (!p) continue;
    const t = tileKey(p.terrain);
    jobs.push(sprite(t), sprite(`${t}_b`), sprite(hillsKey(p.terrain)));
    const fk = featureKey(p.feature);
    if (fk) jobs.push(sprite(fk));
  }
  if (plot?.city) jobs.push(sprite(cityKey(plot, sides)));
  for (const f of fighters) {
    const fig = figOf(f, sides);
    jobs.push(figSprite(fig));
    if (fig.anim) for (const a of Object.keys(ANIMS)) jobs.push(loadImage(dyedKey(fig, `anim:${fig.anim}:${a}`), animUrl(fig.anim, a), fig.dye));
    for (const k of fig.poses) jobs.push(loadImage(dyedKey(fig, `pose:${fig.short}:${k}`), poseUrl(fig.short, k), fig.dye));
  }
  for (const c of IMPACT_CARDS) for (const l of ["back", "front"]) jobs.push(loadImage(`fx:${c}:${l}`, fxUrl(c, l)));
  for (const c of SPELL_CARDS) for (const l of ["back", "front"]) jobs.push(loadImage(`fx:spell_${c}:${l}`, fxUrl(`spell_${c}`, l)));
  for (const c of SPELL_PROJS) jobs.push(loadImage(`fx:spell_${c}:proj`, fxUrl(`spell_${c}`, "proj")));
  return Promise.all(jobs);
}

// ---------------------------------------------------------------------------------------------
// Geometry: the two lines side by side. The attacker's block of cells on the left, the defender's
// on the right; ranks are columns (rear, middle, front | front, middle, rear), lanes are rows (lane
// 0 at the top, the same lane at the same height on both sides), a no-man's-land between the
// fronts. Each block is a parallelogram leaning outward toward the viewer: a lane lower down
// stands `shear` px further from the centre. The ground under them is the M7 tiles' iso lattice
// (tiles 192 x 128, the top diamond in rows 0-95).

/** The board's geometry for `lanes` ([attacker's, defender's]): centred in the frame, below the
 *  top panels. */
export function geom(lanes) {
  const L = Math.max(lanes?.[0] ?? 2, lanes?.[1] ?? 2);
  const ls = [lanes?.[0] ?? 2, lanes?.[1] ?? 2];
  // the lanes close up as they grow in number: the top lane's bars stay under the top panels, the
  // bottom edge over the bottom ones (iso.css caps those at 290 px)
  const pitch = L <= 3 ? 88 : L === 4 ? 74 : 58;
  const y0 = Math.max(FIELD.top, FIELD.y0 - ((L - 1) * pitch) / 2);
  // the lattice of the ground's tiles: a tile's diamond centred on the frame's middle column
  return { L, lanes: ls, cx: 640, gap: FIELD.gap, colW: FIELD.colW, shear: FIELD.shear, pitch, y0, ox: 640, oy: Math.round(y0) - 52 };
}

/** The field's numbers: the gap between the two fronts (at lane 0), a column's width, the outward
 *  shift a lane, the middle of the lanes' feet and the highest the top lane's may stand; `lift`
 *  how far the light reaches above the field (the top lane's figures stand into it); `label` how
 *  far above the bottom edge the ranks' names stand (between the bottom lane's rings and it). */
const FIELD = { gap: 64, colW: 100, shear: 18, y0: 357, top: 246, lift: 64, label: 9 };

const tileTL = (G, d, l) => [G.ox + (d - l) * 96 - 96, G.oy + (d + l) * 48];

/** The point at (fractional) `lane`, `row` of side `side`, `dy` px under the cell's centre line
 *  (the feet are 4 px under it). */
function fieldPt(G, side, lane, row, dy = 0) {
  const sgn = side === 0 ? -1 : 1;
  return [G.cx + sgn * (G.gap / 2 + (row + 0.5) * G.colW + lane * G.shear), G.y0 + lane * G.pitch - 4 + dy];
}

/** The feet of a unit standing in cell (`lane`, `row`) of side `side` (continuous in both). */
export const cellXY = (G, side, lane, row) => fieldPt(G, side, lane, row, 4);

/** Where fighter `f` at `pos` ({lane, row}) stands: a large unit between its two cells. */
export function unitXY(G, f, pos) {
  const [x, y] = cellXY(G, f.side, pos.lane, pos.row);
  if (!f.large) return [x, y];
  const [x2, y2] = cellXY(G, f.side, pos.lane + 1, pos.row);
  return [(x + x2) / 2, (y + y2) / 2];
}

/** The field's outline: both blocks and the no-man's-land between them. */
function fieldPoly(G) {
  const [n0, n1] = G.lanes;
  const e = G.L - 0.5;
  const P = (side, l, r) => fieldPt(G, side, l, r);
  return [P(0, -0.5, 2.5), P(1, -0.5, 2.5), P(1, n1 - 0.5, 2.5), P(1, n1 - 0.5, -0.5), P(1, e, -0.5), P(0, e, -0.5), P(0, n0 - 0.5, -0.5), P(0, n0 - 0.5, 2.5)];
}

/** Side `side`'s block of cells: its corners and the lines between its cells (`hairs`, [from, to]). */
function blockOf(G, side) {
  const n = G.lanes[side];
  const P = (l, r) => fieldPt(G, side, l, r);
  const hairs = [];
  for (let l = 0.5; l < n - 0.5; l++) hairs.push([P(l, -0.5), P(l, 2.5)]);
  for (let r = 0.5; r < 2.5; r++) hairs.push([P(-0.5, r), P(n - 0.5, r)]);
  return { corners: [P(-0.5, -0.5), P(-0.5, 2.5), P(n - 0.5, 2.5), P(n - 0.5, -0.5)], hairs };
}

/** The contact line between the two fronts: its ends. */
const contactLine = (G) => [[G.cx, G.y0 - 0.5 * G.pitch - 4], [G.cx, G.y0 + (G.L - 0.5) * G.pitch - 4]];

/** The board's light (buildBoard): `grade` how far the tiles' colour is pulled to grey (the units
 *  are the brightest, most saturated thing on the field, the ground supports them); `off` the
 *  darkening of the ground off the field; `fall` the falloff into the dark and `pool` the warm
 *  light, as [r, alpha] stops along the light's ellipse (r 1: its half extents); `tint`, `hair` (a
 *  dark line, a cream one beside it), `outline` the sides' blocks. */
const LIGHT = {
  grade: 0.32,
  off: 0.26,
  fall: [[0, 0], [1.04, 0], [1.2, 0.3], [1.42, 0.62], [1.7, 0.88]],
  pool: [[0, 0.14], [0.6, 0.09], [1.12, 0]],
  poolOp: "soft-light",
  tint: 0.05,
  hair: [0.32, 0.16],
  outline: 0.75,
};

/** The ellipse the board's light is centred on: the field's box, a little taller for the figures
 *  standing on its top lane. */
function lightEllipse(G) {
  const P = fieldPoly(G);
  const xs = P.map((p) => p[0]);
  const ys = P.map((p) => p[1]);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys) - FIELD.lift, Math.max(...ys)];
  return { cx: (x0 + x1) / 2, cy: (y0 + y1) / 2, rx: (x1 - x0) / 2, ry: (y1 - y0) / 2 };
}

/** How dark the ground is at frame point (x, y) (0..1): the falloff with the darkening off the field. */
function darkAt(G, x, y) {
  const E = lightEllipse(G);
  const r = Math.hypot((x - E.cx) / E.rx, (y - E.cy) / E.ry);
  const S = LIGHT.fall;
  let a = S.at(-1)[1];
  for (let i = 1; i < S.length; i++)
    if (r <= S[i][0]) {
      const [r0, a0] = S[i - 1];
      const [r1, a1] = S[i];
      a = a0 + ((a1 - a0) * (r - r0)) / (r1 - r0);
      break;
    }
  return 1 - (1 - a) * (1 - LIGHT.off);
}

/** A deterministic hash of a tile (the gaps in a wood). */
function treeHash(d, l) {
  let h = Math.imul(d + 100, 0x27d4eb2d) ^ Math.imul(l + 100, 0x165667b1);
  h = Math.imul(h ^ (h >>> 15), 0x85ebca6b);
  return (h ^ (h >>> 13)) >>> 0;
}

const DARK = new Map();

/** `im` darkened by `a` (a dark fill over its pixels), cached by key and level. */
function darkImage(key, im, a) {
  if (a <= 0) return im;
  const id = `${key}@${a}`;
  let c = DARK.get(id);
  if (!c) {
    c = document.createElement("canvas");
    c.width = im.width;
    c.height = im.height;
    const g = c.getContext("2d");
    g.drawImage(im, 0, 0);
    g.globalCompositeOperation = "source-atop";
    g.fillStyle = `rgba(4, 6, 16, ${a})`;
    g.fillRect(0, 0, c.width, c.height);
    DARK.set(id, c);
  }
  return c;
}

/** Whether point (x, y) is inside polygon `P`, or within `pad` px of it. */
function nearPoly(P, x, y, pad = 0) {
  let inside = false;
  let d2 = Infinity;
  for (let i = 0, j = P.length - 1; i < P.length; j = i++) {
    const [ax, ay] = P[j];
    const [bx, by] = P[i];
    if (ay > y !== by > y && x < ((bx - ax) * (y - ay)) / (by - ay) + ax) inside = !inside;
    const ex = bx - ax;
    const ey = by - ay;
    const t = Math.max(0, Math.min(1, ((x - ax) * ex + (y - ay) * ey) / (ex * ex + ey * ey || 1)));
    d2 = Math.min(d2, (ax + t * ex - x) ** 2 + (ay + t * ey - y) ** 2);
  }
  return inside || d2 <= pad * pad;
}

/** The ground's tiles over the whole frame on the iso lattice, all of plot `p`'s terrain, with its
 *  hills over them. */
function layTiles(g, G, p) {
  const tiles = [];
  for (let d = -14; d <= 20; d++)
    for (let l = -14; l <= 20; l++) {
      const [x, y] = tileTL(G, d, l);
      if (x + 192 > 0 && x < FRAME_W && y + 128 > 0 && y < FRAME_H) tiles.push([d, l]);
    }
  tiles.sort((a, b) => a[0] + a[1] - (b[0] + b[1]) || a[0] - b[0]);
  const base = tileKey(p?.terrain);
  const hl = p?.hills ? IMG.get(hillsKey(p.terrain)) : null;
  for (const [d, l] of tiles) {
    const [x, y] = tileTL(G, d, l);
    const alt = ((d + 40) * 31 + (l + 40) * 17) % 3 === 0;
    const t = (alt && IMG.get(`${base}_b`)) || IMG.get(base);
    if (t) g.drawImage(t, x, y);
    if (hl) g.drawImage(hl, x, y + (hl.height < 128 ? 128 - hl.height : 0));
  }
}

/** The half of the frame where a side's plot lies: `x` left of the middle is the attacker's. */
const halfOf = (G, x) => (x < G.cx ? 0 : 1);

/** The ground: the attacker's plot on the left, the defender's on the right; when they differ,
 *  the right half laid on its own canvas and blended in over a soft seam down the middle (`SEAM`
 *  px wide), not a sawtooth of diamonds. */
function layGround(g, G, from, plot) {
  layTiles(g, G, from);
  const same = tileKey(from?.terrain) === tileKey(plot?.terrain) && !!from?.hills === !!plot?.hills && (!plot?.hills || hillsKey(from?.terrain) === hillsKey(plot?.terrain));
  if (same) return;
  const r = document.createElement("canvas");
  r.width = FRAME_W;
  r.height = FRAME_H;
  const rg = r.getContext("2d");
  rg.imageSmoothingEnabled = false;
  layTiles(rg, G, plot);
  const m = rg.createLinearGradient(G.cx - SEAM / 2, 0, G.cx + SEAM / 2, 0);
  m.addColorStop(0, "rgba(0, 0, 0, 0)");
  m.addColorStop(1, "rgba(0, 0, 0, 1)");
  rg.globalCompositeOperation = "destination-in";
  rg.fillStyle = m;
  rg.fillRect(0, 0, FRAME_W, FRAME_H);
  g.drawImage(r, 0, 0);
}

const SEAM = 60;

/** The scenery: each half's wood (its own plot's feature) on the lattice all round the field,
 *  never on it nor within `TREE_PAD` px of it, and in front of the bottom lane only where it
 *  covers no figure (the ring round the field always, the outer ground with gaps); a wood on one
 *  half only thins out toward the middle over `TREE_FADE` px, so its edge is ragged; the city
 *  behind the defenders' rear column, on the right, clear of the panels. */
function sceneryOf(G, plot, from, sides) {
  const F = fieldPoly(G);
  const bottom = Math.max(...F.map((p) => p[1]));
  const woods = [featureKey(from?.feature), featureKey(plot?.feature)];
  const out = [];
  let city = null;
  if (plot?.city) {
    const key = cityKey(plot, sides);
    const x = Math.round(fieldPt(G, 1, 0.5, 2.5)[0] + 24);
    const base = Math.round(fieldPt(G, 1, 1, 0, 4)[1]);
    city = { key, x, y: base - 96, base, city: true };
  }
  for (let d = -14; d <= 20; d++)
    for (let l = -14; l <= 20; l++) {
      const [x, y] = tileTL(G, d, l);
      if (!(x + 192 > 0 && x < FRAME_W && y + 96 > 0 && y < FRAME_H)) continue;
      const [cx, cy] = [x + 96, y + 48];
      const half = halfOf(G, cx);
      const key = woods[half];
      const im = key && IMG.get(key);
      if (!im) continue;
      const pts = [[cx, cy], [cx - 67, cy], [cx + 67, cy], [cx, cy - 34], [cx, cy + 34]];
      if (pts.some(([px, py]) => nearPoly(F, px, py, TREE_PAD))) continue;
      if (cy > bottom && y + 128 - im.height < bottom + 34) continue;
      if (city && Math.abs(cx - (city.x + 96)) < 150 && Math.abs(y + 96 - city.base) < 90) continue;
      const h = treeHash(d, l);
      if (!nearPoly(F, cx, cy, 150) && h % 100 >= 70) continue;
      // toward the edge of a wood on one half only: kept the less often the nearer the middle
      const edge = Math.abs(cx - G.cx) / TREE_FADE;
      if (!woods[1 - half] && edge < 1 && ((h >>> 8) % 100) / 100 >= edge) continue;
      out.push({ key, x, y, base: y + 96 });
    }
  if (city) out.push(city);
  // each side's standard, behind its rear rank: in the middle lane, or, behind a city's defenders,
  // in the bottom lane (the city stands behind the top ones)
  const standards = [0, 1].map((side) => {
    const lane = side === 1 && city ? G.lanes[1] - 0.75 : (G.lanes[side] - 1) / 2;
    const [x, y] = fieldPt(G, side, lane, 2.75, 4);
    return { standard: side, x: Math.round(x), base: Math.round(y) };
  });
  return [...out.map((s) => {
    // sunk into the falloff: the dark of the ground under it, in steps
    const a = darkAt(G, s.x + 96, s.y + 64) * (s.city ? 0.8 : 1);
    return { ...s, dark: Math.round(a * 5) / 5 };
  }), ...standards];
}

const TREE_PAD = 24;
const TREE_FADE = 200;

// ---------------------------------------------------------------------------------------------
// The stage

export class Stage {
  constructor(canvas) {
    this.canvas = canvas;
    this.g = canvas.getContext("2d");
    /** The canvas's supersampling: its backing store is `n` pixels a frame px (battle.js `fit`). */
    this.n = 0;
    this.setScale(1);
    this.board = null;
    this.boardKey = "";
    this.model = null;
    this.G = geom([2, 2]);
    this.scenery = [];
    /** The viewer's side: its cells are Azure, the other side's Gules. */
    this.me = 0;
    /** Each side's colours (`sideColors`): its player's. */
    this.cols = [COLORS.azure, COLORS.gules];
    /** The camera (`CAM_1X`, `watchCam`), and the zoom the screen shown watches at (battle.js
     *  `fit` supersamples the canvas for it). */
    this.cam = CAM_1X;
    this.zoom = 1;
  }

  /** Sets the camera. */
  setCam(cam) {
    this.cam = cam ?? CAM_1X;
  }

  /** World point `p` on the frame, and back (the screens' pointer tests and tooltips). */
  toFrame(p) {
    return camToFrame(this.cam, p);
  }
  toWorld(p) {
    return camToWorld(this.cam, p);
  }

  /** Supersamples the canvas `n` times (1-3): every drawing stays in frame coordinates under
   *  `base`, the offscreen caches stay at 1x and are drawn through it. */
  setScale(n) {
    if (n === this.n) return;
    this.n = n;
    this.canvas.width = FRAME_W * n;
    this.canvas.height = FRAME_H * n;
    // resizing resets the context's state
    this.g.imageSmoothingEnabled = false;
  }

  /** Sets the base transform: world coordinates under the camera, offset by (dx, dy) world px. */
  base(dx = 0, dy = 0) {
    const n = this.n;
    const { z, cx, cy, fx, fy } = this.cam;
    const k = n * z;
    this.g.setTransform(k, 0, 0, k, n * (fx - cx * z) + k * dx, n * (fy - cy * z) + k * dy);
  }

  /** The board of `model` ({plot, from, sides, lanes}); kept while the model's ground and lanes
   *  do not change. */
  setBoard(model) {
    this.model = model;
    this.G = geom(model.lanes);
    this.cols = sideColors(model.sides, this.me);
    const key = JSON.stringify([model.plot, model.from, model.lanes, this.me, model.sides?.map((s) => s?.player ?? null)]);
    if (key === this.boardKey && this.board) return;
    this.boardKey = key;
    this.board = this.buildBoard();
    this.scenery = this.buildScenery();
  }

  /** The ground, lit as a diorama: tiles over the whole frame (the attacker's plot's terrain on
   *  its half, the defender's on the other), the ground off the field a little darker and falling
   *  off into the dark towards the frame's edges, a warm pool of light on the field; each side's
   *  block of cells outlined in its player's colour, the contact line between the fronts in gold. */
  buildBoard() {
    const { plot, from } = this.model;
    const G = this.G;
    const c = document.createElement("canvas");
    c.width = FRAME_W;
    c.height = FRAME_H;
    const g = c.getContext("2d");
    g.imageSmoothingEnabled = false;
    layGround(g, G, from, plot);
    // the ground's colour, muted
    g.save();
    g.globalCompositeOperation = "saturation";
    g.globalAlpha = LIGHT.grade;
    g.fillStyle = "#808080";
    g.fillRect(0, 0, FRAME_W, FRAME_H);
    g.restore();
    const path = (P) => {
      g.beginPath();
      for (const [i, p] of P.entries()) g[i ? "lineTo" : "moveTo"](...p);
      g.closePath();
    };
    // (a) the ground off the field, a little darker: the frame with the field cut out of it
    g.save();
    g.beginPath();
    g.rect(0, 0, FRAME_W, FRAME_H);
    for (const [i, p] of fieldPoly(G).entries()) g[i ? "lineTo" : "moveTo"](...p);
    g.closePath();
    g.fillStyle = `rgba(6, 10, 28, ${LIGHT.off})`;
    g.fill("evenodd");
    g.restore();
    // (b) the falloff into the dark, and (c) the warm pool of light on the field
    const E = lightEllipse(G);
    const ellipse = (stops, op) => {
      g.save();
      g.globalCompositeOperation = op;
      g.translate(E.cx, E.cy);
      g.scale(1, E.ry / E.rx);
      const R = E.rx * stops.at(-1)[0];
      const gr = g.createRadialGradient(0, 0, 0, 0, 0, R);
      for (const [r, col] of stops) gr.addColorStop(r / stops.at(-1)[0], col);
      g.fillStyle = gr;
      g.fillRect(-4000, -4000, 8000, 8000);
      g.restore();
    };
    ellipse(LIGHT.fall.map(([r, a]) => [r, `rgba(4, 6, 16, ${a})`]), "source-over");
    ellipse(LIGHT.pool.map(([r, a]) => [r, `rgba(255, 236, 196, ${a})`]), LIGHT.poolOp);
    // the sides' blocks: a faint tint, cream hairlines between the cells, the outline in the side's colour
    for (const side of [0, 1]) {
      const B = blockOf(G, side);
      const col = this.cols[side][0];
      g.save();
      path(B.corners);
      g.globalAlpha = LIGHT.tint;
      g.fillStyle = col;
      g.fill();
      g.globalAlpha = 1;
      g.lineWidth = 1;
      for (const [dy, line] of [[0, `rgba(12, 20, 10, ${LIGHT.hair[0]})`], [1, `rgba(255, 245, 210, ${LIGHT.hair[1]})`]]) {
        g.strokeStyle = line;
        g.beginPath();
        for (const [[ax, ay], [bx, by]] of B.hairs) g.moveTo(ax, ay + dy), g.lineTo(bx, by + dy);
        g.stroke();
      }
      g.strokeStyle = col;
      g.globalAlpha = LIGHT.outline;
      g.lineWidth = 2;
      g.lineJoin = "round";
      path(B.corners);
      g.stroke();
      g.restore();
    }
    // the contact line between the two fronts
    g.save();
    g.lineWidth = 2;
    g.setLineDash([8, 6]);
    for (const [dy, col] of [[1, "rgba(10, 6, 2, 0.5)"], [0, "rgba(255, 212, 96, 0.95)"]]) {
      const [[ax, ay], [bx, by]] = contactLine(G);
      g.beginPath();
      g.moveTo(ax, ay + dy);
      g.lineTo(bx, by + dy);
      g.strokeStyle = col;
      g.stroke();
    }
    g.restore();
    return c;
  }

  /** Scenery round the field: trees round a plot with a forest or a jungle, the city behind the
   *  defenders. */
  buildScenery() {
    const { plot, from, sides } = this.model;
    return sceneryOf(this.G, plot, from, sides);
  }

  /** The ranks' names, one a column, inside the bottom lane's cells: centred on the column, just
   *  above the block's bottom edge (under the bottom lane's rings; a large unit's ring may lie
   *  under one). */
  labels() {
    const g = this.g;
    const G = this.G;
    g.save();
    g.font = `${15 / this.cam.z}px Herald, Georgia, serif`;
    g.textAlign = "center";
    g.textBaseline = "middle";
    for (const side of [0, 1])
      for (let row = 0; row < 3; row++) {
        const [x, y] = fieldPt(G, side, G.lanes[side] - 0.5 - FIELD.label / G.pitch, row);
        const t = ROWS[row];
        // a soft dark edge and a 1 px drop shadow: they read on bright sand and on a ring's fill
        g.globalAlpha = 0.45;
        g.strokeStyle = "#05040c";
        g.lineWidth = 3;
        g.lineJoin = "round";
        g.strokeText(t, x, y);
        g.globalAlpha = 0.9;
        g.fillStyle = "#05040c";
        g.fillText(t, x + 1, y + 1);
        g.globalAlpha = 0.92;
        g.fillStyle = "#f3ead2";
        g.fillText(t, x, y);
      }
    g.restore();
  }

  /** Draws a scene: `{figs: [Fig], fx: [Fx], bars: true, shake: [dx, dy] | null}` (`shake`: the
   *  whole scene drawn that far off; the transform stays for what is drawn over it, until the next
   *  `draw`). Fig `{b, x, y, side, large, pic (null: its ring alone), flip, alpha, ring (false:
   *  none), ringAlpha, sel, glow, tint, tintA, dx, dy, sy (a vertical squash about the feet:
   *  breathing), fallen (a unit with no death strip: its remains alone), dissolve (0..1: such a
   *  unit breaking up), bar: {hp, max, was, since} | null (`was`, `since`: the HP before the last
   *  blow and the ms since it landed, for the delayed chunk), odds: text | null, oddsHot}`; Fx
   *  `{type: "float", x, y, text, kind ("dmg", "crit", "heal", "miss"), t}`, `t` its progress 0..1. */
  draw(sc) {
    const g = this.g;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, this.canvas.width, this.canvas.height);
    this.base();
    if (!this.board) return;
    if (sc.shake) this.base(Math.round(sc.shake[0]), Math.round(sc.shake[1]));
    g.drawImage(this.board, 0, 0);
    const figs = sc.figs ?? [];
    // the remains of the fallen lie on the ground, under their rings
    for (const f of figs) if (f.pic && (f.fallen || f.dissolve !== undefined)) drawRemains(g, f.pic, f.x + (f.dx || 0), f.y, { flip: f.flip, alpha: f.fallen ? 1 : f.dissolve });
    for (const f of figs) if (f.ring !== false) this.ring(f);
    const items = [...this.scenery.map((s) => ({ s, base: s.base })), ...figs.filter((f) => !f.fallen).map((f) => ({ f, base: f.y }))];
    items.sort((a, b) => a.base - b.base);
    for (const it of items) {
      if (it.s?.standard !== undefined) this.standard(it.s);
      else if (it.s) {
        const im = IMG.get(it.s.key);
        if (im) g.drawImage(darkImage(it.s.key, im, it.s.dark), it.s.x, it.s.y + 128 - im.height - (it.s.city ? 10 : 0));
      } else this.fig(it.f);
    }
    this.labels();
    if (sc.bars !== false) for (const f of figs) this.bar(f);
    for (const e of sc.fx ?? []) drawFx(g, e);
  }

  /** A side's standard (`buildScenery`): its player's banner, planted behind its rear rank on a
   *  soft shadow. */
  standard(s) {
    const g = this.g;
    const side = s.standard;
    const im = bannerIn(this.cols[side][0]);
    g.save();
    g.fillStyle = "#05040c";
    g.globalAlpha = 0.3;
    g.beginPath();
    g.ellipse(s.x + 2, s.base + 1, 11, 4, 0, 0, Math.PI * 2);
    g.fill();
    g.globalAlpha = 1;
    // the flag flies away from the enemy: the attacker's toward the left
    if (side === 0) {
      g.translate(s.x + BANNER_FOOT[0], 0);
      g.scale(-1, 1);
      g.drawImage(im, 0, s.base - BANNER_FOOT[1]);
    } else g.drawImage(im, s.x - BANNER_FOOT[0], s.base - BANNER_FOOT[1]);
    g.restore();
  }

  /** A unit's ground mark: a soft contact shadow, then its side's ring (its player's colour) with a
   *  faint fill. */
  ring(f) {
    const g = this.g;
    const [c0, c1] = this.cols[f.side];
    const w = f.large ? 70 : 34;
    const h = f.large ? 30 : 15;
    const a = f.ringAlpha ?? f.alpha ?? 1;
    g.save();
    g.fillStyle = "#05040c";
    for (const [k, al] of [[1.14, 0.17], [0.96, 0.22]]) {
      g.globalAlpha = a * al;
      g.beginPath();
      g.ellipse(f.x + 4, f.y + 3, w * k, h * k, 0, 0, Math.PI * 2);
      g.fill();
    }
    g.beginPath();
    g.ellipse(f.x, f.y, w, h, 0, 0, Math.PI * 2);
    g.globalAlpha = a * 0.22;
    g.fillStyle = c1;
    g.fill();
    g.globalAlpha = a;
    g.lineWidth = f.sel ? 3 : 2;
    g.strokeStyle = f.sel ?? c0;
    g.stroke();
    g.restore();
  }

  /** A figure standing, or breaking up (`dissolve`). */
  fig(f) {
    const g = this.g;
    if (!f.pic) return;
    if (f.dissolve !== undefined) drawDissolve(g, f.pic, f.x + (f.dx || 0), f.y, { flip: f.flip, side: f.side, t: f.dissolve });
    else drawPic(g, f.pic, f.x, f.y, f);
  }

  /** The HP bar over a unit's head, and its chance to fall beside it. */
  bar(f) {
    if (!f.bar) return;
    const g = this.g;
    const w = f.large ? 48 : 36;
    const x = Math.round(f.x + (f.dx || 0) - w / 2);
    const y = Math.round(f.y + (f.dy || 0) - (f.large ? 124 : 108));
    const k = Math.max(0, Math.min(1, f.bar.hp / Math.max(1, f.bar.max)));
    g.save();
    g.globalAlpha = f.alpha ?? 1;
    // a 1 px dark frame round a 5 px fill (a lighter top line) and the side's underline
    g.fillStyle = "#070814";
    g.fillRect(x - 1, y - 1, w + 2, 8);
    g.fillStyle = "#262a3c";
    g.fillRect(x, y, w, 5);
    const fw = Math.round(w * k);
    // the delayed chunk: the HP a blow took, in cream, held, then shrinking to the new value
    const b = f.bar;
    if (b.was > b.hp && b.since !== undefined && b.since < CHUNK.hold + CHUNK.shrink) {
      const u = Math.max(0, (b.since - CHUNK.hold) / CHUNK.shrink);
      const top = b.was + (b.hp - b.was) * (1 - (1 - u) * (1 - u));
      const cw = Math.round(w * Math.max(0, Math.min(1, top / Math.max(1, b.max)))) - fw;
      if (cw > 0) {
        g.fillStyle = "#fff5d0";
        g.fillRect(x + fw, y, cw, 5);
      }
    }
    if (fw > 0) {
      const col = hpColor(k);
      g.fillStyle = col;
      g.fillRect(x, y, fw, 5);
      g.fillStyle = HP_LIGHT[col] ?? "rgba(255, 255, 255, 0.45)";
      g.fillRect(x, y, fw, 1);
    }
    g.fillStyle = this.cols[f.side][0];
    g.fillRect(x, y + 5, w, 1);
    // the charms (an arrow up) and hexes (an arrow down) on it, in their spells' colours, left of
    // the bar (battle_spellfx.js)
    (b.charms ?? []).slice(0, 4).forEach((c, i) => {
      const st = FX[c.fx] ?? FX.arcane;
      const cx = x - 6 - i * 7;
      g.fillStyle = "#070814";
      g.fillRect(cx - 3, y - 2, 7, 7);
      g.fillStyle = c.hex ? "#ff8a78" : st.light;
      for (let r = 0; r < 3; r++) g.fillRect(cx - r, c.hex ? y + r : y + 2 - r, 1 + 2 * r, 1);
      g.fillRect(cx, c.hex ? y - 1 : y + 3, 1, 1);
    });
    if (f.odds && f.odds !== "0%") {
      g.font = "10px Herald, Georgia, serif";
      g.textAlign = "left";
      g.textBaseline = "middle";
      // the forecast's chance the unit falls: a skull, then the number
      const tw = Math.ceil(g.measureText(f.odds).width);
      const px = x + w + 4;
      const sk = SKULL[0].length;
      g.fillStyle = f.oddsHot ? "rgba(70, 12, 10, 0.88)" : "rgba(7, 8, 20, 0.82)";
      g.beginPath();
      g.roundRect(px, y - 3, tw + sk + 10, 12, 3);
      g.fill();
      g.fillStyle = f.oddsHot ? "#ffb4a8" : "#e8ecf6";
      SKULL.forEach((row, r) => [...row].forEach((c, k) => c === "#" && g.fillRect(px + 4 + k, y - 1 + r, 1, 1)));
      g.fillText(f.odds, px + sk + 6, y + 3.5);
    }
    g.restore();
  }
}

/** The skull before a fall chance (art px). */
const SKULL = [".#####.", "#######", "#..#..#", "#..#..#", "###.###", ".#####.", ".#.#.#."];

/** The hit box of a figure at (x, y) (the screens' pointer tests). */
export function figBox(f, x, y) {
  return { x0: x - (f.large ? 56 : 30), x1: x + (f.large ? 56 : 30), y0: y - (f.large ? 118 : 100), y1: y + 10 };
}

// ---------------------------------------------------------------------------------------------
// Figures: the sprite or an animation frame

/** Whether fighter `f` is drawn flipped to face the enemy (`toward`: "left" or "right" instead). */
export function faceFlip(f, sides, toward) {
  const fig = figOf(f, sides);
  // The attacker stands on the left and faces right; the defender faces left.
  const wantLeft = toward === "left" || (toward === undefined && f.side === 1);
  return wantLeft !== fig.left;
}

function frameAt(ms, list, loop) {
  const total = list.reduce((a, b) => a + b, 0);
  let t = loop ? ((ms % total) + total) % total : Math.min(Math.max(ms, 0), total - 1);
  for (let k = 0; k < list.length; k++) {
    if (t < list[k]) return k;
    t -= list[k];
  }
  return list.length - 1;
}

/** The picture of fighter `f`: animation `anim` at `ms` when it has the set, its key pose when
 *  `anim` names one it has ("attack", "hit"), else its sprite. */
export function pic(f, sides, anim = null, ms = 0, loop = false) {
  const fig = figOf(f, sides);
  if (anim && fig.poses.has(anim)) {
    // a big unit's pose has a bigger canvas: the feet at its bottom centre, 2 px up, as on the 160 x 128 one
    const im = IMG.get(dyedKey(fig, `pose:${fig.short}:${anim}`));
    if (im) return { im, sx: 0, w: im.width, h: im.height, ax: im.width / 2, ay: im.height - 2, anim };
  }
  if (anim && fig.anim) {
    const im = IMG.get(dyedKey(fig, `anim:${fig.anim}:${anim}`));
    if (im) return { im, sx: frameAt(ms, ANIMS[anim], loop) * ANIM_FRAME.w, w: ANIM_FRAME.w, h: ANIM_FRAME.h, ax: ANIM_FRAME.ax, ay: ANIM_FRAME.ay, anim };
  }
  let im = IMG.get(dyedKey(fig, fig.key));
  if (im && fig.scale) im = scaledImage(dyedKey(fig, fig.key), im, fig.scale);
  return im ? { im, sx: 0, w: im.width, h: im.height, ax: im.width / 2, ay: im.height - 2 } : null;
}

const SCALED = new Map();

/** `im` scaled by `k` (smoothed), drawn once per key. */
function scaledImage(key, im, k) {
  const id = `${key}@${k}`;
  let c = SCALED.get(id);
  if (!c) {
    c = document.createElement("canvas");
    c.width = Math.max(1, Math.round(im.width * k));
    c.height = Math.max(1, Math.round(im.height * k));
    const g = c.getContext("2d");
    g.imageSmoothingEnabled = true;
    g.drawImage(im, 0, 0, c.width, c.height);
    SCALED.set(id, c);
  }
  return c;
}

/** Layer `layer` ("back" or "front") of impact card `card`, or null (not loaded, or missing). */
export const impactPic = (card, layer) => IMG.get(`fx:${card}:${layer}`) ?? null;

/** A spell's picture, or null: `layer` "proj" the projectile of look `fx` (SPELL_PROJS), "icon"
 *  spell `spell`'s own M7 icon (`ui_spell_<type>`), loaded on the first ask. */
export function spellPic(fx, layer, spell = null) {
  if (layer === "icon") {
    const t = spell === null || spell === undefined ? null : tyName("SpellType", spell);
    let key = t ? `ui_spell_${String(t).replace(/^SPELL_/, "").toLowerCase()}` : null;
    // a spell without an icon of its own shows its sphere's
    if (!key || !SPRITES[key]) key = fx ? `ui_promo_${fx === "frost" ? "ice" : fx === "holy" ? "sun" : fx}` : null;
    if (!key || !SPRITES[key]) return null;
    if (!IMG.has(key)) sprite(key);
    return IMG.get(key) ?? null;
  }
  return (layer === "proj" ? SPELL_PROJS : SPELL_CARDS).includes(fx) ? IMG.get(`fx:spell_${fx}:${layer}`) ?? null : null;
}

/** The last frame of the death animation (the fallen), or null when it has none. */
export function deadPic(f, sides) {
  const fig = figOf(f, sides);
  return fig.anim ? pic(f, sides, "death", 1e9, false) : null;
}

const SIL = new Map();

/** The picture's silhouette in `color` (a flash, a glow, an outline), cached. */
export function silhouette(p, flip, color) {
  const key = `${srcOf(p.im)}|${p.sx}|${flip}|${color}`;
  let c = SIL.get(key);
  if (c) return c;
  c = document.createElement("canvas");
  c.width = p.w;
  c.height = p.h;
  const g = c.getContext("2d");
  if (flip) {
    g.translate(p.w, 0);
    g.scale(-1, 1);
  }
  g.drawImage(p.im, p.sx, 0, p.w, p.h, 0, 0, p.w, p.h);
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.globalCompositeOperation = "source-in";
  g.fillStyle = color;
  g.fillRect(0, 0, p.w, p.h);
  SIL.set(key, c);
  return c;
}

function drawPic(g, p, x, y, { flip = false, alpha = 1, dx = 0, dy = 0, sy = 1, tint = null, tintA = 1, glow = null, glowA = 1 } = {}) {
  const X = Math.round(x + dx);
  const Y = Math.round(y + dy);
  const x0 = X - (flip ? p.w - p.ax : p.ax);
  const y0 = Y - p.ay;
  if (sy !== 1) {
    // squashed about the feet: the same drawing under a vertical scale
    g.save();
    g.translate(0, Y);
    g.scale(1, sy);
    g.translate(0, -Y);
    drawPic(g, p, x, y, { flip, alpha, dx, dy, tint, tintA, glow, glowA });
    g.restore();
    return;
  }
  if (glow) {
    const s = silhouette(p, flip, glow);
    g.save();
    g.globalAlpha = glowA * alpha;
    for (const [ox, oy] of [[-2, 0], [2, 0], [0, -2], [0, 2], [-1, -1], [1, 1], [-1, 1], [1, -1]]) g.drawImage(s, x0 + ox, y0 + oy);
    g.restore();
  }
  g.save();
  g.globalAlpha = alpha;
  if (flip) {
    g.translate(x0 + p.w, y0);
    g.scale(-1, 1);
    g.drawImage(p.im, p.sx, 0, p.w, p.h, 0, 0, p.w, p.h);
  } else g.drawImage(p.im, p.sx, 0, p.w, p.h, x0, y0, p.w, p.h);
  g.restore();
  if (tint && tintA > 0) {
    g.save();
    g.globalAlpha = tintA * alpha;
    g.drawImage(silhouette(p, flip, tint), x0, y0);
    g.restore();
  }
}

/** The canvas rotation (radians, clockwise on screen: + tips the head right) that leans a figure
 *  by `lean` (+ the way it faces) when it is drawn mirrored or not (`flip`) and its art faces left
 *  or right (`left`: figOf's; the Champion's faces left). It faces left as drawn when exactly one
 *  of the two holds. */
export const leanTurn = (lean, flip, left = false) => (flip !== left ? -lean : lean);

/** Picture `p` with its feet at (x, y) under a transform about the feet: `scale`, a vertical
 *  squash `sy`, a `lean` (radians; + leans the way the figure faces: `left` says which way its art
 *  faces, `leanTurn`), with a `glow` round it and a `tint` over it (the watch screen's snap,
 *  battle_snap.js). */
export function drawPicX(g, p, x, y, { flip = false, left = false, alpha = 1, tint = null, tintA = 0, glow = null, scale = 1, sy = 1, lean = 0 } = {}) {
  g.save();
  g.translate(Math.round(x), Math.round(y));
  if (lean) g.rotate(leanTurn(lean, flip, left));
  g.scale(flip ? -scale : scale, scale * sy);
  const x0 = -p.ax;
  const y0 = -p.ay;
  if (glow) {
    const sil = silhouette(p, false, glow);
    g.globalAlpha = alpha * 0.95;
    for (const [ox, oy] of [[-2, 0], [2, 0], [0, -2], [0, 2], [-1, -1], [1, 1], [-1, 1], [1, -1]]) g.drawImage(sil, x0 + ox, y0 + oy);
  }
  g.globalAlpha = alpha;
  g.drawImage(p.im, p.sx, 0, p.w, p.h, x0, y0, p.w, p.h);
  if (tint && tintA > 0) {
    g.globalAlpha = tintA * alpha;
    g.drawImage(silhouette(p, false, tint), x0, y0);
  }
  g.restore();
}

/** The delayed chunk on the HP bars (`Stage.bar`; the watch screen times it): ms the lost HP
 *  stays in cream, ms it takes to shrink to the new value. */
export const CHUNK = { hold: 380, shrink: 240 };

/** The remains of a unit with no death frames: its silhouette, dark and translucent, squashed
 *  flat onto the ground at its feet. */
function drawRemains(g, p, x, y, { flip = false, alpha = 1 } = {}) {
  if (alpha <= 0) return;
  const X = Math.round(x);
  const Y = Math.round(y);
  g.save();
  g.globalAlpha = Math.min(1, alpha);
  g.translate(0, Y);
  g.scale(1, 0.16);
  g.translate(0, -Y);
  g.drawImage(silhouette(p, flip, "rgba(10, 8, 20, 0.5)"), X - (flip ? p.w - p.ax : p.ax), Y - p.ay);
  g.restore();
}

const BLOCKS = new Map();

/** The 3 x 3 px blocks of picture `p` as drawn (`flip`) that hold a pixel, each with its turn in
 *  the dissolve (0..1: from the top of the picture down, ragged by a hash), and the picture drawn
 *  plain and in ash; cached per picture. */
function blocksOf(p, flip) {
  const key = `${srcOf(p.im)}|${p.sx}|${flip}`;
  let B = BLOCKS.get(key);
  if (B) return B;
  const c = document.createElement("canvas");
  c.width = p.w;
  c.height = p.h;
  const g = c.getContext("2d");
  if (flip) {
    g.translate(p.w, 0);
    g.scale(-1, 1);
  }
  g.drawImage(p.im, p.sx, 0, p.w, p.h, 0, 0, p.w, p.h);
  const list = [];
  let top = p.h;
  let bot = 0;
  try {
    const d = g.getImageData(0, 0, p.w, p.h).data;
    for (let by = 0; by < p.h; by += 3)
      for (let bx = 0; bx < p.w; bx += 3) {
        let on = false;
        for (let yy = by; yy < Math.min(by + 3, p.h) && !on; yy++) for (let xx = bx; xx < Math.min(bx + 3, p.w) && !on; xx++) on = d[(yy * p.w + xx) * 4 + 3] > 0;
        if (!on) continue;
        list.push({ x: bx, y: by });
        top = Math.min(top, by);
        bot = Math.max(bot, by + 3);
      }
  } catch {
    /* no pixels to read: the whole picture in blocks */
    for (let by = 0; by < p.h; by += 3) for (let bx = 0; bx < p.w; bx += 3) list.push({ x: bx, y: by });
    [top, bot] = [0, p.h];
  }
  for (const b of list) {
    let h = Math.imul(b.x + 7, 0x27d4eb2d) ^ Math.imul(b.y + 13, 0x165667b1);
    h = Math.imul(h ^ (h >>> 15), 0x85ebca6b);
    b.turn = 0.75 * ((b.y - top) / Math.max(1, bot - top)) + 0.25 * (((h ^ (h >>> 13)) >>> 0) / 0x100000000);
  }
  B = { list, plain: c, ash: silhouette(p, flip, "#7a7480") };
  BLOCKS.set(key, B);
  return B;
}

/** A unit with no death frames breaking up at progress `t` (0..1): each block, when its turn
 *  comes, drifts away from the enemy (left for the attacker) and up, fading out and greying to
 *  ash. */
function drawDissolve(g, p, x, y, { flip = false, side = 0, t = 0 } = {}) {
  const B = blocksOf(p, flip);
  const X = Math.round(x) - (flip ? p.w - p.ax : p.ax);
  const Y = Math.round(y) - p.ay;
  const away = side === 0 ? -1 : 1;
  // a block's drift lasts `D` of the dissolve; the turns spread over the rest
  const D = 0.4;
  g.save();
  for (const b of B.list) {
    const u = (t - b.turn * (1 - D)) / D;
    if (u >= 1) continue;
    if (u <= 0) {
      g.globalAlpha = 1;
      g.drawImage(B.plain, b.x, b.y, 3, 3, X + b.x, Y + b.y, 3, 3);
      continue;
    }
    const e = 1 - (1 - u) * (1 - u);
    const bx = Math.round(X + b.x + away * 22 * e);
    const by = Math.round(Y + b.y - 10 * e);
    g.globalAlpha = 1 - u;
    g.drawImage(B.plain, b.x, b.y, 3, 3, bx, by, 3, 3);
    g.globalAlpha = (1 - u) * Math.min(1, u * 1.6);
    g.drawImage(B.ash, b.x, b.y, 3, 3, bx, by, 3, 3);
  }
  g.restore();
}

// ---------------------------------------------------------------------------------------------
// Effects

/** An effect at its progress `t` (0..1): a word floating up (the watch screen's actions with no
 *  blow; battle_snap.js draws the blows). */
function drawFx(g, e) {
  const t = e.t;
  if (t < 0 || t > 1) return;
  g.save();
  if (e.type === "float") {
    const y = e.y - 34 * Math.min(1, t * 1.6);
    const big = e.kind === "crit";
    g.globalAlpha = t < 0.75 ? 1 : 1 - (t - 0.75) / 0.25;
    g.font = `700 ${big ? 26 : e.kind === "miss" ? 16 : 20}px Herald, Georgia, serif`;
    g.textAlign = "center";
    g.lineJoin = "round";
    g.lineWidth = 4;
    g.strokeStyle = "rgba(8, 6, 18, 0.9)";
    g.strokeText(e.text, e.x, y);
    g.fillStyle = { crit: COLORS.goldLt, heal: "#8dffb4", miss: "#d6dbe8", dmg: "#ffffff" }[e.kind] ?? "#ffffff";
    g.fillText(e.text, e.x, y);
  }
  g.restore();
}

// ---------------------------------------------------------------------------------------------
// DOM marks

/** A tiny pixel glyph as inline SVG: rows of '#' (colour) and 'o' (outline) at `s` px a pixel. */
export function pixGlyph(rows, color, s = 2, outline = "#0c0703") {
  const ns = "http://www.w3.org/2000/svg";
  const h = rows.length;
  const w = rows[0].length;
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("class", "bt-px");
  svg.setAttribute("width", String(w * s));
  svg.setAttribute("height", String(h * s));
  svg.setAttribute("viewBox", `0 0 ${w} ${h}`);
  svg.setAttribute("shape-rendering", "crispEdges");
  svg.setAttribute("aria-hidden", "true");
  rows.forEach((row, y) =>
    [...row].forEach((c, x) => {
      if (c !== "#" && c !== "o") return;
      const r = document.createElementNS(ns, "rect");
      r.setAttribute("x", String(x));
      r.setAttribute("y", String(y));
      r.setAttribute("width", "1");
      r.setAttribute("height", "1");
      r.setAttribute("fill", c === "#" ? color : outline);
      svg.append(r);
    }),
  );
  return svg;
}

export const GLYPH = {
  play: ["#...", "##..", "###.", "####", "###.", "##..", "#..."],
  pause: ["##.##", "##.##", "##.##", "##.##", "##.##", "##.##", "##.##"],
  step: ["#..#", "##.#", "####", "##.#", "#..#"],
  skip: ["#..#..", "##.##.", "######", "##.##.", "#..#.."],
};

const HEADS = new Map();

/** Where the head of sprite `im` is: going down from its top, the first three rows whose longest
 *  run of opaque pixels is 13 or more (a raised sword, spear, staff or bow is narrower, outline
 *  and all: it is passed over), centred on the third row's run. */
function headOf(key, im) {
  let s = HEADS.get(key);
  if (s) return s;
  s = { cx: im.width / 2, y0: 0 };
  try {
    const c = document.createElement("canvas");
    c.width = im.width;
    c.height = im.height;
    const g = c.getContext("2d");
    g.drawImage(im, 0, 0);
    const d = g.getImageData(0, 0, im.width, im.height).data;
    const W = im.width;
    const H = im.height;
    /** The longest run of opaque pixels in row `y`: [start, length]. */
    const run = (y) => {
      let best = [0, 0];
      let start = -1;
      for (let x = 0; x <= W; x++) {
        const on = x < W && d[(y * W + x) * 4 + 3] > 64;
        if (on && start < 0) start = x;
        if (!on && start >= 0) {
          if (x - start > best[1]) best = [start, x - start];
          start = -1;
        }
      }
      return best;
    };
    const runs = [];
    for (let y = 0; y < H; y++) runs.push(run(y));
    for (let y = 0; y + 3 <= H; y++) {
      if (runs[y][1] >= 13 && runs[y + 1][1] >= 13 && runs[y + 2][1] >= 13) {
        const [x0, n] = runs[y + 2];
        s = { cx: Math.round(x0 + n / 2), y0: Math.max(0, y - 3) };
        break;
      }
    }
  } catch {
    /* no pixels to read: the middle of the sprite */
  }
  HEADS.set(key, s);
  return s;
}

/** A head-and-shoulders crop of fighter `f`'s sprite (a portrait chip at 1x), drawn once the
 *  sprite has loaded. */
export function headChip(f, sides, { w = 32, h = 30, dead = false, flip = false } = {}) {
  const fig = figOf(f, sides);
  const key = dyedKey(fig, fig.key);
  const c = document.createElement("canvas");
  c.className = `bt-head${dead ? " dead" : ""}`;
  c.width = w;
  c.height = h;
  c.style.width = `${w}px`;
  c.style.height = `${h}px`;
  c.setAttribute("aria-hidden", "true");
  figSprite(fig).then((im) => {
    if (!im) return;
    const { cx, y0 } = headOf(key, im);
    const g = c.getContext("2d");
    g.imageSmoothingEnabled = false;
    if (flip) {
      g.translate(w, 0);
      g.scale(-1, 1);
    }
    g.drawImage(im, Math.round(cx - w / 2), Math.max(0, y0 - 2), w, h, 0, 0, w, h);
  });
  return c;
}

/** The M7 interface icon `ui_<name>_s` as an image of `px` CSS px. */
export function uiIcon(name, px = 16) {
  const im = document.createElement("img");
  const key = SPRITES[`ui_${name}_s`] ? `ui_${name}_s` : "ui_strength_s";
  im.src = spriteUrl(key);
  im.width = px;
  im.height = px;
  im.alt = "";
  im.className = "bt-ic";
  return im;
}

/** The lighter top line of each health colour (the stage's bars). */
const HP_LIGHT = { "#5ad16a": "#a6f2ae", "#f0b040": "#ffd98a", "#ee5040": "#ff9a8a" };

/** A health colour, as the map's bars. */
export const hpColor = (p) => (p > 0.5 ? "#5ad16a" : p > 0.25 ? "#f0b040" : "#ee5040");

/** Appends `children` to `el` as dom.js `h` does: arrays flattened, null, undefined and false
 *  skipped, the rest as text. */
export function add(el, ...children) {
  for (const c of children.flat(Infinity)) {
    if (c === null || c === undefined || c === false) continue;
    el.append(c instanceof Node ? c : document.createTextNode(String(c)));
  }
  return el;
}

/** A button of the battle screens: its label as plain text (no text hook), `on` lit. */
/** The battle's ground as one gold line of names ("Hills · Forest"), each name's rules as its
 *  tooltip (the screens keep rules out of their text); `params`: the battle's rule values. */
export function groundLine(ground, plot, params = null) {
  const line = document.createElement("div");
  line.className = "small gold bt-ground";
  groundTags(ground, plot, params).forEach((g, i) => {
    if (i) line.append(" · ");
    const s = document.createElement("span");
    s.textContent = g.label;
    s.title = g.text;
    line.append(s);
  });
  return line;
}

export function btn(label, { cls = "", title, onclick, on = false, disabled = false, key } = {}) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = `bt-btn${cls ? ` ${cls}` : ""}${on ? " on" : ""}`;
  if (title) b.title = title;
  if (key) b.dataset.k = key;
  if (disabled) b.disabled = true;
  if (onclick) b.addEventListener("click", onclick);
  for (const c of [label].flat()) {
    if (c === null || c === undefined || c === false) continue;
    b.append(c instanceof Node ? c : document.createTextNode(String(c)));
  }
  b.setAttribute("aria-pressed", String(!!on));
  return b;
}

/** Text parts `[{text, cls}]` (or strings) as text and spans. */
export function partsEl(parts) {
  const out = document.createDocumentFragment();
  for (const p of parts) {
    if (typeof p === "string") out.append(document.createTextNode(p));
    else if (p.cls) {
      const s = document.createElement("span");
      s.className = p.cls;
      s.textContent = p.text;
      out.append(s);
    } else out.append(document.createTextNode(p.text));
  }
  return out;
}

/** A health bar `w` px wide: `hp` of `max` (any unit). */
export function hpBar(hp, max, { w = 48 } = {}) {
  const bar = document.createElement("span");
  bar.className = "bt-hp";
  bar.style.width = `${w}px`;
  const q = Math.max(0, hp) / Math.max(1, max);
  const v = document.createElement("i");
  v.style.width = `${Math.round(q * w)}px`;
  v.style.background = hpColor(q);
  bar.append(v);
  return bar;
}

/** A prominent role pill naming who is attacking or defending (`side`: 0 attacker, 1 defender;
 *  `past`: "Attacker" / "Defender" for the report and tooltips, else "Attacking" / "Defending"). */
export function roleBadge(side, { past = false, compact = false } = {}) {
  const att = side === 0;
  const label = past ? (att ? "Attacker" : "Defender") : att ? "Attacking" : "Defending";
  return h(`span.bt-role.${att ? "attacker" : "defender"}${compact ? ".compact" : ""}`, uiIcon(att ? "attack" : "fortify", compact ? 12 : 14), h("span", label));
}

/** A battle side's top-corner identity panel: always Attacker (`side === 0`) on top-left and
 *  Defender (`side === 1`) on top-right so each panel stands directly above its army on the
 *  battlefield. Prominently displays the role (`Attacking`/`Defending` or `Attacker`/`Defender`),
 *  a `You` marker on the viewer's side, the side's flag and leader portrait, and the leader's
 *  name and civilization, followed by any screen-specific `body` rows. */
export function sidePanel(model, side, { color = null, past = false, size = 56 } = {}, ...body) {
  const id = sideIdentity(model, side);
  const right = side === 1;
  const role = roleBadge(side, { past });
  const you = id.isYou ? h("span.bt-you-tag", "You") : null;
  const roleRow = h("div.bt-role-row", ...(right ? [you, role] : [role, you]));
  const leaderRow = h("div.bt-leader-row", h(`span.bt-leader${id.tone ? `.${id.tone}` : ""}`, id.title), id.civ ? h("span.bt-civ", id.civ) : null);
  const cls = `div.bt-pnl.${right ? "bt-tr" : "bt-tl"}.bt-sidepnl.${right ? "bt-defender.right" : "bt-attacker"}${id.isYou ? ".is-you" : ""}`;
  return h(
    cls,
    { "data-side": side, style: color ? { "--side-col": color } : null },
    sideBadge(model?.sides?.[side], { right, size, color, title: id.portraitTitle }),
    h("div.bt-sidebody", roleRow, leaderRow, ...body),
  );
}
