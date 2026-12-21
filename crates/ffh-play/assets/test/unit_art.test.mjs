import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { S } from "../app/state.js";
import { SPRITES } from "../app/iso/sprites.js";
import { KEY_POSES } from "../app/key_poses.js";
import { POSE_WEAPONS } from "../app/pose_weapons.js";
import { unitSpriteKeys } from "../app/iso.js";
import { ANIMS, PORTRAIT_FRAMES, figOf } from "../app/battle_stage.js";
import { paintUnit, roleSprite, unitStyle } from "../app/unit_art.js";
import { civDye } from "../app/r3d/hd2d/civdye.js";

const source = fs.readFileSync(new URL("../../../../data/json/promotions.jsonc", import.meta.url), "utf8");
const PromotionType = JSON.parse(source.replace(/\/\/.*$/gm, ""));
const promo = (name) => PromotionType.findIndex((p) => p.type === "PROMOTION_" + name);
const UnitCombatType = ["MELEE", "ARCHER", "MOUNTED", "RECON", "DISCIPLE", "BEAST"].map((c) => ({ type: "UNITCOMBAT_" + c }));
const UnitType = [];
function add(name, combat, tier, healer = false) {
  return UnitType.push({ type: "UNIT_" + name, unit_combat: combat, tier, healer }) - 1;
}
const warrior = add("WARRIOR", 0, 1), axeman = add("AXEMAN", 0, 2);
const beastman = add("BEASTMAN", 0, 1), wolf = add("WEREWOLF", 5, 3);
const common = [warrior, add("ARCHER", 1, 2), add("HORSEMAN", 2, 2), add("SCOUT", 3, 1), add("CRUSADER", 4, 3), add("DISCIPLE_THE_ORDER", 4, 2, true)];
S.data = { tables: { UnitType, UnitCombatType, PromotionType, CivilizationType: [{ type: "CIVILIZATION_BANNOR" }] } };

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
  const i = add(name, UnitCombatType.findIndex((c) => c.type === u.unit_combat), u.tier);
  UnitType[i].battle = { engage_rows: u.engage_rows.map(({ action, count }) => ({
    kind: action[0] + action.slice(1).toLowerCase(), n: count,
  })) };
  return i;
}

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
    assert.equal(roleSprite(type, { primary: null }), null);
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
      assert.equal(roleSprite(type, { ...look, hero: true }), null);
      const fig = figOf({ side: 0, unit_type: type, look }, [{ civ: 0 }]);
      assert.equal(fig.key, key);
      assert.equal(fig.style.tier, u.tier);
      assert.equal(fig.style.dye, "bannor");
      assert.equal(fig.style.seal, null);
      assert.deepEqual(fig.poses, new Set(["attack", "hit", "dodge"]));
    }
  }
  assert.equal(seen.size, 5 * 8 + 2 * 6 + 5 * 7);
});

test("every archetype figure has a portrait, an idle strip and three distinct combat poses", () => {
  const poses = ["attack", "dodge", "hit"];
  for (const key of Object.keys(SPRITES).filter((k) => k.startsWith("unit_role_"))) {
    const short = key.slice("unit_".length);
    assert.ok(PORTRAIT_FRAMES[short], key);
    const strip = fs.readFileSync(new URL(`../app/anim/${short}_idle.png`, import.meta.url));
    assert.equal(strip.readUInt32BE(16), 160 * ANIMS.idle.length, key);
    assert.equal(strip.readUInt32BE(20), 128, key);
    assert.deepEqual(KEY_POSES[short], poses, key);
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

test("metal tint regions stay inside each drawing and never recolor a pixel twice", () => {
  for (const [key, poses] of Object.entries(POSE_WEAPONS)) {
    assert.ok(key.startsWith("unit_role_") && SPRITES[key], key);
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
        for (const [l, t, r, b] of regions.slice(0, i)) {
          assert.ok(right <= l || bottom <= t || x >= r || y >= b, file);
        }
      }
    }
  }
});

test("map and battle agree on a role, tier and material change independently of the body", () => {
  const look = { primary: promo("ARCHETYPE_WITCH_HUNTER"), race: promo("DARK_ELF"), metal: 1 };
  const key = unitSpriteKeys(warrior, "bannor", look)[0];
  assert.equal(key, "unit_role_dark_elf_melee_witch_hunter");
  const fig = figOf({ side: 0, unit_type: warrior, look }, [{ civ: 0 }]);
  assert.equal(fig.key, key);
  assert.equal(fig.anim, null);
  assert.deepEqual(fig.poses, new Set(["attack", "hit", "dodge"]));
  assert.equal(fig.style.dye, "bannor");
  assert.equal(roleSprite(axeman, { ...look, secondary: 6 }), key);
  assert.equal(unitStyle(key, axeman, "bannor", look).tier, 2);
  const ids = [0, 1, 2, 3].map((metal) => unitStyle(key, warrior, "bannor", { ...look, metal }).id);
  assert.equal(new Set(ids).size, 4);
  assert.ok(!ids.includes(unitStyle(key, axeman, "bannor", look).id));
  assert.equal(roleSprite(warrior, { ...look, primary: null }), null);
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
  checkIdleDye("unit_role_ogre_warchief_melee_mauler");
});

test("individual HD-2D shields stay centred when a figure turns", () => {
  const key = "unit_role_human_melee_mauler";
  const savedDocument = globalThis.document;
  const rects = [];
  const ctx = { drawImage() {}, setTransform() {}, fillRect(x, y, w, h) { rects.push([x, y, w, h]); } };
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

test("the pose moves the metal tint without changing the team's cloth", () => {
  const key = "unit_role_human_melee_mauler";
  const savedDocument = globalThis.document;
  const width = 160, height = 128;
  const [x, y] = POSE_WEAPONS[key].attack[0];
  const start = (y * width + x) * 4;
  const paint = (metal, pose) => {
    const data = new Uint8ClampedArray(width * height * 4);
    // A silver hammer next to dark blue cloth inside the attack region, plus
    // brighter blue fabric elsewhere on the same figure.
    data.set([154, 150, 154, 255, 9, 16, 60, 255], start);
    data.set([20, 80, 190, 255], 0);
    const ctx = { drawImage() {}, getImageData: () => ({ data }), putImageData() {}, setTransform() {} };
    globalThis.document = { createElement: () => ({ getContext: () => ctx }) };
    paintUnit({ width, height }, { key, drawn: true, dye: "bannor", metal }, width, height, { battle: true, pose });
    return data;
  };
  try {
    const plain = paint(0, "attack"), strike = paint(3, "attack");
    assert.notDeepEqual(strike.slice(start, start + 3), plain.slice(start, start + 3));
    assert.deepEqual(strike.slice(start + 4, start + 8), plain.slice(start + 4, start + 8));
    assert.deepEqual(strike.slice(0, 4), plain.slice(0, 4));
    assert.deepEqual(paint(3, "hit"), plain);
  } finally {
    if (savedDocument === undefined) delete globalThis.document;
    else globalThis.document = savedDocument;
  }
});
