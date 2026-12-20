// A civilization's palette on the shared unit figures (docs/HD2D.md, "Civilization dyes"). About a
// third of the unit art is drawn once per civilization (its warriors, axemen, adepts, horsemen,
// settlers and workers: `unit_<civ>_<type>`); every other unit is one figure shared by all. The
// shared troops and civilians below are dyed in their owner's civilization's colours as they load:
// the cloth of the figure (its saturated pixels outside the skin, leather, wood and gold hues) takes
// the civilization's main colour where the figure's main cloth hue is, and its second colour where
// the figure wears another. Figures whose colours are their identity -- monsters, animals, named
// heroes, elementals, ships, siege engines, equipment, a faith's clergy and the races drawn as such
// (lizardmen, goblins, frostlings) -- are not dyed (docs/ART.md §7.4).

/** The civilization's dye, `[main, second]`, picked from its own figures' cloth (the short name of
 *  `civShortName`). */
export const CIV_DYES = {
  amurites: ["#2c3c9c", "#e8e8f0"],
  balseraphs: ["#7a2f9a", "#3f8a2a"],
  bannor: ["#b3262a", "#ece6d6"],
  calabim: ["#8a1820", "#2a262e"],
  clan_of_embers: ["#d0601c", "#5a3a24"],
  doviello: ["#c9c2b2", "#4a5c80"],
  elohim: ["#9cc0e6", "#f0ece0"],
  grigori: ["#217a80", "#8a5a2a"],
  hippus: ["#c4581c", "#e0c890"],
  illians: ["#d6e6f6", "#3a6aa8"],
  infernal: ["#b81c1c", "#2a2024"],
  khazad: ["#d49a2a", "#a8401c"],
  kuriotates: ["#2e8a3c", "#d4b048"],
  lanun: ["#232c6e", "#c0262a"],
  ljosalfar: ["#58a03a", "#e8e0c0"],
  luchuirp: ["#1e7a5c", "#c08a30"],
  malakim: ["#e6d6a8", "#1e8a8a"],
  mercurians: ["#2f62cc", "#f2eee2"],
  sheaim: ["#64289a", "#2a2230"],
  sidar: ["#8c8c94", "#4a4a52"],
  svartalfar: ["#46286a", "#1e1c26"],
  barbarian: ["#8a3a1e", "#5a4a3a"],
};

/** The shared figures that are dyed (sprite keys): the troops and civilians any civilization fields
 *  in its own colours. */
export const DYED = new Set(
  [
    "adept", "adventurer", "archer", "archmage", "arquebus", "artist", "assassin", "axeman",
    "battlemaster", "beastmaster", "berserker", "boarding_party", "champion", "chanter", "chariot",
    "colonist", "commander", "courtesan", "crossbowman", "demagog", "devout", "disciple", "druid",
    "engineer", "flagbearer", "great_person", "horse_archer", "horseman", "hunter", "illusionist",
    "javelin_thrower", "knight", "longbowman", "mage", "marksman", "mercenary", "mercenary_mounted",
    "merchant", "monk", "nightwatch", "paladin", "phalanx", "priest", "prophet", "ranger",
    "royal_guard", "scientist", "scout", "sentinel", "settler", "skirmisher", "swordsman", "warrior",
    "wizard", "worker",
  ].map((n) => `unit_${n}`),
);

/** The dye for sprite `key` of a unit of civilization `civ`, or null: a dyed figure (DYED) of a
 *  civilization with a dye. A civilization's own figure (`unit_<civ>_...`) is never in DYED. */
export function dyeFor(key, civ) {
  if (!civ || !DYED.has(key)) return null;
  return Object.hasOwn(CIV_DYES, civ) ? civ : null;
}

/** Hue 0-360, saturation and lightness 0-1. */
export function toHsl(r, g, b) {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (d === 0) return [0, 0, l];
  const s = d / (1 - Math.abs(2 * l - 1));
  let h;
  if (max === r) h = ((g - b) / d) % 6;
  else if (max === g) h = (b - r) / d + 2;
  else h = (r - g) / d + 4;
  h *= 60;
  return [h < 0 ? h + 360 : h, s, l];
}

export function fromHsl(h, s, l) {
  const k = (n) => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = (n) => l - a * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1));
  return [Math.round(f(0) * 255), Math.round(f(8) * 255), Math.round(f(4) * 255)];
}

function hexHsl(hex) {
  const n = parseInt(hex.slice(1), 16);
  return toHsl((n >> 16) & 255, (n >> 8) & 255, n & 255);
}

/** Cloth: a saturated, not near-black pixel outside the skin, leather, wood and gold hues (12-62). */
export function isCloth(h, s, l) {
  return s >= 0.3 && l >= 0.1 && l <= 0.93 && (h < 12 || h > 62);
}

/** Below this lightness a pixel off the main cloth's hue is shading (of hair, leather or wood). */
const SHADE = 0.3;

/** Second cloth: lit and clearly saturated (not the shading ramp of hair or leather). */
export function isSecond(h, s, l) {
  return l >= SHADE && s >= 0.45;
}

/** The angle between two hues (0-180). */
function hueGap(a, b) {
  const d = Math.abs(a - b) % 360;
  return d > 180 ? 360 - d : d;
}

/** RGBA pixels `p` (premultiplied or not: alpha is only tested for 0) dyed in civilization `civ`'s
 *  colours, in place. The figure's main cloth hue (the 30-degree bin with the most cloth) and the
 *  hues within 40 degrees of it take the main colour, the rest of the lit, saturated cloth (isSecond)
 *  the second; each keeps
 *  its shading, shifted so that its mean lightness is the colour's. */
export function civDye(p, civ, blueOnly = false) {
  const dye = CIV_DYES[civ];
  if (!dye) return;
  const hsl = [];
  const bins = new Array(12).fill(0);
  for (let i = 0; i < p.length; i += 4) {
    if (p[i + 3] === 0) continue;
    const c = toHsl(p[i], p[i + 1], p[i + 2]);
    if (!isCloth(...c)) continue;
    // The role sheets reserve saturated blue cloth. Leave skin, hair and race colours alone.
    if (blueOnly && (c[0] < 210 || c[0] > 242 || c[1] < 0.48)) continue;
    hsl.push(i, c);
    // (The main hue from lit cloth: the art's dark shading ramp under hair and leather is purple
    // and red.)
    if (c[2] >= SHADE) bins[Math.floor(c[0] / 30) % 12] += p[i + 3];
  }
  if (!hsl.length) return;
  if (!Math.max(...bins)) return;
  const top = bins.indexOf(Math.max(...bins)) * 30 + 15;
  const groups = [{ to: hexHsl(dye[0]), px: [], sum: 0 }, { to: hexHsl(dye[1]), px: [], sum: 0 }];
  for (let n = 0; n < hsl.length; n += 2) {
    const c = hsl[n + 1];
    const main = hueGap(c[0], top) <= 40;
    if (!main && !isSecond(...c)) continue;
    const g = groups[main ? 0 : 1];
    g.px.push(hsl[n], c);
    g.sum += c[2];
  }
  for (const g of groups) {
    if (!g.px.length) continue;
    const [th, ts, tl] = g.to;
    const shift = tl - g.sum / (g.px.length / 2);
    // (A grey or white dye keeps almost none of the figure's own saturation.)
    const keep = ts < 0.2 ? 0.1 : 0.35;
    for (let n = 0; n < g.px.length; n += 2) {
      const i = g.px[n];
      const [, s, l] = g.px[n + 1];
      const rgb = fromHsl(th, Math.min(1, s * keep + ts * (1 - keep)), Math.max(0.04, Math.min(0.96, l + shift)));
      p[i] = rgb[0];
      p[i + 1] = rgb[1];
      p[i + 2] = rgb[2];
    }
  }
}
