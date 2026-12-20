import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { S } from "../app/state.js";
import { SPRITES } from "../app/iso/sprites.js";
import { unitSpriteKeys } from "../app/iso.js";
import { figOf } from "../app/battle_stage.js";
import { roleSprite, unitStyle } from "../app/unit_art.js";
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

test("map and battle agree on a role, tier and material change independently of the body", () => {
  const look = { primary: promo("ARCHETYPE_WITCH_HUNTER"), race: promo("DARK_ELF"), metal: 1 };
  const key = unitSpriteKeys(warrior, "bannor", look)[0];
  assert.equal(key, "unit_role_dark_elf_melee_witch_hunter");
  const fig = figOf({ side: 0, unit_type: warrior, look }, [{ civ: 0 }]);
  assert.equal(fig.key, key);
  assert.equal(fig.anim, null);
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
