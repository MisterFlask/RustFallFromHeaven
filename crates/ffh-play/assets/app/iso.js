// The M7 sprite set's tables (docs/ISO.md): which sprite of `iso/` (the art of tools/m7, drawn by
// an image model and brought to one contract by code) stands for which terrain, feature,
// improvement, resource, city and unit, and the owner-colour band that paints a sprite in its
// owner's colour. Read by the HD-2D map's dressing (r3d/hd2d/dress.js, r3d/hd2d/sprites.js), the
// interface (isoui.js) and the battle stage (battle_stage.js). Also the ritual mark, which the flat
// map (map.js) draws.

import { S, me, tname } from "./state.js";
import { manaSpriteKey } from "./mana-art.js";

/** TerrainType name -> tile sprite. Each base terrain may have a `_b` variant, picked per plot. */
const TERRAIN_TILE = {
  TERRAIN_GRASS: "tile_grass",
  TERRAIN_PLAINS: "tile_plains",
  TERRAIN_DESERT: "tile_desert",
  TERRAIN_TUNDRA: "tile_tundra",
  TERRAIN_SNOW: "tile_snow",
  TERRAIN_MARSH: "tile_marsh",
  TERRAIN_COAST: "tile_water",
  TERRAIN_SHALLOWS: "tile_water",
  TERRAIN_OCEAN: "tile_ocean",
  TERRAIN_BURNING_SANDS: "tile_burning_sands",
  TERRAIN_BROKEN_LANDS: "tile_broken_lands",
  TERRAIN_FIELDS_OF_PERDITION: "tile_fields_of_perdition",
  // The Sky Falls' Crater (docs/CARDS.md, always hills): the tundra's grey ground, dry hills.
  TERRAIN_CRATER: "tile_tundra",
};

/** FeatureType name -> sprite: an overlay inside the tile (`ovl_`) or a feature standing on it
 *  (`feat_`), with fallbacks. Unlisted features (blizzards, fallout, the scenario walls) draw
 *  nothing: the tile alone shows. */
const FEATURE_SPRITES = {
  FEATURE_FOREST: ["feat_forest"],
  FEATURE_FOREST_NEW: ["feat_forest_new", "feat_forest"],
  FEATURE_FOREST_ANCIENT: ["feat_forest_ancient", "feat_forest"],
  FEATURE_FOREST_BURNT: ["feat_forest_burnt"],
  FEATURE_JUNGLE: ["feat_jungle", "feat_forest"],
  FEATURE_SCRUB: ["feat_scrub"],
  FEATURE_FLAMES: ["feat_flames"],
  FEATURE_TORMENTED_SOULS: ["feat_tormented_souls"],
  FEATURE_OASIS: ["ovl_oasis"],
  FEATURE_FLOOD_PLAINS: ["ovl_flood_plains"],
  FEATURE_ICE: ["ovl_ice"],
};

/** An ImprovementType name -> its sprites (first that exists), by kind; the exact improvement
 *  shows on hover. Flat works (fields, pastures, quarries) are overlays inside the tile; the rest
 *  stand on it. */
function improvementSprites(t) {
  const mana = manaSpriteKey(t, true);
  if (mana) return [mana, "feat_mana_node"];
  if (/MANA_|STANDING_STONES|RING_OF_CARCER|PORTAL|MIRROR_OF_HEAVEN|JUNGLE_ALTAR|PYRE_OF|POOL_OF_TEARS|BRADELINES_WELL/.test(t)) return ["feat_mana_node", "bld_ruins"];
  if (/YGGDRASIL|SEVEN_PINES/.test(t)) return ["feat_forest_ancient", "feat_forest"];
  if (/FARM|MUSHROOMS/.test(t)) return ["ovl_farm"];
  if (/PASTURE/.test(t)) return ["ovl_pasture", "ovl_farm"];
  if (/PLANTATION/.test(t)) return ["ovl_plantation", "ovl_farm"];
  if (/WINERY/.test(t)) return ["ovl_winery", "ovl_farm"];
  if (/QUARRY/.test(t)) return ["ovl_quarry", "bld_mine"];
  if (/MINE/.test(t)) return ["bld_mine"];
  if (/LUMBERMILL/.test(t)) return ["bld_lumbermill", "bld_workshop"];
  if (/WINDMILL/.test(t)) return ["bld_windmill", "bld_workshop"];
  if (/WORKSHOP/.test(t)) return ["bld_workshop", "bld_hamlet"];
  if (/CAMP/.test(t)) return ["bld_camp"];
  if (/COTTAGE|HAMLET/.test(t)) return ["bld_cottage", "bld_hamlet"];
  if (/VILLAGE|TOWN|GOODY_HUT/.test(t)) return ["bld_hamlet", "bld_cottage"];
  if (/GOBLIN_FORT/.test(t)) return ["bld_goblin_fort", "bld_fort"];
  if (/FORT|CASTLE|CITADEL|ENCLAVE|GUARDIAN/.test(t)) return ["bld_fort"];
  if (/TOWER|WARNING_POST|TRADING_POST/.test(t)) return ["bld_watchtower", "bld_fort"];
  if (/WHALING/.test(t)) return ["feat_whaling_boats", "feat_fishing_boats"];
  if (/FISHING/.test(t)) return ["feat_fishing_boats"];
  if (/PIRATE|SHIP_WRECK/.test(t)) return ["bld_harbor", "bld_ruins"];
  if (/GRAVEYARD|NECROTOTEM|BONES|SKELETON/.test(t)) return ["bld_graveyard", "bld_ruins"];
  if (/BARROW|DUNGEON|DEN$|CAGE|SNAKE_PILLAR|HELLFIRE|ODIOS/.test(t)) return ["bld_lair", "bld_ruins"];
  if (/WORKED|SMOKE/.test(t)) return [];
  return ["bld_ruins", "bld_lair"]; // ruins, sepulchers, tombs and the other unique landmarks
}

/** A BonusType name -> its resource prop (the specific kind shows on hover). */
function resourceSprite(t) {
  const mana = manaSpriteKey(t);
  if (mana) return mana;
  if (/MANA/.test(t)) return "res_mana";
  if (/WHEAT|CORN|RICE/.test(t)) return "res_wheat";
  if (/COW|PIG/.test(t)) return "res_cow";
  if (/SHEEP/.test(t)) return "res_sheep";
  if (/HORSE|NIGHTMARE/.test(t)) return "res_horse";
  if (t === "BONUS_IVORY") return "res_ivory";
  if (/DEER|FUR|GULAGARM/.test(t)) return "res_deer";
  if (/WHALE/.test(t)) return "res_whale";
  if (/FISH|CLAM|CRAB|PEARL/.test(t)) return "res_fish";
  if (/IRON|COPPER|GUNPOWDER/.test(t)) return "res_iron";
  if (/GOLD/.test(t)) return "res_gold";
  if (/GEMS|JEWELS/.test(t)) return "res_gems";
  if (/MARBLE/.test(t)) return "res_marble";
  if (/MITHRIL|SHEUT/.test(t)) return "res_mithril";
  if (/WINE/.test(t)) return "res_wine";
  if (/BANANA|SUGAR|FRUIT/.test(t)) return "res_fruit";
  return "res_goods"; // silk, dye, incense, cotton, ale, fine clothes, reagents, toads, razorweed
}

/** A city's settlement sprite by size, then the others; each tier its civilization's look
 *  (`bld_city_<civ>_town`) before the shared one; the 2x2 city (`bld_city`) last, drawn at half
 *  size since a city holds one plot. */
function citySprites(size, civ) {
  const tiers = ["village", "town", "castle"];
  const i = size <= 3 ? 0 : size <= 8 ? 1 : 2;
  const order = [i, ...[0, 1, 2].filter((j) => j !== i).sort((a, b) => Math.abs(a - i) - Math.abs(b - i))];
  return [...order.flatMap((j) => [...(civ ? [`bld_city_${civ}_${tiers[j]}`] : []), `bld_city_${tiers[j]}`]), "bld_city"];
}

/** A unit type or class (its name without UNIT_ / UNITCLASS_, lower case) -> the sprites that
 *  stand in for it, before its combat type's (UNIT_COMBAT) and domain's. A sprite named after the
 *  exact type, its class, or `<civilization>_<type>` (unit_ljosalfar_archer) needs no entry here. */
const UNIT_ALIASES = {
  caravan: ["settler"], beastman: ["warrior"], bloodpet: ["warrior"], berserker: ["axeman"], immortal: ["champion"],
  dwarven_soldier_runes: ["axeman"], longbowman: ["archer"], firebow: ["archer"], arquebus: ["crossbowman", "archer"],
  marksman: ["crossbowman", "archer"], nightwatch: ["crossbowman", "archer"], crossbowman: ["archer"],
  horse_archer: ["horseman"], chariot: ["horseman"], knight: ["horseman"], frostling_wolf_rider: ["horseman"],
  shadowrider: ["knight"], royal_guard: ["knight"], war_elephant: ["knight"], war_machine: ["catapult"],
  cannon: ["catapult"], battering_ram: ["catapult"], galley: ["trireme"], arcane_barge: ["trireme"],
  caravel: ["frigate", "trireme"], galleon: ["frigate", "trireme"], man_o_war: ["frigate", "trireme"],
  queen_of_the_line: ["frigate", "trireme"], privateer: ["frigate", "trireme"], black_wind: ["frigate", "trireme"],
  sailors_dirge: ["frigate", "trireme"], frigate: ["trireme"], workboat: ["trireme"],
  ranger: ["hunter"], beastmaster: ["hunter"], fawn: ["hunter"], satyr: ["hunter"], adventurer: ["scout"],
  shadow: ["assassin"], revelers: ["assassin"], frostling: ["goblin"], goblin_scorpion_clan: ["goblin"],
  lizardman_assassin: ["lizardman"], lizardman_beastmaster: ["lizardman"], lizardman_druid: ["lizardman"],
  lizardman_ranger: ["lizardman"], imp: ["manes"], archmage: ["mage"], adept: ["mage"],
  monk: ["disciple"], crusader: ["paladin"], lightbringer: ["paladin"], einherjar: ["paladin"],
  slave: ["worker"], mud_golem: ["golem"], prophet: ["great_person"], artist: ["great_person"],
  merchant: ["great_person"], engineer: ["great_person"], scientist: ["great_person"], commander: ["great_person"],
  wolf_pack: ["wolf"], hellhound: ["wolf"], polar_bear: ["bear"], gorilla: ["bear"], lion_pride: ["lion"],
  tiger: ["lion"], sand_lion: ["lion"], baby_spider: ["giant_spider"], scorpion: ["giant_spider"],
  spiderkin: ["giant_spider"], hawk: ["griffon"], eye: ["griffon"], elephant: ["war_elephant"],
  greater_werewolf: ["werewolf"], ravenous_werewolf: ["werewolf"], balor: ["demon"], chaos_marauder: ["demon"],
  succubus: ["demon"], pit_beast: ["demon"], tar_demon: ["demon"], meshabber: ["demon"], manes: ["demon"],
  lightning_elemental: ["air_elemental"], ice_elemental: ["water_elemental"], fireball: ["fire_elemental"],
  meteor: ["fire_elemental"], iron_golem: ["golem"], clockwork_golem: ["golem"], bone_golem: ["golem"],
  flesh_golem: ["golem"], mithril_golem: ["golem"], nullstone_golem: ["golem"], wood_golem: ["golem"],
  seraph: ["angel"], valkyrie: ["angel"], repentant_angel: ["angel"], angel_of_death: ["angel"], ophanim: ["angel"],
  guardian_vines: ["treant"], kraken: ["sea_serpent"], leviathan: ["sea_serpent"], giant_tortoise: ["sea_serpent"],
  wraith: ["spectre"], shade: ["spectre"], ghost: ["spectre"], mistform: ["spectre"], severed_soul: ["spectre"],
  divided_soul: ["spectre"], eidolon: ["spectre"], diseased_corpse: ["skeleton"], pyre_zombie: ["skeleton"],
  drown: ["skeleton"], ogre: ["ogre_embers"], ogre_warchief: ["ogre_embers"], stoneskin_ogre: ["ogre_embers"],
  minotaur: ["ogre_embers"], brigit_held: ["brigit"], rosier_oathtaker: ["rosier"],
  // The tier-1 roots (docs/EARLY_UNITS.md), until they have sprites of their own.
  slinger: ["skirmisher", "archer"], apprentice: ["adept", "mage"], novice: ["lightbringer", "disciple"],
  // The battle cards' units (docs/CARDS.md).
  lutist: ["harlequin", "artist"], host_illusionist: ["mage"], whisperer: ["disciple_octopus_overlords", "disciple"], familiar: ["imp"], homunculus: ["adept"],
  // The great-person cards' new units (docs/CARDS.md), until they have sprites of their own.
  archon: ["archmage", "mage"], dawn_knight: ["paladin"], grand_master: ["paladin"], erlking: ["treant"],
  captain_general: ["champion"],
  // Batch B8's new civilizations (docs/CARDS.md, section 6).
  lich_prince: ["lich"], thrumm: ["hill_giant"], clan_giant: ["hill_giant"], deep_mother: ["kraken", "sea_serpent"],
  slitherking: ["lizardman"], spider_queen: ["giant_spider"], brood_spider: ["giant_spider"], aurivane: ["balor", "demon"],
};

/** The last resorts by combat type and domain. */
const COMBAT_SPRITES = {
  UNITCOMBAT_MELEE: "swordsman", UNITCOMBAT_ARCHER: "archer", UNITCOMBAT_MOUNTED: "horseman", UNITCOMBAT_RECON: "scout",
  UNITCOMBAT_SIEGE: "catapult", UNITCOMBAT_ADEPT: "mage", UNITCOMBAT_DISCIPLE: "disciple", UNITCOMBAT_ANIMAL: "wolf",
  UNITCOMBAT_BEAST: "werewolf", UNITCOMBAT_NAVAL: "trireme",
};
const DOMAIN_SPRITES = { DOMAIN_SEA: "trireme", DOMAIN_AIR: "griffon" };

function shortName(type, prefix) {
  return type?.startsWith(prefix) ? type.slice(prefix.length).toLowerCase() : null;
}

/** The short name of `owner`'s civilization (`clan_of_embers`), the prefix of its own sprites. */
export function civShortName(owner) {
  const civIdx = owner === me()?.player ? me()?.civ : S.players.get(owner)?.civ;
  return shortName(tname("CivilizationType", civIdx), "CIVILIZATION_");
}

/** The sprites that may stand in for unit type `type` of civilization `civ` (its short name), best
 *  first: `unit_<civ>_<type>`, the type when it replaces its class's, `unit_<civ>_<class>`, the type and its aliases, the class and its
 *  aliases, settler or worker by ability, the combat type's and the domain's stand-ins, then the
 *  swordsman. The first that exists is the unit's sprite (also the HD-2D map's, docs/HD2D.md). */
export function unitSpriteKeys(type, civ) {
  const info = S.data?.tables?.UnitType?.[type] ?? {};
  // An equipment item (EQUIPMENT_GODSLAYER) lies on the map as its own object, the treasure chest
  // when it has none.
  const item = shortName(info.type, "EQUIPMENT_");
  const t = item ? `equipment_${item}` : shortName(info.type, "UNIT_");
  const c = shortName(tname("UnitClassType", info.class), "UNITCLASS_");
  const names = [];
  if (civ && t) names.push(`${civ}_${t}`);
  // A unit that replaces its class's (the Illusionist, a Mage) is its own figure before its
  // civilization's look of the class.
  if (t && c && t !== c) names.push(t);
  if (civ && c) names.push(`${civ}_${c}`);
  if (item) names.push("equipment_treasure");
  for (const n of [t, c]) if (n) names.push(n, ...(UNIT_ALIASES[n] ?? []));
  if (info.found) names.push("settler");
  if (info.worker) names.push("worker");
  const combat = COMBAT_SPRITES[tname("UnitCombatType", info.unit_combat)];
  const domain = DOMAIN_SPRITES[tname("DomainType", info.domain)];
  for (const n of [combat, domain, "swordsman"]) if (n) names.push(n, ...(UNIT_ALIASES[n] ?? []));
  return names.map((n) => `unit_${n}`);
}

/** A CSS colour as [r, g, b] (memoised). */
const RGB = new Map();
function rgbOf(css) {
  let v = RGB.get(css);
  if (!v) {
    const c = document.createElement("canvas");
    c.width = 1;
    c.height = 1;
    const g = c.getContext("2d", { willReadFrequently: true });
    g.fillStyle = css;
    g.fillRect(0, 0, 1, 1);
    v = [...g.getImageData(0, 0, 1, 1).data.slice(0, 3)];
    RGB.set(css, v);
  }
  return v;
}

function toHsl(r, g, b) {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  const h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, s, l];
}

function fromHsl(h, s, l) {
  const k = (n) => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = (n) => l - a * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1));
  return [Math.round(f(0) * 255), Math.round(f(8) * 255), Math.round(f(4) * 255)];
}

/** The owner-colour band of the art (docs/ISO.md §3): its stock saturated mid-blue (hue 195-252,
 *  saturation 35% and up: the settlements' roofs, spires and flags) in the RGBA pixels `p` turned to
 *  the owner's colour `css`, in place, keeping each pixel's lightness (a grey owner's colour takes
 *  its lightness half way). Also the HD-2D towns' (r3d/hd2d/sprites.js). */
export function ownerBand(p, css) {
  const [oh, os, ol] = toHsl(...rgbOf(css));
  const grey = os < 0.2;
  for (let i = 0; i < p.length; i += 4) {
    if (p[i + 3] === 0) continue;
    const [h, s, l] = toHsl(p[i], p[i + 1], p[i + 2]);
    if (h < 195 || h > 252 || s < 0.35) continue;
    const rgb = fromHsl(oh, grey ? os : s * 0.4 + os * 0.6, grey ? l * 0.5 + ol * 0.5 : l);
    p[i] = rgb[0];
    p[i + 1] = rgb[1];
    p[i + 2] = rgb[2];
  }
}

/** The colours of a ritual under way (the view's cities carry `ritual`, its name, while their
 *  first build is a ritual: the plot is visible to every player then): a light violet core, a
 *  deep violet ring. The flat map (map.js) and its minimap (`drawMini`) share them. */
export const RITUAL_CORE = "#c9a0ff";
export const RITUAL_RING = "#7a3cff";

/** Draws the map mark of a ritual under way on a city's plot: a violet ring (radii `rx`, `ry`)
 *  about (`cx`, `cy`) and a beam `beam` px tall rising from it; `u` the line unit. */
export function drawRitualMark(g, cx, cy, rx, ry, beam, u = 1) {
  g.save();
  const lw = Math.max(2, 2 * u);
  const bw = Math.max(2, 3 * u);
  g.beginPath();
  g.ellipse(cx, cy, rx, ry, 0, 0, Math.PI * 2);
  g.strokeStyle = "rgba(12,6,24,0.8)";
  g.lineWidth = lw + 2;
  g.stroke();
  g.strokeStyle = RITUAL_RING;
  g.lineWidth = lw;
  g.stroke();
  g.fillStyle = "rgba(12,6,24,0.8)";
  g.fillRect(cx - bw / 2 - 1, cy - beam - 1, bw + 2, beam + 1);
  g.fillStyle = RITUAL_CORE;
  g.fillRect(cx - bw / 2, cy - beam, bw, beam);
  g.restore();
}

/** The lookup tables, for the HD-2D map's dressing, the interface, the battle stage and the tests
 *  (assets/test/iso.test.mjs). */
export const ISO_TABLES = { TERRAIN_TILE, FEATURE_SPRITES, UNIT_ALIASES, COMBAT_SPRITES, DOMAIN_SPRITES, improvementSprites, resourceSprite, citySprites };
