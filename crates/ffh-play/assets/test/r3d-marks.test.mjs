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

test("the path's discs: a number where each turn ends, swords where it attacks", async () => {
  const { pathDiscs, discSizes } = await import("../app/r3d/hud.js");
  const nodes = [{ x: 0, y: 0, turn: 1 }, { x: 1, y: 0, turn: 1 }, { x: 2, y: 0, turn: 2 }, { x: 3, y: 0, turn: 2 }];
  const path = (o) => ({ ok: true, nodes, attack: false, declare_war_team: null, ...o });
  assert.deepEqual(pathDiscs(path()), [
    { x: 1, y: 0, last: false, kind: "move", text: "1", turn: null },
    { x: 3, y: 0, last: true, kind: "move", text: "2", turn: null },
  ]);
  // An attack two turns away: its turn stays beside the swords.
  assert.deepEqual(pathDiscs(path({ attack: true })).at(-1), { x: 3, y: 0, last: true, kind: "attack", text: null, turn: "2" });
  assert.equal(pathDiscs(path({ declare_war_team: 0 })).at(-1).kind, "war");
  assert.equal(pathDiscs(path({ attack: true, nodes: nodes.slice(0, 2) })).at(-1).turn, null);
  assert.deepEqual(pathDiscs({ ok: false, nodes: [] }), []);
  assert.deepEqual(pathDiscs(null), []);
  // The plan's disc goes when a plot cannot hold it; a finger's are larger.
  assert.equal(discSizes(28).plan, 0);
  assert.ok(discSizes(56).plan > 0 && discSizes(56).plan < discSizes(56).end);
  assert.ok(discSizes(96, true).plan > discSizes(96).plan);
});

test("the battle plan's disc is hit on its own plot only, and not while something else is picked", async () => {
  const { MapView } = await import("../app/map.js");
  const plan = { x: 4, y: 5, open() {} };
  const view = (over = {}, ground = { x: 4, y: 5 }) =>
    Object.assign(Object.create(MapView.prototype), {
      r3d: { pathEnd: { plan: { x: 100, y: 80, r: 10 } } },
      overlay: { plan, targets: null, waypoints: null, city: null, ...over },
      canvas: { getBoundingClientRect: () => ({ left: 0, top: 0 }) },
      plotAt: () => ground,
    });
  const at = (x, y, pointerType = "mouse") => ({ clientX: x, clientY: y, pointerType });
  assert.equal(view().planAt(at(100, 80)), plan);
  assert.equal(view().planAt(at(114, 80)), null);
  assert.equal(view().planAt(at(114, 80, "touch")), plan);
  assert.equal(view({}, { x: 5, y: 5 }).planAt(at(100, 80)), null);
  assert.equal(view({ targets: [] }).planAt(at(100, 80)), null);
  assert.equal(view({ waypoints: [[1, 1]] }).planAt(at(100, 80)), null);
  assert.equal(view({ plan: null }).planAt(at(100, 80)), null);
});
