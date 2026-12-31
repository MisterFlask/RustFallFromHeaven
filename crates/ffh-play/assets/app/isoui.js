// The isometric map's interface (docs/ISO.md, "The interface"): the client's chrome redrawn in the
// look of the reference screenshot (tools/m7/ref/reference_full.png) whenever the isometric renderer
// draws the map. The map fills the page and the interface floats over it in gold-framed navy panels:
// a single bar at the top (the date and turn, the empire's numbers, the system buttons), a rail of
// advisor buttons at the left, the selection's card at the bottom left (a portrait, its numbers, its
// orders as icon tiles over a description of the one pointed at), a city panel at the right and the
// minimap with its layer buttons and End turn at the bottom right.
//
// Its parts: the lettering is Herald (isofont.js); the icons are the M7 package's interface icons
// (`ui_<name>`, drawn by the image model on the reference's panels, tools/m7/ui.py) and, for the
// worker's builds and the city's picture, the map's own sprites; the frames are drawn here, as
// nine-slices on the reference's 2 px grid (`--hu`), and the panels' navy carries a faint pixel
// grain. iso.css holds the layout and the states, all under `html.iso`.
//
// The skin follows the renderer (`setIsoSkin`, main.js): the same elements and the same screens,
// rearranged and restyled while the isometric map is on, as they were when it goes.

import { S, me, dname, tname, turns, orderName, emit, isBarbarian } from "./state.js";
import * as T from "./tiles.js";
import { h, fill, COMPACT, compactScreen, typeIconOf } from "./dom.js";
import { installIsoFont } from "./isofont.js";
import { paintUnit, unitStyle } from "./unit_art.js";
import { SPRITES } from "./iso/sprites.js";
import { CARDS, IMPROVEMENTS } from "./r3d/hd2d/art/index.js";
import { cityKeys } from "./r3d/hd2d/cities.js";
import { drawFlag } from "./flags.js";
import { ISO_TABLES, unitSpriteKeys, civShortName, recruitLook } from "./iso.js";
import * as api from "./api.js";
import { infoTip, moodTip } from "./infotips.js";
import { raidTone } from "./raids.js";
import { manaSpriteKey } from "./mana-art.js";

/** Whether the skin is on, and the MapView it dresses. */
export const skin = { on: false, view: null };

/** Whether the isometric interface is on. */
/** The sprite standing in for unit type `type` of `owner`: the isometric map's choice, or (under
 *  another map that wears this interface, the HD-2D one) the first of the same candidates that
 *  exists. */
function unitKeyOf(type, owner, look) {
  const iso = skin.view?.iso;
  if (iso) return iso.unitKey(type, owner, look);
  return unitSpriteKeys(type, civShortName(owner), look).find((k) => Object.hasOwn(SPRITES, k)) ?? null;
}

export function isoSkin() {
  return skin.on;
}

/** Whether the HD-2D obsidian-and-filigree interface is active. */
export function hd2dSkin() {
  return skin.on && document.documentElement.classList.contains("hd2d");
}

const spriteUrl = (key) => new URL(Object.hasOwn(CARDS, key) ? `./r3d/hd2d/art/${key}.png` : `./iso/${key}.png`, import.meta.url).href;

// ---------------------------------------------------------------------------------------------
// Icons

/** An interface icon of the M7 set: `ui_<name>` (the action tiles, 48 CSS px) or `ui_<name>_s`
 *  (the bar and the lists, 32 and smaller) drawn at `px` CSS px; null when there is no such icon.
 *  The icons are smooth flat art stored at twice those sizes (96 and 64 px), sharp on 2x screens. */
export function isoIcon(name, { px = 32, title, cls } = {}) {
  const key = px > 32 ? `ui_${name}` : `ui_${name}_s`;
  if (!Object.hasOwn(SPRITES, key)) return null;
  const im = document.createElement("img");
  im.src = spriteUrl(key);
  im.width = px;
  im.height = px;
  im.alt = "";
  im.draggable = false;
  im.className = `iso-icon${cls ? ` ${cls}` : ""}`;
  if (title) im.title = title;
  return im;
}

/** A map sprite (a building, an overlay, a unit) fitted by its opaque box into `maxWidth` by
 *  `px` CSS pixels, as a span with the sprite as its background. Null for a missing sprite. */
export function spriteIcon(key, px, { title, cls, flip = false, maxWidth = px } = {}) {
  const s = SPRITES[key] ?? CARDS[key];
  if (!s) return null;
  const [x0, y0, x1, y1] = s.box;
  const k = Math.min(maxWidth / (x1 - x0), px / (y1 - y0));
  const el = document.createElement("span");
  el.className = `iso-sprite${cls ? ` ${cls}` : ""}`;
  el.style.cssText = `width:${Math.round((x1 - x0) * k)}px;height:${Math.round((y1 - y0) * k)}px;background-image:url(${spriteUrl(key)});background-size:${s.w * k}px ${s.h * k}px;background-position:${-x0 * k}px ${-y0 * k}px;${flip ? "transform:scaleX(-1);" : ""}`;
  if (title) el.title = title;
  el.setAttribute("aria-hidden", "true");
  return el;
}

/** The 2D art's icon names (look.js callers: `icon16/gold`, `icon8/moves`, ...) -> the M7 set. */
const ART_ICONS = {
  gold: "gold", commerce: "commerce", trade: "commerce", food: "food", production: "production", research: "research",
  research_needed: "research_needed", culture: "culture", espionage: "espionage", happy: "happy", unhappy: "unhappy", angrypop: "unhappy",
  healthy: "health", unhealthy: "unhealthy", greatpeople: "greatpeople", strength: "strength", moves: "moves", defense: "defense",
  mana: "mana", golden_age: "goldenage", anarchy: "anarchy", stasis: "stasis", ai_idle: "ai_idle", turn: "endturn", turn_wait: "turn_wait",
  civic_government: "civics", civic_cultural_values: "culture", civic_labor: "production", civic_economy: "commerce", civic_membership: "diplomacy",
};

/** The M7 icon standing for a 2D art icon (`icon16/<x>`, 32 px; `icon8/<x>`, 16 px inline), or null.
 *  A mana sphere has its own orb (`ui_sphere_<x>`), the generic mana icon when it has none. */
export function isoIconFor(artName, { title, cls } = {}) {
  const m = /^icon(8|16)\/(.+)$/.exec(artName ?? "");
  if (!m) return null;
  let n = m[2];
  if (n.startsWith("armageddon_")) n = "armageddon";
  else if (n.startsWith("sphere_") && !Object.hasOwn(SPRITES, `ui_${n}_s`)) n = "mana";
  const name = ART_ICONS[n] ?? (Object.hasOwn(SPRITES, `ui_${n}_s`) ? n : null);
  return name ? isoIcon(name, { px: m[1] === "8" ? 16 : 32, title, cls }) : null;
}

/** The M7 icon name of spell `spell` (a SpellType index or name): its own (`spell_<type>`, SPELL_
 *  dropped, lower case), the shared spell icon when it has none. */
export function spellIconName(spell) {
  const t = typeof spell === "number" ? tname("SpellType", spell) : spell;
  const n = t ? `spell_${String(t).replace(/^SPELL_/, "").toLowerCase()}` : null;
  return n && Object.hasOwn(SPRITES, `ui_${n}_s`) ? n : "spell";
}

/** A building's own M7 icon (`ui_building_<type>`, BUILDING_ dropped, lower case) at `px` CSS px,
 *  or null when it has none. */
export function isoBuildingIcon(type, { px = 32, title, cls } = {}) {
  if (!type) return null;
  return isoIcon(`building_${type.replace(/^BUILDING_/, "").toLowerCase()}`, { px, title, cls });
}

/** A civic's own M7 icon (`ui_civic_<type>`, CIVIC_ dropped, lower case; `civic` a CivicType index or
 *  name) at `px` CSS px, or null when it has none. */
export function isoCivicIcon(civic, { px = 32, title, cls } = {}) {
  const t = typeof civic === "number" ? tname("CivicType", civic) : civic;
  return t ? isoIcon(`civic_${String(t).replace(/^CIVIC_/, "").toLowerCase()}`, { px, title, cls }) : null;
}

const ROMAN = ["", "I", "II", "III", "IV", "V"];

/** The promotions whose seal is another's icon (they have none of their own). */
const ISO_PROMO_ALIAS = { AMBUSH: "HIDDEN_NATIONALITY", WOUNDED: "WITHERED", GOBLIN: "ORC", METTLE: "VALOR", PACK_HARDENED: "WINTERBORN", WINTERS_WRATH: "WINTERBORN" };

/** The perks of a career (docs/PROMOTIONS.md: the archetype, the specialties, a unit's own role and a
 *  Somnium anatomy) by the icon each borrows, chosen for what the perk does. No two archetypes share
 *  one, nor an archetype and a specialty, so a unit's own seals differ; the lilac rim (iso.css
 *  `.perk`) tells them from the promotion the icon belongs to. */
const PERK_ICONS = {
  heavy: "ARCHETYPE_JUGGERNAUT ROLE_COLOSSUS ROLE_LIVING_ENGINE ROLE_ARCHDEMON",
  defensive: "ARCHETYPE_BULWARK ROLE_LIVING_WALL ROLE_STANDARD_BEARER ROLE_GUARDIAN_FLAME ROLE_CRUSADE_CAPTAIN ROLE_STONE_WALL ROLE_GRAND_MARSHAL",
  dance_of_blades: "ARCHETYPE_DUELIST ROLE_RAPTOR ROLE_SWASHBUCKLER ROLE_FOREST_LANCER ROLE_CHIEFTAIN ROLE_KNIGHT_CHAMPION ANATOMY_SCYTHES",
  golden_hammer: "ARCHETYPE_MAULER ROLE_GORER ROLE_BRUTE ROLE_WARLORD ROLE_WRECKER ROLE_BOAR_CHARGER ROLE_AVALANCHE",
  boarding: "ARCHETYPE_HARPOONIST ROLE_CHAIN_BOLT",
  held: "ARCHETYPE_ABDUCTOR ROLE_ENTICER ROLE_DROWNER ROLE_SOUL_TAKER ROLE_WILD_HUNTSMAN",
  inquisitor: "ARCHETYPE_WITCH_HUNTER ROLE_GHOST_BLADE ROLE_SERPENT_KING",
  formation: "ARCHETYPE_PIKEMAN",
  enraged: "ARCHETYPE_BERSERKER ROLE_RAVAGER ROLE_AVENGER ROLE_WARBRINGER ROLE_FURY ROLE_FROSTFANG ROLE_WRATH_UNBOUND ROLE_FALLEN_FLAME",
  marksman: "ARCHETYPE_MARKSMAN ROLE_MASTER_ARCHER ROLE_LANTERN_BEARER",
  mobility: "ARCHETYPE_SKIRMISHER ROLE_HUNT_LORD",
  sundered: "ARCHETYPE_BREACHER ROLE_CITY_BURNER ROLE_RUNESMITH ROLE_OATHBREAKER ROLE_CONQUEROR ROLE_SIEGEBREAKER ROLE_SIEGE_BEAST",
  undead_slaying: "ARCHETYPE_REAPER ROLE_MAN_EATER ROLE_EXECUTIONER ROLE_CURSEBEARER ROLE_PACK_HUNTER ROLE_NIGHTBLADE ROLE_SOUL_REAPER ROLE_BLOOD_HUNTER ROLE_RAIDER_LORD ROLE_CONDOTTIERE",
  barrage: "ARCHETYPE_FUSILLADE ANATOMY_SPINES",
  medic: "ARCHETYPE_PHYSICIAN ROLE_FIELD_SURGEON ROLE_SUN_PROPHET ROLE_DARK_PROPHET ROLE_ARCHANGEL ROLE_FOREST_LORD",
  shock: "SPECIALTY_SWORDSMAN",
  horselord: "SPECIALTY_HORSE",
  cover: "SPECIALTY_BOW",
  sentry: "SPECIALTY_SCOUT",
  magic_resistance: "SPECIALTY_MAGE",
  blessed: "SPECIALTY_PRIEST",
  city_raider: "SPECIALTY_CITY_ASSAULT",
  woodsman: "SPECIALTY_WOODS",
  guerilla: "SPECIALTY_HILLS",
  nomad: "SPECIALTY_DESERT",
  winterborn: "SPECIALTY_WINTER",
  bounty_hunter: "SPECIALTY_VETERAN_HUNTER",
  strong: "SPECIALTY_BULLY",
  godslayer: "SPECIALTY_HERO_SLAYER",
  demon_slaying: "SPECIALTY_BANISHMENT",
  charmed: "ROLE_TEMPTRESS",
  burning_blood: "ROLE_LIVING_PYRE",
  plague_carrier: "ROLE_PLAGUE_BEARER",
  plagued: "ROLE_PESTILENCE",
  timor_mask: "ROLE_SHAPE_THIEF",
  fear: "ROLE_DREAD_HERALD",
  crazed: "ROLE_MADDENER",
  scourge: "ANATOMY_TENTACLE",
  vile_touch: "ANATOMY_VENOM ROLE_VENOMOUS",
  widow_feast: "ANATOMY_MAW",
  stealth: "ANATOMY_EYES",
  vampire: "ANATOMY_PROBOSCIS",
  mutated: "ANATOMY_WARP",
};
const PERK_ICON = Object.fromEntries(Object.entries(PERK_ICONS).flatMap(([icon, perks]) => perks.split(" ").map((p) => [p, icon])));

/** The icon (`ui_promo_<icon>`) of promotion family `f` (PROMOTION_ and the level digit dropped), and
 *  whether it is a career's perk (a caster's first and second sphere are, by the sphere's own icon). */
export function promoIcon(f) {
  if (Object.hasOwn(PERK_ICON, f)) return { icon: PERK_ICON[f], perk: true };
  const sphere = /^(?:PRIMARY|SECONDARY)_(.+)$/.exec(f);
  if (sphere) return { icon: sphere[1].toLowerCase(), perk: true };
  return { icon: (ISO_PROMO_ALIAS[f] ?? f).toLowerCase().replace(/_$/, ""), perk: false };
}

/** A promotion as the skin's seal: its family's M7 icon (`ui_promo_<family>`: PROMOTION_ and the
 *  level digit dropped, or the one it borrows, `promoIcon`) on a gilt disc, the level (the type
 *  name's last digit) as a badge, a red rim for an affliction (`harmful`, the 2D art's affliction
 *  family), a lilac one for a career's perk; `px` the seal's CSS px. Null when the family has no icon. */
export function isoPromotionIcon(type, { px = 32, title, harmful = false } = {}) {
  const m = /^PROMOTION_(.+?)(\d)?$/.exec(type ?? "");
  if (!m) return null;
  const { icon, perk } = promoIcon(m[1]);
  const im = isoIcon(`promo_${icon}`, { px: px >= 32 ? 32 : 16 });
  if (!im) return null;
  const el = h(`span.iso-seal${harmful ? ".bad" : perk ? ".perk" : ""}`, { style: { width: `${px}px`, height: `${px}px` } }, im);
  const lv = m[2] ? ROMAN[Number(m[2])] ?? m[2] : "";
  if (lv) el.append(h("b.lv", lv));
  if (title) el.title = title;
  return el;
}

/** A progress bar of the skin (the reference's population bar): a gold-framed black track with a
 *  bright fill, `w` CSS px wide; `next` is the part expected next turn. */
export function isoBar(frac, { w = 120, next = null, kind = "", title } = {}) {
  const f = Math.max(0, Math.min(1, Number(frac) || 0));
  const bar = h(`span.iso-bar${kind ? `.${kind}` : ""}`, { style: { width: `${w}px` }, title: title ?? null });
  if (next !== null && next > f) bar.append(h("span.next", { style: { width: `${Math.round(100 * Math.min(1, next))}%` } }));
  bar.append(h("span.fill", { style: { width: `${Math.round(100 * f)}%` } }));
  return bar;
}

// --- the orders' icons ------------------------------------------------------------------------

const MISSION_ICONS = {
  MISSION_SKIP: "skip", MISSION_SLEEP: "sleep", MISSION_FORTIFY: "fortify", MISSION_HEAL: "heal", MISSION_SENTRY: "sentry",
  MISSION_PLUNDER: "seapatrol", MISSION_PILLAGE: "pillage", MISSION_SABOTAGE: "sabotage", MISSION_DESTROY: "destroy",
  MISSION_STEAL_PLANS: "steal_plans", MISSION_ESPIONAGE: "espionage", MISSION_INFILTRATE: "infiltrate", MISSION_RECON: "explore",
  MISSION_RANGE_ATTACK: "rangeattack", MISSION_BOMBARD: "bombard", MISSION_AIRBOMB: "bombard", MISSION_AIRSTRIKE: "bombard",
  MISSION_FOUND: "found", MISSION_SPREAD: "spread", MISSION_SPREAD_CORPORATION: "spread", MISSION_JOIN: "join",
  MISSION_CONSTRUCT: "construct", MISSION_DISCOVER: "discover", MISSION_HURRY: "hurry", MISSION_TRADE: "trade_mission",
  MISSION_GREAT_WORK: "greatwork", MISSION_GOLDEN_AGE: "goldenage", MISSION_LEAD: "lead", MISSION_AIRLIFT: "goto",
  MISSION_PARADROP: "goto", MISSION_MOVE_TO: "goto", MISSION_ROUTE_TO: "road", MISSION_AIRPATROL: "seapatrol", MISSION_SEAPATROL: "seapatrol",
};
const MODE_ICONS = {
  INTERFACEMODE_GO_TO: "goto", INTERFACEMODE_GO_TO_TYPE: "goto", INTERFACEMODE_GO_TO_ALL: "goto", INTERFACEMODE_ROUTE_TO: "road",
  INTERFACEMODE_AIRLIFT: "goto", INTERFACEMODE_RECON: "explore", INTERFACEMODE_PARADROP: "goto", INTERFACEMODE_AIRBOMB: "bombard",
  INTERFACEMODE_RANGE_ATTACK: "rangeattack", INTERFACEMODE_AIRSTRIKE: "bombard", INTERFACEMODE_REBASE: "goto",
  // This game's Break ice order (the art of the spell it was).
  BREAK_ICE: "spell_icebreak",
};
const COMMAND_ICONS = {
  COMMAND_PROMOTION: "promote", COMMAND_UPGRADE: "upgrade", COMMAND_AUTOMATE: "automate", COMMAND_AUTOMATE_SPELL: "spell",
  COMMAND_WAKE: "wake", COMMAND_CANCEL: "cancel", COMMAND_CANCEL_ALL: "cancel", COMMAND_STOP_AUTOMATION: "cancel",
  COMMAND_DELETE: "disband", COMMAND_GIFT: "gift", COMMAND_LOAD: "board", COMMAND_LOAD_UNIT: "board",
  COMMAND_UNLOAD: "unload", COMMAND_UNLOAD_ALL: "unload", COMMAND_CAST: "spell",
};
const AUTOMATE_ICONS = { AUTOMATE_EXPLORE: "explore", AUTOMATE_RELIGION: "spread" };

/** The sprite of a worker's build: the map's own improvement (a farm, a mine ...), a road, or the
 *  feature it clears. */
function buildSprite(b) {
  if (b?.route !== null && b?.route !== undefined) return { icon: "road" };
  const imp = b?.improvement !== null && b?.improvement !== undefined ? tname("ImprovementType", b.improvement) : null;
  if (imp) {
    if (skin.view?.renderer?.() === "hd2d" && IMPROVEMENTS[imp]) return { sprite: IMPROVEMENTS[imp] };
    const key = ISO_TABLES.improvementSprites(imp).find((k) => Object.hasOwn(SPRITES, k));
    if (key) return { sprite: key };
  }
  const t = b?.type ?? "";
  if (/JUNGLE/.test(t)) return { sprite: "feat_jungle", cancel: true };
  if (/FOREST/.test(t)) return { sprite: "feat_forest", cancel: true };
  if (/SCRUB|FALLOUT/.test(t)) return { sprite: "feat_scrub", cancel: true };
  return { icon: "production" };
}

/** An order's icon for its tile (`px` CSS px): an M7 interface icon or, for a build, the map
 *  sprite of what it builds. `a` is a `group` query action. */
export function actionIcon(a, px = 40) {
  let name = null;
  if (a.kind === "mission") {
    const m = tname("MissionType", a.mission);
    if (m === "MISSION_BUILD") {
      const b = buildSprite(S.data?.tables?.BuildType?.[a.data1]);
      if (b.sprite) {
        const box = h("span.iso-build", spriteIcon(b.sprite, px));
        if (b.cancel) box.append(isoIcon("cancel", { px: 16, cls: "badge" }));
        return box;
      }
      name = b.icon;
    } else name = MISSION_ICONS[m] ?? "goto";
  } else if (a.kind === "target") name = MODE_ICONS[a.mode] ?? "goto";
  else if (a.kind === "command" || a.kind === "load") {
    const c = tname("CommandType", a.command);
    // Cancelling every order and stopping the automation each carry the cancel mark on another icon.
    if (c === "COMMAND_CANCEL_ALL") return h("span.iso-build", isoIcon("goto", { px: 32 }), isoIcon("cancel", { px: 16, cls: "badge" }));
    if (c === "COMMAND_STOP_AUTOMATION") return h("span.iso-build", isoIcon("automate", { px: 32 }), isoIcon("cancel", { px: 16, cls: "badge" }));
    name = COMMAND_ICONS[c] ?? (a.kind === "load" ? "board" : "cancel");
  }
  else if (a.kind === "automate") name = AUTOMATE_ICONS[tname("AutomateType", a.automate)] ?? "automate";
  else if (a.kind === "spell") name = spellIconName(a.spell);
  else if (a.kind === "promotion") name = "promote";
  else if (a.kind === "upgrade") {
    const figure = unitFigure(a.unit, me()?.player, px);
    if (figure) return h("span.iso-build", figure, isoIcon("upgrade", { px: 16, cls: "badge" }));
    name = "upgrade";
  }
  const size = { px: px > 32 ? 48 : 32 };
  return isoIcon(name ?? "goto", size) ?? isoIcon("goto", size);
}

/** The hand-painted miniatures in title/knowledge.webp. Each line is one row of ten.
 *  Key by type so that a reordered data table cannot put the wrong picture on a tech. */
const TECH_TILES = new Map(`
  AGRICULTURE ALTERATION ANCIENT_CHANTS ANIMAL_HANDLING ANIMAL_HUSBANDRY ANIMAL_MASTERY ARCANE_LORE ARCHERY ARETE ASTRONOMY
  BLASTING_POWDER BOWYERS BRONZE_WORKING CALENDAR CARTOGRAPHY CODE_OF_LAWS COMMUNE_WITH_NATURE CONSTRUCTION CORRUPTION_OF_SPIRIT CRAFTING
  CURRENCY DECEPTION DIVINATION DIVINE_ESSENCE DRAMA EDUCATION ELEMENTALISM ENGINEERING EXPLORATION FANATICISM
  FERAL_BOND FESTIVALS FEUDALISM FISHING FUTURE_TECH GUILDS HIDDEN_PATHS HONOR HORSEBACK_RIDING HUNTING
  INFERNAL_PACT IRON_WORKING KNOWLEDGE_OF_THE_ETHER MACHINERY MALEVOLENT_DESIGNS MASONRY MATHEMATICS MEDICINE MERCANTILISM MESSAGE_FROM_THE_DEEP
  MILITARY_STRATEGY MIND_STAPLING MINING MITHRIL_WEAPONS MITHRIL_WORKING MYSTICISM NECROMANCY NEVER OMNISCIENCE OPTICS
  ORDERS_FROM_HEAVEN PASS_THROUGH_THE_ETHER PHILOSOPHY POISONS PRECISION PRIESTHOOD RAGE RELIGIOUS_LAW RIGHTEOUSNESS SAILING
  SANITATION SEAFARING SMELTING SORCERY STIRRUPS STRENGTH_OF_WILL TAXATION THEOLOGY TRADE WARFARE
  WARHORSES WAY_OF_THE_EARTHMOTHER WAY_OF_THE_FORESTS WAY_OF_THE_WICKED WAY_OF_THE_WISE WRITING
`.trim().split(/\s+/).map((key, i) => [`TECH_${key}`, i]));

/** A new tech without a painting keeps the caller's existing symbol or text. */
export function techIcon(id, px) {
  if (!hd2dSkin()) return null;
  const i = TECH_TILES.get(tname("TechType", id));
  if (i === undefined) return null;
  return h("span.tech-art", {
    "aria-hidden": "true",
    style: { width: `${px}px`, height: `${px}px`, backgroundPosition: `${(i % 10) * 100 / 9}% ${Math.floor(i / 10) * 100 / 8}%` },
  });
}

/** The icon of something a tech unlocks (the `techs` query's `unlocks`: `kind` "units",
 *  "builds", "buildings", "religions", "civics" or "mana", `type` its index), 32 CSS px: a unit's
 *  map figure, a build's map sprite, a mana sphere's deposit sprite, a civic's own icon, a building's or a religion's icon of the 2D art (as the city screen
 *  lists them), else the interface icon of its kind. */
export function unlockIcon(kind, type) {
  if (kind === "units") {
    const fig = unitFigure(type, me()?.player, 32);
    if (fig) return fig;
  } else if (kind === "builds") {
    const b = buildSprite(S.data?.tables?.BuildType?.[type]);
    if (b.sprite) {
      const box = h("span.iso-build", spriteIcon(b.sprite, 32));
      if (b.cancel) box.append(isoIcon("cancel", { px: 16, cls: "badge" }));
      return box;
    }
    return isoIcon(b.icon, { px: 32 });
  } else if (kind === "buildings" || kind === "religions") {
    const art = typeIconOf(kind === "buildings" ? "building" : "religion", type, 16);
    if (art) return art;
  } else if (kind === "civics") {
    const art = isoCivicIcon(type, { px: 32 });
    if (art) return art;
  } else if (kind === "mana") {
    // A mana sphere that counts from the tech: its deposit's map sprite.
    const key = manaSpriteKey(tname("BonusType", type));
    const art = key ? spriteIcon(key, 32) : null;
    if (art) return art;
  }
  return isoIcon({ units: "strength", buildings: "cities", religions: "religion", civics: "civics" }[kind] ?? "research", { px: 32 });
}

/** The selection's portrait (one unit selected): its map figure on the painted meadow
 *  (`ui_backdrop`), in a gold frame; `tip` its tooltip (else its type's card); with `onOpen`, a
 *  button (a click, Enter or Space calls it). */
export function portrait(type, owner, { tip = null, onOpen = null, look } = {}) {
  const attrs = { tip: tip ?? infoTip("UnitType", type) };
  if (onOpen) {
    Object.assign(attrs, {
      class: "opens",
      role: "button",
      tabIndex: 0,
      "aria-label": "Its unit card",
      onclick: (ev) => onOpen(ev),
      onkeydown: (ev) => {
        if (ev.key !== "Enter" && ev.key !== " ") return;
        ev.preventDefault();
        ev.stopPropagation();
        onOpen(ev);
      },
    });
  }
  // The HD-2D orders panel has a 74px frame with a 2px border on each side.
  const figure = unitFigure(type, owner, 84, hd2dSkin() ? 70 : 84, look);
  return h("div.iso-portrait", attrs, figure, onOpen ? h("span.portrait-card-cue", { "aria-hidden": "true" }, "i") : null);
}

/** Unit type `type`'s map figure for `owner`, fitted into `maxWidth` by `px` CSS pixels. */
export function unitFigure(type, owner, px, maxWidth = px, look = recruitLook(type, owner)) {
  const key = unitKeyOf(type, owner, look);
  if (!key) return null;
  const el = spriteIcon(key, px, { cls: "figure", maxWidth });
  // The watch has a uniform and carts have shaded hardware even in previews.
  const style = unitStyle(key, type, civShortName(owner), look);
  if (el && style && (look || style.drawn || style.fittings)) {
    // Keep the same opaque box and sizing as spriteIcon. Share the painted source
    // across the selection, promotion preview, tooltips and squad tokens.
    const id = `${key}~${style.id}`;
    if (!portraits.has(id)) {
      const im = new Image();
      im.src = spriteUrl(key);
      portraits.set(id, im.decode().then(() => paintUnit(im, style).toDataURL()).catch(() => spriteUrl(key)));
    }
    portraits.get(id).then((url) => { el.style.backgroundImage = `url(${url})`; });
  }
  return el;
}

const portraits = new Map();

// ---------------------------------------------------------------------------------------------
// Frames: nine-slices drawn on the 2 px grid

const C = {
  k: "#0c0703", // the outline
  L: "#ffe58c", // gold, lit
  G: "#f0b443", // gold
  D: "#a86d1c", // gold in shade
  B: "#5a3a10", // bronze, deep
  Y: "#fff7d2", // a glint
  M: "#7a6a4c", // a dulled rule (disabled)
  m: "#4a4030",
  E: "#c84a38", // crimson (danger)
  e: "#6a1a14",
};

/** The frames: `band` the rule's colours from its upper or left side to its lower or right side
 *  (every edge the same way, so the frame reads as a gilt bar lit from the upper left), `nail` a
 *  corner ornament (rows of colour keys, centred on the corner), `out` the art px the frame reaches
 *  outside its box (for the nails), `in` the art px its nails reach inside. */
const NAIL = [
  ".kkkkkkk.",
  "kLLLLLGDk",
  "kLGGGGGDk",
  "kLGkkkGDk",
  "kLGkYkGDk",
  "kLGkkkGDk",
  "kLGGGGGDk",
  "kGDDDDDDk",
  ".kkkkkkk.",
];
const STUD = [".kkk.", "kLLGk", "kLYDk", "kGDDk", ".kkk."];
/** The panels' corner: the reference's gilt knot (cut from its city panel's corner on the 2 px grid
 *  and cleaned), anchored at the rule's outer corner and mirrored at the others. ' ' cuts the
 *  rule away (the corner is open), '.' keeps it, the rest are colour keys. */
const KNOT = [
  "     kDDkk....",
  "    DGLLGD....",
  "   kDLGGD.....",
  "  kkDLGDkk....",
  " kkDGLGkkk....",
  "kGLLGGGGGkGLGk",
  "kGLGGDkLLDkDkk",
  "kGLGkDDGLDk...",
  "kGLDkGLLDkk...",
  "kDGDkDDDkk....",
  "kDDDkDkkk.....",
  ".....LDk......",
  ".....GD.......",
  "..............",
];
const FRAMES = {
  panel: { band: "kLGDk", knot: KNOT, out: 0, in: 9 },
  inset: { band: "kDk", nail: null, out: 0, in: 0 },
  tile: { band: "kGDk", nail: null, out: 0, in: 0 },
  "tile-hover": { band: "kLGk", nail: null, out: 0, in: 0 },
  "tile-down": { band: "kDBk", nail: null, out: 0, in: 0 },
  "tile-off": { band: "kMmk", nail: null, out: 0, in: 0 },
  "tile-danger": { band: "kEek", nail: null, out: 0, in: 0 },
  primary: { band: "kLGDk", nail: STUD, out: 1, in: 1 },
  bar: { band: "kGk", nail: null, out: 0, in: 0 },
};

/** Draws frame `f` at `k` device px per art px: { canvas, slice (art px), band (art px) }. */
function drawFrame(f, k) {
  const n = f.band.length;
  const nail = f.nail ?? [];
  const slice = f.out + n + f.in;
  const size = slice * 2 + 2;
  const c = document.createElement("canvas");
  c.width = size * k;
  c.height = size * k;
  const g = c.getContext("2d");
  const px = (x, y, key) => {
    const col = C[key];
    if (!col) return;
    g.fillStyle = col;
    g.fillRect(x * k, y * k, k, k);
  };
  const o = f.out;
  const lo = o;
  const hi = size - o - n; // the far band's first row / column
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const inH = (y >= lo && y < lo + n) || (y >= hi && y < hi + n);
      const inV = (x >= lo && x < lo + n) || (x >= hi && x < hi + n);
      const within = x >= lo && x < hi + n && y >= lo && y < hi + n;
      if (!within || (!inH && !inV)) continue;
      const i = y >= hi ? y - hi : y - lo; // the band row, top to bottom
      const j = x >= hi ? x - hi : x - lo; // the band column, left to right
      if (inH && !inV) px(x, y, f.band[i]);
      else if (inV && !inH) px(x, y, f.band[j]);
      else {
        // A corner square: mitred, each pixel from the edge it is nearer.
        const dh = y >= hi ? n - 1 - i : i;
        const dv = x >= hi ? n - 1 - j : j;
        px(x, y, f.band[dh <= dv ? i : j]);
      }
    }
  }
  if (nail.length) {
    const s = nail.length;
    for (const [cx, cy] of [[lo, lo], [hi, lo], [lo, hi], [hi, hi]]) {
      const x0 = cx + Math.floor((n - s) / 2);
      const y0 = cy + Math.floor((n - s) / 2);
      nail.forEach((row, dy) => [...row].forEach((key, dx) => px(x0 + dx, y0 + dy, key)));
    }
  }
  if (f.knot) {
    for (const [right, bottom] of [[false, false], [true, false], [false, true], [true, true]]) {
      f.knot.forEach((row, dy) =>
        [...row].forEach((key, dx) => {
          const x = right ? hi + n - 1 - dx : lo + dx;
          const y = bottom ? hi + n - 1 - dy : lo + dy;
          if (key === " ") g.clearRect(x * k, y * k, k, k);
          else px(x, y, key);
        }),
      );
    }
  }
  return { canvas: c, slice, band: n };
}

/** The panels' navy with a faint grain: a tile of 2 px blocks a few shades apart (seeded, so
 *  every page draws the same grain). */
function grain(k) {
  const n = 48;
  const c = document.createElement("canvas");
  c.width = n * k;
  c.height = n * k;
  const g = c.getContext("2d");
  let seed = 0x2f6e2b1;
  const rnd = () => ((seed = (Math.imul(seed, 1103515245) + 12345) >>> 0) / 2 ** 32);
  for (let y = 0; y < n; y += 2) {
    for (let x = 0; x < n; x += 2) {
      const r = rnd();
      if (r < 0.62) continue;
      g.fillStyle = r < 0.8 ? "rgba(90,140,255,0.025)" : r < 0.93 ? "rgba(0,0,10,0.08)" : "rgba(140,180,255,0.035)";
      g.fillRect(x * k, y * k, 2 * k, 2 * k);
    }
  }
  return c;
}

let framesDpr = 0;
/** Defines, for each frame `x`, `--iso-x` (a border-image at the 2 px grid, pre-scaled to the
 *  device pixels) and `--iso-x-w` (its band, the box's border width); and `--iso-grain`. */
export function installFrames() {
  const dpr = Math.max(1, Math.round(Math.min(globalThis.devicePixelRatio || 1, 3)));
  if (dpr === framesDpr) return;
  framesDpr = dpr;
  const hu = 2;
  const k = hu * dpr;
  const lines = [];
  for (const [name, f] of Object.entries(FRAMES)) {
    const d = drawFrame(f, k);
    lines.push(`  --iso-${name}: url(${d.canvas.toDataURL()}) ${d.slice * k} / ${d.slice * hu}px / ${f.out * hu}px stretch;`);
    lines.push(`  --iso-${name}-w: ${d.band * hu}px;`);
  }
  lines.push(`  --iso-grain: url(${grain(dpr).toDataURL()});`);
  lines.push(`  --iso-grain-size: 96px 96px;`);
  let st = document.getElementById("iso-frames");
  if (!st) {
    st = document.createElement("style");
    st.id = "iso-frames";
    document.head.append(st);
  }
  st.textContent = `:root {\n${lines.join("\n")}\n}\n`;
}

// ---------------------------------------------------------------------------------------------
// The skin on and off: the page's elements rearranged

/** The advisor buttons the rail takes, ordered and grouped by domain (`realm`, `arcana`, `war`,
 *  `foreign`), with their icons; the rest of the menu stays in the top bar as icon buttons. */
const RAIL = [
  ["btn-research", "research", "arcana"],
  ["btn-cities", "cities", "realm"],
  ["btn-civics", "civics", "realm"],
  ["btn-governors", "promo_command", "realm"],
  ["btn-trade", "commerce", "realm"],
  ["btn-techs", "techs", "arcana"],
  ["btn-religion", "religion", "arcana"],
  ["btn-rituals", "spell", "arcana"],
  ["btn-armies", "units", "war"],
  ["btn-crusades", "attack", "war"],
  ["btn-seas", "promo_navigation", "war"],
  ["btn-diplo", "diplomacy", "foreign"],
  ["btn-vassals", "building_hall_of_kings", "foreign"],
  ["btn-houses", "building_hall_of_kings", "foreign"],
];
const SYSTEM = [
  ["btn-achievements", "greatpeople"],
  ["btn-tools", "settings"],
  ["btn-save", "save"],
  ["btn-load", "load"],
  ["btn-new", "newgame"],
  ["btn-keys", "help"],
  ["btn-title", "map"],
];
const LAYERS = { terrain: "terrain", political: "political", yield: "yields", sea: "promo_navigation", trade: "commerce" };

/** Where each moved element came from, to put it back when the skin goes. */
const homes = new Map();

function moveTo(el, parent) {
  if (!el || !parent || el.parentElement === parent) return;
  if (!homes.has(el)) homes.set(el, { parent: el.parentElement, next: el.nextSibling });
  parent.append(el);
}

function restore() {
  for (const [el, { parent, next }] of [...homes].reverse()) {
    if (next && next.parentElement === parent) parent.insertBefore(el, next);
    else parent.append(el);
  }
  homes.clear();
}

/** Gives a static button its icon (kept, hidden by CSS, when the skin is off). */
function dress(el, icon, px) {
  if (!el || el.querySelector(":scope > .iso-only")) return;
  const im = isoIcon(icon, { px, cls: "iso-only" });
  if (im) el.prepend(im);
}

// The camera aims within one central rectangle. At far zoom the map can also fit names
// in gaps between these panels, whose bounds only need measuring when the layout changes.
const MAP_PANELS = ["top", "rituals", "doom-events", "bottom", "side", "iso-city", "iso-corner", "end-turn", "iso-rail", "hd-pennant", "hd-research-dock"];

/** The panels' reach into the map (MapView.insets): the top bar, the rail, the right-hand
 *  column, and the selection's card with the strip of the plot's units over it (at least its usual
 *  height, so a unit selected under where the card is about to appear is brought clear of it).
 *  On a phone on its side with a controller commanding units, the bottom bar's buttons are hidden
 *  (iso.css, gamepad.js `pad-command`) and the map reaches down to the button legend. */
export function updateInsets() {
  const v = skin.view;
  if (!v) return;
  v.labelObstacles = [];
  if (!skin.on) {
    v.insets = { top: 0, right: 0, bottom: 0, left: 0 };
    return;
  }
  const side = document.getElementById("side");
  // getClientRects: a fixed element has no offsetParent even when shown.
  const shown = (el) => (el && el.getClientRects().length ? el.getBoundingClientRect() : null);
  // The card, and the strip of the plot's units standing over it on a wide screen (units.js).
  const sideBox = shown(side);
  const strip = side?.querySelector(".iso-strip");
  const stripBox = shown(strip);
  const card = sideBox ? Math.max(sideBox.height, stripBox ? sideBox.bottom - stripBox.top : 0) : 0;
  if (hd2dSkin()) {
    // The HD-2D map covers the viewport, so these are already HUD coordinates in CSS pixels.
    const boxes = MAP_PANELS.map((id) => id === "side" ? sideBox : shown(document.getElementById(id)));
    // On a phone the minimap and the compass row stand outside their panel's own box.
    if (compactScreen()) for (const sel of [".turn", "canvas.minimap"]) boxes.push(shown(document.querySelector(`#iso-corner ${sel}`)));
    // The strip wraps against the right edge. Its empty left margin is
    // open map. Bound all rows so scrolling never exposes a hidden label.
    if (stripBox) {
      let left = stripBox.right;
      for (const child of strip.children) {
        const b = shown(child);
        if (b?.width) left = Math.min(left, b.left);
      }
      if (left < stripBox.right) v.labelObstacles.push([left - 2, stripBox.top - 2, stripBox.right + 2, stripBox.bottom + 2]);
    }
    for (const b of boxes) {
      if (b?.width && b.height) v.labelObstacles.push([b.left - 2, b.top - 2, b.right + 2, b.bottom + 2]);
    }
  }
  const top = document.getElementById("top")?.getBoundingClientRect().bottom ?? 0;
  if (compactScreen()) {
    // A phone (iso.css): the bars span the width; the card sits on the bottom bar (upright) or is
    // a column at the right (on its side). As on a desktop, the card counts with at least the room
    // it usually takes, so a unit selected where it is about to appear is brought clear of it.
    const vh = window.innerHeight;
    const below = Math.max(top, shown(document.getElementById("bottom"))?.bottom ?? 0);
    const bar = vh - (shown(document.getElementById("iso-corner"))?.top ?? vh);
    const upright = globalThis.matchMedia?.("(max-width: 760px)").matches ?? true;
    // On its side with a controller commanding units, only the button legend is at the bottom.
    const command = document.body.classList.contains("pad-command");
    const legend = command ? shown(document.querySelector(".pad-legend")) : null;
    const sideBottom = !command ? Math.ceil(bar) + 8 : legend ? Math.ceil(vh - legend.top) + 6 : 8;
    v.insets = upright
      ? { top: Math.ceil(below) + 4, left: 0, right: 0, bottom: Math.ceil(bar + Math.max(card, Math.min(0.4 * vh, 320))) + 8 }
      : { top: Math.ceil(below) + 4, left: 0, right: 352, bottom: sideBottom };
  } else if (hd2dSkin()) {
    // Keep the party above its orders and the camera clear of the crest rail.
    v.insets = { top: Math.ceil(top) + 10, left: 18, right: 64, bottom: Math.ceil(Math.max(card, 160)) + 18 };
    // The quick city card must clear the top of the squad strip as well as the orders.
    const city = document.getElementById("iso-city");
    if (city) {
      const room = Math.max(0, window.innerHeight - 114 - Math.max(114, Math.ceil(card) + 26));
      city.style.setProperty("--hd-city-room", `${room}px`);
      // A short view uses smaller spacing even with the details open.
      city.classList.toggle("tight", room < 280);
    }
  } else {
    v.insets = { top: Math.ceil(top) + 8, left: 70, right: 332, bottom: Math.ceil(Math.max(card, 200)) + 20 };
  }
  // The city panel ends above the bottom-right cluster (its minimap keeps the map's proportions).
  const corner = document.getElementById("iso-corner");
  if (corner) document.documentElement.style.setProperty("--iso-corner-h", `${Math.ceil(corner.getBoundingClientRect().height)}px`);
}

function ensure(id, parent, tag = "div") {
  let el = document.getElementById(id);
  if (!el) {
    el = document.createElement(tag);
    el.id = id;
    parent.append(el);
  }
  return el;
}

/** The advisors' buttons: on the rail (right edge in HD-2D, left edge in iso), or on a phone
 *  (dom.js `compactScreen`) first in the menu, which folds into its ☰ button there (iso.css). */
function placeRail() {
  const rail = document.getElementById("iso-rail");
  const menu = document.getElementById("menu");
  const buttons = RAIL.map(([id, , group]) => {
    const b = document.getElementById(id);
    if (b) b.dataset.group = group;
    return b;
  }).filter(Boolean);
  // Their homes in order (`restore` puts them back last first, each before the next).
  for (const b of buttons) if (!homes.has(b)) homes.set(b, { parent: b.parentElement, next: b.nextSibling });
  (compactScreen() ? menu : rail)?.prepend(...buttons);
}

let pennantKey = null;

/** The hanging flag (also the game-over screen's): the map banner's cloth and crossbar (flags.js drawFlag) without its pole, at
 *  three times its art pixels, shown at half that (hd2d.css). */
export function pennantFlag(civ, colour) {
  const c = h("canvas.hd-pennant-flag", { width: 84, height: 264, "aria-hidden": "true" });
  const g = c.getContext("2d");
  if (!g) return c;
  g.setTransform(3, 0, 0, 3, -24, -36);
  drawFlag(g, civ, colour);
  return c;
}

/** Top-left hanging faction pennant (HD-2D Proposal C): shows the civilization's flag in the
 *  player's colour (flags.js, as the map flies it), its name, alignment and leader. Click opens Civics; Shift-click centres on the capital. */
export function renderPennant(m) {
  const el = document.getElementById("hd-pennant");
  if (!el) return;
  if (!hd2dSkin() || !m || compactScreen()) {
    el.hidden = true;
    pennantKey = null;
    return;
  }
  const civ = m.civ !== null && m.civ !== undefined ? dname("CivilizationType", m.civ) : "";
  const align = m.alignment !== null && m.alignment !== undefined ? dname("AlignmentType", m.alignment) : "";
  const leader = m.leader !== null && m.leader !== undefined ? dname("LeaderHeadType", m.leader) : (m.name ?? "");
  const religion = m.state_religion !== null && m.state_religion !== undefined ? dname("ReligionType", m.state_religion) : "";
  const col = T.playerColor(m.player, isBarbarian(m.player));
  const key = `${m.player}|${civ}|${align}|${leader}|${religion}|${col}`;
  el.hidden = false;
  if (key === pennantKey && el.childElementCount) return;
  pennantKey = key;
  const sub = [leader, religion].filter(Boolean).join(" · ");
  const capital = () => [...(S.cities?.values?.() ?? [])].find((c) => c.owner === m.player && c.capital) ?? [...(S.cities?.values?.() ?? [])].find((c) => c.owner === m.player);
  fill(
    el,
    h(
      "button.hd-pennant-btn",
      {
        title: `${civ}${align ? ` · ${align}` : ""}${sub ? `\n${sub}` : ""}\nClick: Civics [F3] · Shift-click: center on capital`,
        "aria-label": `${civ}${align ? `, ${align}` : ""}`,
        onclick: (ev) => {
          if (ev.shiftKey) {
            const cap = capital();
            if (cap) emit("center", cap.x, cap.y);
          } else emit("open-screen", "civics");
        },
      },
      pennantFlag(civShortName(m.player), col),
      h(
        "span.hd-pennant-text",
        h("span.hd-pennant-civ", civ || "Empire", align ? h("span.hd-pennant-align", ` · ${align}`) : null),
        sub ? h("span.hd-pennant-sub", sub) : null,
      ),
    ),
  );
}

/** Turns the skin on or off for MapView `view` (main.js, on every renderer change). */
export function setIsoSkin(on, view) {
  on = !!on;
  skin.view = view ?? skin.view;
  if (on === skin.on) return false;
  skin.on = on;
  const root = document.documentElement;
  root.classList.toggle("iso", on);
  if (!on) {
    restore();
    // Take back what the skin added: the static buttons' icons (the 2D art letters a button with
    // one text child only), the folded report, the city panel, the HD-2D docks.
    for (const im of document.querySelectorAll("button > img.iso-only")) im.remove();
    document.body.classList.toggle("bottom-closed", !!skin.bottomWasClosed);
    for (const id of ["iso-city", "hd-pennant", "hd-research-dock"]) {
      const el = document.getElementById(id);
      if (el) {
        el.hidden = true;
        el.replaceChildren();
      }
    }
    cityKey = null;
    pennantKey = null;
    updateInsets();
    return true;
  }
  installIsoFont().then((ok) => ok && root.classList.add("iso-font"));
  installFrames();
  const mapwrap = document.getElementById("mapwrap");
  const pennant = ensure("hd-pennant", mapwrap, "div");
  pennant.hidden = true;
  const resDock = ensure("hd-research-dock", mapwrap, "div");
  resDock.hidden = true;
  const rail = ensure("iso-rail", mapwrap, "nav");
  rail.setAttribute("aria-label", "Advisors");
  const corner = ensure("iso-corner", mapwrap);
  ensure("iso-city", mapwrap, "section").setAttribute("aria-label", "City");
  for (const [id, icon] of RAIL) dress(document.getElementById(id), icon, 32);
  placeRail();
  // A phone turned (or a window resized) across the small-screen layout's edge.
  if (!skin.compactWatch && globalThis.matchMedia) {
    skin.compactWatch = globalThis.matchMedia(COMPACT);
    skin.compactWatch.addEventListener?.("change", () => {
      if (!skin.on) return;
      placeRail();
      updateInsets();
      emit("hud-relayout");
    });
  }
  for (const [id, icon] of SYSTEM) dress(document.getElementById(id), icon, 32);
  const end = document.getElementById("end-turn");
  moveTo(document.querySelector("#mapwrap canvas.minimap"), corner);
  moveTo(document.querySelector("#mapwrap .layers"), corner);
  moveTo(document.querySelector("#mapwrap .zoom"), corner);
  moveTo(document.querySelector("#mapwrap .turn"), corner);
  moveTo(end, corner);
  for (const b of document.querySelectorAll("#mapwrap .layers button")) dress(b, LAYERS[b.dataset.layer] ?? "terrain", 32);
  dress(document.getElementById("zoom-in"), "zoomin", 32);
  dress(document.getElementById("zoom-out"), "zoomout", 32);
  dress(document.querySelector('#bottom-tabs button[data-tab="report"]'), "messages", 16);
  // The panels under the top bar follow its height (it wraps onto a second row when narrow).
  if (!skin.topWatch && typeof ResizeObserver !== "undefined") {
    const top = document.getElementById("top");
    // --iso-top: the bar's bottom (the right column, under the system buttons); --iso-top1: the
    // bottom of the parts that start at its left edge (the left column, beside a wrapped second
    // row): the first row's, or the second's when a wide first row (the phase with the spectator
    // bar) puts the empire's numbers under it.
    const phase = document.getElementById("phase");
    skin.topWatch = new ResizeObserver(() => {
      if (!skin.on) return;
      const left = top.getBoundingClientRect().left;
      let first = phase.getBoundingClientRect().bottom;
      for (const el of top.children) {
        const r = el.getBoundingClientRect();
        if (r.height > 0 && r.left < left + 80) first = Math.max(first, r.bottom);
      }
      root.style.setProperty("--iso-top", `${Math.ceil(top.getBoundingClientRect().bottom)}px`);
      root.style.setProperty("--iso-top1", `${Math.ceil(first)}px`);
    });
    skin.topWatch.observe(top);
  }
  // The map aims at the part of the view the panels leave clear (MapView.insets).
  if (!skin.insetWatch && typeof ResizeObserver !== "undefined") {
    skin.insetWatch = new ResizeObserver(() => {
      updateInsets();
      if (skin.on && skin.view?.r3d?.ts < 60) skin.view.request();
    });
    for (const id of ["mapwrap", ...MAP_PANELS]) {
      const el = document.getElementById(id);
      if (el) skin.insetWatch.observe(el);
    }
  }
  updateInsets();
  // The turn report floats at the top left, folded to its tabs until one is clicked (as it was is
  // put back when the skin goes).
  skin.bottomWasClosed = document.body.classList.contains("bottom-closed");
  document.body.classList.add("bottom-closed");
  if (!skin.folded) {
    skin.folded = true;
    for (const b of document.querySelectorAll("#bottom-tabs button[data-tab]")) {
      b.addEventListener("click", () => skin.on && document.body.classList.remove("bottom-closed"));
    }
  }
  return true;
}

// ---------------------------------------------------------------------------------------------
// The city panel (the reference's right-hand panel)

let focusCity = null;
let cityToken = 0;
let cityKey = null;

/** The city the panel shows: the one last pointed at (`focusOn`), else the capital. */
export function focusOn(id) {
  if (id === focusCity) return;
  focusCity = id;
  renderCityPanel();
}

/** Reads the panel's city again (its screen changed it: worked plots, specialists, the queue). */
export function refreshCityPanel() {
  cityKey = null;
  renderCityPanel();
}

function panelCity() {
  const mine = me()?.player;
  const own = [...(S.cities?.values?.() ?? [])].filter((c) => c.owner === mine);
  return own.find((c) => c.id === focusCity) ?? own.find((c) => c.capital) ?? own[0] ?? null;
}

/** The settlement in the cities list. Prefer the painted HD-2D city at its current tier,
 *  then the settlement sprites kept for every other civilization. */
export function settlementIcon(city, px = 54) {
  const civ = civShortName(city.owner);
  const keys = [...cityKeys(civ, city), ...ISO_TABLES.citySprites(city.size, civ)];
  const key = keys.find((k) => Object.hasOwn(CARDS, k) || Object.hasOwn(SPRITES, k));
  return key ? spriteIcon(key, px, { cls: "settlement" }) : null;
}

/** The city's picture: under the HD-2D map the painting that map draws it with, else the settlement
 *  of its size, in its owner's colour, before the meadow. */
function cityPicture(city) {
  const painted = hd2dSkin() ? cityKeys(civShortName(city.owner), city).find((k) => Object.hasOwn(CARDS, k)) : null;
  if (painted) return h("div.iso-picture.painted", spriteIcon(painted, 100, { cls: "iso-figure", maxWidth: 200 }));
  const keys = ISO_TABLES.citySprites(city.size ?? 1).filter((k) => Object.hasOwn(SPRITES, k));
  const key = keys[0];
  const box = h("div.iso-picture");
  if (!key) return box;
  const store = skin.view?.iso?.sprites;
  const id = store ? store.owned(key, T.playerColor(city.owner, isBarbarian(city.owner))) : key;
  const src = store?.source(id);
  if (src && id !== key) {
    const s = SPRITES[key];
    const [x0, y0, x1, y1] = s.box;
    const k = Math.min(232 / (x1 - x0), 100 / (y1 - y0));
    const c = document.createElement("canvas");
    const dpr = Math.max(1, Math.round(globalThis.devicePixelRatio || 1));
    c.width = Math.round((x1 - x0) * k * dpr);
    c.height = Math.round((y1 - y0) * k * dpr);
    c.style.width = `${Math.round((x1 - x0) * k)}px`;
    c.style.height = `${Math.round((y1 - y0) * k)}px`;
    c.className = "iso-figure";
    const g = c.getContext("2d");
    g.imageSmoothingQuality = "high";
    g.drawImage(src, x0, y0, x1 - x0, y1 - y0, 0, 0, c.width, c.height);
    box.append(c);
  } else box.append(spriteIcon(key, 100, { cls: "iso-figure" }));
  return box;
}

const signed = (n) => `${n >= 0 ? "+" : ""}${n}`;

/** Redraws the city panel (the city may have changed, or the turn). */
export async function renderCityPanel() {
  const el = document.getElementById("iso-city");
  if (!el || !skin.on) return;
  const city = panelCity();
  if (!city || !S.view) {
    cityToken++;
    cityKey = null;
    el.hidden = true;
    fill(el);
    return;
  }
  // Not every command's view (the server counts each): the turn and what the view says of the city.
  const key = `${city.id}|${S.view.turn}|${city.size}|${city.production?.order}|${city.production?.type}|${city.production?.turns}|${city.food_turns}|${city.disorder}|${city.siege?.turn}|${city.siege?.counting}|${city.siege?.relief_turns}|${city.raid?.label}|${city.raid?.percent}`;
  if (key === cityKey && el.childElementCount) return;
  cityKey = key;
  const n = ++cityToken;
  let c;
  try {
    c = await api.query("city", { city: city.id });
  } catch {
    c = null;
  }
  if (n !== cityToken || !skin.on) return;
  el.hidden = false;
  const food = c?.food;
  const prod = c?.production;
  const cur = prod?.current ?? city.production;
  const rates = Object.fromEntries((c?.commerces ?? []).map((x) => [x.commerce, x.rate]));
  const yields = Object.fromEntries((c?.yields ?? []).map((x) => [x.yield, x.rate]));
  // The label names the row (also as its tooltip: short screens show the yields by their icons).
  const row = (icon, label, value, title, tip = null) => h("div.iso-yield", { title: tip ? null : (title ?? label), tip }, isoIcon(icon, { px: 32 }), h("span.label", label), h("span.value", value));
  const tipIcon = (name) => isoIcon(name, { px: 16 });
  const queue = (c?.queue ?? []).slice(0, 4);
  const expanded = el.dataset.city === String(city.id) && el.classList.contains("expanded");
  el.dataset.city = String(city.id);
  el.classList.toggle("expanded", expanded);
  const toggle = h("button.hd-city-details", {
    "aria-expanded": String(expanded),
    onclick: () => {
      const expanded = el.classList.toggle("expanded");
      toggle.setAttribute("aria-expanded", String(expanded));
      toggle.textContent = expanded ? "Less" : "Details";
    },
  }, expanded ? "Less" : "Details");
  fill(
    el,
    h("h3.iso-title", { title: city.capital ? "Your capital" : null }, city.capital ? isoIcon("capital", { px: 16, cls: "capital" }) ?? isoIcon("civics", { px: 16, cls: "capital" }) : null, city.name ?? ""),
    city.siege ? h(`p.siege-status${city.siege.state === "starvation" ? ".bad" : ".warn"}`, { tip: city.siege.text }, city.siege.label) : null,
    // Raids (docs/RAIDS.md, section 8): contested, overrun or stripped, its rule as the tip.
    city.raid ? h(`p.raid-status.${raidTone(city.raid)}`, { tip: city.raid.text }, city.raid.label) : null,
    cityPicture(city),
    h(
      "div.iso-stat",
      { title: food ? `${food.stored}/${food.threshold} food; ${food.turns > 0 ? `grows in ${turns(food.turns)}` : food.difference < 0 ? "starving" : "not growing"}` : null },
      isoIcon("population", { px: 32 }),
      h("span.num", String(city.size ?? "?")),
      h("div.iso-stack", h("span.label", "Population"), food ? isoBar(food.stored / Math.max(1, food.threshold), { w: 168, next: (food.stored + Math.max(0, food.difference)) / Math.max(1, food.threshold), kind: "food" }) : null),
    ),
    h("div.iso-rule"),
    h(
      "div.iso-stat.iso-production",
      { title: prod ? `${prod.stored}/${prod.needed} production, +${prod.rate}/turn` : null },
      isoIcon("production", { px: 32 }),
      h(
        "div.iso-stack",
        h("span.label", "Production"),
        h("span.sub", cur ? `${orderName(cur.order, cur.type)}${cur.turns !== undefined && cur.turns !== null ? ` (${cur.turns})` : ""}` : "nothing"),
        prod?.needed > 0 ? isoBar(prod.stored / prod.needed, { kind: "production", next: (prod.stored + Math.max(0, prod.rate)) / prod.needed }) : null,
      ),
    ),
    h("div.iso-rule"),
    c
      ? h(
          "div.iso-yields",
          row("food", "Food", signed(food?.difference ?? 0), "Food surplus per turn"),
          row("production", "Production", signed(yields[1] ?? 0)),
          row("gold", "Gold", signed(rates[0] ?? 0)),
          row("research", "Research", signed(rates[1] ?? 0)),
          row("culture", "Culture", signed(rates[2] ?? 0), c.culture !== undefined ? `Culture ${c.culture}/${c.culture_threshold}` : null),
          h(
            "div.iso-mood",
            c.happiness ? row(c.happiness.unhappy > c.happiness.happy ? "unhappy" : "happy", "Mood", `${c.happiness.happy}/${c.happiness.unhappy}`, null, () => moodTip(c, true, tipIcon)) : null,
            c.health ? row(c.health.bad > c.health.good ? "unhealthy" : "health", "Health", `${c.health.good}/${c.health.bad}`, null, () => moodTip(c, false, tipIcon)) : null,
          ),
        )
      : null,
    queue.length
      ? h(
          "div.iso-queue",
          h("div.iso-rule"),
          h("h4", "Build queue"),
          queue.map((q) => h("div.iso-qrow", queueIcon(q), h("span.label", orderName(q.order, q.type)), h("span.value", q.turns !== undefined && q.turns !== null ? String(q.turns) : ""))),
        )
      : null,
    // Named seas (docs/NAVAL.md 10): the harbour, open or blockaded.
    c.harbour ? h(`div.small.iso-harbour${c.harbour.state === "blockaded" ? ".warn" : ""}`, { title: c.harbour.text }, c.harbour.state === "blockaded" ? "Harbour: blockaded." : "Harbour: open.") : null,
    h("div.iso-city-controls", toggle, h("button.iso-open", { onclick: () => emit("open-city", city.id), title: "Open the city screen (or double-click the city)" }, "Open city")),
  );
}

/** A queued item's icon (`q`: { order, type }): a unit's figure, a building's or project's icon. */
export function queueIcon(q) {
  const order = tname("OrderType", q.order);
  if (order === "ORDER_TRAIN") {
    const el = unitFigure(q.type, me()?.player, 32);
    if (el) return h("span.iso-qicon", el);
  }
  if (order === "ORDER_CONSTRUCT" && hd2dSkin()) {
    const building = isoBuildingIcon(tname("BuildingType", q.type));
    if (building) return h("span.iso-qicon", building);
  }
  const process = order === "ORDER_MAINTAIN" ? tname("ProcessType", q.type) ?? "" : "";
  const name = order === "ORDER_CREATE" ? "greatwork" : process ? (/RESEARCH/.test(process) ? "research" : /CULTURE/.test(process) ? "culture" : "gold") : "cities";
  return h("span.iso-qicon", isoIcon(name, { px: 32 }));
}
