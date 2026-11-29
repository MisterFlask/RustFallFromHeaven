// Sphere identity shared by the physical HD-2D / isometric PNGs and distant map labels.
import { MANA } from "./r3d/assets/palette.js";
import { CARDS } from "./r3d/hd2d/art/index.js";

export const MANA_SPHERES = {
  AIR: "Ai", BODY: "Bo", CHAOS: "Ch", DEATH: "De", EARTH: "Ea", ENCHANTMENT: "En",
  ENTROPY: "Et", FIRE: "Fi", ICE: "Ic", LAW: "La", LIFE: "Li", METAMAGIC: "Me",
  MIND: "Mi", NATURE: "Na", SHADOW: "Sh", SPIRIT: "Sp", SUN: "Su", WATER: "Wa",
};

export function manaSchool(type) {
  const school = /^(?:BONUS|IMPROVEMENT)_MANA_([A-Z]+)$/.exec(type ?? "")?.[1];
  return Object.hasOwn(MANA_SPHERES, school) ? school : null;
}

export function manaSpriteKey(type, built = false) {
  const school = manaSchool(type);
  const key = school ? `${built ? "feat" : "res"}_mana_${school.toLowerCase()}` : null;
  return Object.hasOwn(MANA_SPRITES, key) ? key : null;
}

export const MANA_SPRITES = Object.fromEntries(Object.entries(CARDS)
  .filter(([key]) => /^(?:res|feat)_mana_/.test(key)));

export function manaColour(type) {
  return MANA[manaSchool(type)] ?? MANA[""];
}

/** Contrasting lettering on the sphere's colour at distant zooms. */
export function manaInk(type) {
  const n = parseInt(manaColour(type).slice(1), 16);
  const light = (n >> 16) * .299 + ((n >> 8) & 255) * .587 + (n & 255) * .114;
  return light < 140 ? "#fff6e5" : "#201a28";
}

/** Unique sites that create their own mana deposit (improvements.jsonc bonus_convert).
 *  Their artwork represents the source, just as a connected sphere shrine does. */
export const SITE_MANA = {
  IMPROVEMENT_BROKEN_SEPULCHER: "DEATH",
  IMPROVEMENT_LETUM_FRIGUS: "ICE",
  IMPROVEMENT_MIRROR_OF_HEAVEN: "SUN",
  IMPROVEMENT_PYRE_OF_THE_SERAPHIC: "FIRE",
  IMPROVEMENT_STANDING_STONES: "EARTH",
  IMPROVEMENT_TOMB_OF_SUCELLUS: "LIFE",
};

/** The improvement a plot is drawn with (`improvement` and `bonus` type names, `manaOn` the map's
 *  `mana_on` layer): its own; else, on a sphere's deposit that counts for its owner with no
 *  improvement (docs/PORTING.md, "Mana needs no node"), the sphere's shrine
 *  (`IMPROVEMENT_MANA_<SPHERE>`); else null. A deposit that does not count stays a deposit. */
export function drawnImprovement(improvement, bonus, manaOn) {
  if (improvement) return improvement;
  const school = manaOn ? manaSchool(bonus) : null;
  return school ? `IMPROVEMENT_MANA_${school}` : null;
}

export function improvementContainsMana(improvement, bonus) {
  const school = manaSchool(improvement) ?? SITE_MANA[improvement];
  return !!school && (bonus === "BONUS_MANA" || manaSchool(bonus) === school);
}
