// The Debug menu's choices (app/debug_view.js).
import test from "node:test";
import assert from "node:assert/strict";
import { unitRows, placesOf, unitChoices, choicesFrom } from "../app/debug_view.js";

const units = [
  { type: "UNIT_WARRIOR", name: "Warrior", places: 1, attacks: true },
  { type: "UNIT_GIANT", name: "Giant", places: 2, attacks: true },
  { type: "UNIT_ARCHER", name: "Archer", places: 1, attacks: true },
  { type: "UNIT_ARCHER_ELF", name: "Archer", places: 1, attacks: true },
  { type: "UNIT_WALL", name: "Guard", places: 1, attacks: false },
];
const lists = { places: 5, units, grounds: [{ type: "open" }, { type: "city" }], situations: [{ type: "vassal" }, { type: "seal" }], seals: [{ type: "DOOM_A:0" }, { type: "DOOM_B:0" }] };

test("a side's rows and places", () => {
  const side = ["UNIT_WARRIOR", "UNIT_GIANT", "UNIT_WARRIOR"];
  assert.deepEqual(unitRows(side), [{ type: "UNIT_WARRIOR", n: 2 }, { type: "UNIT_GIANT", n: 1 }]);
  assert.equal(placesOf(side, units), 4);
});

test("units of one name are told apart", () => {
  assert.deepEqual(unitChoices(units).map((u) => u.label), ["Archer (archer elf)", "Archer (archer)", "Giant", "Guard", "Warrior"]);
});

test("the choices kept are those the lists still have", () => {
  const saved = { attackers: ["UNIT_WALL", "UNIT_GIANT", "UNIT_GONE"], defenders: ["UNIT_WALL"], ground: "city", with: ["seal", "gone"], seal: "DOOM_B:0" };
  assert.deepEqual(choicesFrom(saved, lists), { attackers: ["UNIT_GIANT"], defenders: ["UNIT_WALL"], ground: "city", with: ["seal"], seal: "DOOM_B:0" });
  const first = choicesFrom(null, lists);
  assert.deepEqual(first.with, ["vassal", "seal"]);
  assert.equal(first.seal, "DOOM_A:0");
  assert.equal(first.ground, "open");
});
