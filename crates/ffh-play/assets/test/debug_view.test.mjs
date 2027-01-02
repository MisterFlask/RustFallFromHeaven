// The Debug menu's choices and its formation board's rules (app/debug_view.js).
import test from "node:test";
import assert from "node:assert/strict";
import { placesOf, unitChoices, choicesFrom, averageRows, withUnit, freeCell, refusal, moved, glossaryRows } from "../app/debug_view.js";

const of = (type, name, more = {}) => ({ type, name, size: 1, places: 1, rows: [0, 1, 2], attacks: true, ...more });
const units = [
  of("UNIT_WARRIOR", "Warrior"),
  of("UNIT_GIANT", "Giant", { size: 2, places: 2 }),
  of("UNIT_ARCHER", "Archer", { rows: [2, 1, 0] }),
  of("UNIT_ARCHER_ELF", "Archer"),
  of("UNIT_WALL", "Guard", { attacks: false }),
  of("UNIT_SUMMONER", "Summoner", { places: 2, rows: [2, 1, 0] }),
];
const lists = { places: 5, max_level: 30, units, grounds: [{ type: "open" }, { type: "city" }], situations: [{ type: "vassal" }, { type: "seal" }], seals: [{ type: "DOOM_A:0" }, { type: "DOOM_B:0" }] };
const plain = (type, cell, places = units.find((u) => u.type === type).places) => ({ type, level: 1, promotions: [], places, cell });
const cells = (side) => side.map((u) => `${u.type.slice(5)}@${u.cell}`);

test("a new unit stands in the row it prefers, or in the cell chosen", () => {
  let side = withUnit(units, [], plain("UNIT_ARCHER"));
  side = withUnit(units, side, plain("UNIT_ARCHER"));
  side = withUnit(units, side, plain("UNIT_GIANT"));
  assert.deepEqual(cells(side), ["ARCHER@7", "ARCHER@6", "GIANT@1"]);
  assert.equal(placesOf(side), 4);
  assert.deepEqual(cells(withUnit(units, side, plain("UNIT_WARRIOR"), 5)).at(-1), "WARRIOR@5");
  // A large unit dropped on the last lane stands on the last two; on a taken cell, elsewhere.
  assert.deepEqual(cells(withUnit(units, [], plain("UNIT_GIANT"), 5)), ["GIANT@4"]);
  assert.deepEqual(cells(withUnit(units, [plain("UNIT_WARRIOR", 1)], plain("UNIT_WARRIOR"), 1)), ["WARRIOR@1", "WARRIOR@0"]);
});

test("why a side has no room for a unit", () => {
  const side = [plain("UNIT_GIANT", 0), plain("UNIT_SUMMONER", 7)];
  assert.equal(placesOf(side), 4);
  assert.equal(refusal(units, side, "attackers", 5, plain("UNIT_WARRIOR")), null);
  assert.equal(refusal(units, side, "attackers", 5, plain("UNIT_GIANT")), "It takes 2 places; 1 is free.");
  assert.equal(refusal(units, side, "attackers", 5, plain("UNIT_WALL")), "It cannot attack.");
  assert.equal(refusal(units, side, "defenders", 5, plain("UNIT_WALL")), null);
  const blocked = [1, 4, 7].map((c) => plain("UNIT_WARRIOR", c));
  assert.equal(freeCell(units, blocked, plain("UNIT_GIANT")), null);
  assert.equal(refusal(units, blocked, "attackers", 5, plain("UNIT_GIANT")), "No cell has room for it.");
});

test("a unit moves to a free cell, trades places, and changes sides", () => {
  const sides = { attackers: [plain("UNIT_WARRIOR", 0), plain("UNIT_ARCHER", 7), plain("UNIT_GIANT", 3)], defenders: [plain("UNIT_WALL", 1)] };
  const go = (from, i, to, cell) => moved(units, sides, 5, { from, i }, { to, cell });
  assert.deepEqual(cells(go("attackers", 0, "attackers", 2).sides.attackers), ["WARRIOR@2", "ARCHER@7", "GIANT@3"]);
  assert.deepEqual(cells(go("attackers", 0, "attackers", 7).sides.attackers), ["WARRIOR@7", "ARCHER@0", "GIANT@3"]);
  // A large unit by either of its cells; not through a small one.
  assert.deepEqual(cells(go("attackers", 2, "attackers", 5).sides.attackers), ["WARRIOR@0", "ARCHER@7", "GIANT@4"]);
  assert.deepEqual(cells(go("attackers", 2, "attackers", 2).sides.attackers), ["WARRIOR@0", "ARCHER@7", "GIANT@1"]);
  assert.equal(go("attackers", 2, "attackers", 0), null);
  assert.equal(go("attackers", 0, "attackers", 4), null);
  const over = go("attackers", 1, "defenders", 8);
  assert.deepEqual([cells(over.sides.attackers), cells(over.sides.defenders), over.i], [["WARRIOR@0", "GIANT@3"], ["WALL@1", "ARCHER@8"], 1]);
  assert.equal(go("attackers", 1, "defenders", 1), null);
  assert.equal(go("defenders", 0, "attackers", 8), null);
});

test("units of one name are told apart", () => {
  assert.deepEqual(unitChoices(units).map((u) => u.label), ["Archer (archer elf)", "Archer (archer)", "Giant", "Guard", "Summoner", "Warrior"]);
});

test("the glossary is searched, filtered and sorted", () => {
  const row = (label, combat, tier, attack, magic = null) => ({ label, combat, tier, stats: { attack, magic } });
  const rows = [row("Axeman", "Melee", 2, 40), row("Adept", "Arcane", 2, 10, 30), row("War Elephant", "Mounted", 3, 60), row("Warrior", "Melee", 1, 25)];
  const names = (o) => glossaryRows(rows, o).map((r) => r.label);
  assert.deepEqual(names(), ["Adept", "Axeman", "War Elephant", "Warrior"]);
  assert.deepEqual(names({ search: "WAR" }), ["War Elephant", "Warrior"]);
  assert.deepEqual(names({ search: "ele war" }), ["War Elephant"]);
  assert.deepEqual(names({ combat: "Melee", tier: 2 }), ["Axeman"]);
  assert.deepEqual(names({ by: "attack", down: true }), ["War Elephant", "Axeman", "Warrior", "Adept"]);
  assert.deepEqual(names({ by: "magic", down: true })[0], "Adept");
  assert.deepEqual(names({ by: "magic", down: false })[0], "Adept");
});

test("the averages, a row a side", () => {
  const avg = { runs: 200, sides: [{ damage: 11250, lost: 40, units: 3 }, { damage: 6004, lost: 100, units: 1 }] };
  assert.deepEqual(averageRows(avg), [["Attackers", "112.5 HP", "0.4 of 3 units"], ["Defenders", "60.0 HP", "1.0 of 1 unit"]]);
});

test("the choices kept are those the lists still have", () => {
  const giant = { type: "UNIT_GIANT", level: 4, promotions: ["PROMOTION_A"], places: 2, cell: 7 };
  const saved = { attackers: [{ type: "UNIT_WALL" }, giant, { type: "UNIT_GONE" }, { type: "UNIT_WARRIOR", level: 99, cell: 7 }], defenders: ["UNIT_WALL", "UNIT_ARCHER"], ground: "city", with: ["seal", "gone"], seal: "DOOM_B:0" };
  const kept = choicesFrom(saved, lists);
  assert.deepEqual(kept.attackers, [giant, plain("UNIT_WARRIOR", 1)]);
  // (Type names alone: kept before the board.)
  assert.deepEqual(cells(kept.defenders), ["WALL@1", "ARCHER@7"]);
  assert.deepEqual([kept.ground, kept.with, kept.seal], ["city", ["seal"], "DOOM_B:0"]);
  const first = choicesFrom(null, lists);
  assert.deepEqual(first.with, ["vassal", "seal"]);
  assert.equal(first.seal, "DOOM_A:0");
  assert.equal(first.ground, "open");
});
