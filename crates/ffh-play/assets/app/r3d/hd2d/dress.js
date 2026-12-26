// What the HD-2D mode stands in the world as sprites (docs/HD2D.md): the isometric renderer's art
// (docs/ISO.md), chosen as iso.js chooses it -- a unit's sprite by its civilization, type, class and
// stand-ins (iso.js unitSpriteKeys), an improvement's and a resource's by kind -- and the mode's own
// art (hd2d/art: prop cards, the town kit), placed on the 3D renderer's ground. A stack is the squad
// of its head unit (stacks.js stackFigures: the strongest squad on the plot, or the selected unit's),
// one figure per unit standing in its formation (`squadSpots`), with the land units in no squad (a
// settler, a worker) in a file beside it, under the owner's banner; a ship or a carried unit is one
// figure; a city is a painting by civilization, size and walls (§5c), with a modelled town as
// fallback, under its owner's banner; a standing improvement and a resource are cards (a tribal village
// is five huts). The 3D models of what these replace are not placed (`claims`, read by
// ../dress.js); a town's trees are the land's cards; fields, flat improvements and the land stay
// the 3D renderer's.
//
// Records (hd2d/sprites.js packs them): { key, x, y, z (the base point, world), w, h (the card,
// world units), anchor (0..1 across the card: where the base point is), flip, banner, shadow (a
// figure: casts into the sun's map, has a contact shadow), team [r, g, b], bias (depth toward the
// eye), id (object id), glow, phase, uid (walking: hd2d/index.js) }.

import { tname, info } from "../../state.js";
import { TS as S } from "../turn.js";
import * as T from "../../tiles.js";
import { stackState, stackFigures } from "../../stacks.js";
import { isBarbarian } from "../../state.js";
import { unitSpriteKeys, civShortName, ISO_TABLES } from "../../iso.js";
import { drawInsignia, unitStyle, withTier } from "../../unit_art.js";
import { landFormation } from "./formation.js";
import { hashf, hash32, rng, noise2 } from "../noise.js";
import { SEA, DRAFT, FEAT, KIND, GROUND, RIVER_BANK, RIVER_HALF, RIVER_WANDER } from "../world.js";
import { CARDS, IMPROVEMENTS, RESOURCES } from "./art/index.js";
import { CITY_TIERS, cityKeys, cityTier } from "./cities.js";
import { standHeight, hexRgb } from "../dress.js";
import { MANA } from "../assets/palette.js";
import { drawnImprovement, improvementContainsMana } from "../../mana-art.js";
import { CATALOG } from "../assets/catalog.js";
import { fieldLayout, riversAround } from "../fields.js";
import { clamp } from "../math.js";
import { drawFlag } from "../../flags.js";

/** World units per art pixel: figures (a 96 x 120 unit canvas is 0.46 x 0.58 of a plot), cities (a
 *  192-wide settlement 1.15 plots: its painted ground spans the plot), the other buildings, the
 *  resources' props, the banners. */
export const PX = { unit: 0.00535, building: 0.0038, resource: 0.00365, banner: 0.0053, prop: 0.0031 };

/** Bespoke HD-2D sites first; established works and mana nodes keep their art.
 *  Static dressing and unit clearance must use the same standing footprint. */
export function improvementSpriteKeys(type) {
  const key = IMPROVEMENTS[type];
  const fallback = ISO_TABLES.improvementSprites(type);
  return key ? [key, ...fallback] : fallback;
}
/** A world improvement (the rules' `unique`: Odio's Prison, Yggdrasil, one of each in a world) is
 *  drawn `scale` times an ordinary site's card, and no wider than `wide` plots (Yggdrasil's art is
 *  half again as wide as the others': its crown may hang over its neighbours, its roots not). At
 *  1.5 the usual landmark is 0.9 of a plot wide: as large as one plot holds. */
export const WONDER = { scale: 1.5, wide: 1.25 };
/** Depth toward the eye (world units): a figure before the card of the building it stands at, a
 *  resource on a standing improvement's plot (its ore before the mine) before that card. */
const BIAS = { unit: 0.26, garrison: 0.4, building: 0, resource: 0.08, builtResource: 0.18 };
/** Where a stack stands (plot-local x east, z south); on a city's plot, its front-left corner; on a
 *  standing improvement's, in front of it (`builtSpot`). */
const SPOT = [0, 0.06];
const WHEEL_REACH = 0.09; // From the middle of the axle to either wheel, in plots.
// One baggage wagon travels behind a group of settlers. The dye and crest stay on the figures.
function settlerWagon(civ) {
  if (civ === "khazad" || civ === "luchuirp") return "wagon_forge";
  if (civ === "ljosalfar") return "wagon_vine";
  if (["svartalfar", "sheaim", "calabim", "infernal"].includes(civ)) return "wagon_night";
  return "wagon_oak";
}
const BUILT_SPOT = [0.05, 0.3];
/** A prop of another plot may stand before a site's card only if it is short enough to leave the
 *  card's foot in view: its height against its distance before the foot times `sin`, with `slack`
 *  of overlap. `sin` is of 37 degrees, between the play zoom's pitch (42) and the closest zoom's
 *  (32: hd2d/index.js pitchAt): at the closest a tree may reach a little over the foot. (At sin 32
 *  degrees a world improvement cleared two rows of the plot before it: a bald patch in the wood.) */
export const SITE_VIEW = { sin: 0.6, slack: 0.03 };
/** In front of a site's own card on level ground (`site`: siteArt): a little before where its foot
 *  stands (`siteFootZ`), inside the plot. On a hill, before a village's huts and before an
 *  isometric sprite, BUILT_SPOT. (From the card's art alone: the units are dressed far more often
 *  than the map, and the search for a card's foot on a hill is not cheap.) */
function builtSpot(site, level) {
  return site.own && !site.tribal && level ? [BUILT_SPOT[0], clamp(siteFootZ(site.w) + 0.08, BUILT_SPOT[1], 0.45)] : BUILT_SPOT;
}
const VOLCANO_SPOT = [-0.14, 0.38];
const BONUS_SPOT = [-0.26, 0.2];
/** Where a resource lies on a standing improvement's plot: at the card's front-left, a little behind
 *  its foot (plot-local x, and z back from the foot), drawn before the card (BIAS.builtResource). */
const BUILT_BONUS_SPOT = [-0.28, 0.1];
/** Where a city's banner stands (plot-local): at its front-left. */
const BANNER_SPOT = [-0.44, 0.38];
/** Widths in plots by painting (village, town, city; cities.js CITY_TIERS). */
const CITY_WIDTH = [0.8, 0.95, 1];
/** Missing art leaves the modelled town in place. The local player carries their
 *  civilization on view.me, like the other cards in this dressing. */
function cityCard(atlas, city) {
  const civ = civShortName(city.owner);
  if (!civ) return null;
  const size = city.size ?? 1;
  const tier = cityTier(size);
  const key = cityKeys(civ, city).find((k) => atlas.has(k));
  if (!key) return null;
  const growth = Math.max(0, size - CITY_TIERS[tier]) * 0.015;
  const width = Math.min(1, CITY_WIDTH[tier] + growth + (city.capital ? 0.04 : 0));
  return { key, art: atlas.info(key), width };
}
/** Where a town's painting stands, [lx, lz, width, base]: between the banks of its rivers, its
 *  gate toward the plot's front. A hill town stands on the crown: a card leans back with the
 *  camera, so one with its foot on the slope would lean into the hill and be buried. */
function cityFoot(world, x, y, width) {
  const inset = (u) => world.riverCells.size ? Math.min(0.18, Math.max(0, RIVER_HALF - world.riverDist(x + u, y + 0.5))) : 0;
  const left = -0.5 + inset(0), right = 0.5 - inset(1);
  width *= right - left;
  const dx = clamp(0, left + width / 2, right - width / 2);
  let dz = 0.3;
  // A river across the front of the plot can otherwise swallow the gate.
  while (dz > 0.05 && world.riverCells.size && world.riverDist(x + 0.5 + dx, y + 0.5 - dz) < RIVER_BANK) dz -= 0.04;
  const at = onLand(world, x, y, dx, dz);
  const foot = world.heightAt(x + 0.5 + at[0], y + 0.5 - at[1]);
  if (world.kind[world.index(x, y)] !== KIND.HILLS) return [...at, width, foot];
  return [...at, width, Math.max(foot, hilltopFoot(world, x, y)[2] - HILL_SINK)];
}
/** How far a hill town's foot may stand below its crown: its lower houses step down the front. */
const HILL_SINK = 0.1;

/** Where a city's garrison stands (plot-local): in front of the city's card, the first of a
 *  few spots out of a river, else the one furthest from it. */
const GARRISON = [[-0.36, 0.45], [0.36, 0.45], [-0.1, 0.45], [0.12, 0.45]];
function garrisonSpot(world, x, y) {
  if (!world.riverCells.size) return GARRISON[0];
  let best = GARRISON[0], bestD = -1;
  for (const s of GARRISON) {
    const d = world.riverDist(x + 0.5 + s[0], y + 0.5 - s[1]);
    if (d >= RIVER_BANK + 0.05) return s;
    if (d > bestD) [best, bestD] = [s, d];
  }
  return best;
}

/** The high, supported part of a hill's crown, kept out of river channels. Search in both
 *  directions: crowns are jittered and a fixed front edge is usually at the foot of the hill. */
function hilltopFoot(world, x, y, radius = 0.08) {
  let best = [0, 0, world.heightAt(x + 0.5, y + 0.5)], bestScore = -Infinity;
  for (let dz = -3; dz <= 3; dz++) for (let dx = -3; dx <= 3; dx++) {
    const lx = dx * 0.08, lz = dz * 0.08;
    const mx = x + 0.5 + lx, my = y + 0.5 - lz;
    // (Its sides, its back and its front: the front a little further, where a crown ends in its
    // scarp and a river may run under it.)
    const samples = [[mx, my], [mx - radius, my], [mx + radius, my], [mx, my + radius], [mx, my - radius * 1.2]];
    if (world.riverCells.size && samples.some(([sx, sy]) => world.riverDist(sx, sy) < RIVER_BANK + 0.02)) continue;
    const heights = samples.map(([sx, sy]) => world.heightAt(sx, sy));
    const spread = Math.max(...heights) - Math.min(...heights);
    const score = heights[0] - spread * 0.4 - Math.hypot(lx, lz) * 0.01;
    if (score > bestScore) { best = [lx, lz, heights[0]]; bestScore = score; }
  }
  return best;
}

/** Where a standing work's card stands on a hill, [lx, lz, base]. Its art paints a diamond of
 *  ground half as deep as the card is wide, which an upright card shows as ground reaching back
 *  from its foot (its corners `halfW` to each side, its back tip `2 * halfW` behind). Standing at
 *  the summit (`hilltopFoot`), that diamond lay over land falling away behind and beside it: the
 *  work floated over the hill. So the foot goes where the ground under the whole diamond is
 *  flattest, on the plot's own level (one crown or the shelf, never across a scarp, off the water
 *  and out of river channels), and the card stands at the mean height of that ground: its painted
 *  ground lies on the land, the front tip a little into it rather than over it. */
function hillWorkFoot(world, x, y, halfW) {
  const D = 2 * halfW;
  // (The diamond's outline and middle: the front tip, the corners, the back tip and between.)
  const pts = [[0, 0], [0, 0.5], [0, 1], [-1, 0.5], [1, 0.5], [-0.5, 0.25], [0.5, 0.25], [-0.5, 0.75], [0.5, 0.75]];
  let best = null, bestScore = -Infinity;
  for (let lz = 0.46; lz >= -0.1 + D - 0.5; lz -= 0.04) {
    for (let lx = -0.12; lx <= 0.121; lx += 0.06) {
      let lo = Infinity, hi = -Infinity, sum = 0, ok = true;
      let crown = null;
      for (const [u, v] of pts) {
        const sx = x + 0.5 + lx + u * halfW, sy = y + 0.5 - lz + v * D;
        if (world.riverCells.size && world.riverDist(sx, sy) < RIVER_BANK + 0.02) { ok = false; break; }
        const h = world.heightAt(sx, sy);
        if (world.cliff > 0) {
          // On the land, and all of it on one level: a crown or the shelf below its scarp.
          const up = world.scarp > 0;
          if (world.shore <= 0.012 || (crown !== null && up !== crown)) { ok = false; break; }
          crown = up;
        }
        lo = Math.min(lo, h);
        hi = Math.max(hi, h);
        sum += h;
      }
      if (!ok) continue;
      // Flattest first; then on a crown rather than the shelf, high, and near the plot's front.
      const mean = sum / pts.length;
      const score = -(hi - lo) + (crown ? 0.05 : 0) + mean * 0.02 - Math.abs(lz - 0.3) * 0.02 - Math.abs(lx) * 0.02;
      if (score > bestScore) { bestScore = score; best = [lx, lz, mean]; }
    }
  }
  // (Nowhere clear on the plot: the summit, as before.)
  return best ?? hilltopFoot(world, x, y, halfW * 0.5);
}

/** The painted ground of an isometric work's card (`c`, art `art`: its diamond, as wide as the
 *  art, half as deep, its tip at the opaque bounds' foot) laid on the land: a grid of vertices,
 *  `cols` across the card and, up it, rows on the ground from the diamond's front tip to its
 *  corners (each at the height of the ground there, `heightAt`, as the terrain's mesh), then one
 *  row at the card's top standing over the corners' row. Each vertex: [u across the card, y up it,
 *  world x, y, z, its height over that place in the card's height] (hd2d/sprites.js buildDraped,
 *  shaders.js SPRITE_VS). An upright card's painted ground reads as level ground at its foot's
 *  height, which on a hill's dome hung over the land falling away round it (floating, more so at
 *  the close zooms' lower camera); laid on the land it follows the dome. */
export function drapeGrid(world, c, art) {
  const cols = 7, ground = 5;
  const tip = (art.h - (art.box?.[3] ?? art.h)) / art.h;
  const corners = Math.min(0.9, tip + art.w / 4 / art.h);
  const half = c.w / 2;
  const v = new Float32Array(cols * (ground + 1) * 6);
  const anchor = c.anchor ?? 0.5;
  for (let j = 0; j <= ground; j++) {
    const top = j === ground;
    const y = top ? 1 : (corners * j) / (ground - 1);
    const back = top ? half : Math.min(1, Math.max(0, (y - tip) / (corners - tip))) * half;
    for (let i = 0; i < cols; i++) {
      const u = i / (cols - 1);
      const x = c.x + (u - anchor) * c.w, z = c.z - back;
      const k = (j * cols + i) * 6;
      v.set([u, y, x, world.heightAt(x, -z) + DRAPE_LIFT, z, top ? 1 - corners : 0], k);
    }
  }
  return { cols, rows: ground + 1, v };
}
/** How far a draped card's ground lies over the land (the terrain's mesh runs straight between its
 *  vertices, a sixth of a plot apart, a little under the ground's height on a dome). */
const DRAPE_LIFT = 0.006;

/** A spot of land plot (x, y), plot-local [x east, z south], kept on the plot's own level of land
 *  where the ground steps (world.js `cliff`): drawn toward the plot's middle until it is off the
 *  water, back from the rim of the land's face, and off a neighbouring hill's crown. (A plot's
 *  middle is always its own land.) */
function onLand(world, x, y, lx, lz, reach = 0, caravan = false) {
  if (!(world.cliff > 0)) return [lx, lz];
  const crown = world.kind[world.index(x, y)] === KIND.HILLS;
  const dry = (ax, az) => {
    const mx = x + 0.5 + ax, my = y + 0.5 - az;
    if (caravan && world.riverCells.size && world.riverDist(mx, my) < RIVER_HALF + RIVER_WANDER) return false;
    const base = world.heightAt(mx, my, false);
    // Both wheels and the outer guard need to sit inside the rim on a hill.
    if (caravan && crown && world.scarp < 0.055) return false;
    return base > 0.13 && world.shore > 0.012 && (crown || world.scarp <= 0);
  };
  // (`reach`: what stands there is that wide -- a group of figures: its sides and front as well.)
  for (let k = 0; k < 8; k++) {
    if (dry(lx, lz) && (!reach || (dry(lx - reach, lz) && dry(lx + reach, lz) && dry(lx, lz + reach)))) break;
    lx *= 0.8;
    lz *= 0.8;
  }
  return [lx, lz];
}

/** On level land the painted ground reaches back from the front edge; retreat off a river, and off
 *  the water and a neighbouring hill's crown where the ground steps (`onLand`). */
function builtFoot(world, x, y) {
  let lz = 0.5;
  for (let k = 0; k < 6 && world.riverCells.size && world.riverDist(x + 0.5, y + 0.5 - lz) < RIVER_BANK; k++) lz -= 0.05;
  lz = onLand(world, x, y, 0, lz)[1];
  return [0, lz, world.heightAt(x + 0.5, y + 0.5 - lz, false)];
}

/** How far before its plot's middle a site's own card stands (plot-local z of its foot). Its art is
 *  an object with no ground painted round it, so the foot is the front of its base: the wider the
 *  object the deeper its base, and the nearer the plot's front the foot, so the whole of it stands
 *  on its own plot. (At the plot's front edge, where an isometric sprite's painted ground wants its
 *  foot, such a card read as standing on the plot in front.) */
function siteFootZ(w) {
  return Math.min(0.42, 0.14 + 0.3 * w);
}

/** A site's own card on level land: `siteFootZ`, stepped back off a river and off the water (the
 *  ends of its base too: `onLand`'s reach). */
function siteFoot(world, x, y, w) {
  let lz = siteFootZ(w);
  for (let k = 0; k < 6 && world.riverCells.size && world.riverDist(x + 0.5, y + 0.5 - lz) < RIVER_BANK; k++) lz -= 0.05;
  lz = onLand(world, x, y, 0, lz, Math.min(0.3, w * 0.35))[1];
  return [0, lz, world.heightAt(x + 0.5, y + 0.5 - lz, false)];
}

/** Five separate households around a small open centre, rather than one oversized tribal hut.
 *  Each card has its own ground contact, including on a hill's crown. */
const TRIBAL_HUTS = [[-0.23, -0.16, 0.46], [0.03, -0.21, 0.52], [0.25, -0.10, 0.44], [-0.19, 0.17, 0.49], [0.16, 0.21, 0.47]];

/** The card of plot `i`'s standing improvement, before where it stands: `{ imp, key, art, px
 *  (world units an art pixel), w (the card's width), own (the mode's own art: an object, not an
 *  isometric sprite on its diamond of ground), wonder (a world improvement, drawn larger: WONDER),
 *  tribal, hill }`; null where none stands (no improvement, a flat work, a city's plot). */
function siteArt(world, map, atlas, i) {
  if (map.city[i] >= 0) return null;
  const type = map.improvement[i] >= 0 ? info("ImprovementType", map.improvement[i]) : null;
  // A deposit whose mana counts for its owner (the `mana_on` layer) stands as its sphere's shrine.
  const imp = drawnImprovement(type?.type ?? null, map.bonus[i] >= 0 ? tname("BonusType", map.bonus[i]) : null, map.mana_on?.[i] === 1);
  // The quarry is a stepped stone model. Its order uses ovl_quarry, and the
  // isometric mine fallback would claim the plot before the model can draw.
  if (!imp || imp === "IMPROVEMENT_QUARRY") return null;
  const key = first(atlas, improvementSpriteKeys(imp).filter((k) => k.startsWith("bld_") || k.startsWith("feat_")));
  if (!key) return null;
  const art = atlas.info(key);
  const hill = world.kind[i] === KIND.HILLS;
  const wonder = !!type?.unique;
  // Coarser authored pixels keep a small burial mound's doorway legible at play zoom, while its
  // world footprint stays the same as the full card.
  let px = PX.building * (art.pixelScale ?? 1) * (imp === "IMPROVEMENT_MINE" && hill ? 0.82 : 1);
  if (wonder) px *= Math.min(WONDER.scale, WONDER.wide / (art.w * px));
  return { imp, key, art, px, w: art.w * px, own: key === IMPROVEMENTS[imp], wonder, tribal: imp === "IMPROVEMENT_GOODY_HUT", hill };
}

/** The standing improvement of plot `i` as its card where it stands: `siteArt` and `{ lx, lz (its
 *  foot, plot-local), base (the ground's height there), water }`; null where none stands. One place
 *  for the card and the clearing kept round it. */
export function standingSite(world, map, atlas, i) {
  const site = siteArt(world, map, atlas, i);
  if (!site) return null;
  const { w, own, tribal, hill } = site;
  const x = i % world.w, y = (i - x) / world.w;
  const water = world.isWater(i);
  const [lx, lz, base] = water ? [0, own ? siteFootZ(w) : 0.5, SEA - DRAFT]
    : hill ? (tribal ? hilltopFoot(world, x, y, 0.18) : hillWorkFoot(world, x, y, w * 0.5))
    : tribal ? [0, 0, world.heightAt(x + 0.5, y + 0.5)]
    : own ? siteFoot(world, x, y, w) : builtFoot(world, x, y);
  return { ...site, lx, lz, base, water };
}

/** How a stack's squad stands about its spot (`squadSpots`; plot-local, x east, z toward the
 *  camera): one formation cell is `dx` wide and a row `dz` deep, figures at `scale`. A squad of up to
 *  `cells` cells (a large unit counts two) takes `small`, a bigger one `big` (closer and smaller, so
 *  six fit on a plot). Rows behind the front one are drawn at `rear` of the front's scale; the front
 *  row stands `front` nearer the eye (depth bias), and a row behind it `lift` of its distance behind
 *  the front (so a house or a tree beside the squad that hides none of its front row hides little
 *  of the rows behind: they stay behind the front row, cos(pitch) being above `lift`: cos 50°, the
 *  farthest zoom's pitch, is 0.64). On a city's plot all of it is times `city`. */
export const SQUAD = {
  cells: 3,
  small: { dx: 0.25, dz: 0.21, scale: 1 },
  big: { dx: 0.22, dz: 0.225, scale: 0.9 },
  rear: 0.94,
  front: 0.02,
  lift: 0.6,
  city: 0.62,
};

/** How much a caster's bound summon glows (stacks.js summonFigures): marked as a summon. */
const SUMMON_GLOW = 0.6;

/** Where each figure of a squad stands (`figs`: units with the view's `stand`, as stacks.js
 *  stackFigures gives them): one `{ ox, oz, row, scale }` per figure, in `figs`' order -- offsets
 *  from the stack's spot (x east, z toward the camera), the drawn row (0 the front) and the figure's
 *  scale. Only the formation's non-empty rows are drawn, the front nearest the camera, each further
 *  one `dz` behind, the rows together centred in depth on the spot. A row's figures stand side by
 *  side in lane order, centred, one cell `dx` wide each (a large unit two, standing at their middle).
 *  A row whose cells would line up with the drawn row in front of it is shifted by half a cell,
 *  alternately right and left, so the figures behind show between the shoulders of those in front.
 *  Figures without a stand (units in no squad: a settler, a worker) stand, beside a squad, in a file
 *  at its right, the first in the front row and each next one a row further back, the odd ones half
 *  a cell to the left where that row leaves room (so they show between the shoulders too), the
 *  squad and its file then centred together; with no squad, side by side as one front row. */
export function squadSpots(figs) {
  if (figs.length <= 1) return figs.map(() => ({ ox: 0, oz: 0, row: 0, scale: SQUAD.small.scale }));
  const width = (f) => (f.stand?.large ? 2 : 1);
  const formed = figs.some((f) => f.stand);
  const inFile = (f) => formed && !f.stand;
  const rowOf = (f) => (f.stand ? Math.floor(f.stand.cell / 3) : 0);
  const laneOf = (f) => (f.stand ? f.stand.cell % 3 : 0);
  const cells = figs.reduce((n, f) => n + width(f), 0);
  const { dx, dz, scale } = cells <= SQUAD.cells ? SQUAD.small : SQUAD.big;
  const rows = [...new Set(figs.filter((f) => !inFile(f)).map(rowOf))].sort((a, b) => a - b);
  const file = figs.map((f, k) => [f, k]).filter(([f]) => inFile(f));
  const R = Math.max(rows.length, file.length);
  // (Offsets in cells until the end, then times `dx`; `edge`: each drawn row's right end.)
  const out = new Array(figs.length);
  const edge = [];
  // (The phase, in cells, of the drawn row in front: where its cells' middles fall, mod one cell.)
  let phase = 0;
  rows.forEach((row, d) => {
    const members = figs.map((f, k) => [f, k]).filter(([f]) => !inFile(f) && rowOf(f) === row).sort((a, b) => laneOf(a[0]) - laneOf(b[0]) || a[1] - b[1]);
    const W = members.reduce((n, [f]) => n + width(f), 0);
    // A centred row of W cells has its cells' middles at a whole cell (W odd) or half a cell (even).
    let shift = 0;
    const own = W % 2 ? 0 : 0.5;
    if (d > 0 && own === phase) shift = d % 2 ? 0.5 : -0.5;
    phase = (((own + shift) % 1) + 1) % 1;
    const oz = ((R - 1) / 2 - d) * dz;
    let at = -W / 2;
    for (const [f, k] of members) {
      const w = width(f);
      out[k] = { ox: at + w / 2 + shift, oz, row: d, scale: scale * (d === 0 ? 1 : SQUAD.rear) };
      at += w;
    }
    edge[d] = W / 2 + shift;
  });
  if (file.length) {
    const right = Math.max(...edge);
    file.forEach(([, k], d) => {
      const ox = Math.max(right + 0.5 - (d % 2) * 0.5, (edge[d] ?? -Infinity) + 0.5);
      out[k] = { ox, oz: ((R - 1) / 2 - d) * dz, row: d, scale: scale * (d === 0 ? 1 : SQUAD.rear) };
    });
    const lo = Math.min(...out.map((p, k) => p.ox - width(figs[k]) / 2));
    const hi = Math.max(...out.map((p, k) => p.ox + width(figs[k]) / 2));
    for (const p of out) p.ox -= (lo + hi) / 2;
  }
  for (const p of out) p.ox *= dx;
  return out;
}

/** Leave space for the settler's cart on the right. The escort keeps its own ranks
 *  and lanes, stepping in toward the left flank. A caravan must still fit on one
 *  plot, including at the coast. In a crowded army keep the normal formation. */
function caravanSpots(figs, settler) {
  if (!settler || figs.length > 5) return squadSpots(figs.map((f) => f.u));
  const guards = squadSpots(figs.filter((f) => f !== settler).map((f) => f.u));
  const lo = Math.min(0, ...guards.map((p) => p.ox));
  const hi = Math.max(0, ...guards.map((p) => p.ox));
  const span = Math.min(hi - lo, 0.38);
  const dx = Math.min(0.91, span / (hi - lo || 1));
  const start = -0.235 - span * 0.45;
  const lead = Math.max(0, ...guards.map((p) => p.oz));
  const x = guards.length ? start + (hi - lo) * dx + 0.21 : -0.15;
  let i = 0;
  return figs.map((f) => {
    if (f === settler) return { ox: x, oz: lead + 0.04, row: 0, scale: 1.02 };
    const p = guards[i++];
    return { ...p, ox: start + (p.ox - lo) * dx, oz: p.oz + 0.04 - (p.row > 0 ? 0.145 : 0), scale: p.scale * 0.72 };
  });
}

const ids = new Map();
let nextId = 1;
/** A painted town's id is over 1: the ghost pass shows a force behind one in its own colours. */
export const TOWN_ID = 1;
/** A stable object id in 0..1 (the ghost pass tells a figure's own pixels by it). */
function idOf(key) {
  let v = ids.get(key);
  if (v === undefined) {
    v = ((hash32(nextId++ * 2246822519) % 9973) + 1) / 9975;
    ids.set(key, v);
  }
  return v;
}

function teamCss(owner) {
  return T.playerColor(owner, isBarbarian(owner));
}

/** The first of `keys` the atlas has, or null. */
function first(atlas, keys) {
  for (const k of keys) if (k && atlas.has(k)) return k;
  return null;
}

/** The owner's banner as a sprite (drawn here, so the colour stays a runtime choice): its
 *  civilization's flag (flags.js: each its own cloth, field and charge) in the owner's colour, on a
 *  pole under a gold finial. The pole's foot is the card's base. */
export function bannerKey(atlas, css, civ = null, badge = null) {
  const key = `banner:${civ ?? ""}:${css}` + (badge ? `:${badge.tier}/${badge.metal}` : "");
  if (atlas.has(key)) return key;
  // Raise the shield above a mounted rider or a plumed helmet. Only the pole
  // grows, so the cloth and the pixels of the charge stay the same size.
  const W = 40, H = badge ? 170 : 150;
  const c = typeof OffscreenCanvas !== "undefined" ? new OffscreenCanvas(W, H) : Object.assign(document.createElement("canvas"), { width: W, height: H });
  // (In memory: a 2D canvas on the GPU is read back to upload.) The civilization's flag in the
  // owner's colour (flags.js: its cloth, field and charge).
  const g = c.getContext("2d", { willReadFrequently: true });
  drawFlag(g, civ, cssHex(css), !!badge);
  // A primary seal belongs to its fighter, even when everyone shares a tier.
  if (badge) drawInsignia(g, { tier: badge.tier, metal: badge.metal }, [9, 0, 35, 58]);
  atlas.put(key, c);
  return key;
}

/** A shallow rowing boat, seen broadside. The near gunwale covers the passengers' boots.
 *  Cache one hull per team colour, like the flags, independent of the units riding in it. */
function boatKey(atlas, css) {
  const key = `boat:${css}`;
  if (atlas.has(key)) return key;
  const c = typeof OffscreenCanvas !== "undefined" ? new OffscreenCanvas(144, 52) : Object.assign(document.createElement("canvas"), { width: 144, height: 52 });
  const g = c.getContext("2d", { willReadFrequently: true });
  const ink = "#301d24", gold = "#edac4b", sun = "#ffe49a", foam = "#d2fffa";
  const poly = (colour, ...pts) => {
    g.fillStyle = colour;
    g.beginPath();
    for (let i = 0; i < pts.length; i += 2) g.lineTo(pts[i], pts[i + 1]);
    g.closePath();
    g.fill();
  };
  // The wake, dark keel, clinker planks, and a painted strake between brass rails.
  poly("#449eaf", 0,42, 45,38, 113,36, 143,41, 114,46, 78,48, 19,46);
  poly(ink, 5,7, 16,10, 30,15, 58,18, 101,17, 123,12, 133,1, 141,1, 138,12, 128,28, 114,40, 98,44, 36,44, 21,37, 12,25);
  poly("#774026", 11,14, 38,21, 98,21, 130,13, 122,28, 109,39, 89,42, 35,41, 23,34);
  poly("#bd6834", 17,25, 38,31, 95,32, 122,26, 117,32, 94,36, 39,35, 21,31);
  poly(ink, 19,28, 38,33, 93,34, 119,30, 112,34, 92,36, 37,35, 22,31);
  poly("#e59949", 25,34, 52,38, 83,38, 74,39, 38,39);
  poly(ink, 10,13, 36,19, 98,20, 133,11, 127,24, 100,31, 37,30, 16,25);
  poly(css, 12,14, 36,20, 98,21, 132,12, 127,22, 100,28, 37,27, 16,23);
  poly(gold, 8,10, 32,16, 58,20, 99,19, 126,13, 135,4, 138,4, 134,13, 123,18, 99,23, 40,23, 11,15);
  poly(sun, 10,11, 36,17, 75,20, 42,20, 11,13);
  poly(gold, 16,22, 37,27, 99,28, 128,21, 126,23, 99,29, 37,28, 17,23);
  poly(sun, 131,9, 135,3, 138,3, 136,8);
  // Two oars slant aft into the water. Small broken lines of foam curl round the bow.
  for (const x of [50, 96]) {
    poly(ink, x-2,18, x+10,9, x+13,12, x+5,21, x+5,25, x-10,38, x-13,43, x-25,50, x-29,46, x-21,37, x-16,35, x-3,24);
    poly(gold, x,19, x+10,11, x+11,12, x+4,19);
    poly("#c7803b", x+1,21, x+3,23, x-13,38, x-16,42, x-25,47, x-26,46, x-19,38, x-15,37);
    poly(sun, x-1,20, x+3,20, x+3,23, x-1,24);
    poly("#ffd17b", x-4,26, x-17,40, x-24,45, x-19,39);
  }
  poly(foam, 3,41, 16,39, 24,42, 11,42);
  poly(foam, 75,46, 105,43, 118,37, 126,38, 138,34, 128,41, 115,42, 109,45);
  poly("#8ddeda", 27,48, 48,45, 65,46, 48,48);
  poly(foam, 112,48, 132,44, 124,48);
  atlas.put(key, c);
  return key;
}

/** Seat the visible passengers in order, up to three abreast. Stagger extra boats so the
 *  passengers behind show between heads. */
function boatSpots(figs) {
  const rows = Math.ceil(figs.length / 3);
  const seats = Math.ceil(figs.length / rows);
  const span = rows === 1 ? 1 : rows === 2 ? 0.86 : 0.72;
  return figs.map((_, n) => {
    const row = Math.floor(n / seats), seat = n % seats;
    const count = Math.min(seats, figs.length - row * seats);
    const centre = rows === 1 ? 0 : row % 2 ? 0.095 : -0.095;
    const dx = (seat - (count - 1) / 2) * 0.215 * span;
    const scale = span * (count === 1 ? 0.8 : count === 2 ? 0.75 : 0.71);
    const oz = ((rows - 1) / 2 - row) * (rows < 3 ? 0.37 : 0.245);
    // Lengthen the bench for more passengers without raising the rail over their heads.
    const hull = seat === 0 ? { offset: -dx, width: (0.46 + count * 0.15) * span, height: 0.215 * span } : null;
    return { ox: centre + dx, oz, row, scale, hull };
  });
}

/** Expand the lead passenger's card after movement interpolation, keeping its boat
 *  attached even on the very first step off the coast. Both have the same pick id. */
export function boatCard(r) {
  const { key, width, height, offset } = r.hull;
  return { ...r, key, x: r.x + offset, y: SEA, w: width, h: height,
    bias: r.bias + 0.035, shadow: true, glow: 0 };
}

/** A sea's buoy as a sprite (the Sea layer, docs/NAVAL.md 10): a tarred float with a gold band, a
 *  pole and the holder's banner -- as the owner's banner, smaller -- or, for a contested sea, two
 *  poles crossed over the float, yours on the left and the other party's on the right. 56 x 120
 *  art px (72 wide crossed), the float's middle the card's base; its foot is under the water. */
export function seaBuoyKey(atlas, cssA, cssB = null) {
  const key = `seabuoy:${cssA}:${cssB ?? ""}`;
  if (atlas.has(key)) return key;
  const W = cssB ? 72 : 56, H = 120;
  const c = typeof OffscreenCanvas !== "undefined" ? new OffscreenCanvas(W, H) : Object.assign(document.createElement("canvas"), { width: W, height: H });
  const g = c.getContext("2d", { willReadFrequently: true });
  const px = (x, y, w, h, col) => {
    g.fillStyle = col;
    g.fillRect(Math.round(x), Math.round(y), w, h);
  };
  const cx = W / 2;
  // A pole from its foot (x0, 104) to its top (x1, 12), a pixel column a row.
  const pole = (x0, x1) => {
    for (let y = 12; y <= 104; y++) {
      const x = x0 + ((x1 - x0) * (104 - y)) / 92;
      px(x - 1, y, 3, 1, "#4a2c14");
      px(x - 1, y, 1, 1, "#8a5a2c");
    }
    px(x1 - 2, 6, 5, 6, "#f0c040");
    px(x1 - 1, 5, 3, 1, "#fff0a0");
  };
  // A cloth hanging from the top of a pole at x, to the right (dir 1) or the left (-1).
  const cloth = (x, dir, css) => {
    const [r, gg, b] = hexRgb(cssHex(css)).map((v) => v * 255);
    const shade = (k) => `rgb(${Math.round(r * k)},${Math.round(gg * k)},${Math.round(b * k)})`;
    const L = dir > 0 ? x + 1 : x - 21, R = L + 20;
    px(Math.min(x, L), 14, 22, 2, "#6a4018");
    const top = 16, bottom = 58;
    for (let y = top; y < bottom; y++) {
      const notch = y > bottom - 10 ? Math.round(((y - (bottom - 10)) / 10) * 5) : 0;
      for (let xx = L; xx < R; xx++) {
        const mid = (L + R) / 2;
        if (notch && Math.abs(xx + 0.5 - mid) < notch) continue;
        const edge = xx === L || xx === R - 1 || y === top;
        const fold = (xx - L) % 7 < 2 ? 0.86 : 1;
        px(xx, y, 1, 1, edge ? "#e8b838" : shade(fold * (y < top + 3 ? 1.12 : 1)));
      }
    }
    // The charge: a small pale star.
    const sx = (L + R) / 2 - 0.5, sy = 32;
    for (let k = -5; k <= 5; k++) {
      const t = 5 - Math.abs(k);
      px(sx + k, sy - Math.floor(t / 3), 1, Math.floor(t / 1.5) + 1, "#f4eedc");
      px(sx - Math.floor(t / 3), sy + k, Math.floor(t / 1.5) + 1, 1, "#f4eedc");
    }
    px(L, 48, R - L, 2, "#e8b838");
  };
  if (cssB) {
    pole(cx + 5, cx - 16);
    pole(cx - 5, cx + 16);
    cloth(cx - 16, -1, cssA);
    cloth(cx + 16, 1, cssB);
  } else {
    pole(cx - 1, cx - 1);
    cloth(cx - 1, 1, cssA);
  }
  // The float: a squat tarred cask, planked, a gold band round it, its foot in the water.
  for (let y = 98; y < 120; y++) {
    const t = (y - 108.5) / 11;
    const half = Math.round(13 * Math.sqrt(Math.max(0, 1 - t * t * 0.55)));
    for (let x = -half; x < half; x++) {
      const plank = ((x + 40) % 5 === 0) ? 0.75 : 1;
      const lit = x < -half / 3 ? 1.25 : x > half / 2 ? 0.75 : 1;
      const v = Math.round(58 * plank * lit);
      px(cx + x, y, 1, 1, `rgb(${v},${Math.round(v * 0.8)},${Math.round(v * 0.62)})`);
    }
  }
  px(cx - 12, 105, 24, 2, "#d8a838");
  px(cx - 12, 105, 6, 1, "#fff0a0");
  px(cx - 9, 98, 18, 1, "#2a1e14");
  atlas.put(key, c);
  return key;
}

/** The buoys of the seas held, contested or patrolled (r3d/sealayer.js `banners`), as cards: each
 *  stands in the water at its spot, its banner rippling. */
export function dressSeaBuoys(buoys, atlas) {
  const out = [];
  for (const b of buoys ?? []) {
    const key = seaBuoyKey(atlas, b.a, b.b);
    const r = card(key, atlas.info(key), PX.banner * 1.25, b.x, SEA - 0.04, -b.y, { anchor: 0.5, banner: true, team: hexRgb(cssHex(b.a)), bias: BIAS.unit, id: idOf(`sea${b.id}`), phase: hashf(b.id, 11) });
    r.uid = `sea:${b.id}`;
    r.ground = false;
    out.push(r);
  }
  return out;
}

/** "#rrggbb" for any CSS colour tiles.js gives (#rgb, #rrggbb, hsl()). */
function cssHex(css) {
  if (/^#[0-9a-f]{6}$/i.test(css)) return css;
  if (/^#[0-9a-f]{3}$/i.test(css)) return `#${[...css.slice(1)].map((c) => c + c).join("")}`;
  const c = (typeof OffscreenCanvas !== "undefined" ? new OffscreenCanvas(1, 1) : document.createElement("canvas")).getContext("2d");
  c.fillStyle = css;
  return c.fillStyle.startsWith("#") ? c.fillStyle : "#888888";
}

/** A card record. */
function card(key, art, px, x, y, z, o = {}) {
  return { key, x, y, z, w: art.w * px, h: art.h * px, anchor: 0.5, flip: false, banner: false, shadow: false, team: [1, 1, 1], bias: 0, id: 0, glow: 0, phase: 0, ...o };
}

/** The mana school of a node or a resource, from its name (`IMPROVEMENT_MANA_FIRE`), else null. */
function manaColour(name) {
  const m = /MANA_([A-Z]+)/.exec(name ?? "");
  return m ? MANA[m[1]] ?? "#b48aff" : /MANA/.test(name ?? "") ? "#b48aff" : null;
}

/** The variants of a prop card (`tree_oak` -> tree_oak_1, tree_oak_2, ...), from the art index. */
const variantsOf = new Map();
function variants(kind) {
  let v = variantsOf.get(kind);
  if (!v) {
    // A kind names its numbered cards (`tree_oak` -> tree_oak_1, ...), or one card itself.
    // Straw is for the prairie. A green meadow gets only fresh blades.
    v = Object.keys(CARDS).filter((k) => k.startsWith(`${kind}_`) && /^\d+$/.test(k.slice(kind.length + 1)) && k !== "grass_3").sort();
    if (!v.length && Object.hasOwn(CARDS, kind)) v = [kind];
    variantsOf.set(kind, v);
  }
  return v;
}

const WOODED = new Set([FEAT.FOREST, FEAT.JUNGLE, FEAT.ANCIENT, FEAT.BURNT, FEAT.YOUNG]);
/** A wood's trees against a lone prop's scale (PX.prop): smaller, many to a plot -- the look
 *  target's woods are crowds of trees about half a figure's height. */
const TREE = 0.68;
/** The small props (stones, reeds, fences, haystacks) are drawn for about one art pixel
 *  a screen pixel at gameplay zoom (96 px a plot): their scale against PX.prop. */
const FINE = 2.6;
/** Open ground's grass tufts, smaller than the other small props: they say what the ground is
 *  without standing out of it (at FINE they read as dark stumps under the grade). */
const TUFT = FINE * 0.7;
const HELLISH = new Set([GROUND.BURNING_SANDS, GROUND.BROKEN_LANDS, GROUND.PERDITION]);

/** The trees of a wooded plot, by its feature and ground: [kind, weight, scale]. */
function woodOf(feat, ground, hills) {
  const cold = ground === GROUND.TUNDRA || ground === GROUND.SNOW;
  if (feat === FEAT.JUNGLE) return [["tree_jungle", 3, 1], ["tree_oak", 1, 0.9]];
  if (feat === FEAT.ANCIENT) return [["tree_ancient", 1, 1], ["tree_oak", 2, 1]];
  if (feat === FEAT.BURNT || HELLISH.has(ground)) return [["tree_dead", 1, 0.9]];
  if (feat === FEAT.YOUNG) return [["tree_oak", 2, 0.62], ["bush", 1, 1.2]];
  if (cold) return [[ground === GROUND.SNOW ? "tree_pine_snow" : "tree_pine", 3, 1], ["tree_pine_snow", 1, 0.95]];
  return hills ? [["tree_pine", 1, 1], ["tree_oak", 1, 1]] : [["tree_oak", 3, 1], ["tree_pine", 1, 1]];
}

/** Low ground cover by terrain, as [kind, expected count, scale]. A freestanding object
 *  should tell the player something about its plot. Faction and faith colour the landscape
 *  in the mood pass and never plant lookalikes for resources, improvements or encounters. */
function groundCover(ground) {
  if (HELLISH.has(ground) || ground === GROUND.SNOW || ground === GROUND.DESERT) return [];
  if (ground === GROUND.TUNDRA) return [["grass", 1.5, TUFT]];
  if (ground === GROUND.MARSH) return [["reeds", 3.5, FINE], ["grass", 1.0, TUFT]];
  if (ground === GROUND.GRASS) return [["grass", 3.0, TUFT]];
  return [["grass_3", 2.1, TUFT * 0.84], ["grass", 1.1, TUFT * 0.88]];
}

/** How far a town reaches round its plot centre (plot-local, z toward the camera): an ellipse
 *  about (0, cz), rx across and rz deep, from the modelled town's reach (CATALOG.cityReach: within
 *  its plot). The land's cards keep off it. */
function townShape(city) {
  const reach = CATALOG.cityReach?.({ size: city.size ?? 1, walls: !!city.walls, capital: !!city.capital }) ?? 0.45;
  return { cz: 0, rx: reach, rz: reach };
}

/** What may stand on a town's clearing (config.js townClearing): low things and the fields. */
const LOW = new Set(["flowers", "grass", "grass_3", "fence", "hay"]);

/** Props too low to cast a shadow worth the shadow map's while. */
const FLAT = new Set(["flowers", "grass", "grass_3"]);

/** Agricultural improvements carry fences and haystacks. */
const FARMED = /FARM|PASTURE|COTTAGE|HAMLET|VILLAGE|PLANTATION|WINERY/;

/** Trees on wooded plots and low cover on open ground. Keep the roads, rivers, towns,
 *  standing improvements (`sites`) and the spot where a stack stands clear. */
function dressProps(world, map, atlas, env, list, sites) {
  const w = world.w;
  const H = (mx, my) => world.heightAt(mx, my);
  /** A town's shape (townShape), by its plot: worked out once a dressing. */
  const shapeAt = new Map();
  for (const c of S.cities.values()) shapeAt.set(c.y * w + c.x, townShape(c));
  // A town on a clearing keeps tall vegetation farther from its buildings.
  const clearing = env.town?.clearing ?? 0;
  const margin = (kindKey) => (clearing > 0 && !LOW.has(kindKey) ? 0.6 * clearing : 0);
  const cityNear = (x, y, lx, lz, m = 0) => {
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        const j = world.index(x + dx, y + dy);
        if (j < 0 || map.city[j] < 0) continue;
        const ex = lx - dx, ez = lz + dy;
        const shape = shapeAt.get(j);
        if (!shape) continue;
        // The town's reach and a little round it.
        const { cz, rx, rz } = shape;
        const ax = rx + 0.06 + m, az = rz + 0.08 + m;
        if ((ex * ex) / (ax * ax) + ((ez - cz) * (ez - cz)) / (az * az) < 1) return true;
        // And a lane before its middle: the way to its gate, where the HUD's plate stands.
        if (Math.abs(ex) < 0.24 && ez > cz && ez < cz + rz + 0.45) return true;
      }
    }
    return false;
  };
  for (let i = 0; i < w * world.h; i++) {
    const kind = world.kind[i];
    if (kind === KIND.VOID || kind === KIND.OCEAN || kind === KIND.COAST || kind === KIND.ICE || map.city[i] >= 0) continue;
    const x = i % w, y = (i - x) / w;
    const feat = world.feat[i];
    const id = world.id(i), r = rng(id * 7919 + 101);
    const site = sites.get(i);
    // (A site with no improvement: the shrine of a deposit whose mana counts.)
    const held = env.unitAt.has(i) || map.improvement[i] >= 0 || !!site;
    const tribal = tname("ImprovementType", map.improvement[i]) === "IMPROVEMENT_GOODY_HUT";
    const villageFoot = tribal && kind === KIND.HILLS ? hilltopFoot(world, x, y, 0.18) : [0, 0];
    const road = map.route[i] >= 0;
    // Something stands on the plot behind (north): this plot's trees stand between it and the
    // camera, so its back row goes and its middle row keeps low.
    const n = world.index(x, y + 1);
    const northHeld = n >= 0 && (env.unitAt.has(n) || map.city[n] >= 0);
    // The sites' cards on the plots round this one, their feet in this plot's frame: what stands
    // here before one of them keeps low enough to leave its foot in view (SITE_VIEW).
    const sitesNear = [];
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        const near = dx || dy ? sites.get(world.index(x + dx, y + dy)) : null;
        if (near && !near.tribal) sitesNear.push([dx + near.lx, near.lz - dy, near.w]);
      }
    }
    const ok = (lx, lz, m = 0) => {
      const mx = x + 0.5 + lx, my = y + 0.5 - lz;
      if (world.riverCells.size && world.riverDist(mx, my) < RIVER_HALF + 0.1) return false;
      if (road && (Math.abs(lx) < 0.12 || Math.abs(lz) < 0.12)) return false;
      // A site's card: nothing of the plot before it (it would hide it) or on its base, which
      // reaches back from its foot; the wood behind it stays.
      if (site && !tribal) {
        if (Math.abs(lx - site.lx) < site.w / 2 + 0.05 && lz > site.lz - Math.max(0.2, site.w * 0.3)) return false;
      } else if (held && Math.hypot(lx - (tribal ? villageFoot[0] : 0), lz - (tribal ? villageFoot[1] : 0.08)) < (tribal ? 0.46 : 0.3)) return false;
      return !cityNear(x, y, lx, lz, m);
    };
    const unknown = (a, b) => !world.kind[world.index(x + a, y + b)];
    // What grows stands where it does on the game's plot, whichever side the plot is seen from
    // (`grow`: its offset the game's); what is set out for the camera is put as it is seen (`put`).
    const grow = (kindKey, lx, lz, scale) => put(kindKey, ...world.spinLocal(lx, lz), scale);
    const put = (kindKey, lx, lz, scale) => {
      // Leave a fringe for drifting fog. Cluster grass toward the middle
      // rather than losing a plot's ground cover at the edge of the map.
      const dx = Math.abs(lx) > 0.24 ? Math.sign(lx) : 0;
      const dy = Math.abs(lz) > 0.24 ? -Math.sign(lz) : 0;
      if ((dx && unknown(dx, 0)) || (dy && unknown(0, dy)) || (dx && dy && unknown(dx, dy))) {
        if (!kindKey.startsWith("grass")) return;
        lx *= 0.49;
        lz *= 0.49;
      }
      const vs = variants(kindKey);
      if (!vs.length || !ok(lx, lz, margin(kindKey))) return;
      const mx = x + 0.5 + lx, my = y + 0.5 - lz;
      const key = vs[Math.floor(world.rollAt(mx, my, 1) * vs.length)];
      const art = atlas.info(key);
      for (const [sx, sz, sw] of sitesNear) {
        if (lz > sz && Math.abs(lx - sx) < sw / 2 + 0.05 && art.h * PX.prop * scale > (lz - sz) * SITE_VIEW.sin + SITE_VIEW.slack) return;
      }
      // Keep the light on the left of painted ledges and tree crowns.
      const flip = world.rollAt(mx, my, 2) < 0.5 && kindKey !== "bluff" && !kindKey.startsWith("tree_");
      const base = H(mx, my);
      // Clear the dry bank, the beach below it and the edge of the known map.
      if (world.cliff > 0 && (world.shore <= 0.004 || base <= 0.14)) return;
      const tile = world.index(Math.floor(mx), Math.floor(my));
      if (tile < 0 || world.kind[tile] === KIND.VOID) return;
      // The smooth height field can stand slightly above the triangles
      // spanning a crest. Sink a tree's painted roots into that ground.
      const foot = kindKey.startsWith("tree_") ? 0.037 : kindKey === "bluff" ? 0.024 : 0.01;
      list.push(card(key, art, PX.prop * scale, mx, base - foot, -my, { landscape: true, shadow: !FLAT.has(kindKey), flip, id: 0.0002, vis: [x + 0.5, y + 0.5] }));
    };
    if (WOODED.has(feat)) {
      const wood = woodOf(feat, world.ground[i], kind === KIND.HILLS);
      const total = wood.reduce((s, [, wt]) => s + wt, 0);
      // The giants of an ancient wood stand one or two to a plot, in its middle.
      if (feat === FEAT.ANCIENT && variants("tree_ancient").length) {
        grow("tree_ancient", r.range(-0.12, 0.12), r.range(-0.18, 0.0), r.range(0.95, 1.15));
      }
      // Let one mature tree rise over a grove. Leave the sightline to a
      // party or town clear and keep the special crowns of ancient woods.
      const tall = !held && !northHeld && (feat === FEAT.FOREST || feat === FEAT.JUNGLE);
      const leaderX = hashf(id, 61) < 0.5 ? 1 : 2;
      const full = feat === FEAT.FOREST || feat === FEAT.JUNGLE || feat === FEAT.ANCIENT;
      // A crowd of trees: four rows of four, every other row shifted half a step (no columns of
      // trees show), jittered, reaching a little over the plot's edge. A field of the map (not of
      // the plot) thins them into clumps and glades that run across plots, so a wood is not a
      // filled square.
      for (let gy = 0; gy < 4; gy++) {
        for (let gx = 0; gx < 4; gx++) {
          let pick = r() * total, k = wood[0];
          for (const it of wood) if ((pick -= it[1]) <= 0) { k = it; break; }
          if (k[0] === "tree_ancient") k = ["tree_oak", 1, 1];
          const s = TREE * k[2] * r.range(0.76, 1.24);
          const [lx, lz] = world.spinLocal((gx - 1.5 + (gy % 2 ? 0.25 : -0.25)) * 0.27 + r.range(-0.07, 0.07), (gy - 1.5) * 0.26 + r.range(-0.07, 0.07));
          // (Its row from the back, as the plot is seen.)
          const row = world.dir ? world.spinLocal(gx - 1.5, gy - 1.5)[1] + 1.5 : gy;
          if (northHeld && row === 0) continue;
          // Leave a glade in front of a squad. Keep the back and side crowns as a backdrop.
          if (env.unitAt.has(i) && lz > -0.22 && Math.abs(lx) < 0.445) continue;
          const [wx, wy] = world.gamePoint(x + 0.5 + lx, y + 0.5 - lz);
          const grove = noise2(wx * 2.3 + 17.0, wy * 2.3 + 5.0);
          if (grove < -0.18) continue;
          const crown = tall && gx === leaderX && gy === 1;
          // Raise the rear canopy, lower the front row at a sunny edge. Woods in
          // front of a town, site or party still leave a window onto its feet.
          const canopy = full && !held && !northHeld ? [1.45, 1.25, 1.04, 0.83][row] : 1;
          put(k[0], lx, lz, crown ? s * 1.98 : northHeld && row === 1 ? s * 0.58 : s * canopy);
        }
      }
      if (r() < 0.7) grow("bush", r.range(-0.42, 0.42), r.range(-0.42, 0.42), r.range(0.7, 1.0));
      // Small plants on the lit fringes give way to trunks inside the wood.
      for (let k = 0; k < 2; k++) put("grass", r.range(-0.46, 0.46), r.range(0.3, 0.48), FINE * r.range(0.85, 1.1));
      const ground = world.ground[i];
      if (full && (ground === GROUND.GRASS || ground === GROUND.PLAINS || ground === GROUND.MARSH)) {
        for (const [dx, dy] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) {
          const [vx, vy] = world.spin(dx, dy);
          if (WOODED.has(world.feat[world.index(x + vx, y + vy)])) continue;
          const along = r.range(-0.32, 0.32);
          const lx = 0.43 * dx + along * dy, lz = -0.44 * dy + along * dx;
          grow("bracken", lx, lz, r.range(0.50, 0.84));
          if (r() < 0.55) grow("flowers", lx + 0.11 * dy, lz + 0.11 * dx, r.range(0.43, 0.67));
        }
      }
    } else if (kind === KIND.LAND || kind === KIND.HILLS || kind === KIND.PEAK) {
      // Clumps: most things gather round one or two spots of the plot, the rest lie anywhere.
      const clumps = [[r.range(-0.3, 0.3), r.range(-0.3, 0.3)], [r.range(-0.3, 0.3), r.range(-0.3, 0.3)]];
      const at = () => {
        if (r() < 0.3) return [r.range(-0.44, 0.44), r.range(-0.44, 0.44)];
        const c = clumps[r() < 0.6 ? 0 : 1];
        return [c[0] + r.range(-0.16, 0.16), c[1] + r.range(-0.14, 0.14)];
      };
      for (const [k, n, s] of groundCover(world.ground[i])) {
        let count = Math.floor(n) + (r() < n - Math.floor(n) ? 1 : 0);
        while (count-- > 0) grow(k, ...at(), s * r.range(0.8, 1.15));
      }
      if (feat === FEAT.FLOOD && !held && !road && map.bonus[i] < 0) {
        // Match the fine silt in the ground painting with small groups of
        // rushes. These stand on the dry side of the wandering channel.
        for (const [lx, lz] of clumps) {
          grow("sedge", lx, lz, r.range(0.52, 0.77));
          grow("reeds", lx + 0.12, lz + 0.08, FINE * 0.76);
        }
      } else if (!held && !road && map.bonus[i] < 0 && world.ground[i] === GROUND.PLAINS && kind === KIND.LAND && r() < 0.54) {
        grow("sedge", ...at(), r.range(0.46, 0.7));
      }
      // Only worked land carries agricultural props; nearby bare terrain stays open.
      const imp = map.improvement[i] >= 0 ? tname("ImprovementType", map.improvement[i]) : "";
      if (FARMED.test(imp)) {
        if (r() < 0.75) put("fence", r.range(-0.2, 0.2), r() < 0.5 ? 0.42 : -0.4, FINE);
        if (r() < 0.55) put("hay", r.range(-0.35, 0.35), r.range(-0.1, 0.38), FINE * r.range(0.85, 1.05));
      }
    }
    // Frame open turf with a flowering bank or a few ferns. Keep the
    // centre free of tall plants on the approaches to a town or resource.
    if (!held && !road && !northHeld && map.bonus[i] < 0 && !WOODED.has(feat) &&
        (world.ground[i] === GROUND.GRASS || world.ground[i] === GROUND.PLAINS) && r() < 0.66) {
      const side = r.sign();
      const lx = r.range(0.18, 0.38) * side;
      const lz = r.range(-0.32, 0.34);
      grow("bracken", lx, lz, r.range(0.49, 0.78));
      if (r() < 0.62) grow("flowers", lx - 0.16 * side, lz + 0.055, r.range(0.61, 0.86));
    }
    // Tuck outcrops against an exposed step. Use the actual height difference so a
    // wooded plateau acquires ledges on its outside slope, never across its top.
    const mild = world.ground[i] === GROUND.GRASS || world.ground[i] === GROUND.PLAINS;
    if (kind === KIND.HILLS && mild && !held && !road && map.bonus[i] < 0 && !northHeld) {
      const side = r.sign();
      for (let k = 0; k < 2; k++) {
        if (k && r() < 0.55) break;
        const lx = (k ? -side : side) * r.range(0.13, 0.33);
        const mx = x + 0.5 + lx;
        for (let lz = 0.46; lz > 0.1; lz -= 0.07) {
          const my = y + 0.5 - lz;
          const base = H(mx, my);
          if (base > 0.18 && H(mx, my + 0.16) > base + 0.115) {
            put("bluff", lx, lz, k ? 0.55 : r.range(0.76, 1.09));
            break;
          }
        }
      }
    }
  }
}

/** The look target's land ends at its water in dark, wet stones: a loose row of them in the
 *  shallows at the foot of the land's face, along the sea's and the lakes' shores, and rows along
 *  the river banks, with reeds here and there. One stone a cell of about a fifth of a plot at most (a global
 *  grid, so two plots never stack theirs); a pure function of the state. */
function dressShores(world, map, atlas, env, list) {
  const w = world.w;
  const taken = new Set();
  const columns = Math.round(world.game.w / 0.17);
  const cellOf = (mx, my) => {
    const [gx, gy] = world.gamePoint(mx, my);
    const col = Math.floor(gx * columns / world.game.w);
    return `${world.noiseW ? ((col % columns) + columns) % columns : col},${Math.floor(gy / 0.17)}`;
  };
  const place = (kindKey, mx, my, y, scale) => {
    const vs = variants(kindKey);
    const c = cellOf(mx, my);
    if (!vs.length || taken.has(c)) return;
    taken.add(c);
    const key = vs[Math.floor(world.rollAt(mx, my, 1) * vs.length)];
    const art = atlas.info(key);
    list.push(card(key, art, PX.prop * scale, mx, y, -my, { landscape: true, flip: kindKey !== "shore_reef" && world.rollAt(mx, my, 2) < 0.5, id: 0.0002, vis: [Math.floor(mx) + 0.5, Math.floor(my) + 0.5] }));
  };
  const dry = (k) => k === KIND.LAND || k === KIND.HILLS || k === KIND.PEAK;
  for (const i of world.ordered()) {
    const kind = world.kind[i];
    const x = i % w, y = (i - x) / w;
    // A reef belongs to one shallow tile, with a clear passage through its centre.
    // Bias the reef toward dry land and leave shipping, deposits and river mouths free.
    if (kind === KIND.COAST && hashf(world.id(i), 1701) < 0.52 && !world.lake[i] && !env.unitAt.has(i) && map.bonus[i] < 0 && map.improvement[i] < 0) {
      const roll = rng(world.id(i) * 1933 + 313);
      const first = roll.int(0, 3);
      for (let k = 0; k < 4; k++) {
        const [dx, dy] = world.spin(...[[1, 0], [0, -1], [-1, 0], [0, 1]][(first + k) % 4]);
        const j = world.index(x + dx, y + dy);
        if (j < 0 || !dry(world.kind[j]) || map.city[j] >= 0 || HELLISH.has(world.ground[j])) continue;
        const along = roll.range(-0.29, 0.29);
        const mx = x + 0.5 + 0.28 * dx + along * dy;
        const my = y + 0.5 + 0.28 * dy + along * dx;
        if (world.shoreAt(mx, my) >= -0.012 || (world.riverCells.size && world.riverDist(mx, my) < RIVER_BANK)) continue;
        place("shore_reef", mx, my, SEA + 0.004, roll.range(0.55, 1.0));
        break;
      }
    }
    if (!dry(kind) || map.city[i] >= 0) continue;
    const r = rng(world.id(i) * 104729 + 7);
    let coast = false;
    for (let dy = -1; dy <= 1 && !coast; dy++) for (let dx = -1; dx <= 1; dx++) if ((dx || dy) && world.index(x + dx, y + dy) >= 0 && world.isWater(world.index(x + dx, y + dy))) coast = true;
    const river = world.riverCells.size > 0 && world.riverDist(x + 0.5, y + 0.5) < 1.2;
    if (!coast && !river) continue;
    const road = map.route[i] >= 0;
    // Over the plot and a quarter plot past its edges (the warped coast wanders off the grid).
    for (let gy = 0; gy < 14; gy++) {
      for (let gx = 0; gx < 14; gx++) {
        const [ox, oy] = world.spin((gx + r.range(0.2, 0.8)) * 0.107 - 0.75, (gy + r.range(0.2, 0.8)) * 0.107 - 0.75);
        const mx = x + 0.5 + ox, my = y + 0.5 + oy;
        const own = world.index(Math.floor(mx), Math.floor(my));
        // A point past the edge belongs to this plot only if it lies over water (or the next plot
        // is not land, whose own pass draws it).
        if (own !== i && (own < 0 || world.kind[own] === KIND.VOID || dry(world.kind[own]))) continue;
        if (road && Math.abs(mx - x - 0.5) < 0.12) continue;
        if (coast) {
          // The land ends in a face (world.js `cliff`): its fallen stones stand in the shallows at
          // its foot, a little way out (the shore field just under the sea's level) -- a loose
          // row, a boulder now and then, not a rim.
          const s = world.shoreAt(mx, my);
          if (s < 0 && s > -0.12) {
            // (How far out: the field's value over its slope.)
            const e = 0.03;
            const [ax, ay] = world.spin(e, 0), [bx, by] = world.spin(0, e);
            const off = -s / (Math.hypot(world.shoreAt(mx + ax, my + ay) - s, world.shoreAt(mx + bx, my + by) - s) / e || 1);
            // Keep gaps between groups of rocks so that the sand shows.
            const [wx, wy] = world.gamePoint(mx, my);
            const cluster = noise2(wx * 3.4 + 5.0, wy * 3.4 + 1.5);
            // (None under a river's mouth, where its water falls.)
            if (off > 0.03 && off < 0.155 && !(river && world.riverDist(mx, my) < RIVER_HALF) && r() < (cluster > 0 ? 0.41 : 0.12)) {
              // (Their feet just over the water's level: a card cut by the water's plane would
              // wear its foam in a straight bar.)
              place("shore", mx, my, SEA + 0.003, FINE * r.range(0.65, 1.08));
              continue;
            }
          }
        }
        if (river) {
          const d = world.riverDist(mx, my);
          if (d > RIVER_HALF + 0.01 && d < RIVER_HALF + 0.055 && r() < 0.55) {
            const k = r() < 0.15 ? "reeds" : r() < 0.7 ? "shore" : "pebbles";
            const bank = world.heightAt(mx, my);
            if (bank <= SEA || world.shore <= 0) continue;
            place(k, mx, my, bank - 0.004, FINE * (k === "shore" ? r.range(0.55, 0.8) : r.range(0.8, 1)));
          }
        }
      }
    }
  }
}

/** Keep a little sky/ground around a resource's silhouette. A tree's crown can hide a resource
 *  on the next plot, so test the cards' opaque bounds across plots, at the gameplay camera's
 *  full 30–50 degree range (hd2d/index.js pitchAt: 50° far out, 32° closest). Removing props after dressing keeps every other prop's RNG unchanged.
 *  Buckets make this local work even on a fully revealed Huge map. */
function resourceClearings(world, atlas, props, resources) {
  if (!resources.size) return props;
  const bounds = (it) => {
    const art = atlas.info(it.key);
    const [x0, y0, x1, y1] = art.box ?? [0, 0, art.w, art.h];
    const left = (x0 / art.w - it.anchor) * it.w;
    const right = (x1 / art.w - it.anchor) * it.w;
    return { left: it.flip ? -right : left, right: it.flip ? -left : right,
      bottom: (1 - y1 / art.h) * it.h, top: (1 - y0 / art.h) * it.h };
  };
  const nearby = new Map();
  const targets = new Map([...resources].map(([i, it]) => [i, { ...it, ...bounds(it) }]));
  return props.filter((it) => {
    const x = Math.floor(it.x), y = Math.floor(-it.z), index = world.index(x, y);
    const cell = index < 0 ? `${x},${y}` : index;
    let around = nearby.get(cell);
    if (!around) {
      around = [];
      for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++) {
        const target = targets.get(world.index(x + dx, y + dy));
        if (target) around.push(target);
      }
      nearby.set(cell, around);
    }
    if (!around.length) return true;
    const b = bounds(it), pad = 0.08;
    return !around.some((r) => {
      let dx = it.x - r.x;
      if (world.wrapX) dx -= Math.round(dx / world.w) * world.w;
      if (dx + b.right < r.left - pad || dx + b.left > r.right + pad) return false;
      let dy = r.z - it.z;
      if (world.wrapY) dy -= Math.round(dy / world.h) * world.h;
      const dh = it.y - r.y;
      // Conservative bounds over the camera's pitch, including intermediate angles. The cards
      // face the camera; only their bases move in screen height as the pitch changes.
      // (sin and cos of 30° and 50°.)
      const lo = Math.min(dy * 0.5, dy * 0.766) + Math.min(dh * 0.6428, dh * 0.8661);
      const hi = Math.max(dy * 0.5, dy * 0.766) + Math.max(dh * 0.6428, dh * 0.8661);
      return hi + b.top > r.bottom - pad && lo + b.bottom < r.top + pad;
    });
  });
}

const BARNS = ["yard_barn", "yard_barn_red", "yard_granary", "yard_granary_round"];

/** A plot can have both painted and modelled parts. Stand the small buildings in
 *  the same river-adjusted yards as the models, leaving crops and animals alone. */
function dressYard(world, map, atlas, i, imp, bonus, unit, list, claims) {
  const x = i % world.w, y = (i - x) / world.w;
  function put(model, key, lx, lz) {
    if (!atlas.has(key)) return;
    const mx = x + 0.5 + lx, my = y + 0.5 - lz;
    list.push(card(key, atlas.info(key), PX.building, mx, world.heightAt(mx, my), -my,
      { id: idOf(`i${i}`), vis: [x + 0.5, y + 0.5] }));
    if (!claims.parts.has(i)) claims.parts.set(i, new Set());
    claims.parts.get(i).add(model);
  }
  if (imp === "IMPROVEMENT_SMOKE") {
    // The foot sits just in front of the smoke emitter. The curl remains if effects are off.
    put("imp.ash", "yard_ash", unit ? 0.19 : 0, unit ? -0.05 : 0.08);
    return;
  }
  const id = world.id(i);
  const lay = fieldLayout(id, imp, bonus, riversAround(world, map, x, y));
  const p = lay?.paddock, yard = lay?.yard;
  if (p?.turf) put("imp.shelter", "yard_shelter", p.x + (p.variant ? 0.08 : -0.08) * p.sx, p.z - 0.15 * p.sz);
  if (!yard) return;
  const z = yard.z + 0.07;
  if (imp === "IMPROVEMENT_FARM") {
    put("imp.barn", BARNS[hash32(id ^ 537) % BARNS.length], yard.x, z);
    put("imp.haystacks", "yard_hay", yard.x - yard.side * 0.2, z + 0.03);
  } else if (imp === "IMPROVEMENT_PLANTATION") put("imp.shed", "yard_shed", yard.x, z);
  else if (imp === "IMPROVEMENT_WINERY") put("imp.press", "yard_press", yard.x, z);
}

/** The static cards (cities, standing improvements, resources and their banners, the land's prop
 *  cards) and the light beams over mana nodes and towers; `claims` names what the 3D dressing no
 *  longer models (with prop cards: its trees, plants and rocks). */
export function dressSpriteStatic(world, map, atlas, env = null) {
  const list = [];
  const beams = [];
  const claims = { improvement: new Set(), parts: new Map(), bonus: new Set(), city: new Set() };
  const sites = new Map();
  for (let i = 0; i < map.improvement.length; i++) {
    const site = (map.improvement[i] >= 0 || map.mana_on?.[i] === 1) && world.kind[i] !== KIND.VOID ? standingSite(world, map, atlas, i) : null;
    if (site) sites.set(i, site);
  }
  if (env && Object.keys(CARDS).length) {
    dressProps(world, map, atlas, env, list, sites);
    dressShores(world, map, atlas, env, list);
    claims.trees = claims.flora = claims.rocks = claims.banks = true;
  }
  const propCount = list.length;
  const resources = new Map();
  const w = world.w;
  const H = (mx, my) => world.heightAt(mx, my);
  const cityAt = new Map();
  for (const c of S.cities.values()) cityAt.set(c.y * w + c.x, c);
  for (let i = 0; i < w * world.h; i++) {
    if (world.kind[i] === KIND.VOID) continue;
    const x = i % w, y = (i - x) / w;
    const at = (lx, lz) => [x + 0.5 + lx, y + 0.5 - lz];
    const city = cityAt.get(i);
    if (city) {
      // Claim only the buildings. The 3D dressing keeps the plate and light pool, and the
      // banner and garrison stand before the painting. Use the plot centre for visibility.
      const cc = cityCard(atlas, city);
      if (cc) {
        const [dx, dz, width, base] = cityFoot(world, x, y, cc.width);
        const [cx, cy] = at(dx, dz);
        list.push(card(cc.key, cc.art, width / cc.art.w, cx, base, -cy, {
          city: true, bias: BIAS.building, id: TOWN_ID + idOf(`city${city.id}`), vis: [x + 0.5, y + 0.5],
        }));
        claims.city.add(i);
      }
      const css = teamCss(city.owner);
      const bk = bannerKey(atlas, css, civShortName(city.owner));
      const [bx, by] = at(...onLand(world, x, y, ...BANNER_SPOT));
      list.push(card(bk, atlas.info(bk), PX.banner, bx, H(bx, by), -by, { anchor: 5.5 / 40, banner: true, team: hexRgb(cssHex(css)), bias: BIAS.unit, id: idOf(`cb${city.id}`), phase: hashf(city.id, 5) }));
    }
    // A deposit whose mana counts for its owner (the `mana_on` layer) stands as its sphere's shrine.
    const imp = drawnImprovement(map.improvement[i] >= 0 ? tname("ImprovementType", map.improvement[i]) : null, map.bonus[i] >= 0 ? tname("BonusType", map.bonus[i]) : null, map.mana_on?.[i] === 1);
    // The standing improvement's card, when one stands here (`site`: its foot, its width).
    const site = sites.get(i) ?? null;
    if (site) {
      const { key, art, px, lx, lz, base, tribal, water, hill } = site;
      const [mx, my] = at(lx, lz);
      const mana = manaColour(imp);
      const landmark = site.wonder || tribal || T.isLair(imp);
      const huts = tribal ? TRIBAL_HUTS : [[0, 0, 1]];
      for (const [ox, oz, scale] of huts) {
        const hx = mx + ox, hy = my - oz;
        // (The foot's dither is for an isometric sprite's painted ground; a site's own art is an
        // object down to its foot.)
        const c = card(key, art, px * scale, hx, tribal ? H(hx, hy) : base, -hy, { landmark, id: idOf(`i${i}`), glow: mana ? 0.4 : 0, fade: !water && !site.own, vis: [x + 0.5, y + 0.5] });
        // A hill work drawn from an isometric sprite lays its painted ground on the hill (not the
        // HD-2D sites' own art, which has none).
        if (hill && !tribal && !key.startsWith("bld_site_") && art.box) c.drape = drapeGrid(world, c, art);
        list.push(c);
      }
      claims.improvement.add(i);
      const tower = /TOWER/.test(imp) && !/WATCH|WARNING/.test(imp);
      if (mana || tower) {
        const col = hexRgb(mana ?? "#ffe6a8");
        const [cx, cy] = at(0, 0.02);
        beams.push({ key: null, x: cx, y: H(cx, cy), z: -cy, w: mana ? 0.22 : 0.4, h: mana ? 0.6 : 1.5, anchor: 0.5, team: col, glow: mana ? 0.12 : 0.3, id: 0, phase: hashf(i, 9) });
      }
    }
    const bonus = map.bonus[i] >= 0 ? tname("BonusType", map.bonus[i]) : null;
    if (imp && !site && !city) dressYard(world, map, atlas, i, imp, bonus, env?.unitAt?.has(i), list, claims);
    // A connected shrine or mana-producing landmark represents the deposit itself.
    const connectedMana = improvementContainsMana(imp, bonus);
    if (connectedMana) claims.bonus.add(i);
    if (bonus && !city && !connectedMana) {
      const key = first(atlas, [RESOURCES[bonus], ISO_TABLES.resourceSprite(bonus)]);
      if (key) {
        const art = atlas.info(key);
        const water = world.isWater(i);
        // Before what stands on the plot (the mine's card would hide its ore), else at the front-left.
        // (At a wide card's front-left: a world improvement's reaches further from its middle.)
        const built = site !== null;
        const bonusSpot = built ? [Math.max(-0.4, site.lx + Math.min(BUILT_BONUS_SPOT[0], 0.14 - site.w / 2)), site.lz - BUILT_BONUS_SPOT[1]] : BONUS_SPOT;
        const [mx, my] = at(...(water ? bonusSpot : onLand(world, x, y, ...bonusSpot)));
        const base = water ? SEA : H(mx, my);
        const glow = /MANA/.test(bonus) ? 0.3 : /GEMS|JEWELS|MITHRIL/.test(bonus) ? 1.2 : 0;
        const resource = card(key, art, PX.resource, mx, base, -my, { resource: true, id: idOf(`b${i}`), glow, bias: built ? BIAS.builtResource : BIAS.resource, vis: [x + 0.5, y + 0.5] });
        list.push(resource);
        resources.set(i, resource);
        claims.bonus.add(i);
        if (/MANA/.test(bonus)) beams.push({ key: null, x: mx, y: base, z: -my, w: 0.16, h: 0.3, anchor: 0.5, team: hexRgb(manaColour(bonus) ?? "#b48aff"), glow: 0.08, id: 0, phase: hashf(i, 11) });
      }
    }
  }
  const props = resourceClearings(world, atlas, list.slice(0, propCount), resources);
  return { list: props.concat(list.slice(propCount)), beams, claims, resources };
}

/** The unit stacks in sight as squads of figures under their banners, and the seas' buoys `buoys`
 *  (on the Sea layer: dressSeaBuoys; null without). Returns `{list, stacks}` in the shape of
 *  ../dress.js dressUnits (stacks: for the HUD's badges and the team rings; also `moves`, the
 *  ready dot's state, and `reach`, how far the figures stand to either side of the spot). */
export function dressSpriteUnits(world, map, atlas, buoys = null) {
  const list = [];
  const stacks = [];
  const w = world.w;
  const mine = S.view?.me?.player;
  const sel = S.sel?.units ?? [];
  const rating = (u) => S.data?.tables?.UnitType?.[u.type]?.rating ?? 0;
  const sctx = {
    me: mine,
    selected: sel,
    unitInfo: (t) => {
      const s = rating({ type: t });
      return { hero: false, combat: s > 0 ? "COMBAT" : "NONE", rating: s };
    },
    activity: (a) => tname("ActivityType", a),
    automated: (g) => {
      const grp = S.groups?.get?.(g);
      return !!grp && grp.automated !== null && grp.automated !== undefined;
    },
  };
  for (const units of S.unitsAt.values()) {
    const u0 = units[0];
    const i = u0.y * w + u0.x;
    const st = stackState(units, sctx);
    const top = st?.head ?? u0;
    // (A unit drawn as another type, the view's `art`: a caravan on water is a ship, docs/TRADE.md 2.)
    const domOf = (u) => {
      const info = S.data?.tables?.UnitType?.[u.art ?? u.type];
      return info ? tname("DomainType", info.domain) : null;
    };
    // One figure per unit of the head's squad and of the units in no squad beside it (stacks.js
    // stackFigures: land units that are not carried stand together), each its own sprite; one the
    // atlas has no sprite for is left out.
    const boating = !!top.boats;
    const beside = (u) => !!u.boats === boating && (u.transport === null || u.transport === undefined) && domOf(u) === "DOMAIN_LAND";
    const figs = [];
    for (const f of stackFigures(units, top, beside)) {
      // (A shared figure in its civilization's dye, civdye.js.)
      const civ = civShortName(f.owner);
      const type = f.art ?? f.type;
      const found = first(atlas, unitSpriteKeys(type, civ, f.look));
      if (found) figs.push({ u: f, key: found, dom: domOf(f), style: unitStyle(found, type, civ, f.look) });
    }
    if (!figs.length) continue;
    const onCity = map.city[i] >= 0;
    const ownCity = onCity && S.cities.get(map.city[i])?.owner === top.owner;
    // A lone fighter or a uniform squad can share the mark on the flag.
    // Keep individual shields if the town supplies the only flag, or if a
    // shared mark could misrepresent another unit on this tile.
    const firstStyle = figs[0].style;
    const badge = !ownCity && figs.length === units.length && firstStyle?.tier &&
      figs.every(({ u, style }) => u.owner === top.owner && style?.drawn &&
        style.tier === firstStyle.tier && style.metal === firstStyle.metal) ? firstStyle : null;
    for (const f of figs) {
      const style = badge ? withTier(f.style, 0) : f.style;
      if (style) f.key = atlas.dyed(f.key, style.dye, style);
      f.art = atlas.info(f.key);
    }
    const settler = !onCity && !world.isWater(i) && figs.find((f) => f.dom === "DOMAIN_LAND" && tname("UnitType", f.u.art ?? f.u.type) === "UNIT_SETTLER");
    const dom = domOf(top);
    const site = onCity ? null : siteArt(world, map, atlas, i);
    const home = onCity ? garrisonSpot(world, u0.x, u0.y) : world.feat[i] === FEAT.VOLCANO ? VOLCANO_SPOT : site ? builtSpot(site, !site.hill) : SPOT;
    const land = !world.isWater(i) && world.kind[i] !== KIND.ICE && dom !== "DOMAIN_SEA" && dom !== "DOMAIN_AIR";
    const size = onCity ? SQUAD.city : 1;
    // A wide group needs room for each silhouette and dry ground under every foot.
    // Its fitted offsets and scales already include the city's size factor.
    const formation = land && !boating && !settler && figs.length >= (onCity ? 2 : 4) && figs.every((f) => f.dom === "DOMAIN_LAND")
      ? landFormation(world, figs, home, onCity, size * (figs.length <= SQUAD.cells ? SQUAD.small.scale : SQUAD.big.scale), PX.unit)
      : null;
    const spots = formation?.spots ?? (boating ? boatSpots(figs) : caravanSpots(figs, settler));
    const k = formation ? 1 : size;
    const reach = Math.max(settler ? 0.27 : 0, ...spots.map((p) => p.hull ? Math.abs(p.ox + p.hull.offset) + p.hull.width / 2 : Math.abs(p.ox) * k));
    let spot = formation?.spot ?? (land ? onLand(world, u0.x, u0.y, home[0], home[1], Math.max(0.13, reach)) : home);
    if (!formation && onCity && spot[0] < 0) for (const p of spots) p.ox = -p.ox;
    // Both wagon wheels need ground under them. At a river or cove tuck
    // the cart back onto the bank, leaving the escort in its own lanes.
    let cart = null;
    if (settler) {
      const p = spots[figs.indexOf(settler)];
      const want = Math.min(0.355, spot[0] + p.ox + 0.295);
      cart = onLand(world, u0.x, u0.y, want, spot[1] + p.oz - 0.115, WHEEL_REACH, true);
      if (figs.length <= 5) {
        // Shift the line with the cart if possible. Tighten its spacing if
        // the opposite flank runs out of room on a narrow ridge or bank.
        const flank = spots.reduce((a, b) => a.ox < b.ox ? a : b);
        const left = spot[0] + flank.ox;
        const aim = Math.max(-0.47, left + cart[0] - want);
        const [edge] = onLand(world, u0.x, u0.y, aim, spot[1] + flank.oz, 0, true);
        const spacing = Math.min(1, (cart[0] - edge) / (want - left));
        spot = [edge - flank.ox * spacing, spot[1]];
        if (spacing < 1) for (const s of spots) s.ox *= spacing;
      }
    }
    const css = teamCss(top.owner);
    const team = hexRgb(cssHex(css));
    const front = [];
    const frontOz = Math.max(...spots.map((p) => p.oz));
    const tops = [];
    figs.forEach((f, n) => {
      const p = spots[n];
      const lx = spot[0] + p.ox * k, lz = spot[1] + p.oz * k;
      const mx = u0.x + 0.5 + lx, my = u0.y + 0.5 - lz;
      const ground = Math.max(SEA, standHeight(world, mx, my, 0.06));
      const y = f.u.boats ? SEA + 0.035 : f.dom === "DOMAIN_SEA" ? SEA - DRAFT : f.dom === "DOMAIN_AIR" ? ground + 0.12 : ground;
      const fcss = teamCss(f.u.owner);
      // (A caster's bound summon glows: it is the caster's, not a unit of its own.)
      const r = card(f.key, f.art, PX.unit * p.scale * k, mx, y, -my, { shadow: true, team: fcss === css ? team : hexRgb(cssHex(fcss)), bias: (onCity ? BIAS.garrison : BIAS.unit) + (p.row === 0 ? SQUAD.front : (frontOz - p.oz) * k * SQUAD.lift), id: idOf(`u${top.id}`), phase: hashf(f.u.id, 3), glow: f.u.summon ? SUMMON_GLOW : 0 });
      // (Keyed by the unit: each unit's figure walks when that unit moves, map3d.js startTweens.)
      r.uid = String(f.u.id);
      r.selected = sel.includes(f.u.id);
      if (formation && p.row > 0) r.rear = true;
      r.ground = !f.u.boats && f.dom !== "DOMAIN_SEA" && f.dom !== "DOMAIN_AIR";
      if (f.u.boats) {
        r.embarked = true;
        r.shadow = false;
        if (p.hull) r.hull = { ...p.hull, key: boatKey(atlas, fcss) };
      }
      list.push(r);
      if (f === settler) {
        const wagon = settlerWagon(civShortName(f.u.owner));
        if (atlas.has(wagon)) {
          // A separate tween key, the same pick as the unit. Keep the wheels on shore.
          const x = u0.x + 0.5 + cart[0], y = u0.y + 0.5 - cart[1];
          // The downhill wheel settles into the slope. Limit the dip so
          // the other wheel still reads clearly above the grass.
          const ground = world.heightAt(x, y);
          const low = Math.min(world.heightAt(x - WHEEL_REACH, y), world.heightAt(x + WHEEL_REACH, y));
          const axle = Math.max(SEA, ground - 0.065, Math.min(ground, low + 0.025));
          list.push(card(wagon, atlas.info(wagon), 0.00285, x, axle, -y,
            { shadow: true, bias: BIAS.unit * 0.55, id: r.id, uid: `${r.uid}:wagon`, ground: true }));
        }
      }
      if (p.row === 0) front.push(r);
      // Measure to the first row of ink. An idle frame adds padding above the same foot.
      const height = r.h * (1 - (f.art.box?.[1] ?? 0) / f.art.h);
      tops.push({ y: r.y, z: r.z, height });
    });
    // Centre the badge on the front rank. Project every passenger's height and depth
    // so it also clears the people in the boats behind the first one.
    const x = settler ? u0.x + 0.5 + spot[0] + 0.10 : front.reduce((s, r) => s + r.x, 0) / front.length;
    const anchor = { x, tops };
    if (onCity && formation) {
      // Keep the force tag outside the standard even when the ranks straddle the gate.
      anchor.side = formation.side;
      anchor.x = u0.x + 0.5 + 0.315 * anchor.side;
    }
    stacks.push({ units, top, x: u0.x, y: u0.y, k: i, anchor, onCity, picked: sel.includes(top.id), team: css, spot, mark: st?.state?.mark ?? null, hero: st?.state?.hero ?? false, moves: st?.state?.moves, reach, halfDepth: formation?.halfDepth });
    // The town already flies the owner's colours. Only visiting units need a second flag.
    if (ownCity) continue;
    // The banner behind the group's left, its cloth above the figures' heads.
    const bk = bannerKey(atlas, css, civShortName(top.owner), badge);
    let bx, by;
    if (boating) {
      const lead = spots[0];
      bx = u0.x + 0.5 + spot[0] + lead.ox + lead.hull.offset - lead.hull.width * 0.41;
      by = u0.y + 0.5 - (spot[1] + lead.oz - 0.045);
    } else if (settler) {
      // Fly the standard above the escort. The force tag sits over the cart.
      const [fx, fz] = onLand(world, u0.x, u0.y, spot[0] - 0.165, spot[1] - 0.245, 0, true);
      bx = u0.x + 0.5 + fx;
      by = u0.y + 0.5 - fz;
    } else if (figs.length === 1) {
      bx = u0.x + 0.5 + spot[0] - Math.min(0.3, figs[0].art.w * PX.unit * 0.42);
      by = u0.y + 0.5 - (spot[1] - 0.11);
    } else {
      const left = Math.min(...spots.map((p) => p.ox)), back = Math.min(...spots.map((p) => p.oz));
      const fx = spot[0] + (left - 0.16) * k, fz = spot[1] + (back - 0.03) * k;
      const [dx, dz] = formation ? onLand(world, u0.x, u0.y, Math.max(-0.46, fx), fz) : [fx, fz];
      bx = u0.x + 0.5 + dx;
      by = u0.y + 0.5 - dz;
    }
    const bg = Math.max(SEA, world.heightAt(bx, by));
    const b = card(bk, atlas.info(bk), PX.banner * size * (boating ? 0.78 : 1), bx, boating || dom === "DOMAIN_SEA" ? SEA : bg, -by, { anchor: 5.5 / 40, banner: true, team, bias: BIAS.unit, id: idOf(`ub${top.id}`), phase: hashf(top.id, 7) });
    b.uid = `${top.id}:b`;
    b.ground = !boating && dom !== "DOMAIN_SEA";
    anchor.banner = b;
    list.push(b);
  }
  if (buoys) list.push(...dressSeaBuoys(buoys, atlas));
  return { list, stacks };
}
