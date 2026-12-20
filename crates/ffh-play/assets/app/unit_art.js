// One figure per body, combat class and primary. The same paint runs at sprite load
// in the portrait, isometric, HD-2D and battle caches. No per-frame pixel reads.
import { info, tname } from "./state.js";
import { POSE_WEAPONS } from "./pose_weapons.js";
import { SPRITES } from "./iso/sprites.js";
import { CIV_DYES, civDye, dyeFor, fromHsl, toHsl } from "./r3d/hd2d/civdye.js";

const UNIQUE = {
  UNIT_BEASTMAN: "beastman", UNIT_SONS_OF_ASENA: "beastman", UNIT_BATTLEMASTER: "beastman",
  UNIT_VAMPIRE: "vampire", UNIT_VAMPIRE_LORD: "vampire", UNIT_BRUJAH: "vampire",
};

// Keep a distinctive anatomy, vehicle or mount even when its combat class is humanoid.
const ORIGINAL = new Set([
  "HELLHOUND", "MYCONID", "SPIDERKIN", "FAWN", "SATYR", "SLITHERKING", "FREAK",
  "MINOTAUR", "OGRE", "OGRE_WARCHIEF", "STONESKIN_OGRE", "MISTFORM", "SPECTRE",
  "BALOR", "SUCCUBUS", "TAR_DEMON", "CHARIOT", "CHARIOT_SCORPION_CLAN",
  "WAR_ELEPHANT", "WAR_MACHINE", "WAR_TORTOISE", "GRYPHON_RIDER", "BISON_RIDER",
  "NYXKIN", "FYRDWELL", "CAMEL_ARCHER", "RATHA",
].map((s) => "UNIT_" + s));

function roleOf(look) {
  const p = tname("PromotionType", look?.primary);
  return p?.startsWith("PROMOTION_ARCHETYPE_") ? p.slice("PROMOTION_ARCHETYPE_".length).toLowerCase() : null;
}

export function roleSprite(type, look) {
  const role = roleOf(look);
  const t = info("UnitType", type);
  if (!role || !t || look.hero || ORIGINAL.has(t.type)) return null;
  let cls = tname("UnitCombatType", t.unit_combat)?.replace(/^UNITCOMBAT_/, "").toLowerCase();
  if (cls === "disciple") cls = t.healer ? "healer" : "paladin";
  // Horse archers can charge in front. Their other rows still call for a crossbow.
  if (cls === "mounted" && role === "witch_hunter" &&
      !t.battle?.engage_rows?.some((row) => row.kind === "Shoot" && row.n > 0)) {
    cls = "mounted_melee";
  }
  const race = tname("PromotionType", look.race)?.replace(/^PROMOTION_/, "").toLowerCase();
  // A captured or converted unit keeps its body. The current owner supplies only the dye.
  const body = UNIQUE[t.type] ?? race ?? "human";
  const key = `unit_role_${body}_${cls}_${role}`;
  return Object.hasOwn(SPRITES, key) ? key : null;
}

// A class without a role sheet keeps its figure and wears a small role seal.
// Each row is a seven-bit mask. No text, so the marks can also face left.
const SEALS = {
  juggernaut: [62, 127, 127, 73, 107, 42, 8],
  bulwark: [127, 127, 119, 119, 62, 28, 8],
  duelist: [3, 7, 14, 84, 56, 44, 64],
  mauler: [62, 127, 127, 8, 8, 8, 28],
  harpoonist: [8, 28, 62, 107, 8, 8, 8],
  abductor: [28, 20, 8, 8, 75, 73, 62],
  witch_hunter: [12, 28, 28, 62, 34, 127, 127],
  pikeman: [8, 28, 28, 8, 8, 8, 8],
  berserker: [99, 119, 127, 28, 28, 54, 99],
  marksman: [28, 34, 65, 73, 65, 34, 28],
  skirmisher: [68, 102, 51, 25, 51, 102, 68],
  reaper: [62, 127, 73, 8, 8, 8, 8],
  breacher: [3, 5, 57, 127, 57, 5, 3],
  fusillade: [0, 127, 0, 127, 0, 127, 0],
  physician: [28, 28, 127, 127, 127, 28, 28],
};

export function unitStyle(key, type, civ, look) {
  const t = info("UnitType", type);
  const role = roleOf(look);
  const drawn = key.startsWith("unit_role_");
  const tier = look && t?.unit_combat != null && t.tier > 0 ? Math.min(4, t.tier) : 0;
  const dye = drawn ? (Object.hasOwn(CIV_DYES, civ) ? civ : null) : dyeFor(key, civ);
  const seal = !drawn && SEALS[role] ? role : null;
  const metal = look?.metal || 0;
  if (!dye && !tier && !seal && !metal) return null;
  return { key, dye, tier, metal, seal, drawn, id: [dye, tier, metal, seal].join("/") };
}

// Only the silver pixels in a weapon's part of the drawing take the metal ramp.
// Coordinates are fractions of opaque bounds, allowing larger weapons and short bodies.
// The optional fifth value excludes dark pixels where a bright blade passes the hat brim.
const WEAPONS = {
  melee_juggernaut: [[0.08, 0.49, 0.4, 0.83], [0.66, 0.49, 1, 0.83]],
  melee_bulwark: [[0.44, 0.28, 1, 1]],
  melee_mauler: [[0.57, 0, 1, 0.45]],
  melee_breacher: [[0, 0.46, 1, 0.77]],
  melee_berserker: [[0, 0.06, 0.31, 0.55], [0.7, 0.06, 1, 0.55]],
  melee_witch_hunter: [[0.74, 0.15, 1, 0.53, 125]],
  melee_pikeman: [[0.67, 0, 1, 0.31]],
  melee_duelist: [[0.6, 0, 1, 0.55]],
  recon_duelist: [[0, 0.57, 0.32, 0.95], [0.7, 0.57, 1, 0.95]],
  recon_abductor: [[0.3, 0.41, 1, 1]],
  recon_reaper: [[0.24, 0, 1, 0.31]],
  recon_skirmisher: [[0, 0, 0.53, 0.29]],
  mounted_berserker: [[0, 0, 0.29, 0.38], [0.7, 0, 1, 0.38]],
  mounted_reaper: [[0.12, 0, 1, 0.32]],
  mounted_skirmisher: [[0, 0, 0.34, 0.24], [0.71, 0, 1, 0.29]],
  mounted_juggernaut: [[0.66, 0, 1, 0.44]],
  mounted_melee_witch_hunter: [[0.67, 0.07, 1, 0.38, 125]],
  archer_skirmisher: [],
  healer_physician: [],
};
const METALS = [null, [27, 0.87, -0.09, "#ff9847"], [209, 0.34, 0.02, "#c5d6e8"], [179, 0.95, 0.08, "#51ffed"]];

// Key poses are individually framed, sometimes wider than the idle strip.
// An empty list leaves a stowed weapon alone. The badge still shows the material.
function weaponRegions(key, pose, [x, y, right, bottom]) {
  if (pose) return POSE_WEAPONS[key]?.[pose] ?? [];
  const slot = key.match(/_(melee|archer|mounted|recon|healer|paladin)_.+$/)?.[0].slice(1);
  const regions = WEAPONS[slot] ?? [[0.64, 0, 1, 0.71]];
  return regions.map(([x0, y0, x1, y1, minBlue]) => [
    Math.round(x + x0 * (right - x)), Math.round(y + y0 * (bottom - y)),
    x + x1 * (right - x), y + y1 * (bottom - y), minBlue,
  ]);
}

function weaponPixels(p, w, box, { key, metal }, pose) {
  const [hue, sat, shift] = METALS[metal];
  // The smaller, hand-marked pose regions can include warm reflections on steel.
  const warmth = pose ? 28 : 9;
  for (const [x0, y0, x1, y1, minBlue = 53] of weaponRegions(key, pose, box)) {
    for (let j = y0; j < y1; j++) {
      for (let i = x0; i < x1; i++) {
        const k = (j * w + i) * 4;
        const r = p[k], g = p[k + 1], b = p[k + 2];
        if (!p[k + 3] || b < minBlue || b < r - warmth || Math.max(r, g, b) - Math.min(r, g, b) > 52) continue;
        // Keep saturated blue shadows in the cloth sample. Removing even a few
        // of them shifts the mean lightness used by civDye for the whole coat.
        if (b > r && b > g && toHsl(r, g, b)[1] >= 0.48) continue;
        p.set(fromHsl(hue, sat, Math.min(0.96, (r + g + b) / 765 + shift)), k);
      }
    }
  }
}

const TRIM = [null, "#eadcc5", "#79e5a7", "#78caff", "#ffcc4e"];

// The same little shield fits every figure. Count the bars even in monochrome.
// The separate inlay records equipment even if the weapon is stowed or obscured.
function insignia(g, style, [left, , right, bottom], compact) {
  const { tier, metal, seal } = style;
  const rect = (color, a, b, w, h) => {
    g.fillStyle = color;
    g.fillRect(a, b, w, h);
  };
  if (tier) {
    // On the battle line, keep the badge clear of the next lane's HP bar
    // behind the fighter and the opponent's badge at a 62 px melee separation.
    const x = compact ? SPRITES[style.key].w / 2 + 9 : left;
    const [w, h] = compact ? [20, 18] : [26, 23];
    const y = bottom - h;
    rect("#100d13", x, y, w, h - 3);
    rect("#100d13", x + 4, bottom - 3, w - 8, 3);
    rect(TRIM[tier], x + 2, y + 2, w - 4, h - 7);
    rect(TRIM[tier], x + 6, bottom - 5, w - 12, 3);
    rect("#161824", x + 3, y + 4, w - 6, h - 11);
    for (let i = 0; i < tier; i++) {
      if (compact) rect(TRIM[tier], x + 11 - 2 * tier + 4 * i, y + 5, 2, 5);
      else rect(TRIM[tier], x + 14 - 3 * tier + 5 * i, y + 6, 3, 8);
    }
    if (METALS[metal]) {
      rect("#14111a", x + 3, bottom - 7, w - 6, 6);
      rect(METALS[metal][3], x + 5, bottom - 6, w - 10, 4);
    }
  }
  if (seal) {
    rect("#151220", right - 21, bottom - 21, 21, 21);
    rect("#bd914e", right - 19, bottom - 19, 17, 17);
    rect("#432739", right - 18, bottom - 18, 15, 15);
    SEALS[seal].forEach((row, j) => {
      for (let i = 0; i < 7; i++) if (row & (64 >> i)) rect("#fff6d5", right - 17 + i * 2, bottom - 17 + j * 2, 2, 2);
    });
  }
}

// Combat uses a horizontal strip. HD-2D packs smaller frames in a 2x2 grid.
export function paintUnit(im, style, fw = im.width, fh = im.height, { battle = false, pose = null } = {}) {
  const c = document.createElement("canvas");
  c.width = im.width;
  c.height = im.height;
  const g = c.getContext("2d", { willReadFrequently: true });
  g.drawImage(im, 0, 0);
  const { w, h, box } = SPRITES[style.key];
  const frames = [];
  for (let y = 0; y < c.height; y += fh) {
    for (let x = 0; x < c.width; x += fw) {
      frames.push([x + Math.floor((fw - w) / 2), y + fh - h]);
    }
  }
  if (style.dye || (style.drawn && METALS[style.metal])) {
    const pixels = g.getImageData(0, 0, c.width, c.height);
    if (style.drawn && METALS[style.metal]) {
      for (const [x, y] of frames) {
        const region = [x + box[0], y + box[1], x + box[2], y + box[3]];
        weaponPixels(pixels.data, c.width, region, style, pose);
      }
    }
    if (style.dye) civDye(pixels.data, style.dye, style.drawn);
    g.putImageData(pixels, 0, 0);
  }
  for (const [x, y] of frames) {
    g.setTransform(1, 0, 0, 1, x, y);
    insignia(g, style, box, battle && style.drawn);
  }
  return c;
}
