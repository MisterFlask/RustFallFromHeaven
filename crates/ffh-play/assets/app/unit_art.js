// Recruits show their kit. Specialists show their primary. The same paint runs at sprite load
// in the portrait, isometric, HD-2D and battle caches. No per-frame pixel reads.
import { info, tname } from "./state.js";
import { POSE_WEAPONS } from "./pose_weapons.js";
import { SPRITES } from "./iso/sprites.js";
import { CIV_DYES, civDye, dyeFor, fromHsl, toHsl } from "./r3d/hd2d/civdye.js";

const UNIQUE = {
  UNIT_BEASTMAN: "beastman", UNIT_SONS_OF_ASENA: "beastman", UNIT_BATTLEMASTER: "beastman",
  UNIT_VAMPIRE: "vampire", UNIT_VAMPIRE_LORD: "vampire", UNIT_BRUJAH: "vampire",
  UNIT_OGRE: "ogre", UNIT_STONESKIN_OGRE: "stoneskin_ogre", UNIT_OGRE_WARCHIEF: "ogre_warchief",
  UNIT_BALOR: "balor", UNIT_FREAK: "freak", UNIT_HELLHOUND: "hellhound", UNIT_MYCONID: "myconid",
  UNIT_BISON_RIDER: "bison_rider", UNIT_WAR_TORTOISE: "war_tortoise",
  UNIT_CAMEL_ARCHER: "camel_archer", UNIT_FYRDWELL: "fyrdwell", UNIT_NYXKIN: "nyxkin",
};

// Before a martial primary supplies the equipment, show the unit's own kit.
// Unlisted upgrades share a class figure and keep their individual tier badges.
const RECRUIT = {
  UNIT_MILITIA: "militia", UNIT_WARRIOR: "warrior", UNIT_AXEMAN: "axeman", UNIT_PHALANX: "phalanx",
  UNIT_SLINGER: "slinger", UNIT_DWARVEN_SLINGER: "slinger", UNIT_CROSSBOWMAN: "crossbow",
  UNIT_ARQUEBUS: "arquebus", UNIT_JAVELIN_THROWER: "javelin",
  UNIT_ASSASSIN: "assassin", UNIT_SHADOW: "assassin", UNIT_DWARVEN_SHADOW: "assassin",
  UNIT_LIZARDMAN_ASSASSIN: "assassin", UNIT_GHOST: "assassin",
  UNIT_APPRENTICE: "mystic", UNIT_IMP: "imp",
  UNIT_DISEASED_CORPSE: "zombie", UNIT_PYRE_ZOMBIE: "pyre", UNIT_DROWN: "drown",
};

// Distinctive starting outfits, including units gained through spells and cards.
const RECRUIT_BODY = {
  UNIT_GOBLIN: "goblin", UNIT_GOBLIN_SCORPION_CLAN: "goblin", UNIT_GRIGORI_MEDIC: "grigori_medic",
  UNIT_FLAGBEARER: "flagbearer", UNIT_MIMIC: "mimic", UNIT_BLOODPET: "bloodpet",
  UNIT_LICH: "lich", UNIT_HOMUNCULUS: "homunculus", UNIT_HOST_ILLUSIONIST: "host_illusionist",
  UNIT_MOBIUS_WITCH: "mobius_witch", UNIT_DAWNBRINGER: "dawnbringer", UNIT_WHISPERER: "whisperer",
  UNIT_HERALD_OF_AGARES: "herald_of_agares", UNIT_RUNEGUARD: "runeguard",
};

// These bodies have one drawing. A seal continues to show their martial primary.
const ONE_FIGURE = {
  UNIT_CHARIOT: "chariot", UNIT_RATHA: "ratha", UNIT_WAR_ELEPHANT: "war_elephant",
  UNIT_FAWN: "fawn", UNIT_SATYR: "satyr", UNIT_MINOTAUR: "minotaur",
  UNIT_AZER: "azer", UNIT_ICE_ELEMENTAL: "ice_elemental", UNIT_MISTFORM: "mistform",
  UNIT_SPECTRE: "spectre", UNIT_SUCCUBUS: "succubus", UNIT_TAR_DEMON: "tar_demon",
  UNIT_FROSTLING: "frostling", UNIT_FROSTLING_ARCHER: "frostling", UNIT_FROSTLING_WOLF_RIDER: "frostling",
  UNIT_GRYPHON_RIDER: "gryphon_rider", UNIT_SPIDERKIN: "spiderkin", UNIT_DAWN_KNIGHT: "dawn_knight",
  // The card's Witch-Hunter is a unit type in its own right, even before training.
  UNIT_WITCH_HUNTER: "witch_hunter",
};

// Keep a distinctive anatomy, vehicle or mount even when its combat class is humanoid.
const ORIGINAL = new Set([
  "SLITHERKING", "CHARIOT_SCORPION_CLAN", "WAR_MACHINE",
].map((s) => "UNIT_" + s));

function roleOf(look) {
  const p = tname("PromotionType", look?.primary);
  return p?.startsWith("PROMOTION_ARCHETYPE_") ? p.slice("PROMOTION_ARCHETYPE_".length).toLowerCase() : null;
}

// Pick a counterpart only after resolving the exact kit. A missing drawing
// must never substitute another weapon, race or mount. Previews have no sex.
export function personalSprite(key, look) {
  if (!look?.sex) return key;
  const prefix = key.startsWith("unit_role_") ? "unit_role_" : "unit_";
  const variant = prefix + look.sex + "_" + key.slice(prefix.length);
  return Object.hasOwn(SPRITES, variant) ? variant : key;
}

export function roleSprite(type, look) {
  const t = info("UnitType", type);
  // A soldier who earns Hero after recruitment keeps their individual figure.
  if (!look || !t || (look.hero && !look.sex) || ORIGINAL.has(t.type)) return null;
  let cls = tname("UnitCombatType", t.unit_combat)?.replace(/^UNITCOMBAT_/, "").toLowerCase();
  // Learning a mana sphere changes spells, leaving the caster in the same outfit.
  const sphere = cls === "adept" && tname("PromotionType", look.primary)?.startsWith("PROMOTION_PRIMARY_");
  const recruit = look.primary == null || sphere;
  if (recruit && (t.no_experience || info("UnitClassType", t.class)?.world)) return null;
  const fixed = ONE_FIGURE[t.type];
  const primary = roleOf(look);
  if (!recruit && !primary) return null;
  const role = recruit || fixed ? "untrained" : primary;
  if (cls === "disciple") cls = t.healer ? "healer" : "paladin";
  // Keep the bow or crossbow on the map for mounted shooters. The replay switches to a
  // lance or blade on contact, including on a charge grounded by the terrain.
  if (cls === "mounted" && (role === "untrained" || role === "witch_hunter") &&
      !t.battle?.engage_rows?.some((row) => row.kind === "Shoot" && row.n > 0)) {
    cls = "mounted_melee";
  }
  const race = tname("PromotionType", look.race)?.replace(/^PROMOTION_/, "").toLowerCase();
  // A captured or converted unit keeps its body. The current owner supplies only the dye.
  const body = fixed ?? (recruit ? RECRUIT_BODY[t.type] : null) ?? UNIQUE[t.type] ?? race ?? "human";
  if (recruit && RECRUIT[t.type]) {
    const kit = `unit_role_${body}_${RECRUIT[t.type]}_untrained`;
    if (Object.hasOwn(SPRITES, kit)) return personalSprite(kit, look);
  }
  const key = `unit_role_${body}_${cls}_${role}`;
  return Object.hasOwn(SPRITES, key) ? personalSprite(key, look) : null;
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
  const dye = drawn ? (Object.hasOwn(CIV_DYES, civ) ? civ : null) : dyeFor(key.replace(/^unit_(female|male)_/, "unit_"), civ);
  const seal = (!drawn || key.endsWith("_untrained")) && SEALS[role] ? role : null;
  const metal = look?.metal || 0;
  if (!dye && !tier && !seal && !metal) return null;
  return withTier({ key, dye, metal, seal, drawn }, tier);
}

// A field standard can carry the mark for the whole squad. Keep the weapon
// tint, and let figures without a foot badge share one cache entry across tiers.
export function withTier(style, tier) {
  return { ...style, tier, id: [style.dye, tier, style.metal, style.seal].join("/") };
}

const METALS = [null, [27, 0.87, -0.09, "#ff9847"], [209, 0.34, 0.02, "#c5d6e8"], [179, 0.95, 0.08, "#51ffed"]];

// Idle rectangles follow each copy of the standing sprite inside a strip or
// atlas. A held combat pose fills its own PNG and can extend past both arms.
function weaponPixels(p, w, { key, metal }, pose, dx = 0, dy = 0) {
  const [hue, sat, shift] = METALS[metal];
  for (const [x0, y0, x1, y1, minBlue = 81] of POSE_WEAPONS[key]?.[pose] ?? []) {
    for (let j = y0 + dy; j < y1 + dy; j++) {
      for (let i = x0 + dx; i < x1 + dx; i++) {
        const k = (j * w + i) * 4;
        const r = p[k], g = p[k + 1], b = p[k + 2];
        // Exclude warm skin and deep outline pixels alongside the weapon.
        if (!p[k + 3] || b < minBlue || b < r - 28 || r - g > 27 || Math.max(r, g, b) - Math.min(r, g, b) > 52) continue;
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
export function drawInsignia(g, style, [left, , right, bottom], placement = "corner") {
  const { tier, metal, seal } = style;
  const rect = (color, a, b, w, h) => {
    g.fillStyle = color;
    g.fillRect(a, b, w, h);
  };
  if (tier) {
    // On the battle line, keep the badge clear of the next lane's HP bar
    // behind the fighter and the opponent's badge at a 62 px melee separation.
    const compact = placement === "battle";
    const [w, h] = compact ? [20, 18] : [26, 23];
    // HD-2D squadmates overlap at the edges. Keep each individual shield
    // directly under its fighter, even after the figure turns around.
    let x = left;
    if (compact) x = SPRITES[style.key].w / 2 + 9;
    if (placement === "squad") x = (SPRITES[style.key].w - w) / 2 - (seal ? 12 : 0);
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
    // On the battle line, put the seal by the other foot. In a squad centre
    // both marks as a pair, or just the seal when the flag carries the tier.
    let x = right - 21;
    if (placement === "battle") x = SPRITES[style.key].w / 2 - 29;
    if (placement === "squad") x = SPRITES[style.key].w / 2 + (tier ? 3 : -11);
    rect("#151220", x, bottom - 21, 21, 21);
    rect("#bd914e", x + 2, bottom - 19, 17, 17);
    rect("#432739", x + 3, bottom - 18, 15, 15);
    SEALS[seal].forEach((row, j) => {
      for (let i = 0; i < 7; i++) if (row & (64 >> i)) rect("#fff6d5", x + 4 + i * 2, bottom - 17 + j * 2, 2, 2);
    });
  }
}

// Combat uses a horizontal strip. HD-2D packs smaller frames in a 2x2 grid.
export function paintUnit(im, style, fw = im.width, fh = im.height, { battle = false, pose = null, squad = false } = {}) {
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
      if (pose) {
        weaponPixels(pixels.data, c.width, style, pose);
      } else {
        for (const [x, y] of frames) weaponPixels(pixels.data, c.width, style, "idle", x, y);
      }
    }
    if (style.dye) civDye(pixels.data, style.dye, style.drawn);
    g.putImageData(pixels, 0, 0);
  }
  const placement = !style.drawn ? "corner" : battle ? "battle" : squad ? "squad" : "corner";
  for (const [x, y] of frames) {
    g.setTransform(1, 0, 0, 1, x, y);
    drawInsignia(g, style, box, placement);
  }
  return c;
}
