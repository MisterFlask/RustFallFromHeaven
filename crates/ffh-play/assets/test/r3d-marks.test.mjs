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
  // The plan's disc goes when a plot cannot hold the two; a finger's are larger.
  assert.equal(discSizes(28).plan, 0);
  assert.ok(discSizes(40).plan > 0);
  assert.ok(discSizes(56).plan > 0 && discSizes(56).plan < discSizes(56).end);
  assert.ok(discSizes(96, true).plan > discSizes(96).plan);
  for (const ts of [28, 40, 56]) assert.equal(discSizes(ts, true).plan, 0);
  // At 72 px a finger's fits up the screen too, where plots are drawn narrower.
  assert.ok(discSizes(72, true, 64).plan > 0);
  // Drawn smaller than the zoom's size (away from the camera), it can hold less.
  assert.equal(discSizes(40, false, 34).plan, 0);
});

test("the path's end stays on its plot beside the plan's disc", async () => {
  const { discSizes } = await import("../app/r3d/hud.js");
  for (const touch of [false, true]) {
    for (let ts = 24; ts <= 220; ts++) {
      for (const w of [ts, ts * 0.8, ts * 1.2]) {
        const R = discSizes(ts, touch, w);
        if (!R.plan) {
          assert.equal(R.shift, 0);
          continue;
        }
        assert.ok(R.shift < w / 2, `${ts} ${w}: the centre`);
        if (touch) assert.ok(R.shift + R.end <= w / 2, `${ts} ${w}: all of a finger's`);
        assert.ok(R.shift - R.end - 2 * R.plan - 5 >= -w / 2, `${ts} ${w}: the plan's`);
      }
    }
  }
});

test("a resting pointer's plot is the one under it once the camera has moved", async () => {
  const { MapView } = await import("../app/map.js");
  const view = (over = {}) =>
    Object.assign(Object.create(MapView.prototype), {
      overlay: { hover: { x: 1, y: 1 } },
      tipAt: { x: 50, y: 60 },
      wrap: { getBoundingClientRect: () => ({ left: 10, top: 20 }) },
      plotAt: (ev) => (ev.clientX === 60 && ev.clientY === 80 ? { x: 3, y: 2 } : null),
      request() {},
      ...over,
    });
  const v = view();
  assert.deepEqual(v.restingPlot(), { x: 3, y: 2 });
  assert.deepEqual(v.overlay.hover, { x: 3, y: 2 });
  const off = view({ plotAt: () => null });
  assert.equal(off.restingPlot(), null);
  assert.equal(off.overlay.hover, null);
  assert.deepEqual(view({ touch: true }).restingPlot(), { x: 1, y: 1 }, "a tap keeps its plot");
  assert.equal(view({ seaHover: 4 }).restingPlot(), null, "a sea's mark");
  assert.equal(view({ overlay: { hover: null } }).restingPlot(), null);
});

test("the battle plan's disc is hit whatever ground it covers, the margin round it on its own plot only, and not while something else is picked", async () => {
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
  assert.equal(view({}, { x: 5, y: 5 }).planAt(at(100, 80)), plan, "a hill before it");
  assert.equal(view({}, { x: 5, y: 5 }).planAt(at(114, 80, "touch")), null);
  assert.equal(view({ targets: [] }).planAt(at(100, 80)), null);
  assert.equal(view({ waypoints: [[1, 1]] }).planAt(at(100, 80)), null);
  assert.equal(view({ plan: null }).planAt(at(100, 80)), null);
});

test("a city screen over the map ends the hover, and with it the selection's preview", async () => {
  const { MapView } = await import("../app/map.js");
  const hovers = [];
  const view = Object.assign(Object.create(MapView.prototype), {
    overlay: { hover: { x: 4, y: 5 }, city: null },
    cam: { cx: 0, cy: 0, ts: 96 },
    h: { hover: (x) => hovers.push(x) },
    hideTip() {},
    planHover() {},
    frameCity() {},
    request() {},
  });
  view.cityOverlay({ id: 7, x: 4, y: 5 });
  assert.deepEqual(hovers, [null]);
  assert.equal(view.overlay.hover, null);
  assert.equal(view.overlay.city.id, 7);
});
