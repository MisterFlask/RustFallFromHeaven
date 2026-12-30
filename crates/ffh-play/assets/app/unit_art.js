// Recruits show their kit. Specialists show their primary. The same paint runs at sprite load
// in the portrait, isometric, HD-2D and battle caches. No per-frame pixel reads.
import { shownTier } from "./stacks.js";
import { info, tname } from "./state.js";
import { POSE_CLOTH } from "./pose_cloth.js";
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
  UNIT_SLINGER: "slinger", UNIT_GOBLIN_SLINGER: "slinger", UNIT_DWARVEN_SLINGER: "slinger", UNIT_CROSSBOWMAN: "crossbow",
  UNIT_ARQUEBUS: "arquebus", UNIT_JAVELIN_THROWER: "javelin",
  UNIT_ASSASSIN: "assassin", UNIT_SHADOW: "assassin", UNIT_DWARVEN_SHADOW: "assassin",
  UNIT_LIZARDMAN_ASSASSIN: "assassin", UNIT_GHOST: "assassin",
  UNIT_APPRENTICE: "mystic", UNIT_IMP: "imp",
};

// Distinctive starting outfits, including units gained through spells and cards.
const RECRUIT_BODY = {
  UNIT_GOBLIN: "goblin", UNIT_GOBLIN_SCORPION_CLAN: "goblin",
  UNIT_BLOODPET: "bloodpet",
  UNIT_LICH: "lich", UNIT_HOMUNCULUS: "homunculus", UNIT_HOST_ILLUSIONIST: "host_illusionist",
  UNIT_MOBIUS_WITCH: "mobius_witch",
};

// A unit type with a fixed role (docs/PROMOTIONS.md) has one drawing for good: no recruit's kit,
// no specialist's sheet and no seal.
const ROLE_FIGURE = {
  UNIT_CHAOS_MARAUDER: "unit_chaos_marauder", UNIT_REVELERS: "unit_revelers",
  UNIT_SUCCUBUS: "unit_role_succubus_melee_untrained", UNIT_TAR_DEMON: "unit_role_tar_demon_paladin_untrained",
  UNIT_MANTICORE: "unit_manticore", UNIT_MINOTAUR: "unit_role_minotaur_melee_untrained",
  UNIT_PYRE_ZOMBIE: "unit_role_undead_pyre_untrained", UNIT_FLAGBEARER: "unit_role_flagbearer_melee_untrained",
  UNIT_GRIGORI_MEDIC: "unit_role_grigori_medic_melee_untrained", UNIT_DISEASED_CORPSE: "unit_role_undead_zombie_untrained",
  UNIT_DROWN: "unit_role_undead_drown_untrained", UNIT_MIMIC: "unit_role_mimic_melee_untrained",
  UNIT_IRA: "unit_ira", UNIT_DAWNBRINGER: "unit_role_dawnbringer_archer_untrained",
  UNIT_WHISPERER: "unit_role_whisperer_healer_untrained",
  UNIT_ANGEL_OF_DEATH: "unit_angel_of_death", UNIT_HERALD_OF_AGARES: "unit_role_herald_of_agares_melee_untrained",
};

// These bodies have one drawing. A seal continues to show their martial primary.
const ONE_FIGURE = {
  UNIT_CHARIOT: "chariot", UNIT_RATHA: "ratha", UNIT_WAR_ELEPHANT: "war_elephant",
  UNIT_FAWN: "fawn", UNIT_SATYR: "satyr",
  UNIT_AZER: "azer", UNIT_ICE_ELEMENTAL: "ice_elemental", UNIT_MISTFORM: "mistform",
  UNIT_SPECTRE: "spectre",
  UNIT_FROSTLING: "frostling", UNIT_FROSTLING_ARCHER: "frostling", UNIT_FROSTLING_WOLF_RIDER: "frostling",
  UNIT_GRYPHON_RIDER: "gryphon_rider", UNIT_SPIDERKIN: "spiderkin", UNIT_DAWN_KNIGHT: "dawn_knight",
  // The card's Witch-Hunter is a unit type in its own right, even before training.
  UNIT_WITCH_HUNTER: "witch_hunter", UNIT_RUNEGUARD: "runeguard",
};

// Keep a distinctive anatomy, vehicle or mount even when its combat class is humanoid.
const ORIGINAL = new Set([
  "SLITHERKING", "CHARIOT_SCORPION_CLAN", "GOBLIN_CHARIOT", "WAR_MACHINE",
  // Keep the weapons and silhouettes of the Armageddon civilizations through promotion.
  "MEDJAY", "SOLAR_PRIEST", "ROYAL_MUMMY", "BROOD_SPIDER", "SEAMSTRESS", "BLACK_WIDOW", "SPIDER_QUEEN",
  "NATIONAL_GUARD", "FUSILIER", "GRENADIER", "VOLTIGEUR", "OLD_GUARD", "CITIZEN_GUARD", "PEOPLES_CANNON",
].map((s) => "UNIT_" + s));

// These bodies cannot wear the humanoid specialist sheets. Keep the
// wings, armor and limb arrangement through training and put the primary on a seal.
const OWN_BODIES = new Set([
  "UNIT_HERALD", "UNIT_OPHANIM", "UNIT_REPENTANT_ANGEL", "UNIT_SERAPH",
  "UNIT_DEATH_KNIGHT", "UNIT_EIDOLON", "UNIT_STYGIAN_GUARD", "UNIT_VALKYRIE",
  "UNIT_CINDER_ANGEL", "UNIT_ASHEN_SERAPH",
]);

// A native recruit can use its own kit without replacing a shared race sheet.
// Converted soldiers and trained specialists still use their actual race and gear.
const NATIVE_KIT = new Set([
  "UNIT_ANGEL", "UNIT_ANGEL_OF_DEATH", "UNIT_EINHERJAR", "UNIT_IRA",
]);

const GUARDS = new Set(["UNIT_PALACE_GUARD", "UNIT_PALISADE_GUARD", "UNIT_TOWN_GUARD", "UNIT_WALL_GUARD"]);

// The porcelain, haloes and fire on these figures have no cloth to dye.
const FIXED_PALETTE = new Set(["UNIT_OPHANIM", "UNIT_REPENTANT_ANGEL", "UNIT_SERAPH", "UNIT_ASHEN_SERAPH", "UNIT_CINDER_ANGEL"]);

function roleOf(look) {
  const p = tname("PromotionType", look?.primary);
  return p?.startsWith("PROMOTION_ARCHETYPE_") ? p.slice("PROMOTION_ARCHETYPE_".length).toLowerCase() : null;
}

// Whole drawings a unit type borrows until it has one of its own.
const BORROWED = {
  UNIT_GOBLIN_BRAWLER: "unit_role_goblin_recon_untrained", UNIT_GOBLIN_ARCHER: "unit_archer_scorpion_clan",
};

// A race with few sheets of its own wears another's where it has none.
const KIN = { goblin: "orc" };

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
  if (look && ROLE_FIGURE[t?.type]) return personalSprite(ROLE_FIGURE[t.type], look);
  if (!look || !t || (look.hero && !look.sex) || ORIGINAL.has(t.type)) return null;
  let cls = tname("UnitCombatType", t.unit_combat)?.replace(/^UNITCOMBAT_/, "").toLowerCase();
  // Learning a mana sphere changes spells, leaving the caster in the same outfit.
  const sphere = cls === "adept" && tname("PromotionType", look.primary)?.startsWith("PROMOTION_PRIMARY_");
  const recruit = look.primary == null || sphere;
  if (recruit && (t.no_experience || t.no_promotions || info("UnitClassType", t.class)?.world)) return null;
  const fixed = ONE_FIGURE[t.type];
  const primary = roleOf(look);
  if (!recruit && !primary) return null;
  if (t.race != null && look.race === t.race && (OWN_BODIES.has(t.type) || (recruit && NATIVE_KIT.has(t.type)))) {
    return personalSprite(t.type.toLowerCase(), look);
  }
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
  if (recruit && race === "goblin" && BORROWED[t.type]) return personalSprite(BORROWED[t.type], look);
  for (const b of KIN[body] ? [body, KIN[body]] : [body]) {
    const kits = recruit && RECRUIT[t.type] ? [RECRUIT[t.type]] : [];
    for (const key of [...kits.map((k) => `unit_role_${b}_${k}_untrained`), `unit_role_${b}_${cls}_${role}`]) {
      if (Object.hasOwn(SPRITES, key)) return personalSprite(key, look);
    }
  }
  return null;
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
  const roleArt = key.startsWith("unit_role_");
  const drawn = roleArt || GUARDS.has(t?.type) || OWN_BODIES.has(t?.type) || NATIVE_KIT.has(t?.type) || t?.type === "UNIT_CHAOS_MARAUDER" || t?.type === "UNIT_REVELERS";
  const tier = look ? shownTier(t) : 0;
  const canDye = roleArt || !FIXED_PALETTE.has(t?.type);
  const dye = drawn
    ? (canDye && Object.hasOwn(CIV_DYES, civ) ? civ : null)
    : dyeFor(key.replace(/^unit_(female|male)_/, "unit_"), civ);
  const seal = (!roleArt || key.endsWith("_untrained")) && SEALS[role] ? role : null;
  const metal = look?.metal || 0;
  const fittings = CART_FITTINGS[key];
  if (!roleArt && !fittings && !dye && !tier && !seal && !metal) return null;
  return { key, dye, metal, seal, drawn, fittings, tier, id: [dye, tier, metal, seal].join("/") };
}

const METALS = [null, [27, 0.87, -0.09, "#ff9847"], [209, 0.34, 0.02, "#c5d6e8"], [179, 0.95, 0.08, "#51ffed"]];

// Wheel rims and buckles, below the Caravan's canvas and the Catapult's
// throwing arm. The idle strip shares its coordinates with the standing PNG.
const CART_FITTINGS = {
  unit_caravan: {
    idle: [0, 67, 36, 112], attack: [24, 78, 62, 126], cast: [32, 81, 71, 126],
    dodge: [31, 80, 70, 121], hit: [41, 85, 79, 126],
  },
  unit_catapult: {
    idle: [1, 80, 95, 118], attack: [40, 87, 131, 126], cast: [29, 92, 96, 126],
    dodge: [27, 87, 130, 126], hit: [36, 87, 129, 126],
  },
};

function softenFittings(p, w, [left, top, right, bottom], frames) {
  for (const [dx, dy] of frames) {
    for (let y = top + dy; y < bottom + dy; y++) {
      for (let x = left + dx; x < right + dx; x++) {
        const i = (y * w + x) * 4;
        // Roll off only the bright brass and silver. Leave wood shadows,
        // outlines, and the blue spell on the Catapult at full contrast.
        const light = Math.min(p[i], p[i + 1]);
        if (!p[i + 3] || light <= 148) continue;
        const shade = 1 - (light - 148) / 640;
        for (let j = i; j < i + 3; j++) p[j] *= shade;
      }
    }
  }
}

// Sampled from the Witch Hunter's boot and the Bulwark's shield rim and helmet.
// Keep the same ink and broad steps of reflected light on both drawings of a
// role. Apply before the owner's dye so even grey uniforms keep their shading.
const STEEL = [
  0x150718, 0x28172e, 0x3c3044, 0x554a60, 0x71677c, 0x867e92,
  0x9a969a, 0xb3aabd, 0xc8c1cf, 0xe1dce6, 0xf6f4f7,
];

function roleShading(p, cloth) {
  for (let i = 0; i < p.length; i += 4) {
    if (!p[i + 3] || cloth?.[i / 4]) continue;
    const r = p[i], g = p[i + 1], b = p[i + 2];
    const high = Math.max(r, g, b);
    const ink = high <= 32 && g <= 18;
    // Leave skin, hair, leather, saturated cloth and enchanted blades alone.
    if (!ink && (high - Math.min(r, g, b) > 22 || r - b > 9 || b - r > 15)) continue;
    const rgb = STEEL[ink ? 0 : Math.floor((r + g + b) / (3 * 24))];
    p[i] = rgb >> 16;
    p[i + 1] = (rgb >> 8) & 255;
    p[i + 2] = rgb & 255;
  }
}

// Some drawings share the cloth colour with a mount or ice armour. Others
// only expose a dark fold. Sample the specified material locally at load.
function clothMask(p, w, regions, frames) {
  if (!regions) return null;
  const mask = new Uint8Array(p.length / 4);
  for (const [dx, dy] of frames) {
    for (const [x0, y0, x1, y1, rgb, radius] of regions) {
      const r = rgb >> 16, g = (rgb >> 8) & 255, b = rgb & 255;
      for (let y = y0 + dy; y < y1 + dy; y++) {
        for (let x = x0 + dx; x < x1 + dx; x++) {
          const i = y * w + x, k = i * 4;
          if (!p[k + 3]) continue;
          const dr = p[k] - r, dg = p[k + 1] - g, db = p[k + 2] - b;
          if (dr * dr + dg * dg + db * db <= radius * radius) mask[i] = 1;
        }
      }
    }
  }
  return mask;
}

// Idle rectangles follow each copy of the standing sprite inside a strip or
// atlas. A held combat pose fills its own PNG and can extend past both arms.
function weaponPixels(p, w, { key, metal }, pose, cloth, dx = 0, dy = 0) {
  const [hue, sat, shift] = METALS[metal];
  for (const [x0, y0, x1, y1, minBlue = 81] of POSE_WEAPONS[key]?.[pose] ?? []) {
    for (let j = y0 + dy; j < y1 + dy; j++) {
      for (let i = x0 + dx; i < x1 + dx; i++) {
        const k = (j * w + i) * 4;
        if (cloth?.[k / 4]) continue;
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
    // both marks as a pair, or just the seal on a unit without a tier.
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
  const roleArt = style.key.startsWith("unit_role_");
  const fittings = style.fittings?.[pose ?? "idle"];
  if (roleArt || fittings || style.dye || (style.drawn && METALS[style.metal])) {
    const pixels = g.getImageData(0, 0, c.width, c.height);
    const regions = POSE_CLOTH[style.key]?.[pose ?? "idle"];
    const origins = pose ? [[0, 0]] : frames;
    const cloth = clothMask(pixels.data, c.width, regions, origins);
    if (fittings) softenFittings(pixels.data, c.width, fittings, origins);
    if (style.drawn && METALS[style.metal]) {
      if (pose) {
        weaponPixels(pixels.data, c.width, style, pose, cloth);
      } else {
        for (const [x, y] of frames) weaponPixels(pixels.data, c.width, style, "idle", cloth, x, y);
      }
    }
    if (roleArt) roleShading(pixels.data, cloth);
    if (style.dye) civDye(pixels.data, style.dye, style.drawn, cloth);
    g.putImageData(pixels, 0, 0);
  }
  const placement = !style.drawn ? "corner" : battle ? "battle" : squad ? "squad" : "corner";
  for (const [x, y] of frames) {
    g.setTransform(1, 0, 0, 1, x, y);
    drawInsignia(g, style, box, placement);
  }
  return c;
}
