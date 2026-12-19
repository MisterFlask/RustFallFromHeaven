// The HD-2D overlay's marks texture (r3d/scene.js `marksData`): r valid targets, g the path, b the
// selection's reach this turn (128 a move, 255 an attack).
import test from "node:test";
import assert from "node:assert/strict";

const { marksData } = await import("../app/r3d/scene.js");

const at = (a, w, x, y) => Array.from(a.slice((y * w + x) * 4, (y * w + x) * 4 + 4));

test("marks: reach in blue, attacks over moves, targets and path in their channels", () => {
  const w = 5, h = 4;
  const a = marksData(w, h, [[1, 1]], [[2, 2]], { plots: [[0, 0], [1, 1], [3, 2], [4, 3]], attacks: [[3, 2]] });
  assert.equal(a.length, w * h * 4);
  assert.deepEqual(at(a, w, 0, 0), [0, 0, 128, 0]);
  assert.deepEqual(at(a, w, 1, 1), [255, 0, 128, 0]);
  assert.deepEqual(at(a, w, 2, 2), [0, 255, 0, 0]);
  assert.deepEqual(at(a, w, 3, 2), [0, 0, 255, 0]);
  assert.deepEqual(at(a, w, 4, 3), [0, 0, 128, 0]);
  assert.deepEqual(at(a, w, 2, 0), [0, 0, 0, 0]);
});

test("the travel perimeter includes the party's plot only while it can move", () => {
  const r = { x: 1, y: 0, plots: [[0, 0], [2, 0]] };
  assert.deepEqual(at(marksData(3, 1, [], [], r), 3, 1, 0), [0, 0, 128, 0]);
  assert.deepEqual(at(marksData(3, 1, [], [], { ...r, plots: [] }), 3, 1, 0), [0, 0, 0, 0]);
});

test("marks: no reach marks nothing in blue; plots off the map are left out", () => {
  const w = 3, h = 2;
  for (const reach of [null, undefined, { plots: [], attacks: [] }]) {
    const a = marksData(w, h, [], [], reach);
    assert.ok(a.every((v) => v === 0));
  }
  const a = marksData(w, h, [[-1, 0]], [[3, 0]], { plots: [[0, 2], [5, 5], [-1, -1]], attacks: [[0, -1]] });
  assert.ok(a.every((v) => v === 0));
});
