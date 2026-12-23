// node --test: the units of the plot tooltip as text, from app/plot_tip.js (alike units together,
// grouped by owner, the owner named only on a plot that is not all yours, the cap).
import test from "node:test";
import assert from "node:assert/strict";
import { unitRows, stackGroups, entryText, tileDefense } from "../app/plot_tip.js";

const NAMES = { 1: "Warrior", 2: "Slinger", 3: "Settler", 4: "Archer" };
const opts = { me: 0, nameOf: (u) => u.name ?? NAMES[u.type], ownerName: (p) => ["Cardith Lorda", "Hannah"][p] };
let next = 1;
const unit = (owner, type, extra = {}) => ({ id: next++, owner, type, level: 1, hp: 100, max_hp: 100, ...extra });
const texts = (g) => g.entries.map(entryText);

test("your own stack: alike units counted, no owner label, nothing for the normal case", () => {
  const units = [unit(0, 3), ...Array.from({ length: 6 }, () => unit(0, 1)), unit(0, 2), unit(0, 2)];
  const { groups, rest } = stackGroups(unitRows(units), opts);
  assert.equal(groups.length, 1);
  assert.equal(groups[0].label, null);
  assert.deepEqual(texts(groups[0]), ["Settler", "Warrior ×6", "Slinger ×2"]);
  assert.equal(rest, 0);
});

test("a lone recruit is named, alike troops group by type, and fixed characters stay separate", () => {
  const a = unit(0, 1, { name: "Thea", look: { sex: "female" } });
  const b = unit(0, 1, { name: "Hugo", look: { sex: "male" } });
  const hero = unit(0, 1, { name: "Donal", look: { hero: true } });
  const entries = (xs) => texts(stackGroups(unitRows(xs), opts).groups[0]);
  assert.deepEqual(entries([a]), ["Thea"]);
  assert.deepEqual(entries([a, b, hero]), ["Warrior ×2", "Donal"]);
  assert.equal(a.name, "Thea");
  assert.equal(b.name, "Hugo");
});

test("a mixed plot: each owner labelled, yours too, in order of first appearance", () => {
  const units = [unit(1, 4), unit(0, 1), unit(1, 4)];
  const { groups } = stackGroups(unitRows(units), opts);
  assert.deepEqual(groups.map((g) => g.label), ["Hannah", "Cardith Lorda"]);
  assert.deepEqual(texts(groups[0]), ["Archer ×2"]);
  assert.deepEqual(texts(groups[1]), ["Warrior"]);
});

test("level and health: only what is not the normal case, and they split alike units", () => {
  const units = [unit(0, 1, { level: 3 }), unit(0, 1, { level: 3 }), unit(0, 4, { hp: 60 }), unit(0, 1, { name: "Hero", level: 5, hp: 40 }), unit(0, 1)];
  const { groups } = stackGroups(unitRows(units), opts);
  assert.deepEqual(texts(groups[0]), ["Warrior ×2 (level 3)", "Archer (60% health)", "Hero (level 5, 40% health)", "Warrior"]);
});

test("a unit with a line of its own is kept apart, after its owner's line", () => {
  const units = [unit(0, 1, { name: "Hero", wounds: { text: "Wounds 1" } }), unit(0, 1), unit(0, 1)];
  const { groups } = stackGroups(unitRows(units), opts);
  assert.deepEqual(texts(groups[0]), ["Warrior ×2"]);
  assert.equal(groups[0].own.length, 1);
  assert.equal(groups[0].own[0].name, "Hero");
  assert.equal(groups[0].own[0].row.u.wounds.text, "Wounds 1");
});

test("the cap: at most 8 rows across all owners, then the units left", () => {
  const units = [];
  for (let i = 0; i < 6; i++) units.push(unit(0, 1, { level: i + 1 }));
  for (let i = 0; i < 4; i++) units.push(unit(1, 4, { level: i + 1 }), unit(1, 4, { level: i + 1 }));
  const { groups, rest } = stackGroups(unitRows(units), opts);
  assert.equal(groups.reduce((t, g) => t + g.entries.length + g.own.length, 0), 8);
  assert.equal(groups[1].entries.length, 2);
  assert.equal(rest, 4);
});

test("the plot query's fields are merged over the view's", () => {
  const u = unit(0, 1);
  const rows = unitRows([u], new Map([[u.id, { level: 2, force: 30 }]]));
  assert.equal(rows[0].force, 30);
  assert.equal(entryText({ name: "Warrior", n: 1, meta: "level 2" }), "Warrior (level 2)");
});

test("a tile's defense says that land units get it only against missiles", () => {
  assert.deepEqual(tileDefense(25), { short: "25% vs. missiles", long: "25% (land units: only against missiles)" });
  // A Pirate Cove: its ships get it.
  assert.deepEqual(tileDefense(10, { water: true }), { short: "10%", long: "10% (land units: only against missiles)" });
  // A city: its guards grow with its defense in every battle.
  assert.equal(tileDefense(20, { city: true }).long, "20% (land units except city guards: only against missiles)");
  assert.deepEqual(tileDefense(0), { short: "0%", long: "0%" });
});
