// The battle stage (the formation-battle prototype's battlefield): the two lines side by side on
// a painted field at 1x, the attacker's block of three ranks on the left facing right, the
// defender's on the right facing left, the lanes as rows, a no-man's-land between the fronts; the
// ground round the field dimmed, with its scenery (each side's wood round a forest or jungle, the
// city behind its defenders). The same stage serves the plan, the battle and the report. Drawing is
// a function of a scene description (figures, effects), so the screens own their state. Canvas and
// DOM; the geometry is the battle overlay's 1280 x 800 frame (battle.js centres it).
//
// Art: M7 sprites and idle strips for every fighter. Five full sets also have strike, flinch
// and death strips. Frames are 160 wide with the feet 2 px above bottom centre, including tall
// units (anim-sprint/ANIMATING_UNITS.md). Pixel art is drawn at 1x outside the watch screen's snap.
// Key poses (`app/pose/<unit>_<pose>.png`) are held frames, normally 160 x 128, wider
// for large units like Basium, feet at (width / 2, 126). Impact cards (`app/fx/<card>_<back|front>.png`)
// are what a ranged blow does where it lands (anim-sprint/ANIMATING_UNITS.md, "Impact cards and key
// poses"; made by anim-sprint/lib/impact_cards.py). A unit without a death strip falls in a white
// flash, breaks up into blocks blown away from the enemy and leaves its remains on the ground.

import { h } from "./dom.js";
import { SPRITES } from "./iso/sprites.js";
import { CIV_BODIES, UNIT_ALIASES, unitSpriteKeys, ISO_TABLES } from "./iso.js";
import { tyName, tyIdx, ROWS, groundTags, sideIdentity } from "./battle_log.js";
import { KEY_POSES } from "./key_poses.js";
import { drawShield } from "./bodyguard.js";
import { FX } from "./battle_spellfx.js";
import { unitStyle, paintUnit } from "./unit_art.js";
import { bannerIn, ownerColor, darken, rgbOf, BANNER_FOOT, sideBadge, sideLeader } from "./banner.js";
import { portraitKey } from "./portraits.js";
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
/** The impact cards the client ships (each a `back` layer, drawn behind the target, and a `front`). */
export const IMPACT_CARDS = ["rubble", "hawk", "arrows", "javelin", "cannonshot", "sling", "musket", "ram"];
/** Small missiles carried over the target in a single foreground layer. */
export const MISSILES = ["bolt", "barb", "hook", "harpoon", "quarrel", "spines", "fire_arrow", "dawn_arrow", "knives", "icespear", "spores", "web", "fireball", "sunlance", "vial", "phantom"];
/** The spell looks (battle_spellfx.js `FX`) with an impact card of their own in app/fx
 *  (`spell_<fx>_back|front.png`, anim-sprint/lib/gemini_cards.py), and those with a projectile
 *  (`spell_<fx>_proj.png`, anim-sprint/lib/spell_fx.py). The others are drawn. */
export const SPELL_CARDS = ["fire", "frost", "lightning", "death", "holy", "nature", "water", "arcane", "starfall"];
export const SPELL_PROJS = [];
/** A ram drives its head into the target from its cell, even on a Strike. */
const UNIT_CARDS = { UNIT_BATTERING_RAM: "ram" };
/** Chaos can grant a natural shot independently of the unit's usual attacks. */
export const MUTATION_SHOT = "spines";
/** The cards units' shots and bombards land as, by unit type (anim-sprint/lib/gemini_cards.py): the bows'
 *  and crossbows' arrows, the javelin thrower's javelins, the
 *  slingers' stones, the arquebus's ball, the cannons' shot. Their other actions (a
 *  horse archer's charge) are staged as usual; a bombard without one lands as the rubble. */
const RANGED_CARDS = {
  ...Object.fromEntries(
    ["ARCHER", "ARCHER_SCORPION_CLAN", "GOBLIN_ARCHER", "LONGBOWMAN", "CROSSBOWMAN", "FLURRY", "MARKSMAN", "ARTHENDAIN", "FROSTLING_ARCHER", "HORSE_ARCHER", "CAMEL_ARCHER", "CENTAUR_ARCHER", "FYRDWELL", "LIZARDMAN_RANGER", "GILDEN", "HUNTER", "NIGHTWATCH", "NYXKIN", "GOBLIN_SCORPION_CLAN", "WALL_GUARD"].map((u) => [`UNIT_${u}`, "arrows"]),
  ),
  UNIT_JAVELIN_THROWER: "javelin",
  UNIT_CANNON: "cannonshot",
  UNIT_DWARVEN_CANNON: "cannonshot",
  UNIT_DAWNBRINGER: "dawn_arrow",
  UNIT_FIREBOW: "fire_arrow",
  UNIT_SIEGE_BALLISTA: "bolt",
  UNIT_SLINGER: "sling",
  UNIT_DWARVEN_SLINGER: "sling",
  UNIT_GOBLIN_SLINGER: "sling",
  UNIT_FAWN: "sling",
  UNIT_ARQUEBUS: "musket",
  UNIT_NATIONAL_GUARD: "musket",
  UNIT_CITIZEN_GUARD: "musket",
  UNIT_FUSILIER: "musket",
  UNIT_OLD_GUARD: "musket",
  UNIT_VOLTIGEUR: "musket",
  UNIT_GRENADIER: "fireball",
  UNIT_PEOPLES_CANNON: "cannonshot",
  UNIT_SOLAR_PRIEST: "sunlance",
  UNIT_TEUTORIX: "musket",
  UNIT_GOBLIN: "barb",
  UNIT_LIZARDMAN: "barb",
  UNIT_RANGER: "hawk",
  UNIT_BEASTMASTER: "hawk",
  UNIT_LIZARDMAN_BEASTMASTER: "hawk",
  UNIT_AIRSHIP: "cannonshot",
  UNIT_DIVIDED_SOUL: "phantom",
  UNIT_SATYR: "phantom",
  UNIT_DEVOUT: "sunlance",
  UNIT_HERALD: "sunlance",
  UNIT_MYCONID: "spores",
  UNIT_SPIDERKIN: "web",
  UNIT_FROSTLING: "icespear",
  UNIT_HELLHOUND: "fireball",
  UNIT_HARLEQUIN: "knives",
  UNIT_SCOUT: "knives",
  UNIT_REVELERS: "knives",
};
// Match the projectile to the weapon drawn in the primary's kit. Natural attacks and
// recruits have their own missiles. Keep the enchanted arrow when a bow can fire it.
function shotOf(short, own) {
  const shot = RANGED_CARDS[own];
  if (!shot) return null;
  if (own === "UNIT_HELLHOUND") return shot;
  if (own === "UNIT_MYCONID") return short.endsWith("_recon_marksman") ? "arrows" : shot;
  if (short.endsWith("_goblin_recon_untrained")) return "barb";
  if (short.endsWith("_archer_harpoonist")) return "harpoon";
  if (short.endsWith("_archer_fusillade")) return "musket";
  if (short.endsWith("_recon_abductor")) return "hook";
  if (short.endsWith("_crossbow_untrained") || /_(archer|recon|mounted)_witch_hunter$/.test(short)) return "quarrel";
  if (short.endsWith("_recon_duelist")) return "knives";
  if (short.endsWith("_recon_skirmisher")) return "javelin";
  if (/_recon_(marksman|reaper)$/.test(short)) return "arrows";
  if (/_archer_(marksman|skirmisher|untrained)$/.test(short)) {
    return shot === "fire_arrow" || shot === "dawn_arrow" ? shot : "arrows";
  }
  return shot;
}

/** ms from the start of the strike strip to its blow (the frame the hit lands on). */
export const STRIKE_HIT = 430;
/** M7 unit sprites that face lower-left (the rest face lower-right), from the anim-sprint roster's
 *  facings (anim-sprint/roster_classified.json on the anim-all branch). */
const FACES_LEFT = new Set(["auric_ascended", "azer", "balseraphs_adept", "barbarian_axeman", "berserker", "bloodpet", "champion", "circle_of_urd", "clockwork_golem", "crusader", "demagog", "dwarven_soldier_runes", "flesh_golem", "harlequin", "high_priest_of_the_veil", "female_hill_giant", "hill_giant", "kraken", "lightbringer", "lucian", "monk", "myconid", "ogre_embers", "priest_of_kilmorph", "priest_of_leaves", "priest_of_the_veil", "sheaim_mage", "workboat"]);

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
  const civ = sideCiv(s);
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

/** A phone on its side (`battleLayout`): the plan's field across, and a corner panel (iso.css
 *  `.bt-short`), in px. */
const SHORT = { field: 826, panel: 283 };

/** Fit the board and the panels together on wide screens. A tall screen can use a separate
 *  scale for the controls, with the board between the two stacks of panels. The plan and
 *  report can crop the outer scenery. The replay needs the full width for its close-ups. */
export function battleLayout(w, h, { watch = false, city = false } = {}) {
  if (w > h) {
    const scale = Math.min(2.5, w / FRAME_W, h / FRAME_H);
    if (scale >= 0.7 || w < 1.9 * h) return { stacked: false, short: false, width: FRAME_W, height: FRAME_H, scale, field: 1, panel: 1 };
    // A phone on its side: the frame reaches the screen's edges, the field in its middle. The
    // corner panels, `SHORT.panel` px wide, stand beside the field, enlarged to fill the room there.
    const width = w / scale;
    const room = (width - SHORT.field) / 2 - 16;
    return { stacked: false, short: true, width, height: FRAME_H, scale, field: 1, panel: Math.max(1.2, Math.min(1.7, room / SHORT.panel)) };
  }
  // A column fits a pair of leaders, the odds, the field, reserves and orders.
  // On a tablet fill the available width until the panels reach comfortable limits.
  const scale = Math.min(1.6, w / 472, h / 996);
  const width = Math.min(856, w / scale);
  const height = Math.min(1170, h / scale);
  // Leave room for the gate beyond the last defender in a siege. The field takes
  // at most 41% of the vertical space. Its shaded margins can extend under panels.
  const span = watch ? FRAME_W : city ? 1176 : 1000;
  const field = Math.min(width / span, (height * 0.41) / FRAME_H);
  return { stacked: true, short: false, width, height, scale, field, panel: 1 };
}

/** The canvas's supersampling for zoom `z` on a screen of `px` device px a frame px: a whole
 *  number of canvas pixels an art pixel (`n * z` whole), at least `px` where that stays at most
 *  4 (else the browser scales the rest up). */
export function superOf(z, px, nativeScale = false) {
  const den = Math.abs(z * 3 - Math.round(z * 3)) < 1e-6 && !Number.isInteger(z * 2) ? 3 : Number.isInteger(z) ? 1 : 2;
  const cap = den === 1 ? 3 : den === 2 ? 4 : 3;
  let n = den;
  while (n < px - 0.01 && n + den <= cap) n += den;
  // Slow machines can skip the extra samples used to keep n * z integral.
  return nativeScale ? Math.min(n, Math.max(1, Math.ceil(px - 0.01))) : n;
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

/** Cache a figure variant separately from other equipment, tiers and team colours. */
function loadImage(key, url, style = null, pose = null) {
  if (IMG.has(key)) return Promise.resolve(IMG.get(key));
  if (PENDING.has(key)) return PENDING.get(key);
  const p = new Promise((resolve) => {
    const im = new Image();
    im.onload = () => {
      const width = key.startsWith("anim:") ? 160 : im.width;
      const out = style ? paintUnit(im, style, width, im.height, { battle: true, pose }) : im;
      if (style) SRC.set(out, key);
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

/** An image key of figure `fig`'s art (`id`), its dye's variant when the figure is dyed. */
const dyedKey = (fig, id) => (fig.style ? `${id}~${fig.style.id}` : id);

/** Figure `fig`'s sprite, dyed when it is. */
const figSprite = (fig) => (SPRITES[fig.key] ? loadImage(dyedKey(fig, fig.key), spriteUrl(fig.key), fig.style) : Promise.resolve(null));

/** The civilization's short name (`calabim`) of a side's `civ` (index or type name). */
function civShort(civ) {
  const n = tyName("CivilizationType", civ);
  return n ? n.replace(/^CIVILIZATION_/, "").toLowerCase() : null;
}

// Paint banners, uniforms and gates with the same public identity.
function sideCiv(side) {
  return civShort(side?.shown_civ ?? side?.civ);
}

const FIGS = new WeakMap();

/** A fighter's art: its M7 sprite key, its civilization's dye (civdye.js) or null, its anim-sprint
 *  set (or null) and its facing. */
export function figOf(f, sides) {
  let fig = FIGS.get(f);
  if (fig) return fig;
  const civ = sideCiv(sides?.[f.side]);
  const t = tyIdx("UnitType", f.unit_type);
  const keys = t >= 0 ? unitSpriteKeys(t, civ, f.look) : [];
  const own = tyName("UnitType", f.unit_type);
  if (own && !f.look?.sex && !keys[0]?.startsWith("unit_role_") && !CIV_BODIES.has(keys[0])) {
    const name = own.replace(/^UNIT_/, "").toLowerCase();
    keys.unshift(...[name, ...(UNIT_ALIASES[name] ?? [])].map((n) => `unit_${n}`));
  }
  const key = keys.find((k) => SPRITES[k]) ?? "unit_swordsman";
  const short = key.replace(/^unit_/, "");
  const poses = new Set(KEY_POSES[short] ?? []);
  const card = UNIT_CARDS[own] ?? null;
  fig = { key, style: unitStyle(key, t, civ, f.look), anim: ANIM_SETS[short] ? short : null, short, poses, card, shot: shotOf(short, own), left: FACES_LEFT.has(short) };
  FIGS.set(f, fig);
  return fig;
}

/** Whether fighter `f` has an animation set (it strikes, flinches and dies with its frames). */
export const animated = (sides) => (f) => !!figOf(f, sides).anim;

/** Fighter `f`'s held actions and reactions, shared by the windup, impact and return. */
export const keyPoses = (sides) => (f) => figOf(f, sides).poses;

/** Fighter `f`'s own impact card (its blows land as it, from its cell), or null. */
export const unitCard = (sides) => (f) => figOf(f, sides).card;

/** The card fighter `f`'s shots and bombards land as (`RANGED_CARDS`), or null. */
export const unitShot = (sides) => (f) => figOf(f, sides).shot;

const DRY = /PLAINS|DESERT|BURNING_SANDS|BROKEN_LANDS|FIELDS_OF_PERDITION|CRATER/;
const COLD = /TUNDRA|SNOW/;

// The ground under each line follows its own plot. Water and unknown terrain keep their
// map tiles, also the fallback if a painting cannot be loaded.
export function fieldArt(terrain, city = null) {
  const n = tyName("TerrainType", terrain);
  switch (n) {
    case "TERRAIN_GRASS":
    case "TERRAIN_MARSH": return city ? "field_ruins" : "field_meadow";
    case "TERRAIN_PLAINS":
    case "TERRAIN_DESERT": return "field_straw";
    case "TERRAIN_TUNDRA":
    case "TERRAIN_SNOW": return "field_frost";
    case "TERRAIN_CRATER":
    case "TERRAIN_BURNING_SANDS":
    case "TERRAIN_BROKEN_LANDS":
    case "TERRAIN_FIELDS_OF_PERDITION": return "field_ash";
    default: return null;
  }
}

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

/** The same canopies as the map, picked per side. Other features and missing
 *  paintings use their original tile. */
function treesFor(plot) {
  switch (tyName("FeatureType", plot?.feature)) {
    case "FEATURE_JUNGLE": return ["tree_jungle_1", "tree_jungle_2"];
    case "FEATURE_FOREST_BURNT": return ["tree_dead_1", "tree_dead_2"];
    case "FEATURE_FOREST_ANCIENT": return ["tree_ancient_1", "tree_ancient_2"];
    case "FEATURE_FOREST":
    case "FEATURE_FOREST_NEW": return COLD.test(tyName("TerrainType", plot.terrain))
      ? ["tree_pine_snow_1", "tree_pine_snow_2"]
      : ["tree_oak_1", "tree_oak_2", "tree_pine_2", "tree_oak_4", "tree_pine_3"];
    default: return [];
  }
}

/** A hill's outcrops: the HD-2D map's bluffs, on the ground it puts them on (grass and plains). */
const bluffsFor = (plot) => (plot?.hills && !plot.city && /^field_(meadow|straw)$/.test(fieldArt(plot.terrain)) ? [1, 2, 3, 4].map((k) => `bluff_${k}`) : []);

// Whitelist the painted entrances. An old log can lack the owner's identity,
// and future civilizations retain their normal city sprite until painted.
const GATES = new Set([
  "aifon", "amurites", "balseraphs", "bannor", "barbarian",
  "brood", "calabim", "clan_of_embers", "dawn_knights", "doviello",
  "elohim", "fey_court", "free_city", "free_companies", "grigori",
  "hill_clans", "hippus", "illians", "infernal", "khazad",
  "kuriotates", "lanun", "ljosalfar", "luchuirp", "malakim",
  "mercurians", "necropolis", "patrians", "scaled_kingdom", "scorched_host",
  "sheaim", "sidar", "svartalfar",
]);

function cityCiv(plot, sides) {
  const owner = sides?.find((s) => s.player === plot.city.owner) ?? sides?.[1];
  return sideCiv(owner);
}

export function gateArt(plot, sides) {
  const civ = plot?.city && cityCiv(plot, sides);
  return GATES.has(civ) ? `gate_${civ}` : null;
}

function cityKey(plot, sides) {
  return ISO_TABLES.citySprites(plot.city.size ?? 4, cityCiv(plot, sides)).find((k) => SPRITES[k]) ?? "bld_city";
}

// Only the main roster has reaction art. Never request missing frames for breakaway leaders.
const REACTIVE_PORTRAITS = new Set([
  "alexis", "amelanchier", "arendel", "arturus", "auric", "barbarian", "basium", "beeri", "capria", "cardith",
  "cassiel", "charadon", "dain", "decius", "einion", "ethne", "faeryl", "falamar", "flauros", "garrim",
  "hannah", "hyborem", "jonas", "kandros", "keelyn", "mahala", "os_gabella", "perpentach", "random",
  "rhoanna", "sabathiel", "sandalphon", "sheelba", "tasunke", "tebryn", "thessa", "valledia", "varn",
].map((name) => `leader_${name}`));

export function reactionPortraitKey(side) {
  const key = portraitKey(tyName("LeaderHeadType", sideLeader(side)));
  return REACTIVE_PORTRAITS.has(key) ? key : null;
}

/** Preload a side panel's three faces. Keep the regular crop on load failure. */
export async function loadLeaderFaces(side) {
  const key = reactionPortraitKey(side);
  if (!key) return null;
  const frame = (mood) => loadImage(`${key}_${mood}`, new URL(`./fx/${key}_${mood}.webp`, import.meta.url).href);
  const [neutral, smug, dismay] = await Promise.all([sprite(`${key}_face`), frame("smug"), frame("dismay")]);
  return neutral ? { neutral: neutral.src, smug: smug?.src ?? neutral.src, dismay: dismay?.src ?? neutral.src } : null;
}

/** Shows each side's face of `faces` (`loadLeaderFaces`) for its mood in `moods`, in the screen `ui`'s
 *  side panels: the portraits alone change, the panel's layout stays put. */
export function setLeaderFaces(ui, faces, moods) {
  faces.forEach((set, side) => {
    const img = set && ui.querySelector(`.bt-sidepnl[data-side="${side}"] .leader-portrait`);
    const src = set?.[moods[side]];
    if (img && img.src !== src) img.src = src;
  });
}

/** Loads the art a battle needs: the board's tiles, overlays and scenery, every fighter's sprite
 *  and the animation strips the screens draw. */
export function loadArt({ fighters, plot, from, sides, events }) {
  const jobs = [];
  for (const p of [plot, from]) {
    if (!p) continue;
    const field = fieldArt(p.terrain, p.city);
    if (field) jobs.push(loadImage(field, new URL(`./fx/${field}.webp`, import.meta.url).href));
    const t = tileKey(p.terrain);
    jobs.push(sprite(t), sprite(`${t}_b`), sprite(hillsKey(p.terrain)));
    const fk = featureKey(p.feature);
    if (fk) jobs.push(sprite(fk));
    for (const tree of [...treesFor(p), ...bluffsFor(p)]) jobs.push(loadImage(tree, new URL(`./r3d/hd2d/art/${tree}.png`, import.meta.url).href));
  }
  if (plot?.city) {
    const gate = gateArt(plot, sides);
    const fallback = () => sprite(cityKey(plot, sides));
    jobs.push(gate ? loadImage(gate, new URL(`./fx/${gate}.webp`, import.meta.url).href).then((im) => im ?? fallback()) : fallback());
  }
  for (const f of fighters) {
    const fig = figOf(f, sides);
    jobs.push(figSprite(fig));
    for (const a of fig.anim ? Object.keys(ANIMS) : ["idle"]) {
      jobs.push(loadImage(dyedKey(fig, `anim:${fig.short}:${a}`), animUrl(fig.short, a), fig.style));
    }
    // The formation screen and report use the standing art and strips only. A shared
    // scout body needs just its own weapon, not every possible recruit's projectile.
    if (!events) continue;
    if (MISSILES.includes(fig.shot)) jobs.push(loadImage(`fx:${fig.shot}:front`, fxUrl(fig.shot, "front")));
    for (const k of fig.poses) {
      if (k !== fig.shot && (MISSILES.includes(k) || IMPACT_CARDS.includes(k))) continue;
      jobs.push(loadImage(dyedKey(fig, `pose:${fig.short}:${k}`), poseUrl(fig.short, k), fig.style, k));
    }
  }
  if (!events) return Promise.all(jobs);
  if (events.some((e) => e.note === "Mutation" && e.kind === "Shoot")) {
    jobs.push(loadImage(`fx:${MUTATION_SHOT}:front`, fxUrl(MUTATION_SHOT, "front")));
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
export function geom(lanes, planning = false, stacked = false) {
  const L = Math.max(lanes?.[0] ?? 2, lanes?.[1] ?? 2);
  const ls = [lanes?.[0] ?? 2, lanes?.[1] ?? 2];
  // the lanes close up as they grow in number: the top lane's bars stay under the top panels, the
  // bottom edge over the bottom ones (iso.css caps those at 290 px)
  // The shorter plan panels leave room to separate the ranks, especially the bars above
  // the middle lane. All the pointer tests and scenery use these same cell positions.
  const tallPlan = planning && stacked;
  let pitch = L <= 3 ? 88 : L === 4 ? 74 : 58;
  if (planning) pitch = L <= 3 ? 106 : L === 4 ? 80 : 64;
  // With panels off the field, put the fall chance above the bar and clear of
  // the next fighter's feet. Preserve the original spacing for the replay.
  if (tallPlan) pitch = L <= 3 ? 147 : L === 4 ? 112 : 89;
  const middle = tallPlan ? 419 : planning ? 389 : FIELD.y0;
  const y0 = Math.max(FIELD.top, middle - ((L - 1) * pitch) / 2);
  const colW = planning ? 112 : FIELD.colW;
  return { L, lanes: ls, cx: 640, gap: FIELD.gap, colW, shear: FIELD.shear, pitch, y0, ox: 640, oy: Math.round(y0) - 52 };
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
  grade: 0.12,
  off: 0.045,
  fall: [[0, 0], [1.04, 0], [1.2, 0.04], [1.42, 0.075], [1.85, 0.19]],
  pool: [[0, 0.09], [0.6, 0.05], [1.12, 0]],
  poolOp: "soft-light",
  tint: 0.145,
  hair: [0.5, 0.45],
  outline: 0.95,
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

/** One side's terrain occupies the whole frame before the two halves are blended: its painting
 *  (a hill's outcrops stand on it with the scenery, `BLUFFS`), else its map tiles. */
function layTiles(g, G, p) {
  const painting = IMG.get(fieldArt(p?.terrain, p?.city));
  if (painting) {
    g.save();
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = "high";
    g.drawImage(painting, 0, 0, FRAME_W, FRAME_H);
    g.restore();
    return;
  }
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
  const art = fieldArt(plot?.terrain, plot?.city);
  const tiles = (p) => [tileKey(p?.terrain), p?.hills ? hillsKey(p.terrain) : ""].join();
  const same = art === fieldArt(from?.terrain, from?.city) && (!!IMG.get(art) || tiles(from) === tiles(plot));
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

const SEAM = 220;

/** The scenery: each half's wood (its own plot's feature) on the lattice all round the field,
 *  never on it nor within `TREE_PAD` px of it, and in front of the bottom lane only where it
 *  covers no figure (the ring round the field always, the outer ground with gaps); a wood on one
 *  half only thins out toward the middle over `TREE_FADE` px, so its edge is ragged; the city
 *  behind the defenders' rear column, on the right, clear of the panels. */
function sceneryOf(G, plot, from, sides) {
  const F = fieldPoly(G);
  const bottom = Math.max(...F.map((p) => p[1]));
  const woods = [featureKey(from?.feature), featureKey(plot?.feature)];
  const trees = [from, plot].map((p) => treesFor(p).filter((k) => IMG.get(k)));
  const out = [];
  let city = null;
  if (plot?.city) {
    const gate = gateArt(plot, sides), image = IMG.get(gate);
    const key = image ? gate : cityKey(plot, sides);
    const x = Math.round(fieldPt(G, 1, 0.5, 2.5)[0] + 24);
    const base = Math.round(fieldPt(G, 1, 1, 0, 4)[1]);
    city = { key, x, y: base - 96, base, city: true };
    if (image) {
      // Keep even a capital outside the rear rank. A gate at the side of
      // the field can never cover a projectile or an evading defender.
      const scale = Math.min(164, 126 + 4 * (plot.city.size ?? 4)) / Math.max(image.width, image.height);
      city.width = Math.round(image.width * scale);
      city.height = Math.round(image.height * scale);
      city.gate = true;
      city.base += 20;
    }
  }
  for (let d = -14; d <= 20; d++)
    for (let l = -14; l <= 20; l++) {
      const [x, y] = tileTL(G, d, l);
      if (!(x + 192 > 0 && x < FRAME_W && y + 96 > 0 && y < FRAME_H)) continue;
      const [cx, cy] = [x + 96, y + 48];
      const half = halfOf(G, cx);
      const key = woods[half];
      const im = key && IMG.get(key);
      if (!im && !trees[half].length) continue;
      const pts = [[cx, cy], [cx - 67, cy], [cx + 67, cy], [cx, cy - 34], [cx, cy + 34]];
      if (pts.some(([px, py]) => nearPoly(F, px, py, TREE_PAD))) continue;
      if (cy > bottom && y + 128 - (trees[half].length ? 144 : im.height) < bottom + 34) continue;
      if (city && Math.abs(cx - (city.x + 96)) < 150 && Math.abs(y + 96 - city.base) < 90) continue;
      const h = treeHash(d, l);
      if (!nearPoly(F, cx, cy, 150) && h % 100 >= 70) continue;
      // toward the edge of a wood on one half only: kept the less often the nearer the middle
      const edge = Math.abs(cx - G.cx) / TREE_FADE;
      if (!woods[1 - half] && edge < 1 && ((h >>> 8) % 100) / 100 >= edge) continue;
      const variants = trees[half];
      if (!variants.length) out.push({ key, x, y, base: y + 96 });
      else {
        const tree = variants[(h >>> 10) % variants.length];
        const height = (tree.startsWith("tree_ancient") ? 122 : 100) + (h % 23);
        const width = Math.round(height * IMG.get(tree).width / IMG.get(tree).height);
        const base = y + 88 + ((h >>> 8) % 12);
        const centre = cx + ((h >>> 16) % 33) - 16;
        out.push({ key: tree, tree: true, base, width, height, x: centre - 96, y: base - 96 });
      }
    }
  for (const [side, plot_] of [from, plot].entries()) {
    const bluffs = bluffsFor(plot_).filter((k) => IMG.get(k));
    if (!bluffs.length) continue;
    BLUFFS.forEach(([off, down, width], k) => {
      const key = bluffs[(k + 2 * side) % bluffs.length];
      const im = IMG.get(key);
      const [edge] = fieldPt(G, side, down * G.L - 0.5, 2.5);
      const x = edge + (side ? off : -off);
      const base = G.y0 + (down * G.L - 0.5) * G.pitch;
      out.push({ key, tree: true, base, width, height: Math.round((width * im.height) / im.width), x: x - 96, y: base - 96 });
    });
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

/** A hill's outcrops in its half's wing: px out from the rear column's edge, how far down the
 *  field (0 its top edge, 1 its bottom one), px wide. They leave the standard's place (the middle
 *  of the field) and the board clear. */
const BLUFFS = [[96, 0.02, 150], [166, 0.27, 180], [140, 0.84, 160], [72, 1.06, 120]];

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
    this.stacked = false;
    /** A phone on its side (`battleLayout`). */
    this.short = false;
    this.planning = false;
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
    this.dim = 0;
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

  /** How much larger the words over the field are drawn: a phone's canvas is shown at a third of
   *  its size, at half of it on its side. */
  get textScale() {
    return this.stacked ? 1.8 : this.short ? 1.4 : 1;
  }

  /** The dark over the whole field (0..1), for the painted ground that goes on round the canvas on
   *  a tall screen (iso.css `--bt-dim`). */
  setDim(a) {
    const dim = Math.round(a * 100) / 100;
    if (dim === this.dim) return;
    this.dim = dim;
    this.canvas.parentElement?.style.setProperty("--bt-dim", 1 - dim);
  }

  /** Plan geometry changes on rotation, including the cell centers used for taps. */
  setStacked(stacked) {
    if (stacked === this.stacked) return;
    this.stacked = stacked;
    if (this.planning) this.setBoard(this.model, { planning: true });
  }

  /** The board of `model` ({plot, from, sides, lanes}); kept while the model's ground and lanes
   *  do not change. */
  setBoard(model, { planning = false } = {}) {
    this.model = model;
    this.planning = planning;
    this.G = geom(model.lanes, planning, this.stacked);
    this.cols = sideColors(model.sides, this.me);
    const key = JSON.stringify([model.plot, model.from, model.lanes, planning, planning && this.stacked, this.me, model.sides?.map((s) => s?.player ?? null)]);
    if (key === this.boardKey && this.board) return;
    this.boardKey = key;
    // On tall screens the margins continue the loaded paintings behind the board.
    for (const side of ["from", "plot"]) {
      const plot = model[side];
      const src = IMG.get(fieldArt(plot?.terrain, plot?.city))?.src;
      this.canvas.parentElement?.style.setProperty(`--bt-${side}`, src ? `url("${src}")` : "none");
    }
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
      // A narrow dark band under the rank names, aligned to the sloped side of the field.
      const lane = G.lanes[side] - 0.5;
      const top = lane - 21 / G.pitch;
      path([fieldPt(G, side, top, -0.5), fieldPt(G, side, top, 2.5), B.corners[2], B.corners[3]]);
      g.fillStyle = "rgba(7, 13, 22, 0.56)";
      g.fill();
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
    g.setLineDash([4, 8]);
    for (const [dy, col] of [[1, "rgba(10, 6, 2, 0.5)"], [0, "rgba(255, 232, 177, 0.65)"]]) {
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
    // Bake the trees and the city entrance into the board. The standards
    // and moving units still sort by depth.
    const items = sceneryOf(this.G, plot, from, sides);
    const g = this.board.getContext("2d");
    g.save();
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = "high";
    const painted = (s) => s.tree || s.gate;
    for (const t of items.filter(painted).sort((a, b) => a.base - b.base)) {
      const x = t.x + 96;
      g.fillStyle = "rgba(9, 18, 30, 0.4)";
      g.beginPath();
      g.ellipse(x + 8, t.base - 4, t.width * 0.42, 13, 0, 0, Math.PI * 2);
      g.fill();
      g.drawImage(darkImage(t.key, IMG.get(t.key), t.dark), Math.round(x - t.width / 2), t.base - t.height, t.width, t.height);
    }
    g.restore();
    return items.filter((s) => !painted(s));
  }

  /** The ranks' names, one a column, inside the bottom lane's cells: centred on the column, just
   *  above the block's bottom edge (under the bottom lane's rings; a large unit's ring may lie
   *  under one). */
  labels() {
    const g = this.g;
    const G = this.G;
    g.save();
    // a phone's watch shows the whole frame small: the names grow as its camera moves in
    const close = Math.max(0, Math.min(1, (this.cam.z - 1) * 3));
    g.font = `600 ${(this.stacked ? 24 + 12 * close : this.short ? 24 : 17) / this.cam.z}px Vollkorn, Georgia, serif`;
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
    // a bodyguard's line to the ally behind it, behind the figures; its shield over them
    for (const e of sc.guards ?? []) this.guardLine(e);
    const items = [...this.scenery.map((s) => ({ s, base: s.base })), ...figs.filter((f) => !f.fallen).map((f) => ({ f, base: f.y }))];
    items.sort((a, b) => a.base - b.base);
    for (const it of items) {
      if (it.s?.standard !== undefined) this.standard(it.s);
      else if (it.s) {
        const im = IMG.get(it.s.key);
        if (im) g.drawImage(darkImage(it.s.key, im, it.s.dark), it.s.x, it.s.y + 128 - im.height - (it.s.city ? 10 : 0));
      } else this.fig(it.f);
    }
    for (const [a, b] of sc.guards ?? []) drawShield(g, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2, 24);
    this.labels();
    if (sc.bars !== false) for (const f of figs) this.bar(f);
    for (const e of sc.fx ?? []) drawFx(g, e, this.textScale);
  }

  /** The line from a bodyguard to the ally behind it. */
  guardLine([a, b]) {
    const g = this.g;
    g.save();
    g.lineCap = "round";
    for (const [w, col] of [[6, "rgba(5, 9, 18, 0.7)"], [3, "#bfe3ff"]]) {
      g.lineWidth = w;
      g.strokeStyle = col;
      g.beginPath();
      g.moveTo(...a);
      g.lineTo(...b);
      g.stroke();
    }
    g.restore();
  }

  /** A side's standard (`buildScenery`): its player's banner, planted behind its rear rank on a
   *  soft shadow. */
  standard(s) {
    const g = this.g;
    const side = s.standard;
    const im = bannerIn(this.cols[side][0], sideCiv(this.model?.sides?.[side]));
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
    for (const [k, al] of [[1.2, 0.12], [1.08, 0.24], [0.94, 0.32]]) {
      g.globalAlpha = a * al;
      g.beginPath();
      g.ellipse(f.x + 7, f.y + 3, w * k, h * k, 0, 0, Math.PI * 2);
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
      g.font = "700 13px Vollkorn, Georgia, serif";
      g.textAlign = "left";
      g.textBaseline = "middle";
      // the forecast's chance the unit falls: a skull, then the number
      const tw = Math.ceil(g.measureText(f.odds).width);
      const sk = SKULL[0].length;
      const width = tw + sk + 10;
      const above = this.stacked && this.G.L <= 3;
      // A dense four- or five-lane plan still needs the badge beside the bar.
      const scale = above ? 1.75 : this.stacked || this.short ? 1.35 : 1;
      if (above) g.translate(x + (w - width * scale) / 2, y - 15 - 7 * scale);
      else g.translate(x + w + 4, y + 3 - 7 * scale);
      g.scale(scale, scale);
      g.fillStyle = f.oddsHot ? "rgba(70, 12, 10, 0.88)" : "rgba(10, 14, 24, 0.9)";
      g.beginPath();
      g.roundRect(0, 0, width, 14, 3);
      g.fill();
      g.fillStyle = f.oddsHot ? "#ffb4a8" : "#e8ecf6";
      SKULL.forEach((row, r) => [...row].forEach((c, k) => c === "#" && g.fillRect(4 + k, 3 + r, 1, 1)));
      g.fillText(f.odds, sk + 6, 7.5);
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

/** Standing fighters share the map's idle strips. Stagger the start and respect reduced motion. */
export function idlePic(f, sides, wall, reduced) {
  return pic(f, sides, "idle", reduced ? 0 : wall + f.b * 137, true);
}

/** The picture of fighter `f`: animation `anim` at `ms` when it has the set, its key pose when
 *  `anim` names one it has, else its sprite. */
export function pic(f, sides, anim = null, ms = 0, loop = false) {
  const fig = figOf(f, sides);
  if (anim && fig.poses.has(anim)) {
    // a big unit's pose has a bigger canvas: the feet at its bottom centre, 2 px up, as on the 160 x 128 one
    const im = IMG.get(dyedKey(fig, `pose:${fig.short}:${anim}`));
    if (im) return { im, sx: 0, w: im.width, h: im.height, ax: im.width / 2, ay: im.height - 2, anim };
  }
  if (anim === "idle" || (anim && fig.anim)) {
    const im = IMG.get(dyedKey(fig, `anim:${fig.short}:${anim}`));
    if (im) {
      const w = im.width / ANIMS[anim].length, h = im.height;
      return { im, sx: frameAt(ms, ANIMS[anim], loop) * w, w, h, ax: w / 2, ay: h - 2, anim };
    }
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
function drawFx(g, e, scale = 1) {
  const t = e.t;
  if (t < 0 || t > 1) return;
  g.save();
  if (e.type === "float") {
    const y = e.y - 34 * Math.min(1, t * 1.6);
    const big = e.kind === "crit";
    g.globalAlpha = t < 0.75 ? 1 : 1 - (t - 0.75) / 0.25;
    g.font = `700 ${(big ? 26 : e.kind === "miss" ? 16 : 20) * scale}px Vollkorn, Georgia, serif`;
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

// Portraits are crops of the standing art. For figures with a plume, weapon, wing or
// mount above the face, use the artist's centre and square span in source pixels. For
// engines and swarms the frame shows the machine or group. A dye changes no coordinates.
export const PORTRAIT_FRAMES = {
  black_widow: [53, 80, 78],
  brood_caravan: [50, 73, 90],
  brood_worker: [51, 78, 82],
  citizen_guard: [42, 53, 50],
  female_national_guard: [39, 55, 54],
  fusilier: [38, 54, 56],
  grenadier: [47, 53, 56],
  medjay: [50, 59, 50],
  national_guard: [38, 55, 54],
  old_guard: [45, 51, 56],
  peoples_cannon: [49, 73, 94],
  royal_mummy: [48, 57, 56],
  scaled_kingdom_lizardman_ranger: [52, 55, 54],
  scorched_host_settler: [38, 52, 50],
  seamstress: [52, 77, 82],
  slitherking: [54, 48, 56],
  solar_priest: [51, 55, 56],
  voltigeur: [45, 54, 52],
  female_angel: [59, 54, 50],
  female_angel_of_death: [51, 58, 51],
  female_ashen_seraph: [53, 47, 60],
  female_chaos_marauder: [51, 62, 46],
  female_cinder_angel: [54, 50, 56],
  female_death_knight: [49, 41, 48],
  female_eidolon: [75, 43, 57],
  female_einherjar: [53, 63, 50],
  female_herald: [61, 42, 59],
  female_ira: [63, 66, 46],
  female_repentant_angel: [68, 38, 71],
  female_seraph: [68, 43, 58],
  female_stygian_guard: [49, 55, 47],
  amurites_settler: [55, 55, 46],
  amurites_worker: [46, 60, 42],
  balseraphs_settler: [48, 55, 46],
  balseraphs_worker: [46, 60, 42],
  bannor_settler: [48, 55, 46],
  bannor_worker: [45, 60, 42],
  barbarian_worker: [48, 60, 42],
  calabim_settler: [55, 55, 46],
  calabim_worker: [45, 60, 42],
  clan_of_embers_settler: [57, 55, 46],
  clan_of_embers_worker: [46, 62, 43],
  doviello_settler: [54, 55, 46],
  doviello_worker: [45, 63, 42],
  elohim_settler: [55, 55, 46],
  elohim_worker: [45, 60, 42],
  grigori_settler: [54, 55, 46],
  grigori_worker: [45, 60, 42],
  hippus_settler: [54, 58, 46],
  hippus_worker: [45, 63, 42],
  illians_settler: [54, 55, 46],
  illians_worker: [45, 60, 42],
  infernal_settler: [56, 55, 46],
  infernal_worker: [47, 63, 42],
  khazad_settler: [54, 64, 40],
  khazad_worker: [46, 68, 36],
  kuriotates_settler: [54, 55, 46],
  kuriotates_worker: [46, 60, 42],
  lanun_settler: [54, 55, 46],
  lanun_worker: [48, 60, 42],
  ljosalfar_settler: [55, 54, 47],
  ljosalfar_worker: [45, 58, 43],
  luchuirp_settler: [54, 64, 40],
  malakim_settler: [54, 55, 46],
  malakim_worker: [46, 60, 42],
  mercurians_settler: [55, 55, 48],
  mercurians_worker: [45, 59, 44],
  sheaim_settler: [55, 55, 46],
  sheaim_worker: [45, 60, 42],
  sidar_settler: [54, 55, 46],
  sidar_worker: [45, 60, 42],
  svartalfar_settler: [55, 54, 47],
  svartalfar_worker: [45, 58, 43],
  worker: [45, 60, 42],
  palisade_guard: [47, 59, 49],
  town_guard: [44, 58, 42],
  wall_guard: [44, 55, 44],
  herald: [57, 40, 60],
  valkyrie: [51, 55, 50],
  brigit: [48, 57, 52],
  sariel: [60, 44, 58],
  tar_demon: [48, 61, 47],
  manes: [46, 63, 49],
  saverous: [60, 36, 53],
  stygian_guard: [47, 54, 50],
  ira: [48, 60, 40],
  death_knight: [49, 36, 49],
  buboes: [49, 37, 51],
  stephanos: [48, 38, 46],
  yersinia: [55, 34, 53],
  abashi: [88, 43, 52], acheron: [88, 38, 56], air_elemental: [53, 44, 54], airship: [65, 60, 118],
  alazkan: [48, 47, 40], angel: [49, 52, 53], angel_of_death: [48, 55, 50],
  archer_scorpion_clan: [43, 80, 35], archmage: [42, 58, 43], archon: [50, 46, 42], ars: [54, 45, 43],
  artist: [46, 54, 39], ashen_seraph: [52, 47, 60], auric: [47, 58, 44], auric_ascended: [65, 31, 55],
  automaton: [67, 46, 49], baby_spider: [45, 95, 52], balor: [57, 42, 57], barnaxus: [46, 28, 46],
  basium: [70, 42, 59], bastion: [54, 61, 97], battering_ram: [50, 80, 97], battlemaster: [35, 64, 37],
  bear: [73, 78, 48], beast_of_agares: [105, 57, 74], beastman: [57, 65, 41], berserker: [44, 55, 41],
  bison_rider: [40, 33, 41], bloodpet: [54, 56, 38], bone_golem: [55, 44, 48], brigit_held: [58, 65, 53],
  brood_spider: [54, 80, 78], brujah: [62, 59, 42], cairn_golem: [67, 38, 57], camel_archer: [39, 33, 37],
  cannon: [52, 77, 86], captain_general: [49, 52, 40], caravan: [51, 80, 90], catapult: [47, 79, 93],
  centaur_charger: [57, 50, 38], chalid: [42, 49, 44], champion: [51, 43, 46], chaos_marauder: [44, 58, 46],
  chariot_scorpion_clan: [39, 68, 48], cinder_angel: [52, 50, 56], circle_of_urd: [48, 67, 43],
  city_caravan: [58, 71, 110], clan_giant: [60, 45, 49], clockwork_golem: [50, 46, 61],
  corlindale: [39, 48, 40], crusader: [51, 59, 39], dawn_knight: [55, 37, 41], demagog: [47, 64, 37],
  devout: [54, 53, 36], disciple_empyrean: [41, 57, 37], disciple_of_acheron: [51, 62, 38],
  disciple_runes_of_kilmorph: [49, 56, 36], diseased_corpse: [50, 55, 45], divided_soul: [52, 57, 41],
  drifa: [82, 43, 54], druid: [40, 55, 46], duin: [67, 28, 49], dwarven_druid: [52, 66, 37],
  dwarven_slinger: [51, 78, 36], dwarven_soldier_runes: [44, 59, 39], earth_elemental: [61, 46, 53],
  eater_of_dreams: [45, 49, 44], eidolon: [53, 39, 53], einherjar: [48, 60, 48], elephant: [81, 56, 76],
  eurabatres: [80, 49, 57], familiar: [59, 86, 56], fireball: [55, 80, 82], flagbearer: [59, 75, 45],
  female_amurites_settler: [55, 55, 46],
  female_amurites_worker: [50, 60, 42],
  female_balseraphs_settler: [48, 55, 46],
  female_balseraphs_worker: [50, 60, 42],
  female_bannor_settler: [48, 55, 46],
  female_bannor_worker: [50, 60, 42],
  female_barbarian_worker: [52, 60, 42],
  female_calabim_settler: [54, 55, 46],
  female_calabim_worker: [50, 60, 42],
  female_chariot_scorpion_clan: [36, 71, 52],
  female_clan_giant: [62, 48, 53],
  female_clan_of_embers_settler: [56, 55, 46],
  female_clan_of_embers_worker: [50, 62, 43],
  female_djinn: [54, 45, 52],
  female_doviello_settler: [55, 55, 46],
  female_doviello_worker: [50, 63, 42],
  female_elohim_settler: [54, 55, 46],
  female_elohim_worker: [50, 60, 42],
  female_greater_werewolf: [70, 33, 53],
  female_grigori_settler: [54, 55, 46],
  female_grigori_worker: [50, 60, 42],
  female_hill_giant: [51, 38, 52],
  female_hippus_settler: [55, 58, 46],
  female_hippus_worker: [50, 63, 42],
  female_illians_settler: [55, 55, 46],
  female_illians_worker: [50, 60, 42],
  female_infernal_settler: [56, 55, 46],
  female_infernal_worker: [52, 63, 42],
  female_khazad_settler: [54, 64, 40],
  female_khazad_worker: [49, 68, 36],
  female_kuriotates_settler: [54, 55, 46],
  female_kuriotates_worker: [50, 60, 42],
  female_lanun_settler: [54, 55, 46],
  female_lanun_worker: [52, 60, 42],
  female_ljosalfar_settler: [56, 54, 47],
  female_ljosalfar_worker: [50, 58, 43],
  female_luchuirp_settler: [54, 64, 40],
  female_lutist: [51, 63, 42],
  female_malakim_settler: [54, 55, 46],
  female_malakim_worker: [50, 60, 42],
  female_masker: [59, 54, 48],
  female_mercurians_settler: [55, 55, 48],
  female_mercurians_worker: [50, 59, 44],
  female_palace_guard: [41, 53, 50],
  female_palisade_guard: [46, 59, 49],
  female_paymaster: [54, 66, 44],
  female_pioneer: [49, 58, 46],
  female_ravenous_werewolf: [68, 43, 59],
  female_settler: [55, 55, 46],
  female_shade: [55, 55, 46],
  female_sheaim_settler: [55, 55, 46],
  female_sheaim_worker: [50, 60, 42],
  female_sidar_settler: [54, 55, 46],
  female_sidar_worker: [50, 60, 42],
  female_slave: [58, 63, 42],
  female_svartalfar_settler: [55, 54, 47],
  female_svartalfar_worker: [50, 58, 43],
  female_town_guard: [45, 58, 42],
  female_wall_guard: [45, 55, 44],
  female_war_drummer: [53, 57, 46],
  female_werewolf: [61, 37, 50],
  female_worker: [50, 60, 42],
  flesh_golem: [39, 32, 48], gargoyle: [67, 62, 46], ghost: [51, 54, 40], giant_spider: [53, 77, 57],
  goblin_scorpion_clan: [48, 78, 45], gorilla: [64, 70, 45], govannon: [47, 53, 39],
  grand_master: [79, 47, 43], greater_werewolf: [65, 37, 49], griffon: [65, 63, 51],
  gryphon_rider: [61, 47, 39], guardian_vines: [45, 66, 85], gurid: [61, 24, 56], guybrush: [31, 47, 39],
  harlequin: [44, 54, 45], hellhound: [71, 64, 53], herald_of_agares: [47, 38, 62], herne: [46, 46, 41],
  high_priest_of_kilmorph: [43, 50, 43], high_priest_of_the_empyrean: [41, 54, 45],
  high_priest_of_the_order: [54, 51, 43], high_priest_of_the_veil: [59, 54, 39],
  high_priest_of_winter: [47, 50, 47], hill_giant: [51, 37, 48], hyborem: [65, 39, 65], imp: [46, 64, 48],
  javelin_thrower: [52, 62, 37], knight: [38, 32, 43], lich: [46, 54, 43], lich_prince: [61, 45, 56],
  lightbringer: [53, 61, 38], lizardman_beastmaster: [48, 49, 39], lizardman_druid: [52, 55, 38],
  lizardman_ranger: [48, 52, 45], loki: [56, 56, 37], lunatic: [50, 63, 38], lutist: [47, 61, 39],
  mage: [40, 55, 42], manticore: [86, 66, 50], mardero: [54, 47, 59], margalard: [82, 47, 79],
  male_amurites_settler: [55, 55, 46],
  male_elohim_settler: [54, 55, 46],
  male_ljosalfar_settler: [55, 54, 47],
  male_ljosalfar_worker: [45, 58, 43],
  male_masker: [54, 54, 48],
  male_svartalfar_settler: [56, 54, 47],
  male_svartalfar_worker: [45, 58, 43],
  male_wall_guard: [45, 55, 44],
  revelers: [49, 50, 46],
  masker: [54, 55, 44], meshabber: [64, 31, 56], meteor: [51, 80, 78], militia: [50, 62, 36],
  mistform: [49, 51, 40], mithril_golem: [62, 44, 52], mobius_witch: [46, 55, 42], mokka: [50, 63, 38],
  myconid: [58, 69, 54], novice: [42, 59, 37], nullstone_golem: [52, 31, 43], ogre_warchief: [65, 28, 56],
  ophanim: [52, 52, 63], orthus: [57, 58, 46], palace_guard: [41, 53, 50], paramander: [45, 50, 45],
  phalanx: [50, 49, 43], pit_beast: [95, 46, 57], polar_bear: [73, 78, 44], priest_of_kilmorph: [42, 56, 39],
  priest_of_leaves: [41, 59, 39], priest_of_the_empyrean: [42, 51, 36], priest_of_the_order: [49, 55, 37],
  priest_of_the_overlords: [43, 57, 38], priest_of_winter: [46, 57, 40], puppet_loki: [47, 57, 44],
  ranger: [40, 57, 36], ravenous_werewolf: [60, 44, 55], repentant_angel: [69, 36, 72],
  role_angel_melee_berserker: [55, 57, 48],
  role_angel_melee_breacher: [47, 54, 45],
  role_angel_melee_bulwark: [55, 55, 46],
  role_angel_melee_duelist: [53, 57, 45],
  role_angel_melee_juggernaut: [55, 55, 46],
  role_angel_melee_mauler: [47, 56, 42],
  role_angel_melee_pikeman: [42, 56, 45],
  role_angel_melee_untrained: [62, 56, 48],
  role_angel_melee_witch_hunter: [53, 49, 60],
  role_angel_mounted_abductor: [42, 46, 40],
  role_angel_mounted_berserker: [46, 43, 42],
  role_angel_mounted_duelist: [47, 45, 40],
  role_angel_mounted_juggernaut: [46, 42, 40],
  role_angel_mounted_melee_untrained: [62, 38, 41],
  role_angel_mounted_melee_witch_hunter: [49, 44, 54],
  role_angel_mounted_reaper: [44, 44, 40],
  role_angel_mounted_skirmisher: [48, 44, 41],
  role_angel_mounted_untrained: [62, 41, 42],
  role_angel_mounted_witch_hunter: [46, 44, 44],
  role_angel_paladin_bulwark: [47, 53, 44],
  role_angel_paladin_duelist: [47, 53, 44],
  role_angel_paladin_juggernaut: [46, 52, 44],
  role_angel_paladin_pikeman: [48, 51, 44],
  role_angel_paladin_untrained: [62, 52, 44],
  role_angel_paladin_witch_hunter: [50, 54, 46],
  role_angel_recon_abductor: [44, 60, 44],
  role_angel_recon_duelist: [57, 62, 46],
  role_angel_recon_marksman: [47, 55, 42],
  role_angel_recon_reaper: [45, 62, 42],
  role_angel_recon_skirmisher: [50, 57, 42],
  role_angel_recon_untrained: [66, 59, 44],
  role_angel_recon_witch_hunter: [51, 54, 46],
  role_azer_melee_untrained: [54, 65, 47],
  role_balor_melee_berserker: [74, 43, 56],
  role_balor_melee_breacher: [69, 42, 55],
  role_balor_melee_bulwark: [76, 41, 54],
  role_balor_melee_duelist: [76, 44, 57],
  role_balor_melee_juggernaut: [74, 39, 54],
  role_balor_melee_mauler: [73, 45, 56],
  role_balor_melee_pikeman: [67, 47, 55],
  role_balor_melee_untrained: [64, 47, 54],
  role_balor_melee_witch_hunter: [71, 43, 63],
  role_beastman_melee_berserker: [52, 51, 48],
  role_beastman_melee_breacher: [45, 51, 45],
  role_beastman_melee_bulwark: [54, 53, 46],
  role_beastman_melee_duelist: [51, 52, 45],
  role_beastman_melee_juggernaut: [54, 53, 46],
  role_beastman_melee_mauler: [40, 51, 42],
  role_beastman_melee_pikeman: [43, 53, 45],
  role_beastman_melee_untrained: [55, 52, 46],
  role_beastman_melee_witch_hunter: [46, 51, 48],
  role_bison_rider_mounted_abductor: [52, 35, 41],
  role_bison_rider_mounted_berserker: [56, 32, 43],
  role_bison_rider_mounted_duelist: [56, 36, 44],
  role_bison_rider_mounted_juggernaut: [59, 34, 44],
  role_bison_rider_mounted_melee_untrained: [58, 37, 43],
  role_bison_rider_mounted_melee_witch_hunter: [55, 35, 47],
  role_bison_rider_mounted_reaper: [56, 37, 42],
  role_bison_rider_mounted_skirmisher: [59, 36, 42],
  role_bloodpet_melee_untrained: [60, 62, 44],
  role_camel_archer_mounted_abductor: [55, 31, 42],
  role_camel_archer_mounted_berserker: [58, 31, 41],
  role_camel_archer_mounted_duelist: [55, 34, 44],
  role_camel_archer_mounted_juggernaut: [59, 33, 44],
  role_camel_archer_mounted_reaper: [58, 36, 44],
  role_camel_archer_mounted_skirmisher: [60, 36, 42],
  role_camel_archer_mounted_untrained: [54, 40, 42],
  role_camel_archer_mounted_witch_hunter: [54, 34, 46],
  role_centaur_mounted_abductor: [43, 53, 40],
  role_centaur_mounted_berserker: [52, 48, 42],
  role_centaur_mounted_duelist: [47, 45, 40],
  role_centaur_mounted_juggernaut: [51, 42, 40],
  role_centaur_mounted_melee_untrained: [66, 35, 43],
  role_centaur_mounted_melee_witch_hunter: [54, 41, 48],
  role_centaur_mounted_reaper: [46, 49, 40],
  role_centaur_mounted_skirmisher: [50, 44, 41],
  role_centaur_mounted_untrained: [72, 41, 43],
  role_centaur_mounted_witch_hunter: [47, 44, 44],
  role_chariot_mounted_melee_untrained: [43, 53, 40],
  role_dark_elf_adept_untrained: [62, 51, 51],
  role_dark_elf_archer_fusillade: [39, 54, 44],
  role_dark_elf_archer_harpoonist: [43, 54, 42],
  role_dark_elf_archer_marksman: [44, 54, 44],
  role_dark_elf_archer_skirmisher: [55, 55, 42],
  role_dark_elf_archer_untrained: [64, 58, 44],
  role_dark_elf_archer_witch_hunter: [44, 51, 46],
  role_dark_elf_assassin_untrained: [66, 57, 46],
  role_dark_elf_crossbow_untrained: [55, 55, 46],
  role_dark_elf_healer_bulwark: [45, 51, 43],
  role_dark_elf_healer_duelist: [47, 51, 42],
  role_dark_elf_healer_juggernaut: [41, 50, 46],
  role_dark_elf_healer_physician: [47, 55, 44],
  role_dark_elf_healer_pikeman: [36, 51, 42],
  role_dark_elf_healer_untrained: [57, 58, 45],
  role_dark_elf_healer_witch_hunter: [46, 51, 46],
  role_dark_elf_melee_berserker: [52, 54, 48],
  role_dark_elf_melee_breacher: [46, 52, 45],
  role_dark_elf_melee_bulwark: [54, 55, 46],
  role_dark_elf_melee_duelist: [49, 54, 45],
  role_dark_elf_melee_juggernaut: [52, 52, 46],
  role_dark_elf_melee_mauler: [38, 53, 42],
  role_dark_elf_melee_pikeman: [39, 54, 45],
  role_dark_elf_melee_untrained: [60, 56, 47],
  role_dark_elf_melee_witch_hunter: [46, 51, 48],
  role_dark_elf_militia_untrained: [59, 57, 44],
  role_dark_elf_mounted_abductor: [39, 49, 40],
  role_dark_elf_mounted_berserker: [44, 41, 42],
  role_dark_elf_mounted_duelist: [41, 45, 40],
  role_dark_elf_mounted_juggernaut: [45, 41, 40],
  role_dark_elf_mounted_melee_untrained: [60, 40, 43],
  role_dark_elf_mounted_melee_witch_hunter: [48, 41, 48],
  role_dark_elf_mounted_reaper: [39, 52, 40],
  role_dark_elf_mounted_skirmisher: [45, 42, 41],
  role_dark_elf_mounted_untrained: [61, 40, 43],
  role_dark_elf_mounted_witch_hunter: [43, 44, 44],
  role_dark_elf_mystic_untrained: [68, 57, 45],
  role_dark_elf_paladin_bulwark: [42, 51, 44],
  role_dark_elf_paladin_duelist: [45, 50, 44],
  role_dark_elf_paladin_juggernaut: [40, 50, 44],
  role_dark_elf_paladin_pikeman: [39, 50, 44],
  role_dark_elf_paladin_untrained: [60, 55, 46],
  role_dark_elf_paladin_witch_hunter: [49, 53, 46],
  role_dark_elf_phalanx_untrained: [59, 51, 47],
  role_dark_elf_recon_abductor: [35, 54, 44],
  role_dark_elf_recon_duelist: [55, 54, 46],
  role_dark_elf_recon_marksman: [40, 52, 42],
  role_dark_elf_recon_reaper: [37, 55, 42],
  role_dark_elf_recon_skirmisher: [47, 55, 42],
  role_dark_elf_recon_untrained: [68, 57, 48],
  role_dark_elf_recon_witch_hunter: [46, 51, 46],
  role_dark_elf_slinger_untrained: [60, 60, 48],
  role_dark_elf_warrior_untrained: [62, 60, 48],
  role_dawn_knight_paladin_untrained: [58, 39, 38],
  role_dawnbringer_archer_untrained: [61, 57, 45],
  role_demon_adept_untrained: [57, 52, 53],
  role_demon_archer_fusillade: [42, 53, 44],
  role_demon_archer_harpoonist: [44, 52, 42],
  role_demon_archer_marksman: [45, 54, 44],
  role_demon_archer_skirmisher: [55, 55, 42],
  role_demon_archer_untrained: [62, 56, 45],
  role_demon_archer_witch_hunter: [45, 51, 46],
  role_demon_assassin_untrained: [62, 53, 51],
  role_demon_axeman_untrained: [55, 55, 46],
  role_demon_crossbow_untrained: [51, 56, 48],
  role_demon_healer_bulwark: [46, 51, 43],
  role_demon_healer_duelist: [49, 49, 42],
  role_demon_healer_juggernaut: [43, 51, 46],
  role_demon_healer_physician: [46, 53, 44],
  role_demon_healer_pikeman: [38, 50, 42],
  role_demon_healer_untrained: [56, 55, 49],
  role_demon_healer_witch_hunter: [46, 52, 46],
  role_demon_imp_untrained: [56, 71, 44],
  role_demon_melee_berserker: [52, 52, 48],
  role_demon_melee_breacher: [45, 51, 45],
  role_demon_melee_bulwark: [52, 52, 46],
  role_demon_melee_duelist: [54, 52, 45],
  role_demon_melee_juggernaut: [51, 51, 46],
  role_demon_melee_mauler: [40, 51, 42],
  role_demon_melee_pikeman: [38, 54, 45],
  role_demon_melee_untrained: [61, 53, 48],
  role_demon_melee_witch_hunter: [46, 51, 48],
  role_demon_militia_untrained: [55, 55, 47],
  role_demon_mounted_abductor: [40, 44, 40],
  role_demon_mounted_berserker: [47, 41, 42],
  role_demon_mounted_duelist: [45, 45, 40],
  role_demon_mounted_juggernaut: [45, 43, 40],
  role_demon_mounted_melee_untrained: [62, 35, 44],
  role_demon_mounted_melee_witch_hunter: [49, 41, 48],
  role_demon_mounted_reaper: [42, 42, 40],
  role_demon_mounted_skirmisher: [44, 42, 41],
  role_demon_mounted_untrained: [63, 36, 43],
  role_demon_mounted_witch_hunter: [45, 43, 44],
  role_demon_mystic_untrained: [64, 54, 47],
  role_demon_paladin_bulwark: [43, 49, 44],
  role_demon_paladin_duelist: [46, 49, 44],
  role_demon_paladin_juggernaut: [43, 49, 44],
  role_demon_paladin_pikeman: [44, 49, 44],
  role_demon_paladin_untrained: [62, 54, 48],
  role_demon_paladin_witch_hunter: [49, 51, 46],
  role_demon_phalanx_untrained: [57, 55, 49],
  role_demon_recon_abductor: [36, 52, 44],
  role_demon_recon_duelist: [56, 63, 46],
  role_demon_recon_marksman: [46, 51, 42],
  role_demon_recon_reaper: [38, 53, 42],
  role_demon_recon_skirmisher: [48, 53, 42],
  role_demon_recon_untrained: [63, 56, 47],
  role_demon_recon_witch_hunter: [46, 50, 46],
  role_demon_slinger_untrained: [58, 59, 47],
  role_demon_warrior_untrained: [59, 58, 46],
  role_dwarf_adept_untrained: [59, 64, 49],
  role_dwarf_archer_fusillade: [42, 65, 44],
  role_dwarf_archer_harpoonist: [45, 65, 42],
  role_dwarf_archer_marksman: [49, 65, 44],
  role_dwarf_archer_skirmisher: [55, 65, 42],
  role_dwarf_archer_untrained: [59, 68, 45],
  role_dwarf_archer_witch_hunter: [46, 62, 46],
  role_dwarf_arquebus_untrained: [51, 66, 46],
  role_dwarf_assassin_untrained: [60, 67, 46],
  role_dwarf_axeman_untrained: [56, 66, 46],
  role_dwarf_crossbow_untrained: [55, 66, 46],
  role_dwarf_healer_bulwark: [48, 59, 43],
  role_dwarf_healer_duelist: [50, 59, 42],
  role_dwarf_healer_juggernaut: [44, 59, 46],
  role_dwarf_healer_physician: [48, 65, 44],
  role_dwarf_healer_pikeman: [39, 59, 42],
  role_dwarf_healer_untrained: [56, 67, 48],
  role_dwarf_healer_witch_hunter: [45, 61, 46],
  role_dwarf_melee_berserker: [52, 65, 48],
  role_dwarf_melee_breacher: [47, 65, 45],
  role_dwarf_melee_bulwark: [53, 65, 46],
  role_dwarf_melee_duelist: [53, 65, 45],
  role_dwarf_melee_juggernaut: [54, 65, 46],
  role_dwarf_melee_mauler: [42, 65, 42],
  role_dwarf_melee_pikeman: [42, 65, 45],
  role_dwarf_melee_untrained: [59, 65, 47],
  role_dwarf_melee_witch_hunter: [46, 60, 46],
  role_dwarf_militia_untrained: [56, 71, 47],
  role_dwarf_mounted_abductor: [41, 51, 40],
  role_dwarf_mounted_berserker: [48, 54, 42],
  role_dwarf_mounted_duelist: [43, 49, 40],
  role_dwarf_mounted_juggernaut: [43, 49, 40],
  role_dwarf_mounted_melee_untrained: [56, 45, 44],
  role_dwarf_mounted_melee_witch_hunter: [43, 48, 46],
  role_dwarf_mounted_reaper: [41, 53, 40],
  role_dwarf_mounted_skirmisher: [45, 49, 41],
  role_dwarf_mounted_untrained: [57, 47, 45],
  role_dwarf_mounted_witch_hunter: [43, 49, 44],
  role_dwarf_mystic_untrained: [66, 69, 47],
  role_dwarf_paladin_bulwark: [44, 59, 44],
  role_dwarf_paladin_duelist: [47, 59, 44],
  role_dwarf_paladin_juggernaut: [41, 59, 44],
  role_dwarf_paladin_pikeman: [44, 59, 44],
  role_dwarf_paladin_untrained: [57, 65, 49],
  role_dwarf_paladin_witch_hunter: [46, 62, 46],
  role_dwarf_phalanx_untrained: [58, 65, 47],
  role_dwarf_recon_abductor: [42, 65, 44],
  role_dwarf_recon_duelist: [59, 71, 46],
  role_dwarf_recon_marksman: [47, 64, 42],
  role_dwarf_recon_reaper: [41, 65, 42],
  role_dwarf_recon_skirmisher: [50, 65, 42],
  role_dwarf_recon_untrained: [63, 69, 46],
  role_dwarf_recon_witch_hunter: [47, 61, 46],
  role_dwarf_slinger_untrained: [57, 72, 46],
  role_dwarf_warrior_untrained: [61, 71, 47],
  role_elf_adept_untrained: [62, 52, 51],
  role_elf_archer_fusillade: [40, 54, 44],
  role_elf_archer_harpoonist: [42, 54, 42],
  role_elf_archer_marksman: [45, 55, 44],
  role_elf_archer_skirmisher: [54, 55, 42],
  role_elf_archer_untrained: [62, 56, 44],
  role_elf_archer_witch_hunter: [45, 52, 46],
  role_elf_assassin_untrained: [64, 57, 47],
  role_elf_healer_bulwark: [48, 53, 43],
  role_elf_healer_duelist: [48, 52, 42],
  role_elf_healer_juggernaut: [44, 54, 46],
  role_elf_healer_physician: [47, 55, 44],
  role_elf_healer_pikeman: [39, 52, 42],
  role_elf_healer_untrained: [62, 55, 49],
  role_elf_healer_witch_hunter: [46, 52, 46],
  role_elf_melee_berserker: [52, 54, 48],
  role_elf_melee_breacher: [47, 52, 45],
  role_elf_melee_bulwark: [54, 55, 46],
  role_elf_melee_duelist: [50, 55, 45],
  role_elf_melee_juggernaut: [51, 52, 46],
  role_elf_melee_mauler: [40, 54, 42],
  role_elf_melee_pikeman: [39, 54, 45],
  role_elf_melee_untrained: [63, 55, 47],
  role_elf_melee_witch_hunter: [46, 51, 48],
  role_elf_militia_untrained: [61, 57, 44],
  role_elf_mounted_abductor: [41, 45, 40],
  role_elf_mounted_berserker: [44, 41, 42],
  role_elf_mounted_duelist: [45, 46, 40],
  role_elf_mounted_juggernaut: [45, 41, 40],
  role_elf_mounted_melee_untrained: [59, 38, 42],
  role_elf_mounted_melee_witch_hunter: [49, 41, 48],
  role_elf_mounted_reaper: [42, 44, 40],
  role_elf_mounted_skirmisher: [49, 41, 41],
  role_elf_mounted_untrained: [59, 39, 42],
  role_elf_mounted_witch_hunter: [45, 46, 44],
  role_elf_mystic_untrained: [66, 57, 48],
  role_elf_paladin_bulwark: [44, 53, 44],
  role_elf_paladin_duelist: [47, 53, 44],
  role_elf_paladin_juggernaut: [43, 52, 44],
  role_elf_paladin_pikeman: [44, 52, 44],
  role_elf_paladin_untrained: [60, 55, 46],
  role_elf_paladin_witch_hunter: [50, 54, 46],
  role_elf_phalanx_untrained: [62, 51, 48],
  role_elf_recon_abductor: [38, 55, 44],
  role_elf_recon_duelist: [60, 64, 46],
  role_elf_recon_marksman: [46, 54, 42],
  role_elf_recon_reaper: [38, 55, 42],
  role_elf_recon_skirmisher: [49, 56, 42],
  role_elf_recon_untrained: [66, 57, 47],
  role_elf_recon_witch_hunter: [45, 51, 46],
  role_elf_slinger_untrained: [62, 58, 45],
  role_elf_warrior_untrained: [64, 59, 48],
  role_fawn_recon_untrained: [56, 66, 46],
  role_female_angel_melee_berserker: [58, 61, 52],
  role_female_angel_melee_breacher: [66, 63, 49],
  role_female_angel_melee_bulwark: [62, 66, 50],
  role_female_angel_melee_duelist: [59, 62, 49],
  role_female_angel_melee_juggernaut: [61, 60, 50],
  role_female_angel_melee_mauler: [56, 65, 48],
  role_female_angel_melee_pikeman: [63, 61, 53],
  role_female_angel_melee_untrained: [68, 61, 52],
  role_female_angel_melee_witch_hunter: [61, 63, 65],
  role_female_angel_mounted_abductor: [57, 54, 43],
  role_female_angel_mounted_berserker: [63, 48, 45],
  role_female_angel_mounted_duelist: [55, 52, 43],
  role_female_angel_mounted_juggernaut: [55, 50, 46],
  role_female_angel_mounted_melee_untrained: [68, 47, 46],
  role_female_angel_mounted_melee_witch_hunter: [58, 55, 60],
  role_female_angel_mounted_reaper: [58, 48, 43],
  role_female_angel_mounted_skirmisher: [52, 49, 44],
  role_female_angel_mounted_untrained: [66, 46, 45],
  role_female_angel_mounted_witch_hunter: [55, 53, 48],
  role_female_angel_paladin_bulwark: [63, 58, 48],
  role_female_angel_paladin_duelist: [53, 58, 48],
  role_female_angel_paladin_juggernaut: [63, 59, 48],
  role_female_angel_paladin_pikeman: [69, 58, 48],
  role_female_angel_paladin_untrained: [68, 59, 48],
  role_female_angel_paladin_witch_hunter: [59, 60, 50],
  role_female_angel_recon_abductor: [61, 63, 48],
  role_female_angel_recon_duelist: [68, 68, 50],
  role_female_angel_recon_marksman: [56, 64, 45],
  role_female_angel_recon_reaper: [60, 66, 45],
  role_female_angel_recon_skirmisher: [55, 61, 45],
  role_female_angel_recon_untrained: [74, 65, 48],
  role_female_angel_recon_witch_hunter: [58, 61, 50],
  role_female_azer_melee_untrained: [61, 66, 51],
  role_female_balor_melee_berserker: [81, 50, 60],
  role_female_balor_melee_breacher: [72, 54, 59],
  role_female_balor_melee_bulwark: [78, 48, 58],
  role_female_balor_melee_duelist: [80, 52, 62],
  role_female_balor_melee_juggernaut: [82, 48, 58],
  role_female_balor_melee_mauler: [74, 53, 60],
  role_female_balor_melee_pikeman: [72, 55, 59],
  role_female_balor_melee_untrained: [67, 50, 54],
  role_female_balor_melee_witch_hunter: [75, 53, 68],
  role_female_beastman_melee_berserker: [70, 56, 52],
  role_female_beastman_melee_breacher: [52, 58, 49],
  role_female_beastman_melee_bulwark: [64, 60, 50],
  role_female_beastman_melee_duelist: [59, 59, 49],
  role_female_beastman_melee_juggernaut: [64, 57, 50],
  role_female_beastman_melee_mauler: [61, 58, 45],
  role_female_beastman_melee_pikeman: [60, 56, 49],
  role_female_beastman_melee_untrained: [64, 58, 50],
  role_female_beastman_melee_witch_hunter: [54, 57, 52],
  role_female_bison_rider_mounted_abductor: [59, 39, 44],
  role_female_bison_rider_mounted_berserker: [62, 32, 46],
  role_female_bison_rider_mounted_duelist: [60, 47, 48],
  role_female_bison_rider_mounted_juggernaut: [65, 39, 48],
  role_female_bison_rider_mounted_melee_untrained: [60, 38, 46],
  role_female_bison_rider_mounted_melee_witch_hunter: [62, 41, 51],
  role_female_bison_rider_mounted_reaper: [61, 44, 45],
  role_female_bison_rider_mounted_skirmisher: [63, 40, 45],
  role_female_bloodpet_melee_untrained: [66, 64, 48],
  role_female_camel_archer_mounted_abductor: [61, 39, 45],
  role_female_camel_archer_mounted_berserker: [65, 37, 44],
  role_female_camel_archer_mounted_duelist: [63, 43, 48],
  role_female_camel_archer_mounted_juggernaut: [68, 40, 48],
  role_female_camel_archer_mounted_reaper: [65, 43, 48],
  role_female_camel_archer_mounted_skirmisher: [65, 41, 45],
  role_female_camel_archer_mounted_untrained: [60, 42, 45],
  role_female_camel_archer_mounted_witch_hunter: [59, 41, 50],
  role_female_centaur_mounted_abductor: [61, 61, 43],
  role_female_centaur_mounted_berserker: [59, 55, 45],
  role_female_centaur_mounted_duelist: [65, 53, 45],
  role_female_centaur_mounted_juggernaut: [59, 48, 45],
  role_female_centaur_mounted_melee_untrained: [69, 38, 46],
  role_female_centaur_mounted_melee_witch_hunter: [58, 48, 52],
  role_female_centaur_mounted_reaper: [61, 56, 43],
  role_female_centaur_mounted_skirmisher: [67, 48, 44],
  role_female_centaur_mounted_untrained: [77, 44, 46],
  role_female_centaur_mounted_witch_hunter: [59, 51, 52],
  role_female_chariot_mounted_melee_untrained: [52, 58, 43],
  role_female_dark_elf_adept_untrained: [66, 55, 58],
  role_female_dark_elf_archer_fusillade: [42, 59, 51],
  role_female_dark_elf_archer_harpoonist: [47, 59, 48],
  role_female_dark_elf_archer_marksman: [48, 57, 51],
  role_female_dark_elf_archer_skirmisher: [58, 59, 48],
  role_female_dark_elf_archer_untrained: [66, 59, 52],
  role_female_dark_elf_archer_witch_hunter: [48, 57, 52],
  role_female_dark_elf_assassin_untrained: [69, 62, 53],
  role_female_dark_elf_crossbow_untrained: [60, 61, 53],
  role_female_dark_elf_healer_bulwark: [58, 57, 48],
  role_female_dark_elf_healer_duelist: [49, 55, 48],
  role_female_dark_elf_healer_juggernaut: [56, 54, 52],
  role_female_dark_elf_healer_physician: [51, 58, 51],
  role_female_dark_elf_healer_pikeman: [40, 54, 48],
  role_female_dark_elf_healer_untrained: [61, 63, 51],
  role_female_dark_elf_healer_witch_hunter: [53, 54, 53],
  role_female_dark_elf_melee_berserker: [70, 59, 55],
  role_female_dark_elf_melee_breacher: [51, 58, 51],
  role_female_dark_elf_melee_bulwark: [62, 60, 52],
  role_female_dark_elf_melee_duelist: [53, 61, 51],
  role_female_dark_elf_melee_juggernaut: [57, 61, 53],
  role_female_dark_elf_melee_mauler: [39, 56, 45],
  role_female_dark_elf_melee_pikeman: [42, 59, 49],
  role_female_dark_elf_melee_untrained: [64, 59, 54],
  role_female_dark_elf_melee_witch_hunter: [49, 61, 52],
  role_female_dark_elf_militia_untrained: [63, 61, 51],
  role_female_dark_elf_mounted_abductor: [55, 52, 45],
  role_female_dark_elf_mounted_berserker: [58, 44, 48],
  role_female_dark_elf_mounted_duelist: [43, 51, 45],
  role_female_dark_elf_mounted_juggernaut: [46, 44, 43],
  role_female_dark_elf_mounted_melee_untrained: [65, 42, 46],
  role_female_dark_elf_mounted_melee_witch_hunter: [51, 46, 52],
  role_female_dark_elf_mounted_reaper: [53, 53, 45],
  role_female_dark_elf_mounted_skirmisher: [60, 46, 47],
  role_female_dark_elf_mounted_untrained: [69, 48, 49],
  role_female_dark_elf_mounted_witch_hunter: [58, 50, 50],
  role_female_dark_elf_mystic_untrained: [74, 58, 52],
  role_female_dark_elf_paladin_bulwark: [48, 58, 51],
  role_female_dark_elf_paladin_duelist: [46, 52, 51],
  role_female_dark_elf_paladin_juggernaut: [52, 54, 51],
  role_female_dark_elf_paladin_pikeman: [42, 56, 51],
  role_female_dark_elf_paladin_untrained: [64, 58, 53],
  role_female_dark_elf_paladin_witch_hunter: [52, 56, 54],
  role_female_dark_elf_phalanx_untrained: [66, 55, 54],
  role_female_dark_elf_recon_abductor: [48, 57, 52],
  role_female_dark_elf_recon_duelist: [58, 57, 53],
  role_female_dark_elf_recon_marksman: [53, 56, 48],
  role_female_dark_elf_recon_reaper: [50, 59, 48],
  role_female_dark_elf_recon_skirmisher: [52, 59, 48],
  role_female_dark_elf_recon_untrained: [75, 60, 56],
  role_female_dark_elf_recon_witch_hunter: [50, 58, 53],
  role_female_dark_elf_slinger_untrained: [65, 65, 55],
  role_female_dark_elf_warrior_untrained: [65, 63, 52],
  role_female_dawn_knight_paladin_untrained: [60, 46, 41],
  role_female_dawnbringer_archer_untrained: [65, 63, 49],
  role_female_demon_adept_untrained: [62, 55, 57],
  role_female_demon_archer_fusillade: [53, 59, 48],
  role_female_demon_archer_harpoonist: [58, 57, 45],
  role_female_demon_archer_marksman: [51, 59, 48],
  role_female_demon_archer_skirmisher: [59, 63, 45],
  role_female_demon_archer_untrained: [64, 58, 49],
  role_female_demon_archer_witch_hunter: [46, 62, 50],
  role_female_demon_assassin_untrained: [66, 58, 55],
  role_female_demon_axeman_untrained: [56, 56, 50],
  role_female_demon_crossbow_untrained: [54, 59, 52],
  role_female_demon_healer_bulwark: [59, 57, 46],
  role_female_demon_healer_duelist: [62, 57, 45],
  role_female_demon_healer_juggernaut: [46, 57, 50],
  role_female_demon_healer_physician: [48, 60, 48],
  role_female_demon_healer_pikeman: [50, 53, 45],
  role_female_demon_healer_untrained: [63, 57, 53],
  role_female_demon_healer_witch_hunter: [48, 58, 50],
  role_female_demon_imp_untrained: [55, 71, 45],
  role_female_demon_melee_berserker: [55, 58, 52],
  role_female_demon_melee_breacher: [59, 56, 49],
  role_female_demon_melee_bulwark: [59, 61, 50],
  role_female_demon_melee_duelist: [57, 60, 49],
  role_female_demon_melee_juggernaut: [55, 59, 50],
  role_female_demon_melee_mauler: [42, 57, 45],
  role_female_demon_melee_pikeman: [39, 60, 49],
  role_female_demon_melee_untrained: [67, 56, 52],
  role_female_demon_melee_witch_hunter: [50, 62, 52],
  role_female_demon_militia_untrained: [58, 59, 51],
  role_female_demon_mounted_abductor: [54, 48, 43],
  role_female_demon_mounted_berserker: [61, 45, 45],
  role_female_demon_mounted_duelist: [46, 51, 43],
  role_female_demon_mounted_juggernaut: [46, 51, 43],
  role_female_demon_mounted_melee_untrained: [65, 42, 48],
  role_female_demon_mounted_melee_witch_hunter: [52, 47, 52],
  role_female_demon_mounted_reaper: [56, 47, 43],
  role_female_demon_mounted_skirmisher: [56, 48, 44],
  role_female_demon_mounted_untrained: [66, 41, 46],
  role_female_demon_mounted_witch_hunter: [49, 48, 48],
  role_female_demon_mystic_untrained: [69, 58, 51],
  role_female_demon_paladin_bulwark: [51, 56, 48],
  role_female_demon_paladin_duelist: [52, 57, 48],
  role_female_demon_paladin_juggernaut: [59, 56, 48],
  role_female_demon_paladin_pikeman: [51, 56, 48],
  role_female_demon_paladin_untrained: [62, 55, 52],
  role_female_demon_paladin_witch_hunter: [55, 60, 50],
  role_female_demon_phalanx_untrained: [59, 59, 53],
  role_female_demon_recon_abductor: [50, 59, 48],
  role_female_demon_recon_duelist: [61, 65, 50],
  role_female_demon_recon_marksman: [59, 55, 45],
  role_female_demon_recon_reaper: [51, 58, 45],
  role_female_demon_recon_skirmisher: [53, 60, 45],
  role_female_demon_recon_untrained: [67, 59, 51],
  role_female_demon_recon_witch_hunter: [53, 59, 50],
  role_female_demon_slinger_untrained: [60, 65, 51],
  role_female_demon_warrior_untrained: [60, 61, 50],
  role_female_dwarf_adept_untrained: [61, 65, 53],
  role_female_dwarf_archer_fusillade: [43, 71, 48],
  role_female_dwarf_archer_harpoonist: [49, 76, 45],
  role_female_dwarf_archer_marksman: [52, 72, 48],
  role_female_dwarf_archer_skirmisher: [59, 69, 45],
  role_female_dwarf_archer_untrained: [64, 70, 49],
  role_female_dwarf_archer_witch_hunter: [49, 68, 50],
  role_female_dwarf_arquebus_untrained: [51, 72, 50],
  role_female_dwarf_assassin_untrained: [65, 70, 50],
  role_female_dwarf_axeman_untrained: [58, 69, 50],
  role_female_dwarf_crossbow_untrained: [58, 70, 50],
  role_female_dwarf_healer_bulwark: [51, 66, 46],
  role_female_dwarf_healer_duelist: [51, 63, 45],
  role_female_dwarf_healer_juggernaut: [45, 65, 50],
  role_female_dwarf_healer_physician: [50, 72, 48],
  role_female_dwarf_healer_pikeman: [40, 65, 45],
  role_female_dwarf_healer_untrained: [58, 68, 52],
  role_female_dwarf_healer_witch_hunter: [46, 70, 50],
  role_female_dwarf_melee_berserker: [54, 70, 52],
  role_female_dwarf_melee_breacher: [54, 68, 49],
  role_female_dwarf_melee_bulwark: [58, 70, 50],
  role_female_dwarf_melee_duelist: [55, 67, 49],
  role_female_dwarf_melee_juggernaut: [62, 70, 50],
  role_female_dwarf_melee_mauler: [44, 69, 45],
  role_female_dwarf_melee_pikeman: [47, 70, 49],
  role_female_dwarf_melee_untrained: [62, 71, 51],
  role_female_dwarf_melee_witch_hunter: [49, 63, 50],
  role_female_dwarf_militia_untrained: [56, 76, 51],
  role_female_dwarf_mounted_abductor: [54, 58, 43],
  role_female_dwarf_mounted_berserker: [52, 58, 45],
  role_female_dwarf_mounted_duelist: [45, 55, 43],
  role_female_dwarf_mounted_juggernaut: [56, 53, 43],
  role_female_dwarf_mounted_melee_untrained: [58, 52, 48],
  role_female_dwarf_mounted_melee_witch_hunter: [41, 56, 50],
  role_female_dwarf_mounted_reaper: [52, 58, 43],
  role_female_dwarf_mounted_skirmisher: [57, 55, 44],
  role_female_dwarf_mounted_untrained: [61, 53, 49],
  role_female_dwarf_mounted_witch_hunter: [44, 52, 48],
  role_female_dwarf_mystic_untrained: [68, 74, 51],
  role_female_dwarf_paladin_bulwark: [45, 65, 48],
  role_female_dwarf_paladin_duelist: [51, 66, 48],
  role_female_dwarf_paladin_juggernaut: [45, 65, 48],
  role_female_dwarf_paladin_pikeman: [46, 66, 48],
  role_female_dwarf_paladin_untrained: [61, 71, 53],
  role_female_dwarf_paladin_witch_hunter: [48, 68, 50],
  role_female_dwarf_phalanx_untrained: [62, 72, 51],
  role_female_dwarf_recon_abductor: [42, 72, 48],
  role_female_dwarf_recon_duelist: [65, 75, 50],
  role_female_dwarf_recon_marksman: [51, 68, 45],
  role_female_dwarf_recon_reaper: [44, 69, 45],
  role_female_dwarf_recon_skirmisher: [55, 69, 45],
  role_female_dwarf_recon_untrained: [64, 72, 50],
  role_female_dwarf_recon_witch_hunter: [48, 72, 50],
  role_female_dwarf_slinger_untrained: [56, 79, 50],
  role_female_dwarf_warrior_untrained: [64, 73, 51],
  role_female_elf_adept_untrained: [69, 56, 59],
  role_female_elf_archer_fusillade: [43, 56, 52],
  role_female_elf_archer_harpoonist: [46, 55, 48],
  role_female_elf_archer_marksman: [49, 57, 52],
  role_female_elf_archer_skirmisher: [58, 56, 48],
  role_female_elf_archer_untrained: [69, 57, 52],
  role_female_elf_archer_witch_hunter: [49, 57, 53],
  role_female_elf_assassin_untrained: [71, 58, 55],
  role_female_elf_healer_bulwark: [54, 58, 49],
  role_female_elf_healer_duelist: [49, 55, 48],
  role_female_elf_healer_juggernaut: [46, 59, 53],
  role_female_elf_healer_physician: [51, 61, 51],
  role_female_elf_healer_pikeman: [41, 53, 48],
  role_female_elf_healer_untrained: [69, 58, 57],
  role_female_elf_healer_witch_hunter: [51, 56, 53],
  role_female_elf_melee_berserker: [55, 58, 55],
  role_female_elf_melee_breacher: [51, 59, 52],
  role_female_elf_melee_bulwark: [60, 58, 53],
  role_female_elf_melee_duelist: [56, 61, 52],
  role_female_elf_melee_juggernaut: [59, 58, 53],
  role_female_elf_melee_mauler: [42, 59, 48],
  role_female_elf_melee_pikeman: [45, 60, 52],
  role_female_elf_melee_untrained: [69, 56, 55],
  role_female_elf_melee_witch_hunter: [52, 59, 56],
  role_female_elf_militia_untrained: [67, 58, 52],
  role_female_elf_mounted_abductor: [56, 51, 45],
  role_female_elf_mounted_berserker: [50, 46, 48],
  role_female_elf_mounted_duelist: [48, 53, 46],
  role_female_elf_mounted_juggernaut: [47, 45, 45],
  role_female_elf_mounted_melee_untrained: [64, 42, 48],
  role_female_elf_mounted_melee_witch_hunter: [55, 48, 55],
  role_female_elf_mounted_reaper: [44, 48, 45],
  role_female_elf_mounted_skirmisher: [52, 44, 47],
  role_female_elf_mounted_untrained: [62, 40, 48],
  role_female_elf_mounted_witch_hunter: [48, 53, 48],
  role_female_elf_mystic_untrained: [73, 58, 56],
  role_female_elf_paladin_bulwark: [50, 60, 51],
  role_female_elf_paladin_duelist: [53, 60, 50],
  role_female_elf_paladin_juggernaut: [47, 59, 51],
  role_female_elf_paladin_pikeman: [48, 57, 52],
  role_female_elf_paladin_untrained: [66, 56, 54],
  role_female_elf_paladin_witch_hunter: [53, 59, 53],
  role_female_elf_phalanx_untrained: [67, 56, 56],
  role_female_elf_recon_abductor: [42, 60, 51],
  role_female_elf_recon_duelist: [64, 70, 53],
  role_female_elf_recon_marksman: [49, 60, 48],
  role_female_elf_recon_reaper: [41, 59, 48],
  role_female_elf_recon_skirmisher: [54, 60, 48],
  role_female_elf_recon_untrained: [71, 58, 55],
  role_female_elf_recon_witch_hunter: [50, 52, 53],
  role_female_elf_slinger_untrained: [67, 58, 53],
  role_female_elf_warrior_untrained: [70, 61, 56],
  role_female_fawn_recon_untrained: [65, 72, 50],
  role_female_flagbearer_melee_untrained: [70, 71, 46],
  role_female_freak_melee_berserker: [65, 62, 54],
  role_female_freak_melee_breacher: [62, 60, 54],
  role_female_freak_melee_bulwark: [63, 60, 52],
  role_female_freak_melee_duelist: [62, 61, 54],
  role_female_freak_melee_juggernaut: [70, 61, 54],
  role_female_freak_melee_mauler: [64, 60, 52],
  role_female_freak_melee_pikeman: [62, 63, 53],
  role_female_freak_melee_untrained: [69, 53, 54],
  role_female_freak_melee_witch_hunter: [68, 63, 57],
  role_female_frostling_archer_untrained: [68, 71, 49],
  role_female_frostling_mounted_melee_untrained: [59, 57, 45],
  role_female_frostling_recon_untrained: [63, 71, 50],
  role_female_fyrdwell_mounted_abductor: [59, 51, 45],
  role_female_fyrdwell_mounted_berserker: [59, 39, 45],
  role_female_fyrdwell_mounted_duelist: [56, 47, 49],
  role_female_fyrdwell_mounted_juggernaut: [62, 47, 45],
  role_female_fyrdwell_mounted_reaper: [59, 50, 46],
  role_female_fyrdwell_mounted_skirmisher: [61, 45, 48],
  role_female_fyrdwell_mounted_untrained: [57, 46, 46],
  role_female_fyrdwell_mounted_witch_hunter: [55, 48, 51],
  role_female_goblin_recon_untrained: [63, 77, 46],
  role_female_grigori_medic_melee_untrained: [61, 60, 52],
  role_female_gryphon_rider_mounted_melee_untrained: [66, 49, 42],
  role_female_herald_of_agares_melee_untrained: [59, 44, 55],
  role_female_host_illusionist_adept_untrained: [71, 54, 50],
  role_female_human_adept_untrained: [65, 60, 56],
  role_female_human_archer_fusillade: [43, 58, 48],
  role_female_human_archer_harpoonist: [55, 55, 45],
  role_female_human_archer_marksman: [49, 59, 48],
  role_female_human_archer_skirmisher: [58, 61, 45],
  role_female_human_archer_untrained: [64, 57, 46],
  role_female_human_archer_witch_hunter: [45, 61, 50],
  role_female_human_arquebus_untrained: [50, 56, 51],
  role_female_human_assassin_untrained: [62, 59, 51],
  role_female_human_axeman_untrained: [58, 60, 49],
  role_female_human_crossbow_untrained: [56, 57, 50],
  role_female_human_healer_bulwark: [47, 55, 46],
  role_female_human_healer_duelist: [59, 55, 45],
  role_female_human_healer_juggernaut: [42, 56, 50],
  role_female_human_healer_physician: [52, 61, 48],
  role_female_human_healer_pikeman: [50, 57, 45],
  role_female_human_healer_untrained: [69, 61, 48],
  role_female_human_healer_witch_hunter: [55, 59, 50],
  role_female_human_javelin_untrained: [63, 66, 49],
  role_female_human_melee_berserker: [52, 57, 52],
  role_female_human_melee_breacher: [48, 56, 49],
  role_female_human_melee_bulwark: [58, 61, 50],
  role_female_human_melee_duelist: [53, 60, 49],
  role_female_human_melee_juggernaut: [55, 56, 50],
  role_female_human_melee_mauler: [42, 57, 45],
  role_female_human_melee_pikeman: [42, 59, 49],
  role_female_human_melee_untrained: [60, 59, 50],
  role_female_human_melee_witch_hunter: [49, 60, 52],
  role_female_human_militia_untrained: [59, 58, 48],
  role_female_human_mounted_abductor: [54, 54, 43],
  role_female_human_mounted_berserker: [47, 47, 45],
  role_female_human_mounted_duelist: [55, 51, 43],
  role_female_human_mounted_juggernaut: [57, 44, 43],
  role_female_human_mounted_melee_untrained: [61, 43, 44],
  role_female_human_mounted_melee_witch_hunter: [63, 54, 52],
  role_female_human_mounted_reaper: [50, 56, 43],
  role_female_human_mounted_skirmisher: [46, 49, 44],
  role_female_human_mounted_untrained: [66, 46, 44],
  role_female_human_mounted_witch_hunter: [46, 53, 48],
  role_female_human_mystic_untrained: [66, 62, 48],
  role_female_human_paladin_bulwark: [46, 56, 48],
  role_female_human_paladin_duelist: [49, 56, 48],
  role_female_human_paladin_juggernaut: [54, 55, 48],
  role_female_human_paladin_pikeman: [42, 53, 48],
  role_female_human_paladin_untrained: [60, 53, 48],
  role_female_human_paladin_witch_hunter: [51, 60, 50],
  role_female_human_phalanx_untrained: [61, 60, 49],
  role_female_human_recon_abductor: [46, 60, 48],
  role_female_human_recon_duelist: [57, 55, 50],
  role_female_human_recon_marksman: [52, 56, 45],
  role_female_human_recon_reaper: [48, 59, 45],
  role_female_human_recon_skirmisher: [48, 61, 45],
  role_female_human_recon_untrained: [73, 63, 50],
  role_female_human_recon_witch_hunter: [50, 61, 50],
  role_female_human_slinger_untrained: [63, 62, 48],
  role_female_human_warrior_untrained: [60, 61, 50],
  role_female_lich_adept_untrained: [70, 51, 53],
  role_female_lizardman_assassin_untrained: [72, 63, 54],
  role_female_lizardman_healer_bulwark: [56, 57, 46],
  role_female_lizardman_healer_duelist: [67, 56, 45],
  role_female_lizardman_healer_juggernaut: [54, 58, 50],
  role_female_lizardman_healer_physician: [55, 60, 48],
  role_female_lizardman_healer_pikeman: [57, 61, 45],
  role_female_lizardman_healer_untrained: [64, 59, 52],
  role_female_lizardman_healer_witch_hunter: [60, 57, 50],
  role_female_lizardman_recon_abductor: [63, 57, 48],
  role_female_lizardman_recon_duelist: [63, 67, 50],
  role_female_lizardman_recon_marksman: [55, 63, 45],
  role_female_lizardman_recon_reaper: [51, 60, 45],
  role_female_lizardman_recon_skirmisher: [55, 59, 45],
  role_female_lizardman_recon_untrained: [75, 59, 52],
  role_female_lizardman_recon_witch_hunter: [60, 60, 50],
  role_female_mimic_melee_untrained: [63, 59, 50],
  role_female_minotaur_melee_untrained: [58, 48, 56],
  role_female_nyxkin_mounted_abductor: [65, 54, 46],
  role_female_nyxkin_mounted_berserker: [63, 41, 46],
  role_female_nyxkin_mounted_duelist: [66, 51, 49],
  role_female_nyxkin_mounted_juggernaut: [67, 46, 46],
  role_female_nyxkin_mounted_reaper: [65, 53, 46],
  role_female_nyxkin_mounted_skirmisher: [65, 45, 46],
  role_female_nyxkin_mounted_untrained: [59, 43, 46],
  role_female_nyxkin_mounted_witch_hunter: [60, 49, 51],
  role_female_ogre_melee_berserker: [68, 52, 59],
  role_female_ogre_melee_breacher: [71, 41, 60],
  role_female_ogre_melee_bulwark: [75, 46, 55],
  role_female_ogre_melee_duelist: [70, 51, 52],
  role_female_ogre_melee_juggernaut: [68, 45, 53],
  role_female_ogre_melee_mauler: [66, 52, 57],
  role_female_ogre_melee_pikeman: [66, 55, 55],
  role_female_ogre_melee_untrained: [62, 48, 54],
  role_female_ogre_melee_witch_hunter: [67, 48, 62],
  role_female_ogre_warchief_melee_berserker: [67, 44, 62],
  role_female_ogre_warchief_melee_breacher: [66, 38, 65],
  role_female_ogre_warchief_melee_bulwark: [74, 40, 60],
  role_female_ogre_warchief_melee_duelist: [69, 42, 56],
  role_female_ogre_warchief_melee_juggernaut: [76, 41, 63],
  role_female_ogre_warchief_melee_mauler: [67, 45, 58],
  role_female_ogre_warchief_melee_pikeman: [64, 41, 63],
  role_female_ogre_warchief_melee_untrained: [66, 57, 59],
  role_female_ogre_warchief_melee_witch_hunter: [67, 47, 66],
  role_female_orc_adept_untrained: [60, 54, 55],
  role_female_orc_archer_fusillade: [45, 57, 48],
  role_female_orc_archer_harpoonist: [48, 58, 45],
  role_female_orc_archer_marksman: [48, 56, 48],
  role_female_orc_archer_skirmisher: [56, 61, 45],
  role_female_orc_archer_untrained: [65, 59, 50],
  role_female_orc_archer_witch_hunter: [43, 60, 50],
  role_female_orc_assassin_untrained: [63, 64, 53],
  role_female_orc_axeman_untrained: [57, 55, 52],
  role_female_orc_crossbow_untrained: [58, 61, 51],
  role_female_orc_healer_bulwark: [47, 55, 46],
  role_female_orc_healer_duelist: [50, 56, 45],
  role_female_orc_healer_juggernaut: [47, 61, 50],
  role_female_orc_healer_physician: [47, 60, 48],
  role_female_orc_healer_pikeman: [49, 54, 45],
  role_female_orc_healer_untrained: [58, 55, 54],
  role_female_orc_healer_witch_hunter: [51, 57, 50],
  role_female_orc_melee_berserker: [54, 55, 52],
  role_female_orc_melee_breacher: [47, 59, 49],
  role_female_orc_melee_bulwark: [56, 58, 50],
  role_female_orc_melee_duelist: [55, 62, 49],
  role_female_orc_melee_juggernaut: [54, 53, 50],
  role_female_orc_melee_mauler: [42, 62, 45],
  role_female_orc_melee_pikeman: [40, 60, 49],
  role_female_orc_melee_untrained: [61, 57, 53],
  role_female_orc_melee_witch_hunter: [47, 58, 52],
  role_female_orc_militia_untrained: [55, 58, 52],
  role_female_orc_mounted_abductor: [52, 51, 43],
  role_female_orc_mounted_berserker: [45, 49, 45],
  role_female_orc_mounted_duelist: [46, 53, 43],
  role_female_orc_mounted_juggernaut: [46, 54, 43],
  role_female_orc_mounted_melee_untrained: [66, 43, 46],
  role_female_orc_mounted_melee_witch_hunter: [49, 50, 52],
  role_female_orc_mounted_reaper: [52, 45, 43],
  role_female_orc_mounted_skirmisher: [50, 54, 44],
  role_female_orc_mounted_untrained: [64, 43, 46],
  role_female_orc_mounted_witch_hunter: [46, 53, 48],
  role_female_orc_mystic_untrained: [71, 63, 53],
  role_female_orc_paladin_bulwark: [45, 55, 48],
  role_female_orc_paladin_duelist: [47, 54, 48],
  role_female_orc_paladin_juggernaut: [53, 54, 48],
  role_female_orc_paladin_pikeman: [45, 54, 48],
  role_female_orc_paladin_untrained: [63, 58, 51],
  role_female_orc_paladin_witch_hunter: [51, 56, 50],
  role_female_orc_recon_abductor: [49, 56, 48],
  role_female_orc_recon_duelist: [60, 68, 50],
  role_female_orc_recon_marksman: [51, 58, 45],
  role_female_orc_recon_reaper: [49, 56, 45],
  role_female_orc_recon_skirmisher: [51, 60, 45],
  role_female_orc_recon_untrained: [64, 63, 52],
  role_female_orc_recon_witch_hunter: [46, 62, 50],
  role_female_orc_slinger_untrained: [59, 69, 48],
  role_female_orc_warrior_untrained: [63, 62, 53],
  role_female_ratha_mounted_melee_untrained: [42, 47, 46],
  role_female_runeguard_melee_untrained: [68, 58, 44],
  role_female_satyr_recon_untrained: [62, 56, 49],
  role_female_spiderkin_recon_untrained: [73, 66, 48],
  role_female_stoneskin_ogre_melee_berserker: [70, 45, 59],
  role_female_stoneskin_ogre_melee_breacher: [67, 42, 57],
  role_female_stoneskin_ogre_melee_bulwark: [72, 42, 53],
  role_female_stoneskin_ogre_melee_duelist: [74, 50, 52],
  role_female_stoneskin_ogre_melee_juggernaut: [71, 43, 53],
  role_female_stoneskin_ogre_melee_mauler: [60, 44, 53],
  role_female_stoneskin_ogre_melee_pikeman: [63, 48, 56],
  role_female_stoneskin_ogre_melee_untrained: [68, 49, 55],
  role_female_stoneskin_ogre_melee_witch_hunter: [70, 51, 63],
  role_female_vampire_melee_berserker: [60, 64, 52],
  role_female_vampire_melee_breacher: [55, 60, 49],
  role_female_vampire_melee_bulwark: [61, 59, 50],
  role_female_vampire_melee_duelist: [58, 62, 49],
  role_female_vampire_melee_juggernaut: [61, 59, 50],
  role_female_vampire_melee_mauler: [52, 60, 45],
  role_female_vampire_melee_pikeman: [50, 62, 49],
  role_female_vampire_melee_untrained: [60, 59, 49],
  role_female_vampire_melee_witch_hunter: [50, 58, 52],
  role_female_war_elephant_mounted_melee_untrained: [44, 32, 41],
  role_female_war_tortoise_mounted_abductor: [63, 43, 46],
  role_female_war_tortoise_mounted_berserker: [60, 44, 48],
  role_female_war_tortoise_mounted_duelist: [58, 39, 48],
  role_female_war_tortoise_mounted_juggernaut: [67, 38, 46],
  role_female_war_tortoise_mounted_melee_untrained: [62, 43, 46],
  role_female_war_tortoise_mounted_melee_witch_hunter: [65, 42, 50],
  role_female_war_tortoise_mounted_reaper: [63, 43, 46],
  role_female_war_tortoise_mounted_skirmisher: [64, 44, 50],
  role_female_whisperer_healer_untrained: [71, 61, 51],
  role_female_witch_hunter_recon_untrained: [69, 63, 52],
  role_flagbearer_melee_untrained: [65, 68, 43],
  role_freak_melee_berserker: [62, 54, 50],
  role_freak_melee_breacher: [60, 57, 50],
  role_freak_melee_bulwark: [64, 54, 48],
  role_freak_melee_duelist: [62, 55, 50],
  role_freak_melee_juggernaut: [65, 55, 50],
  role_freak_melee_mauler: [61, 56, 48],
  role_freak_melee_pikeman: [58, 56, 49],
  role_freak_melee_untrained: [62, 46, 50],
  role_freak_melee_witch_hunter: [62, 55, 53],
  role_frostling_archer_untrained: [61, 66, 45],
  role_frostling_mounted_melee_untrained: [56, 51, 42],
  role_frostling_recon_untrained: [55, 65, 46],
  role_fyrdwell_mounted_abductor: [52, 45, 42],
  role_fyrdwell_mounted_berserker: [58, 34, 42],
  role_fyrdwell_mounted_duelist: [54, 40, 45],
  role_fyrdwell_mounted_juggernaut: [56, 42, 42],
  role_fyrdwell_mounted_reaper: [57, 43, 43],
  role_fyrdwell_mounted_skirmisher: [56, 39, 44],
  role_fyrdwell_mounted_untrained: [52, 41, 43],
  role_fyrdwell_mounted_witch_hunter: [52, 45, 47],
  role_goblin_recon_untrained: [56, 75, 43],
  role_grigori_medic_melee_untrained: [55, 57, 48],
  role_gryphon_rider_mounted_melee_untrained: [62, 46, 39],
  role_hellhound_recon_abductor: [74, 76, 53],
  role_hellhound_recon_duelist: [72, 74, 51],
  role_hellhound_recon_marksman: [81, 74, 55],
  role_hellhound_recon_reaper: [70, 76, 55],
  role_hellhound_recon_skirmisher: [78, 79, 52],
  role_hellhound_recon_untrained: [67, 68, 49],
  role_hellhound_recon_witch_hunter: [74, 73, 55],
  role_herald_of_agares_melee_untrained: [54, 44, 56],
  role_homunculus_adept_untrained: [63, 65, 42],
  role_host_illusionist_adept_untrained: [61, 52, 46],
  role_human_adept_untrained: [61, 56, 52],
  role_human_archer_fusillade: [39, 54, 44],
  role_human_archer_harpoonist: [43, 54, 42],
  role_human_archer_marksman: [44, 54, 44],
  role_human_archer_skirmisher: [55, 55, 42],
  role_human_archer_untrained: [63, 56, 43],
  role_human_archer_witch_hunter: [44, 51, 46],
  role_human_arquebus_untrained: [50, 55, 47],
  role_human_assassin_untrained: [59, 58, 47],
  role_human_axeman_untrained: [55, 56, 45],
  role_human_crossbow_untrained: [54, 56, 46],
  role_human_healer_bulwark: [45, 51, 43],
  role_human_healer_duelist: [47, 51, 42],
  role_human_healer_juggernaut: [41, 50, 46],
  role_human_healer_physician: [47, 55, 44],
  role_human_healer_pikeman: [36, 51, 42],
  role_human_healer_untrained: [62, 57, 44],
  role_human_healer_witch_hunter: [46, 51, 46],
  role_human_javelin_untrained: [59, 61, 45],
  role_human_melee_berserker: [52, 54, 48],
  role_human_melee_breacher: [46, 52, 45],
  role_human_melee_bulwark: [54, 55, 46],
  role_human_melee_duelist: [49, 54, 45],
  role_human_melee_juggernaut: [52, 52, 46],
  role_human_melee_mauler: [38, 53, 42],
  role_human_melee_pikeman: [39, 54, 45],
  role_human_melee_untrained: [57, 56, 46],
  role_human_melee_witch_hunter: [46, 51, 48],
  role_human_militia_untrained: [57, 57, 44],
  role_human_mounted_abductor: [39, 49, 40],
  role_human_mounted_berserker: [44, 41, 42],
  role_human_mounted_duelist: [41, 45, 40],
  role_human_mounted_juggernaut: [45, 41, 40],
  role_human_mounted_melee_untrained: [59, 40, 41],
  role_human_mounted_melee_witch_hunter: [48, 41, 48],
  role_human_mounted_reaper: [39, 52, 40],
  role_human_mounted_skirmisher: [45, 42, 41],
  role_human_mounted_untrained: [61, 39, 41],
  role_human_mounted_witch_hunter: [43, 44, 44],
  role_human_mystic_untrained: [63, 61, 44],
  role_human_paladin_bulwark: [41, 51, 44],
  role_human_paladin_duelist: [44, 50, 44],
  role_human_paladin_juggernaut: [39, 50, 44],
  role_human_paladin_pikeman: [39, 50, 44],
  role_human_paladin_untrained: [58, 52, 44],
  role_human_paladin_witch_hunter: [49, 53, 46],
  role_human_phalanx_untrained: [58, 55, 45],
  role_human_recon_abductor: [35, 54, 44],
  role_human_recon_duelist: [55, 54, 46],
  role_human_recon_marksman: [40, 52, 42],
  role_human_recon_reaper: [37, 55, 42],
  role_human_recon_skirmisher: [47, 55, 42],
  role_human_recon_untrained: [67, 57, 46],
  role_human_recon_witch_hunter: [46, 51, 46],
  role_human_slinger_untrained: [56, 59, 44],
  role_human_warrior_untrained: [58, 60, 46],
  role_ice_elemental_melee_untrained: [64, 45, 56],
  role_lich_adept_untrained: [58, 49, 46],
  role_lizardman_assassin_untrained: [66, 58, 50],
  role_lizardman_healer_bulwark: [48, 52, 43],
  role_lizardman_healer_duelist: [49, 51, 42],
  role_lizardman_healer_juggernaut: [46, 52, 46],
  role_lizardman_healer_physician: [48, 54, 44],
  role_lizardman_healer_pikeman: [42, 53, 42],
  role_lizardman_healer_untrained: [60, 55, 48],
  role_lizardman_healer_witch_hunter: [51, 52, 46],
  role_lizardman_recon_abductor: [46, 52, 44],
  role_lizardman_recon_duelist: [55, 62, 46],
  role_lizardman_recon_marksman: [49, 52, 42],
  role_lizardman_recon_reaper: [46, 55, 42],
  role_lizardman_recon_skirmisher: [49, 54, 42],
  role_lizardman_recon_untrained: [63, 56, 48],
  role_lizardman_recon_witch_hunter: [51, 53, 46],
  role_male_centaur_mounted_skirmisher: [49, 43, 44],
  role_male_centaur_mounted_untrained: [72, 40, 46],
  role_male_dawnbringer_archer_untrained: [62, 62, 49],
  role_male_frostling_archer_untrained: [66, 70, 49],
  role_male_frostling_mounted_melee_untrained: [60, 54, 45],
  role_male_frostling_recon_untrained: [58, 72, 50],
  role_male_fyrdwell_mounted_skirmisher: [53, 40, 48],
  role_male_fyrdwell_mounted_untrained: [51, 42, 46],
  role_male_host_illusionist_adept_untrained: [66, 56, 50],
  role_male_nyxkin_mounted_skirmisher: [57, 44, 46],
  role_male_nyxkin_mounted_untrained: [51, 44, 46],
  role_male_runeguard_melee_untrained: [61, 60, 44],
  role_mimic_melee_untrained: [52, 55, 46],
  role_minotaur_melee_untrained: [57, 42, 52],
  role_mistform_melee_untrained: [59, 57, 46],
  role_mobius_witch_adept_untrained: [61, 56, 46],
  role_myconid_recon_abductor: [56, 60, 59],
  role_myconid_recon_duelist: [62, 61, 61],
  role_myconid_recon_marksman: [62, 65, 59],
  role_myconid_recon_reaper: [57, 65, 60],
  role_myconid_recon_skirmisher: [63, 59, 61],
  role_myconid_recon_untrained: [58, 66, 57],
  role_myconid_recon_witch_hunter: [63, 63, 60],
  role_nyxkin_mounted_abductor: [53, 46, 43],
  role_nyxkin_mounted_berserker: [56, 38, 43],
  role_nyxkin_mounted_duelist: [57, 43, 45],
  role_nyxkin_mounted_juggernaut: [56, 41, 43],
  role_nyxkin_mounted_reaper: [56, 44, 43],
  role_nyxkin_mounted_skirmisher: [60, 41, 43],
  role_nyxkin_mounted_untrained: [52, 42, 43],
  role_nyxkin_mounted_witch_hunter: [55, 40, 47],
  role_ogre_melee_berserker: [69, 45, 55],
  role_ogre_melee_breacher: [63, 39, 56],
  role_ogre_melee_bulwark: [67, 40, 51],
  role_ogre_melee_duelist: [67, 44, 48],
  role_ogre_melee_juggernaut: [67, 37, 49],
  role_ogre_melee_mauler: [62, 41, 53],
  role_ogre_melee_pikeman: [61, 52, 51],
  role_ogre_melee_untrained: [56, 43, 50],
  role_ogre_melee_witch_hunter: [65, 42, 57],
  role_ogre_warchief_melee_berserker: [67, 39, 57],
  role_ogre_warchief_melee_breacher: [65, 34, 60],
  role_ogre_warchief_melee_bulwark: [68, 36, 56],
  role_ogre_warchief_melee_duelist: [66, 39, 52],
  role_ogre_warchief_melee_juggernaut: [68, 36, 58],
  role_ogre_warchief_melee_mauler: [65, 33, 54],
  role_ogre_warchief_melee_pikeman: [62, 36, 58],
  role_ogre_warchief_melee_untrained: [59, 45, 55],
  role_ogre_warchief_melee_witch_hunter: [65, 36, 61],
  role_orc_adept_untrained: [57, 53, 51],
  role_orc_archer_fusillade: [43, 53, 44],
  role_orc_archer_harpoonist: [44, 54, 42],
  role_orc_archer_marksman: [47, 55, 44],
  role_orc_archer_skirmisher: [56, 55, 42],
  role_orc_archer_untrained: [63, 58, 46],
  role_orc_archer_witch_hunter: [42, 50, 46],
  role_orc_assassin_untrained: [61, 60, 49],
  role_orc_axeman_untrained: [56, 54, 48],
  role_orc_crossbow_untrained: [54, 55, 47],
  role_orc_healer_bulwark: [48, 50, 43],
  role_orc_healer_duelist: [50, 50, 42],
  role_orc_healer_juggernaut: [44, 51, 46],
  role_orc_healer_physician: [46, 53, 44],
  role_orc_healer_pikeman: [38, 50, 42],
  role_orc_healer_untrained: [56, 54, 50],
  role_orc_healer_witch_hunter: [49, 51, 46],
  role_orc_melee_berserker: [53, 52, 48],
  role_orc_melee_breacher: [44, 51, 45],
  role_orc_melee_bulwark: [53, 52, 46],
  role_orc_melee_duelist: [51, 55, 45],
  role_orc_melee_juggernaut: [51, 51, 46],
  role_orc_melee_mauler: [41, 51, 42],
  role_orc_melee_pikeman: [38, 53, 45],
  role_orc_melee_untrained: [59, 53, 49],
  role_orc_melee_witch_hunter: [46, 51, 48],
  role_orc_militia_untrained: [54, 56, 48],
  role_orc_mounted_abductor: [40, 48, 40],
  role_orc_mounted_berserker: [45, 44, 42],
  role_orc_mounted_duelist: [46, 47, 40],
  role_orc_mounted_juggernaut: [45, 49, 40],
  role_orc_mounted_melee_untrained: [63, 38, 43],
  role_orc_mounted_melee_witch_hunter: [49, 41, 48],
  role_orc_mounted_reaper: [40, 42, 40],
  role_orc_mounted_skirmisher: [47, 47, 41],
  role_orc_mounted_untrained: [64, 38, 43],
  role_orc_mounted_witch_hunter: [46, 46, 44],
  role_orc_mystic_untrained: [66, 57, 49],
  role_orc_paladin_bulwark: [44, 49, 44],
  role_orc_paladin_duelist: [45, 49, 44],
  role_orc_paladin_juggernaut: [42, 48, 44],
  role_orc_paladin_pikeman: [44, 49, 44],
  role_orc_paladin_untrained: [58, 52, 47],
  role_orc_paladin_witch_hunter: [48, 52, 46],
  role_orc_recon_abductor: [36, 52, 44],
  role_orc_recon_duelist: [56, 62, 46],
  role_orc_recon_marksman: [49, 51, 42],
  role_orc_recon_reaper: [38, 53, 42],
  role_orc_recon_skirmisher: [49, 56, 42],
  role_orc_recon_untrained: [61, 61, 48],
  role_orc_recon_witch_hunter: [45, 52, 46],
  role_orc_slinger_untrained: [58, 64, 44],
  role_orc_warrior_untrained: [62, 56, 49],
  role_ratha_mounted_melee_untrained: [41, 46, 43],
  role_runeguard_melee_untrained: [60, 53, 41],
  role_satyr_recon_untrained: [56, 54, 45],
  role_spectre_melee_untrained: [58, 56, 45],
  role_spiderkin_recon_untrained: [67, 59, 44],
  role_stoneskin_ogre_melee_berserker: [65, 43, 55],
  role_stoneskin_ogre_melee_breacher: [62, 40, 53],
  role_stoneskin_ogre_melee_bulwark: [65, 34, 49],
  role_stoneskin_ogre_melee_duelist: [67, 42, 48],
  role_stoneskin_ogre_melee_juggernaut: [65, 35, 49],
  role_stoneskin_ogre_melee_mauler: [57, 36, 49],
  role_stoneskin_ogre_melee_pikeman: [59, 41, 52],
  role_stoneskin_ogre_melee_untrained: [60, 41, 51],
  role_stoneskin_ogre_melee_witch_hunter: [63, 40, 58],
  role_succubus_melee_untrained: [61, 54, 46],
  role_tar_demon_paladin_untrained: [48, 61, 47],
  role_undead_drown_untrained: [59, 59, 46],
  role_undead_melee_berserker: [52, 54, 48],
  role_undead_melee_breacher: [45, 52, 45],
  role_undead_melee_bulwark: [54, 54, 46],
  role_undead_melee_duelist: [50, 55, 45],
  role_undead_melee_juggernaut: [52, 52, 46],
  role_undead_melee_mauler: [40, 53, 42],
  role_undead_melee_pikeman: [39, 55, 45],
  role_undead_melee_untrained: [53, 51, 45],
  role_undead_melee_witch_hunter: [46, 51, 48],
  role_undead_pyre_untrained: [63, 58, 47],
  role_undead_zombie_untrained: [60, 58, 46],
  role_vampire_melee_berserker: [52, 54, 48],
  role_vampire_melee_breacher: [45, 52, 45],
  role_vampire_melee_bulwark: [52, 54, 46],
  role_vampire_melee_duelist: [51, 55, 45],
  role_vampire_melee_juggernaut: [52, 52, 46],
  role_vampire_melee_mauler: [44, 53, 42],
  role_vampire_melee_pikeman: [40, 55, 45],
  role_vampire_melee_untrained: [57, 55, 45],
  role_vampire_melee_witch_hunter: [46, 51, 48],
  role_war_elephant_mounted_melee_untrained: [44, 28, 38],
  role_war_tortoise_mounted_abductor: [59, 40, 43],
  role_war_tortoise_mounted_berserker: [59, 39, 44],
  role_war_tortoise_mounted_duelist: [55, 33, 44],
  role_war_tortoise_mounted_juggernaut: [67, 34, 43],
  role_war_tortoise_mounted_melee_untrained: [58, 40, 43],
  role_war_tortoise_mounted_melee_witch_hunter: [60, 36, 46],
  role_war_tortoise_mounted_reaper: [60, 39, 43],
  role_war_tortoise_mounted_skirmisher: [61, 41, 46],
  role_whisperer_healer_untrained: [63, 54, 47],
  role_witch_hunter_recon_untrained: [59, 56, 48],
  sand_lion: [70, 73, 48], scorpion: [47, 91, 70], seraph: [68, 43, 58], settler: [54, 55, 46],
  shaman: [45, 66, 40], siege_colossus: [82, 41, 53], sphener: [78, 44, 60], spider_queen: [74, 64, 72],
  spiderkin: [50, 58, 44], succubus: [55, 52, 49], supplies: [53, 70, 104], sylvarith: [102, 35, 53],
  taskmaster: [48, 58, 38], thrumm: [72, 48, 55], tiger: [70, 81, 44], treant: [47, 44, 57],
  treant_guard: [74, 41, 56], trebuchet: [52, 70, 99], tumtum: [46, 44, 45], verdandi: [71, 33, 53],
  war_elephant: [76, 66, 66], war_tortoise: [71, 68, 96], warrior: [51, 55, 39], werewolf: [55, 39, 46],
  wilboman: [56, 41, 54], wizard: [45, 53, 39], wolf: [75, 92, 42], wolf_pack: [67, 88, 54],
  wrath: [70, 44, 58], yvain: [55, 51, 41],
};

const HEADS = new Map();

/** Where the head of sprite `im` is: going down from its top, the first three rows whose longest
 *  run of opaque pixels is 13 or more (a raised sword, spear, staff or bow is narrower, outline
 *  and all: it is passed over), centred on the third row's run. */
function headOf(key, im) {
  let s = HEADS.get(key);
  if (s) return s;
  s = [im.width / 2, im.height * 0.38, 38];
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
        s = [Math.round(x0 + n / 2), Math.max(0, y - 3) + 20, 38];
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
  const c = document.createElement("canvas");
  c.className = `bt-head${dead ? " dead" : ""}`;
  c.style.width = `${w}px`;
  c.style.height = `${h}px`;
  c.setAttribute("aria-hidden", "true");
  figSprite(fig).then((im) => {
    if (!im) return;
    const [cx, cy, span] = PORTRAIT_FRAMES[fig.short] ?? headOf(fig.short, im);
    // Retain the source pixels at every chip size. In particular, a small report
    // portrait and a large reserve portrait should show the same face.
    const sw = Math.min(span, im.width);
    const sh = Math.min(Math.round(sw * h / w), im.height);
    const x = Math.max(0, Math.min(im.width - sw, Math.round(cx - sw / 2)));
    const y = Math.max(0, Math.min(im.height - sh, Math.round(cy - sh / 2)));
    c.width = sw;
    c.height = sh;
    const g = c.getContext("2d");
    g.imageSmoothingEnabled = false;
    if (flip !== fig.left) {
      g.translate(sw, 0);
      g.scale(-1, 1);
    }
    g.drawImage(im, x, y, sw, sh, 0, 0, sw, sh);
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
    sideBadge(model?.sides?.[side], { right, size, color, title: id.portraitTitle, civ: sideCiv(model?.sides?.[side]) }),
    h("div.bt-sidebody", roleRow, leaderRow, ...body),
  );
}
