import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { S, unitLabel } from "../app/state.js";
import { SPRITES } from "../app/iso/sprites.js";
import { KEY_POSES } from "../app/key_poses.js";
import { POSE_CLOTH } from "../app/pose_cloth.js";
import { POSE_WEAPONS } from "../app/pose_weapons.js";
import { recruitLook, unitSpriteKeys } from "../app/iso.js";
import { phaseOf, planOf, poseOf, rolesOf } from "../app/battle_snap.js";
import { ANIMS, PORTRAIT_FRAMES, figOf } from "../app/battle_stage.js";
import { drawInsignia, paintUnit, personalSprite, roleSprite, unitStyle } from "../app/unit_art.js";
import { civDye } from "../app/r3d/hd2d/civdye.js";

const source = fs.readFileSync(new URL("../../../../data/json/promotions.jsonc", import.meta.url), "utf8");
const PromotionType = JSON.parse(source.replace(/\/\/.*$/gm, ""));
const promo = (name) => PromotionType.findIndex((p) => p.type === "PROMOTION_" + name);
const UnitCombatType = ["MELEE", "ARCHER", "MOUNTED", "RECON", "DISCIPLE", "BEAST", "ADEPT"].map((c) => ({ type: "UNITCOMBAT_" + c }));
const UnitType = [];
function add(name, combat, tier, healer = false) {
  return UnitType.push({ type: "UNIT_" + name, unit_combat: combat, tier, healer }) - 1;
}
const warrior = add("WARRIOR", 0, 1), axeman = add("AXEMAN", 0, 2);
const beastman = add("BEASTMAN", 0, 1), wolf = add("WEREWOLF", 5, 3);
const common = [warrior, add("ARCHER", 1, 2), add("HORSEMAN", 2, 2), add("SCOUT", 3, 1), add("CRUSADER", 4, 3), add("DISCIPLE_THE_ORDER", 4, 2, true)];
S.data = { tables: { UnitType, UnitCombatType, PromotionType, CivilizationType: [{ type: "CIVILIZATION_BANNOR" }] } };

test("a unit with a fixed role keeps its own figure, whatever its race, and wears no seal", () => {
  const figures = {
    CHAOS_MARAUDER: [0, "unit_chaos_marauder"], REVELERS: [3, "unit_revelers"], MANTICORE: [5, "unit_manticore"],
    SUCCUBUS: [0, "unit_role_succubus_melee_untrained"], TAR_DEMON: [4, "unit_role_tar_demon_paladin_untrained"],
    MINOTAUR: [0, "unit_role_minotaur_melee_untrained"], PYRE_ZOMBIE: [0, "unit_role_undead_pyre_untrained"],
    FLAGBEARER: [0, "unit_role_flagbearer_melee_untrained"], GRIGORI_MEDIC: [0, "unit_role_grigori_medic_melee_untrained"],
    DISEASED_CORPSE: [0, "unit_role_undead_zombie_untrained"], DROWN: [0, "unit_role_undead_drown_untrained"],
    MIMIC: [0, "unit_role_mimic_melee_untrained"], ANGEL_OF_DEATH: [3, "unit_angel_of_death"],
    IRA: [0, "unit_ira"], DAWNBRINGER: [1, "unit_role_dawnbringer_archer_untrained"],
    WHISPERER: [4, "unit_role_whisperer_healer_untrained"], HERALD_OF_AGARES: [0, "unit_role_herald_of_agares_melee_untrained"],
  };
  const role = promo("ROLE_ENTICER");
  for (const [name, [combat, key]] of Object.entries(figures)) {
    const type = add(name, combat, 3);
    try {
      for (const race of [null, promo("DEMON"), promo("ELF")]) {
        for (const primary of [null, role]) {
          const look = { primary, race };
          assert.equal(unitSpriteKeys(type, "sheaim", look).find((k) => SPRITES[k]), key);
          assert.equal(unitStyle(key, type, "sheaim", look)?.seal ?? null, null);
        }
      }
    } finally {
      UnitType.pop();
    }
  }
});

test("dropped equipment uses the item's own drawing before the treasure fallback", () => {
  const items = Object.keys(SPRITES).filter((key) => key.startsWith("unit_equipment_"));
  assert.ok(items.includes("unit_equipment_godslayer"));
  function first(type) {
    const id = UnitType.push({ type }) - 1;
    try {
      return unitSpriteKeys(id, "bannor").find((k) => SPRITES[k]);
    } finally {
      UnitType.pop();
    }
  }
  for (const key of items) assert.equal(first(key.slice(5).toUpperCase()), key);
  assert.equal(first("EQUIPMENT_WITHOUT_A_DRAWING"), "unit_equipment_treasure");
});

function checkPair(type, look, key) {
  for (const sex of ["male", "female"]) {
    const variant = key.replace("unit_role_", `unit_role_${sex}_`);
    const expected = sex === "male" && !SPRITES[variant] ? key : variant;
    const person = { ...look, sex };
    assert.equal(unitSpriteKeys(type, "bannor", person)[0], expected);
    const fig = figOf({ side: 0, unit_type: type, look: person }, [{ civ: 0 }]);
    assert.equal(fig.key, expected);
    assert.deepEqual(fig.poses, new Set(KEY_POSES[key.slice(5)]));
    assert.equal(fig.style.dye, "bannor");
    assert.equal(fig.style.metal, look.metal ?? 0);
  }
}

test("each legal martial class and primary has its own sprite for every full set", () => {
  const seen = new Set();
  for (const body of [null, "ELF", "DARK_ELF", "DWARF", "ORC", "DEMON"]) {
    const race = body ? promo(body) : null;
    for (const type of common) {
      const u = UnitType[type];
      for (const [primary, p] of PromotionType.entries()) {
        if (!p.type.startsWith("PROMOTION_ARCHETYPE_") || !p.unit_combats[UnitCombatType[u.unit_combat].type]) continue;
        if (p.training === "PHYSICIAN" && !u.healer) continue;
        const key = roleSprite(type, { primary, race });
        assert.ok(key, [body, u.type, p.type].join(" "));
        assert.ok(!seen.has(key), key);
        assert.equal(SPRITES[key].h, 120);
        checkPair(type, { primary, race }, key);
        assert.ok(fs.existsSync(new URL("../app/iso/" + key + ".png", import.meta.url)));
        seen.add(key);
      }
    }
  }
  assert.equal(seen.size, 6 * 37);
});

const data = fs.readFileSync(new URL("../../../../data/json/units.jsonc", import.meta.url), "utf8");
const units = JSON.parse(data.replace(/\/\/.*$/gm, ""));
function troop(name) {
  const u = units.find((v) => v.type === "UNIT_" + name);
  const i = add(name, UnitCombatType.findIndex((c) => c.type === u.unit_combat), u.tier, u.engage_rows.some((r) => r.action === "HEAL"));
  UnitType[i].battle = { engage_rows: u.engage_rows.map(({ action, count }) => ({
    kind: action[0] + action.slice(1).toLowerCase(), n: count,
  })) };
  return i;
}

test("recruits show their starting kit on the map and in combat before choosing a primary", () => {
  const kits = {
    MILITIA: "militia", WARRIOR: "warrior", SWORDSMAN: "melee", SLINGER: "slinger", ARCHER: "archer",
    SCOUT: "recon", ASSASSIN: "assassin", NOVICE: "healer", CRUSADER: "paladin", APPRENTICE: "mystic",
    ADEPT: "adept", HORSEMAN: "mounted_melee", HORSE_ARCHER: "mounted",
  };
  const types = Object.entries(kits).map(([name, kit]) => [troop(name), kit]);
  for (const body of ["human", "elf", "dark_elf", "dwarf", "orc", "demon"]) {
    const look = { primary: null, race: body === "human" ? null : promo(body.toUpperCase()), metal: 3 };
    for (const [type, kit] of types) {
      const key = `unit_role_${body}_${kit}_untrained`;
      assert.equal(unitSpriteKeys(type, "bannor", look)[0], key);
      checkPair(type, look, key);
      const fig = figOf({ side: 0, unit_type: type, look }, [{ civ: 0 }]);
      assert.equal(fig.key, key);
      assert.equal(fig.style.seal, null);
      assert.equal(fig.style.dye, "bannor");
      assert.equal(fig.style.tier, UnitType[type].tier);
      assert.equal(fig.style.metal, 3);
      assert.deepEqual(fig.poses, new Set(KEY_POSES[fig.short]));
    }
  }
  assert.equal(roleSprite(axeman, { primary: null }), "unit_role_human_axeman_untrained");
  assert.equal(roleSprite(troop("ADEPT"), { primary: promo("PRIMARY_FIRE") }), "unit_role_human_adept_untrained");
  assert.equal(roleSprite(warrior, { primary: promo("PRIMARY_FIRE") }), null);
  assert.equal(roleSprite(warrior, { primary: null, hero: true }), null);
  assert.equal(roleSprite(warrior, undefined), null);
  assert.equal(roleSprite(wolf, { primary: null }), null);
});

test("the four large angels keep their bodies in battle and wear their primary on a seal", () => {
  const race = promo("ANGEL");
  for (const [name, role] of [["REPENTANT_ANGEL", "BULWARK"], ["SERAPH", "MAULER"], ["HERALD", "ABDUCTOR"], ["OPHANIM", "BERSERKER"]]) {
    const type = troop(name);
    UnitType[type].race = race;
    const key = UnitType[type].type.toLowerCase();
    for (const primary of [null, promo("ARCHETYPE_" + role)]) {
      const look = { primary, race };
      assert.equal(unitSpriteKeys(type, "bannor", look)[0], key);
      const fig = figOf({ side: 0, unit_type: type, look }, [{ civ: 0 }]);
      assert.equal(fig.key, key);
      assert.equal(fig.style.seal, primary === null ? null : role.toLowerCase());
      assert.equal(fig.style.dye, name === "HERALD" ? "bannor" : null);
      assert.deepEqual(fig.poses, new Set(KEY_POSES[key.slice(5)]));
      const variant = name === "OPHANIM" ? key : "unit_female_" + name.toLowerCase();
      assert.equal(roleSprite(type, { ...look, sex: "female" }), variant);
    }
  }
});

test("native recruit art follows the starting kit, conversions and specialist training follow the body", () => {
  for (const [name, body] of [["ANGEL", "ANGEL"]]) {
    const type = troop(name);
    const race = promo(body);
    UnitType[type].race = race;
    assert.equal(roleSprite(type, { race }), UnitType[type].type.toLowerCase());
    assert.equal(roleSprite(type, { race, sex: "female" }), "unit_female_" + name.toLowerCase());
    assert.equal(roleSprite(type, { race: promo("ORC") }), "unit_role_orc_melee_untrained");
    const primary = promo("ARCHETYPE_BULWARK");
    const key = "unit_role_" + body.toLowerCase() + "_melee_bulwark";
    assert.equal(roleSprite(type, { race, primary }), key);
    assert.equal(unitStyle(key, type, "bannor", { race, primary }).seal, null);
  }
});

test("an elite with its own armor keeps it through training and wears its primary on a seal", () => {
  const primary = promo("ARCHETYPE_BULWARK"), race = promo("DEMON");
  for (const name of ["STYGIAN_GUARD", "EIDOLON", "DEATH_KNIGHT"]) {
    const type = troop(name), key = "unit_" + name.toLowerCase();
    UnitType[type].race = race;
    for (const look of [{ race }, { race, primary }]) assert.equal(roleSprite(type, look), key);
    assert.equal(unitStyle(key, type, "bannor", { race, primary }).seal, "bulwark");
    assert.notEqual(roleSprite(type, { race: promo("ORC"), primary }), key, name);
  }
});

test("a name supplements the type, and a fixed character keeps their original label and art", () => {
  const look = { sex: "female" };
  assert.equal(unitLabel({ type: warrior, name: "Thea", look }), "Thea · Warrior");
  assert.equal(unitLabel({ type: warrior, name: null, look }), "Warrior");
  assert.equal(unitLabel({ type: warrior, name: "Donal", look: { hero: true } }), "Donal");
  const hero = add("DONAL", 0, 3);
  const fixed = unitSpriteKeys(hero, "bannor", { hero: true, sex: null }).find((k) => SPRITES[k]);
  assert.equal(fixed, "unit_donal");
  assert.equal(roleSprite(warrior, { ...look, hero: true }), roleSprite(warrior, look));
  assert.equal(roleSprite(wolf, look), null);
});

test("civilian and guard variants use their own equipment on the map and in a battle", () => {
  for (const [name, key] of [["WORKER", "bannor_worker"], ["SETTLER", "bannor_settler"], ["TOWN_GUARD", "town_guard"]]) {
    const type = add(name, name === "TOWN_GUARD" ? 0 : null, 1);
    UnitType[type].no_experience = true;
    for (const sex of ["female", "male"]) {
      const look = { sex };
      const expected = "unit_" + (sex === "female" ? "female_" : "") + key;
      assert.equal(unitSpriteKeys(type, "bannor", look).find((k) => SPRITES[k]), expected);
      const fig = figOf({ side: 0, unit_type: type, look }, [{ civ: 0 }]);
      assert.equal(fig.key, expected);
      if (name === "TOWN_GUARD") assert.equal(fig.style.dye, "bannor");
    }
  }
});

test("both variants can have custom art while an unassigned preview keeps the original", () => {
  const type = add("SETTLER", null, 1);
  const civ = S.data.tables.CivilizationType.push({ type: "CIVILIZATION_LJOSALFAR" }) - 1;
  try {
    for (const sex of [null, "male", "female"]) {
      const look = { sex };
      const expected = "unit_" + (sex ? sex + "_" : "") + "ljosalfar_settler";
      assert.equal(unitSpriteKeys(type, "ljosalfar", look).find((k) => SPRITES[k]), expected);
      if (sex) assert.equal(figOf({ side: 0, unit_type: type, look }, [{ civ }]).key, expected);
    }
  } finally {
    S.data.tables.CivilizationType.pop();
  }
});

test("the Armageddon armies keep their weapons and silhouettes from the map to the stage", () => {
  for (const [owner, name, combat, body, shot] of [
    ["scaled_kingdom", "MEDJAY", 0, "medjay", null],
    ["scaled_kingdom", "SOLAR_PRIEST", 4, "solar_priest", "sunlance"],
    ["scaled_kingdom", "LIZARDMAN_RANGER", 3, "scaled_kingdom_lizardman_ranger", "arrows"],
    ["brood", "SEAMSTRESS", 3, "seamstress", null],
    ["brood", "BLACK_WIDOW", 3, "black_widow", null],
    ["brood", "CARAVAN", null, "brood_caravan", null],
    ["brood", "WORKER", null, "brood_worker", null],
    ["scorched_host", "SETTLER", null, "scorched_host_settler", null],
    ["scorched_host", "NATIONAL_GUARD", 1, "national_guard", "musket"],
    ["scorched_host", "FUSILIER", 1, "fusilier", "musket"],
    ["scorched_host", "VOLTIGEUR", 3, "voltigeur", "musket"],
    ["scorched_host", "GRENADIER", 0, "grenadier", "fireball"],
    ["scorched_host", "PEOPLES_CANNON", null, "peoples_cannon", "cannonshot"],
    ["scorched_host", "OLD_GUARD", 1, "old_guard", "musket"],
  ]) {
    const civ = S.data.tables.CivilizationType.push({ type: "CIVILIZATION_" + owner.toUpperCase() }) - 1;
    const type = add(name, combat, 3);
    try {
      for (const sex of [null, "male", "female"]) {
        const look = { sex, primary: combat == null ? null : promo("ARCHETYPE_WITCH_HUNTER") };
        const expected = "unit_" + (name === "NATIONAL_GUARD" && sex === "female" ? "female_" : "") + body;
        assert.equal(unitSpriteKeys(type, owner, look).find((k) => SPRITES[k]), expected);
        const fig = figOf({ side: 0, unit_type: type, look }, [{ civ }]);
        assert.equal(fig.key, expected);
        assert.equal(fig.shot, shot);
        assert.ok(fig.poses.has("attack") && fig.poses.has("hit") && fig.poses.has("dodge"));
        assert.ok(PORTRAIT_FRAMES[fig.short]);
      }
    } finally {
      UnitType.pop();
      S.data.tables.CivilizationType.pop();
    }
  }
});

test("each variant has the original kit's poses, a face and a map animation", () => {
  for (const key of Object.keys(SPRITES)) {
    const m = /^unit_(role_)?(male|female)_(.*)$/.exec(key);
    if (!m) continue;
    const base = "unit_" + (m[1] ?? "") + m[3], short = key.slice(5);
    assert.ok(SPRITES[base], key);
    assert.equal(personalSprite(base, { sex: m[2] }), key);
    assert.ok(PORTRAIT_FRAMES[short], key);
    assert.deepEqual(KEY_POSES[short], KEY_POSES[base.slice(5)], key);
    const strip = fs.readFileSync(new URL(`../app/anim/${short}_idle.png`, import.meta.url));
    assert.equal(strip.readUInt32BE(16), 160 * ANIMS.idle.length, key);
    assert.equal(strip.readUInt32BE(20), SPRITES[key].h > 124 ? 144 : 128, key);
    for (const pose of KEY_POSES[short]) {
      assert.ok(fs.existsSync(new URL(`../app/pose/${short}_${pose}.png`, import.meta.url)), key);
    }
  }
});

test("production previews use the starting race, and live units keep their own race", () => {
  const civ = S.data.tables.CivilizationType.push({ type: "CIVILIZATION_SVARTALFAR", default_race: promo("DARK_ELF") }) - 1;
  const owner = 41;
  S.players.set(owner, { civ });
  try {
    const rider = troop("CENTAUR_ARCHER");
    UnitType[rider].race = promo("CENTAUR");
    assert.equal(roleSprite(rider, recruitLook(rider, owner)), "unit_role_centaur_mounted_untrained");
    assert.equal(roleSprite(warrior, recruitLook(warrior, owner)), "unit_role_dark_elf_warrior_untrained");
    assert.equal(unitSpriteKeys(warrior, "svartalfar", { primary: null, race: null })[0], "unit_role_human_warrior_untrained");
    const guard = add("TOWN_GUARD", 0, 1);
    UnitType[guard].no_experience = true;
    assert.equal(recruitLook(guard, owner), null);
    const hero = add("BASIUM", 0, 4);
    UnitType[hero].free_promotions = [promo("HERO")];
    assert.equal(recruitLook(hero, owner), null);
    const world = add("ORTHUS", 0, 2);
    S.data.tables.UnitClassType = [{ world: true }];
    UnitType[world].class = 0;
    assert.equal(recruitLook(world, owner), null);
    assert.equal(roleSprite(world, { primary: null }), null);
  } finally {
    delete S.data.tables.UnitClassType;
    S.players.delete(owner);
    S.data.tables.CivilizationType.pop();
  }
});

test("a Goblin starts with its own kit and takes the orc recon primary", () => {
  const look = { primary: null, race: promo("ORC") };
  for (const type of [troop("GOBLIN"), troop("GOBLIN_SCORPION_CLAN")]) {
    assert.equal(roleSprite(type, look), "unit_role_goblin_recon_untrained");
    assert.equal(roleSprite(type, { ...look, primary: promo("ARCHETYPE_REAPER") }), "unit_role_orc_recon_reaper");
  }
});

test("the Clan's goblins borrow a goblin's drawing, else the orc sheet", () => {
  const look = { primary: null, race: promo("GOBLIN") };
  assert.equal(roleSprite(troop("GOBLIN"), look), "unit_role_goblin_recon_untrained");
  assert.equal(roleSprite(troop("GOBLIN_BRAWLER"), look), "unit_role_goblin_recon_untrained");
  assert.equal(roleSprite(troop("GOBLIN_ARCHER"), look), "unit_archer_scorpion_clan");
  assert.equal(roleSprite(troop("GOBLIN_SLINGER"), look), "unit_role_orc_slinger_untrained");
  assert.equal(roleSprite(troop("GOBLIN_CHARIOT"), look), null);
});

test("cards and spells preserve distinctive mounts, clothing and caster bodies", () => {
  const witch = add("WITCH_HUNTER", 3, 3), gryphon = add("GRYPHON_RIDER", 2, 3);
  const before = { primary: null }, after = { primary: promo("ARCHETYPE_DUELIST") };
  for (const [type, key] of [[witch, "unit_role_witch_hunter_recon_untrained"], [gryphon, "unit_role_gryphon_rider_mounted_melee_untrained"]]) {
    assert.equal(roleSprite(type, before), key);
    assert.equal(roleSprite(type, after), key);
    checkPair(type, before, key);
    checkPair(type, after, key);
    assert.equal(unitStyle(key, type, "bannor", after).seal, "duelist");
  }
  const lich = troop("LICH");
  assert.equal(roleSprite(lich, { race: promo("UNDEAD"), primary: promo("PRIMARY_DEATH") }), "unit_role_lich_adept_untrained");
});

test("a special body without a specialist drawing keeps its own poses and gains a seal", () => {
  for (const [name, slot] of [["WAR_ELEPHANT", "mounted_melee"], ["FAWN", "recon"], ["SATYR", "recon"], ["MINOTAUR", "melee"]]) {
    const type = troop(name);
    const key = `unit_role_${name.toLowerCase()}_${slot}_untrained`;
    const look = { race: promo("ELF"), primary: null };
    checkPair(type, look, key);
    assert.equal(roleSprite(type, look), key);
    assert.equal(unitStyle(key, type, "bannor", look).seal, null);
    look.primary = promo("ARCHETYPE_DUELIST");
    checkPair(type, look, key);
    const fig = figOf({ side: 0, unit_type: type, look }, [{ civ: 0 }]);
    assert.equal(fig.key, key);
    assert.equal(fig.style.seal, "duelist");
    assert.deepEqual(fig.poses, new Set(KEY_POSES[fig.short]));
  }
});

test("only mounted Witch Hunters with a shooting row keep the crossbow", () => {
  const horseman = troop("HORSEMAN"), archer = troop("HORSE_ARCHER");
  const centaur = troop("CENTAUR"), centaurArcher = troop("CENTAUR_ARCHER");
  const primary = promo("ARCHETYPE_WITCH_HUNTER");
  for (const body of ["human", "elf", "dark_elf", "dwarf", "orc", "demon", "angel", "centaur"]) {
    const look = { primary, race: body === "human" ? null : promo(body.toUpperCase()) };
    const [rider, shooter] = body === "centaur" ? [centaur, centaurArcher] : [horseman, archer];
    for (const [type, slot] of [[rider, "mounted_melee"], [shooter, "mounted"]]) {
      const key = `unit_role_${body}_${slot}_witch_hunter`;
      assert.equal(unitSpriteKeys(type, "bannor", look)[0], key);
      assert.equal(figOf({ side: 0, unit_type: type, look }, [{ civ: 0 }]).key, key);
      assert.ok(fs.existsSync(new URL(`../app/anim/${key.slice(5)}_idle.png`, import.meta.url)), key);
    }
  }
  assert.equal(roleSprite(troop("KNIGHT"), { primary }), "unit_role_human_mounted_melee_witch_hunter");
  for (const name of ["CAMEL_ARCHER", "FYRDWELL", "NYXKIN"]) {
    assert.equal(roleSprite(troop(name), { primary }), `unit_role_${name.toLowerCase()}_mounted_witch_hunter`);
  }
  for (const name of ["BISON_RIDER", "WAR_TORTOISE"]) {
    assert.equal(roleSprite(troop(name), { primary }), `unit_role_${name.toLowerCase()}_mounted_melee_witch_hunter`);
  }
  assert.equal(roleSprite(common[1], { primary }), "unit_role_human_archer_witch_hunter");
  const other = { primary: promo("ARCHETYPE_JUGGERNAUT") };
  assert.equal(roleSprite(horseman, other), roleSprite(archer, other));
});

test("faction troops keep their body and show every legal primary on the map and in battle", () => {
  const seen = new Set();
  for (const name of [
    "OGRE", "STONESKIN_OGRE", "OGRE_WARCHIEF", "FREAK", "BALOR", "HELLHOUND", "MYCONID",
    "BISON_RIDER", "WAR_TORTOISE", "CAMEL_ARCHER", "FYRDWELL", "NYXKIN",
  ]) {
    const type = troop(name);
    const u = UnitType[type], combat = UnitCombatType[u.unit_combat].type;
    const cls = combat.slice("UNITCOMBAT_".length).toLowerCase();
    const base = roleSprite(type, { primary: null });
    assert.ok(base.startsWith(`unit_role_${name.toLowerCase()}_${cls}_`) && base.endsWith("_untrained"), name);
    for (const [primary, p] of PromotionType.entries()) {
      if (!p.type.startsWith("PROMOTION_ARCHETYPE_") || !p.unit_combats[combat]) continue;
      const look = { primary, race: promo("ORC"), metal: 1 };
      const key = unitSpriteKeys(type, "bannor", look)[0];
      const role = p.type.slice("PROMOTION_ARCHETYPE_".length).toLowerCase();
      assert.ok(key.startsWith(`unit_role_${name.toLowerCase()}_${cls}_`), key);
      assert.ok(key.endsWith(`_${role}`), key);
      assert.ok(fs.existsSync(new URL(`../app/iso/${key}.png`, import.meta.url)), key);
      assert.ok(!seen.has(key), key);
      seen.add(key);
      assert.equal(roleSprite(type, { primary }), key);
      if (name !== "HELLHOUND" && name !== "MYCONID") checkPair(type, look, key);
      assert.equal(roleSprite(type, { ...look, hero: true }), null);
      const fig = figOf({ side: 0, unit_type: type, look }, [{ civ: 0 }]);
      assert.equal(fig.key, key);
      assert.equal(fig.style.tier, u.tier);
      assert.equal(fig.style.dye, "bannor");
      assert.equal(fig.style.seal, null);
      assert.deepEqual(fig.poses, new Set(KEY_POSES[fig.short]));
    }
  }
  assert.equal(seen.size, 5 * 8 + 2 * 6 + 5 * 7);
});

function attackPose(fig, kind, shot = null) {
  const hit = { target: 1, dmg: 100 };
  const e = kind === "Heal"
    ? { actor: 0, kind, heal: { target: 1, amount: 100 }, hits: [] }
    : { actor: 0, kind, hits: [hit] };
  const card = kind === "Shoot" ? shot : fig.card;
  const actor = rolesOf(e, card).get(0);
  return poseOf(actor, phaseOf(planOf(e, card), 0), !!fig.anim, null, fig.poses).anim;
}

function checkAttacks(u, fig, kinds) {
  const used = new Map();
  for (const kind of kinds) {
    const anim = attackPose(fig, kind, fig.shot);
    const label = [u.type, fig.short, kind].join(" ");
    assert.ok(fig.poses.has(anim) || (fig.anim && anim === "strike"), label);
    if (kind === "Shoot" && u.unit_combat !== "UNITCOMBAT_ADEPT") assert.ok(fig.shot, label);
    assert.ok(!used.has(anim), label + " doubles as " + used.get(anim));
    used.set(anim, kind);
  }
}

test("every role, recruit and hero has a distinct drawing for each of its possible attacks", () => {
  // Include card units and converted bodies. A figure can serve several units, each
  // bringing different rows, defensive strikes or equipment to the same primary.
  const cards = new URL("../../../../data/json/cards/", import.meta.url);
  const cardUnits = fs.readdirSync(cards).filter((f) => f.endsWith(".jsonc")).flatMap((f) =>
    JSON.parse(fs.readFileSync(new URL(f, cards), "utf8").replace(/\/\/.*$/gm, "")).units ?? []);
  const races = [null, ...PromotionType.flatMap((p, i) => p.race ? [i] : [])];
  const seen = new Set();
  for (const u of [...units, ...cardUnits]) {
    const combat = UnitCombatType.findIndex((c) => c.type === u.unit_combat);
    if (!u.unit_combat || !u.engage_rows || u.no_experience || u.no_promotions) continue;
    const healer = u.engage_rows.some((r) => r.action === "HEAL");
    const rows = u.engage_rows.map(({ action, count }) => ({ kind: action[0] + action.slice(1).toLowerCase(), n: count }));
    // A charge may resolve as a strike. Teach Spellcasting can give a non-mage a spell,
    // and a Chaos mutation can let an adept shoot or strike from an otherwise magical kit.
    const kinds = new Set(rows.filter((r) => r.n && r.kind !== "None").map((r) => r.kind === "Stab" ? "Strike" : r.kind));
    if (kinds.has("Charge") || u.unit_combat === "UNITCOMBAT_ADEPT") kinds.add("Strike");
    if (u.defensive_strike_chance || u.unit_combat === "UNITCOMBAT_ADEPT") kinds.add("Shoot");
    if (u.unit_combat !== "UNITCOMBAT_ANIMAL") kinds.add("Spell");
    if (u.engage_first_pass?.action === "BOMBARD") kinds.add("Bombard");
    // Heroes without a recruit identity use their original unit art, except where a role has its own.
    if (!Object.keys(u.free_promotions ?? {}).some((p) => p.startsWith("PROMOTION_ROLE_"))) checkAttacks(u, figOf({ side: 0, unit_type: u.type, look: { hero: true } }, []), kinds);
    if (combat < 0 || u.free_promotions?.PROMOTION_HERO) continue;
    const type = add(u.type.slice(5), combat, u.tier, healer);
    UnitType[type].battle = { engage_rows: rows };
    // Match view/data.rs so the native outfits are exercised alongside conversions.
    UnitType[type].race = races.find((r) => r != null && u.free_promotions?.[PromotionType[r].type]);
    const primaries = PromotionType.flatMap((p, i) =>
      p.type.startsWith("PROMOTION_ARCHETYPE_") && p.unit_combats[u.unit_combat] && (healer || p.training !== "PHYSICIAN") ? [i] : []);
    for (const primary of [null, ...primaries]) for (const race of races) {
      const look = { primary, race };
      if (!roleSprite(type, look)) continue;
      for (const sex of [null, "male", "female"]) {
        const fig = figOf({ side: 0, unit_type: type, look: { ...look, sex } }, [{ civ: 0 }]);
        checkAttacks(u, fig, kinds);
        if (fig.key.startsWith("unit_role_")) seen.add(fig.key);
      }
    }
  }
  assert.deepEqual(seen, new Set(Object.keys(SPRITES).filter((k) => k.startsWith("unit_role_"))));
});

test("a mounted Witch Hunter changes weapon with the action and keeps the primary outfit", () => {
  const type = troop("HORSE_ARCHER");
  const look = { primary: promo("ARCHETYPE_WITCH_HUNTER"), race: promo("DARK_ELF") };
  const fig = figOf({ side: 1, unit_type: type, look }, [{}, { civ: 0 }]);
  assert.equal(fig.short, "role_dark_elf_mounted_witch_hunter");
  assert.equal(fig.shot, "quarrel");
  assert.deepEqual(["Charge", "Strike", "Shoot", "Spell"].map((k) => attackPose(fig, k, fig.shot)),
    ["charge", "melee", "attack", "cast"]);
});

test("a shared recruit draws its own ranged weapon and a trained unit fires its primary's projectile", () => {
  function figure(name, primary = null, hero = false) {
    const look = { primary: primary && promo("ARCHETYPE_" + primary), hero };
    return figOf({ side: 0, unit_type: troop(name), look }, [{ civ: 0 }]);
  }
  for (const [unit, card, pose] of [
    ["SCOUT", "knives", "shoot"], ["RANGER", "hawk", "hawk"], ["HUNTER", "arrows", "arrows"],
    ["DEVOUT", "sunlance", "sunlance"], ["DIVIDED_SOUL", "phantom", "phantom"],
  ]) {
    const fig = figure(unit);
    assert.equal(fig.short, "role_human_recon_untrained");
    assert.equal(fig.shot, card);
    assert.equal(attackPose(fig, "Shoot", fig.shot), pose);
    assert.equal(attackPose(fig, "Strike"), "attack");
  }
  for (const [role, card] of [
    ["ABDUCTOR", "hook"], ["DUELIST", "knives"], ["MARKSMAN", "arrows"],
    ["REAPER", "arrows"], ["SKIRMISHER", "javelin"], ["WITCH_HUNTER", "quarrel"],
  ]) {
    const fig = figure("RANGER", role);
    assert.equal(fig.card, null);
    assert.equal(fig.shot, card);
    assert.notEqual(attackPose(fig, "Shoot", card), attackPose(fig, "Strike"));
  }
  assert.equal(figure("FIREBOW", "MARKSMAN").shot, "fire_arrow");
  assert.equal(figure("ARCHER", "HARPOONIST").shot, "harpoon");
  assert.equal(figure("LONGBOWMAN", "FUSILLADE").shot, "musket");
  assert.equal(figure("CROSSBOWMAN").shot, "quarrel");
  assert.equal(figure("HELLHOUND", "DUELIST").shot, "fireball");
  assert.equal(figure("MYCONID", "REAPER").shot, "spores");
  // A Grigori adventurer can keep its hero art when it becomes a horse archer.
  const hero = figure("HORSE_ARCHER", "DUELIST", true);
  assert.equal(hero.short, "horse_archer");
  assert.deepEqual(["Charge", "Strike", "Shoot", "Spell"].map((k) => attackPose(hero, k, hero.shot)),
    ["charge", "melee", "attack", "cast"]);
});

test("every recruit and archetype figure has a portrait, an idle strip and distinct combat poses", () => {
  for (const key of Object.keys(SPRITES).filter((k) => k.startsWith("unit_role_"))) {
    const short = key.slice("unit_".length);
    assert.ok(PORTRAIT_FRAMES[short], key);
    const strip = fs.readFileSync(new URL(`../app/anim/${short}_idle.png`, import.meta.url));
    assert.equal(strip.readUInt32BE(16), 160 * ANIMS.idle.length, key);
    assert.equal(strip.readUInt32BE(20), 128, key);
    const poses = KEY_POSES[short];
    for (const expected of ["attack", "dodge", "hit"]) assert.ok(poses.includes(expected), key);
    const frames = [];
    for (const pose of poses) {
      const file = `../app/pose/${short}_${pose}.png`;
      const png = fs.readFileSync(new URL(file, import.meta.url));
      assert.equal(png.toString("hex", 0, 8), "89504e470d0a1a0a", file);
      const width = png.readUInt32BE(16);
      assert.ok(width >= 160 && width % 2 === 0, file);
      assert.equal(png.readUInt32BE(20), 128, file);
      assert.equal(png[25], 6, file); // RGBA
      assert.ok(!frames.some((p) => p.equals(png)), file);
      frames.push(png);
    }
  }
});

function checkRegions(table) {
  for (const [key, poses] of Object.entries(table)) {
    assert.ok(key.startsWith("unit_") && SPRITES[key], key);
    if (!key.startsWith("unit_role_")) {
      const name = key.replace(/^unit_(female_|male_)?/, "").toUpperCase();
      // Guard types are generated, so they are absent from units.jsonc.
      const style = unitStyle(key, add(name, 0, 1), "bannor", { metal: 3 });
      UnitType.pop();
      assert.ok(style.drawn, key);
    }
    const short = key.slice("unit_".length);
    for (const [pose, regions] of Object.entries(poses)) {
      assert.ok(pose === "idle" || KEY_POSES[short].includes(pose), key);
      const file = pose === "idle" ? `../app/iso/${key}.png` : `../app/pose/${short}_${pose}.png`;
      const png = fs.readFileSync(new URL(file, import.meta.url));
      const width = png.readUInt32BE(16), height = png.readUInt32BE(20);
      for (const [i, [x, y, right, bottom]] of regions.entries()) {
        assert.ok([x, y, right, bottom].every(Number.isInteger), file);
        assert.ok(0 <= x && x < right && right <= width, file);
        assert.ok(0 <= y && y < bottom && bottom <= height, file);
        if (table === POSE_CLOTH) {
          // Multiple fabric swatches can overlap. The final mask is a union.
          const [, , , , sample, radius] = regions[i];
          assert.ok(Number.isInteger(sample) && sample >= 0 && sample <= 0xffffff, file);
          assert.ok(Number.isFinite(radius) && radius > 0, file);
          continue;
        }
        for (const [l, t, r, b] of regions.slice(0, i)) {
          assert.ok(right <= l || bottom <= t || x >= r || y >= b, file);
        }
      }
    }
  }
}

test("metal tint regions stay inside each drawing and never recolor a pixel twice", () => checkRegions(POSE_WEAPONS));
test("cloth samples stay inside the standing and combat drawings that use them", () => checkRegions(POSE_CLOTH));

test("map and battle agree on a role, tier and material change independently of the body", () => {
  const look = { primary: promo("ARCHETYPE_WITCH_HUNTER"), race: promo("DARK_ELF"), metal: 1 };
  const key = unitSpriteKeys(warrior, "bannor", look)[0];
  assert.equal(key, "unit_role_dark_elf_melee_witch_hunter");
  const fig = figOf({ side: 0, unit_type: warrior, look }, [{ civ: 0 }]);
  assert.equal(fig.key, key);
  assert.equal(fig.anim, null);
  assert.deepEqual(fig.poses, new Set(KEY_POSES[fig.short]));
  assert.equal(fig.style.dye, "bannor");
  assert.equal(roleSprite(axeman, { ...look, secondary: 6 }), key);
  assert.equal(unitStyle(key, axeman, "bannor", look).tier, 2);
  const ids = [0, 1, 2, 3].map((metal) => unitStyle(key, warrior, "bannor", { ...look, metal }).id);
  assert.equal(new Set(ids).size, 4);
  assert.ok(!ids.includes(unitStyle(key, axeman, "bannor", look).id));
  assert.equal(roleSprite(warrior, { ...look, primary: null }), "unit_role_dark_elf_warrior_untrained");
  assert.equal(roleSprite(warrior, { ...look, hero: true }), null);
  assert.equal(roleSprite(beastman, look), "unit_role_beastman_melee_witch_hunter");
});

test("special bodies keep their artwork and use distinct seals", () => {
  const look = { primary: promo("ARCHETYPE_MAULER") };
  assert.equal(roleSprite(wolf, look), null);
  assert.equal(unitStyle("unit_werewolf", wolf, null, look).seal, "mauler");
  assert.equal(roleSprite(common[4], { primary: promo("ARCHETYPE_PHYSICIAN") }), null);
});

test("team dye on role sheets changes blue fabric and leaves skin and metal alone", () => {
  const p = new Uint8ClampedArray([20, 80, 190, 255, 90, 160, 30, 255, 209, 50, 20, 255, 130, 151, 183, 255]);
  const before = p.slice();
  civDye(p, "bannor", true);
  assert.ok(p[0] > p[2]);
  assert.deepEqual(p.slice(4), before.slice(4));
});

test("paired figures share the ink and helmet ramp even without a civilization dye", () => {
  const saved = globalThis.document;
  const colours = [248, 189, 163, 255, 251, 194, 92, 255, 47, 74, 199, 255, 0, 0, 0, 0];
  function painted(key, ink, steel) {
    const data = Uint8ClampedArray.from([...ink, 255, ...steel, 255, ...colours]);
    const ctx = { drawImage() {}, getImageData: () => ({ data }), putImageData() {}, setTransform() {} };
    globalThis.document = { createElement: () => ({ getContext: () => ctx }) };
    paintUnit({ width: 6, height: 1 }, unitStyle(key, null, null, null));
    return [...data];
  }
  try {
    const a = painted("unit_role_human_melee_bulwark", [21, 8, 31], [200, 193, 207]);
    const b = painted("unit_role_female_human_melee_bulwark", [0, 0, 0], [201, 194, 204]);
    assert.deepEqual(a, b);
    assert.deepEqual(a.slice(0, 4), [21, 7, 24, 255]);
    assert.deepEqual(a.slice(8), colours, "skin, gold, cloth and transparency");
  } finally {
    if (saved === undefined) delete globalThis.document;
    else globalThis.document = saved;
  }
});

test("cart highlights soften only on the fittings, including during combat", () => {
  const saved = globalThis.document;
  try {
    for (const key of ["unit_caravan", "unit_catapult"]) {
      const style = unitStyle(key, null, null, null);
      assert.ok(!style.drawn && !style.dye, "keep the original badge and uniform rules");
      const short = key.slice(5);
      for (const pose of [null, ...KEY_POSES[short]]) {
        const file = pose ? `../app/pose/${short}_${pose}.png` : `../app/iso/${key}.png`;
        const png = fs.readFileSync(new URL(file, import.meta.url));
        const width = png.readUInt32BE(16), height = png.readUInt32BE(20);
        const [x, y, right, bottom] = style.fittings[pose ?? "idle"];
        assert.ok(x >= 0 && y > 0 && x + 2 < right && y < bottom && right <= width && bottom <= height, file);
        const data = new Uint8ClampedArray(width * height * 4);
        const pos = (y * width + x) * 4;
        const marks = [255, 245, 196, 255, 91, 57, 12, 255, 45, 178, 247, 255];
        data.set(marks, pos);
        data.set(marks, pos - width * 4);
        const ctx = { drawImage() {}, getImageData: () => ({ data }), putImageData() {}, setTransform() {} };
        globalThis.document = { createElement: () => ({ getContext: () => ctx }) };
        paintUnit({ width, height }, style, width, height, { pose });
        assert.ok(data[pos] < 255 && data[pos] > 195, "keep a muted glint");
        assert.deepEqual([...data.slice(pos + 3, pos + 12)], marks.slice(3), "alpha, wood and blue magic");
        assert.deepEqual([...data.slice(pos - width * 4, pos - width * 4 + 12)], marks, "above the wheels");
      }
    }
  } finally {
    if (saved === undefined) delete globalThis.document;
    else globalThis.document = saved;
  }
});

test("a local cloth sample tracks every idle frame, leaving the same hue beside it alone", () => {
  const key = "unit_role_female_nyxkin_mounted_berserker";
  const [x, y, , , rgb] = POSE_CLOTH[key].idle[0];
  const saved = globalThis.document;
  const { w, h } = SPRITES[key];
  const swatch = [rgb >> 16, (rgb >> 8) & 255, rgb & 255, 255];
  try {
    for (const [fw, fh, cols, rows] of [[w, h, 1, 1], [128, 128, 2, 2], [160, 128, 4, 1]]) {
      const width = fw * cols, height = fh * rows, marks = [];
      const data = new Uint8ClampedArray(width * height * 4);
      for (let row = 0; row < rows; row++) for (let col = 0; col < cols; col++) {
        const pos = 4 * ((row * fh + fh - h + y) * width + col * fw + Math.floor((fw - w) / 2) + x);
        data.set(swatch, pos - 4);
        data.set(swatch, pos);
        marks.push(pos);
      }
      const ctx = { drawImage() {}, getImageData: () => ({ data }), putImageData() {}, setTransform() {} };
      globalThis.document = { createElement: () => ({ getContext: () => ctx }) };
      paintUnit({ width, height }, { key, drawn: true, dye: "bannor" }, fw, fh);
      for (const pos of marks) {
        assert.ok(data[pos] > data[pos + 2], "saddle cloth takes the owner dye");
        assert.deepEqual([...data.slice(pos - 4, pos)], swatch, "fur stays the same colour");
      }
    }
  } finally {
    if (saved === undefined) delete globalThis.document;
    else globalThis.document = saved;
  }
});

function checkIdleDye(key) {
  const [x, y] = POSE_WEAPONS[key].idle[0];
  const savedDocument = globalThis.document;
  try {
    // Unit card, HD-2D atlas, battle strip.
    const { w, h } = SPRITES[key];
    for (const [fw, fh, cols, rows] of [[w, h, 1, 1], [128, 128, 2, 2], [160, 128, 4, 1]]) {
      const width = fw * cols, height = fh * rows;
      const data = new Uint8ClampedArray(width * height * 4);
      const metal = [154, 150, 154, 255], marks = [];
      for (let i = 0; i < cols * rows; i++) {
        const left = (i % cols) * fw + (fw - w) / 2;
        const top = Math.floor(i / cols) * fh + fh - h;
        const pos = ((top + y) * width + left + x) * 4;
        data.set(metal, pos);
        data.set(metal, pos - 4);
        marks.push(pos);
      }
      const ctx = { drawImage() {}, getImageData: () => ({ data }), putImageData() {}, setTransform() {} };
      globalThis.document = { createElement: () => ({ getContext: () => ctx }) };
      paintUnit({ width, height }, { key, drawn: true, metal: 3 }, fw, fh);
      for (const pos of marks) {
        assert.ok(data[pos + 1] > data[pos], "mithril on the weapon");
        assert.deepEqual([...data.slice(pos - 4, pos)], metal, "adjacent silver stays silver");
      }
    }
  } finally {
    if (savedDocument === undefined) delete globalThis.document;
    else globalThis.document = savedDocument;
  }
}

test("weapon dye follows standard and wide sprites into every map and combat idle frame", () => {
  checkIdleDye("unit_role_human_melee_mauler");
  checkIdleDye("unit_role_female_human_melee_mauler");
  checkIdleDye("unit_role_human_militia_untrained");
  checkIdleDye("unit_role_ogre_warchief_melee_mauler");
});

test("individual HD-2D shields stay centred when a figure turns", () => {
  const key = "unit_role_human_melee_mauler";
  const savedDocument = globalThis.document;
  const rects = [];
  const ctx = {
    drawImage() {}, getImageData: () => ({ data: [] }), putImageData() {}, setTransform() {},
    fillRect(x, y, w, h) { rects.push([x, y, w, h]); },
  };
  try {
    globalThis.document = { createElement: () => ({ getContext: () => ctx }) };
    const { w, h } = SPRITES[key];
    paintUnit({ width: w, height: h }, { key, tier: 1, drawn: true }, w, h, { squad: true });
    const [x, , width] = rects[0];
    assert.equal(x, w - x - width);
  } finally {
    if (savedDocument === undefined) delete globalThis.document;
    else globalThis.document = savedDocument;
  }
});

test("a primary seal and a tier shield stay legible together on small and large recruits", () => {
  for (const key of ["unit_role_fawn_recon_untrained", "unit_role_war_elephant_mounted_melee_untrained"]) {
    const { w, box } = SPRITES[key];
    for (const placement of ["corner", "squad", "battle"]) {
      const marks = [];
      const ctx = { fillRect(x, y, width, height) {
        // The shield background is drawn first. The seal is a 21 px square.
        if (!marks.length || (width === 21 && height === 21)) marks.push([x, x + width]);
      } };
      drawInsignia(ctx, { key, tier: 4, seal: "duelist" }, box, placement);
      assert.equal(marks.length, 2);
      const [first, second] = marks.sort((a, b) => a[0] - b[0]);
      assert.ok(first[0] >= 0 && first[1] < second[0] && second[1] <= w, key + " " + placement);
    }
  }
});

test("the pose moves the metal tint without changing the team's cloth", () => {
  const savedDocument = globalThis.document;
  const check = (key, weapon, other) => {
    const file = `../app/pose/${key.slice(5)}_${weapon}.png`;
    const png = fs.readFileSync(new URL(file, import.meta.url));
    const width = png.readUInt32BE(16), height = png.readUInt32BE(20);
    const [x, y] = POSE_WEAPONS[key][weapon][0];
    const start = (y * width + x) * 4;
    const paint = (metal, pose) => {
      const data = new Uint8ClampedArray(width * height * 4);
      // A silver weapon next to dark blue cloth inside the metal region, plus
      // brighter blue fabric elsewhere on the same figure.
      data.set([154, 150, 154, 255, 9, 16, 60, 255], start);
      data.set([20, 80, 190, 255], 0);
      const ctx = { drawImage() {}, getImageData: () => ({ data }), putImageData() {}, setTransform() {} };
      globalThis.document = { createElement: () => ({ getContext: () => ctx }) };
      paintUnit({ width, height }, { key, drawn: true, dye: "bannor", metal }, width, height, { battle: true, pose });
      return data;
    };
    const plain = paint(0, weapon), strike = paint(3, weapon);
    assert.notDeepEqual(strike.slice(start, start + 3), plain.slice(start, start + 3));
    assert.deepEqual(strike.slice(start + 4, start + 8), plain.slice(start + 4, start + 8));
    assert.deepEqual(strike.slice(0, 4), plain.slice(0, 4));
    assert.deepEqual(paint(3, other), plain);
  };
  try {
    check("unit_role_human_melee_mauler", "attack", "hit");
    for (const action of ["charge", "melee", "attack"]) {
      check("unit_role_dark_elf_mounted_witch_hunter", action, "cast");
    }
  } finally {
    if (savedDocument === undefined) delete globalThis.document;
    else globalThis.document = savedDocument;
  }
});
