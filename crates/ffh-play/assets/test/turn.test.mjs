// The map turned to a heading (app/r3d/turn.js): places there and back, the rivers' edges, the cut
// of a wrapping map, and a renderer that sees the game's own objects while it faces north.
import test from "node:test";
import assert from "node:assert/strict";
import { S, setView, setMap } from "../app/state.js";
import { turn, setTurn, plotTo, plotFrom, pointTo, stepTo, stepFrom, turnedMap, turnedView, TS, unitsAt } from "../app/r3d/turn.js";

const W = 6, H = 4;
const map = (over = {}) => ({ w: W, h: H, wrap_x: true, wrap_y: false, vis: Array.from({ length: W * H }, (_, i) => i), river: new Array(W * H).fill(0), ...over });

test("plots and points turn there and back", () => {
  const m = map();
  setMap(m);
  for (const dir of [0, 1, 2, 3]) for (const cut of [0, 2]) {
    setTurn(dir, cut, m);
    const t = turnedMap(m);
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const [tx, ty] = plotTo(x, y);
      assert.deepEqual(plotFrom(tx, ty), [x, y]);
      assert.equal(t.vis[ty * t.w + tx], y * W + x);
      const [px, py] = pointTo(x + 0.5, y + 0.5);
      assert.deepEqual([Math.floor(px), Math.floor(py)], [tx, ty], `heading ${dir} cut ${cut}`);
    }
  }
});

test("up on the screen is the way the view looks", () => {
  assert.deepEqual([0, 1, 2, 3].map((d) => stepFrom(0, 1, d).map((v) => v + 0)), [[0, 1], [1, 0], [0, -1], [-1, 0]]);
  // A step on the turned map and the same step in the game reach the same plot.
  const m = map();
  setMap(m);
  for (const dir of [0, 1, 2, 3]) {
    setTurn(dir, 0, m);
    const [tx, ty] = plotTo(2, 1);
    for (const [dx, dy] of [[1, 0], [0, 1]]) {
      const [gx, gy] = stepFrom(dx, dy);
      assert.deepEqual(stepTo(gx, gy).map((v) => v + 0), [dx, dy]);
      assert.deepEqual(plotFrom(tx + dx, ty + dy), [2 + gx, 1 + gy]);
    }
  }
});

test("a river keeps its edge of the ground", () => {
  const river = new Array(W * H).fill(0);
  river[1 * W + 2] = 1; // between (2, 1) and (2, 0)
  river[2 * W + 4] = 2; // between (4, 2) and (5, 2)
  const m = map({ river });
  setMap(m);
  const between = new Set(["2,0|2,1", "4,2|5,2"]);
  for (const dir of [0, 1, 2, 3]) {
    setTurn(dir, 0, m);
    const t = turnedMap(m);
    const got = new Set();
    t.river.forEach((v, i) => {
      const x = i % t.w, y = (i - x) / t.w;
      for (const [bit, dx, dy] of [[1, 0, -1], [2, 1, 0]]) if (v & bit) got.add([plotFrom(x, y).join(","), plotFrom(x + dx, y + dy).join(",")].sort().join("|"));
    });
    assert.deepEqual(got, between, `heading ${dir}`);
  }
});

test("a wrapping map faces east or west cut open, not wrapping the other way", () => {
  const m = map();
  setMap(m);
  setTurn(1, 2, m);
  const t = turnedMap(m);
  assert.deepEqual([t.w, t.h, t.wrap_x, t.wrap_y, t.cut_y], [H, W, false, false, true]);
  setTurn(2, 2, m);
  assert.deepEqual([turn.cut, turnedMap(m).wrap_x], [0, true]);
});

test("the view and the units turn; facing north they are the game's own", () => {
  const m = map();
  setMap(m);
  setView({ units: [{ id: 7, x: 1, y: 2 }], groups: [], cities: [{ id: 3, x: 0, y: 0 }], players: [] });
  const calls = [], open = () => {};
  const view = { map: m, cam: { cx: 1.5, cy: 2.5, ts: 96 }, overlay: { hover: { x: 1, y: 2 }, plan: { x: 1, y: 2, open }, targets: [[1, 2]] }, note(v) { this.last = v; calls.push(this === view); } };
  const v = turnedView(view);
  setTurn(0, 0, m);
  assert.equal(TS.view, S.view);
  assert.equal(TS.unitsAt, S.unitsAt);
  assert.equal(v.map, m);
  setTurn(1, 0, m);
  assert.deepEqual(plotTo(1, 2), [1, 1]);
  assert.equal(unitsAt(1, 1)[0].id, 7);
  assert.equal(TS.view.units[0], TS.units.get(7));
  assert.deepEqual(v.overlay.hover, { x: 1, y: 1 });
  assert.deepEqual(v.overlay.plan, { x: 1, y: 1, open });
  assert.deepEqual(v.overlay.targets, [[1, 1]]);
  assert.deepEqual(v.cam, { cx: 1.5, cy: 1.5, ts: 96 });
  v.note(5);
  assert.deepEqual([view.last, calls], [5, [true]]);
  setTurn(0, 0, m);
});
