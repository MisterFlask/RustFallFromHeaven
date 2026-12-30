// node --test: the achievements' profile, from app/achievement_profile.js (docs/HUMAN.md).
import test from "node:test";
import assert from "node:assert/strict";
import * as A from "../app/achievement_profile.js";

const LIST = [
  { id: "battle", group: "War", goal: 1 },
  { id: "gold", group: "Empire", goal: 1000 },
  { id: "civs", group: "War", goal: 2, across: true },
];

test("an achievement is earned once, and stays earned when the game falls back", () => {
  const a = A.takeProgress(A.emptyProfile(), LIST, [1, 400, null], 5);
  assert.deepEqual(a.earned.map((x) => x.id), ["battle"]);
  assert.deepEqual(a.profile.earned, { battle: 5 });
  const b = A.takeProgress(a.profile, LIST, [0, 400, null], 6);
  assert.equal(b.changed, false);
  assert.equal(b.profile, a.profile);
  assert.deepEqual(A.standing(b.profile, LIST, [0, 400, null], 0), { done: true, at: 5, have: 1, goal: 1 });
  assert.deepEqual(A.standing(b.profile, LIST, [0, 400, null], 1), { done: false, at: null, have: 400, goal: 1000 });
  assert.equal(A.tally(b.profile, LIST), 1);
});

test("a game that earns none, or no list yet, changes nothing", () => {
  const p = A.emptyProfile();
  assert.deepEqual(A.takeProgress(p, LIST, null, 5), { profile: p, earned: [], changed: false });
  assert.deepEqual(A.takeProgress(p, undefined, [1], 5), { profile: p, earned: [], changed: false });
  // Without a game: nothing yet.
  assert.equal(A.standing(p, LIST, undefined, 1).have, 0);
});

test("keys of won games add up across games, each once", () => {
  let r = A.takeProgress(A.emptyProfile(), LIST, [0, 0, "CIV_A"], 1);
  assert.deepEqual([r.earned.length, r.changed], [0, true]);
  r = A.takeProgress(r.profile, LIST, [0, 0, "CIV_A"], 2);
  assert.equal(r.changed, false);
  assert.equal(A.standing(r.profile, LIST, null, 2).have, 1);
  r = A.takeProgress(r.profile, LIST, [0, 0, "CIV_B"], 3);
  assert.deepEqual(r.earned.map((x) => x.id), ["civs"]);
});

test("a stored profile reads back; anything else is empty", () => {
  const p = { v: 1, earned: { battle: 5 }, across: { civs: ["CIV_A"] } };
  assert.deepEqual(A.readProfile(JSON.stringify(p)), p);
  for (const bad of [null, "", "x", "[]", "3", '{"earned":{"battle":"y"},"across":{"civs":4}}']) assert.deepEqual(A.readProfile(bad), A.emptyProfile());
});

test("groups keep the list's order", () => {
  assert.deepEqual(A.byGroup(LIST).map((g) => [g.group, g.items.map(([, i]) => i)]), [["War", [0, 2]], ["Empire", [1]]]);
});
