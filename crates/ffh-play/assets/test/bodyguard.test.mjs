// node --test: who guards whom in a squad (app/bodyguard.js; docs/ENGAGEMENTS.md, "Bodyguard").
import test from "node:test";
import assert from "node:assert/strict";
import { guardPairs, squadPairs, cellsAfter, guardLines } from "../app/bodyguard.js";
import { guardAt, moveTargets } from "../app/squads.js";

const N = null;
const units = new Map([1, 2, 3, 4].map((id) => [id, { id, engage_bodyguard: id < 3 }]));
const unitOf = (id) => units.get(id);
const squad = (cells, extra = {}) => ({ id: 9, kind: "loose", places: 4, max_places: 5, cells, ...extra });
const pairs = (cells, extra) => squadPairs(squad(cells, extra), unitOf).map((p) => [p.guard, p.ally, p.lane, p.from, p.to]);

test("a bodyguard guards the nearest ally behind it in its lane", () => {
  assert.deepEqual(pairs([1, 2, N, 3, N, N, N, 4, N]), [[1, 3, 0, 0, 1], [2, 4, 1, 0, 2]], "across an empty cell too");
  assert.deepEqual(pairs([1, N, N, 3, N, N, 4, N, N]), [[1, 3, 0, 0, 1]], "a unit between them");
  assert.deepEqual(pairs([3, 1, N, N, N, N, 4, N, N]), [], "not beside, nor in another lane");
  assert.deepEqual(pairs([1, N, N, 2, N, N, 3, N, N]), [[1, 2, 0, 0, 1], [2, 3, 0, 1, 2]], "bodyguards too");
});

test("large units and bound summons stand in the lanes they fill", () => {
  assert.deepEqual(pairs([1, 1, N, 3, 4, N, N, N, N]), [[1, 3, 0, 0, 1], [1, 4, 1, 0, 1]]);
  assert.deepEqual(pairs([1, 1, N, 3, 3, N, N, N, N]), [[1, 3, 0, 0, 1]], "a pair once");
  assert.deepEqual(pairs([1, N, N, N, N, N, 3, N, N], { summons: [{ cell: 3, caster: 3 }] }), [[1, "summon:3", 0, 0, 1]]);
});

test("where a picked unit would be guarded, or would guard", () => {
  const s = squad([1, 2, N, 3, N, N, N, N, 4]);
  const t = moveTargets([s], 4, (id) => ({ ...unitOf(id), type: 0 })).cells.get(9);
  assert.deepEqual(t.map((x) => x && guardAt(s, 4, x, unitOf)), [N, N, N, "guarded", "guarded", N, N, "guarded", N]);
  // Trading places with the archer: each takes the other's cell.
  assert.deepEqual(cellsAfter(s.cells, 4, t[3]), [1, 2, N, 4, N, N, N, N, 3]);
  // The bodyguard itself, over to the caster's lane.
  const g = moveTargets([s], 2, (id) => ({ ...unitOf(id), type: 0 })).cells.get(9);
  assert.equal(guardAt(s, 2, g[2], unitOf), "guards");
});

test("the card's words", () => {
  const list = guardPairs([{ id: 1, lane: 0, row: 0, guard: true }, { id: 3, lane: 0, row: 1 }]);
  const name = (id) => ({ 1: "Axeman", 3: "Archer" })[id];
  assert.deepEqual(guardLines(list, 1, name), ["Guards: Archer. Once per battle, takes a hit that would kill it."]);
  assert.deepEqual(guardLines(list, 3, name), ["Guarded by: Axeman."]);
});
