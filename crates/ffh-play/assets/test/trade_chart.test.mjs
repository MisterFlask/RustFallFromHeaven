// node --test: the geometry of the Trade screen's map (app/trade_chart.js; docs/HUMAN.md, "Trade").
import test from "node:test";
import assert from "node:assert/strict";
import * as C from "../app/trade_chart.js";

const world = { w: 40, h: 24, wrap_x: true };
const flat = { w: 40, h: 24, wrap_x: false };

test("the frame holds every tile, over a wrapping map's seam too", () => {
  for (const [map, pts] of [[world, [[37, 5], [39, 6], [1, 7], [4, 8]]], [flat, [[2, 1], [30, 20]]], [world, [[10, 10]]], [world, []]]) {
    const f = C.frameOf(pts, map, 800, 500);
    for (const [x, y] of pts) {
      const p = f.at(x, y);
      assert.ok(p.x > 0 && p.x < 800 && p.y > 0 && p.y < 500, `${x},${y} at ${p.x},${p.y}`);
    }
    assert.ok(Math.abs(f.w * f.s - 800) < 1e-6 && Math.abs(f.h * f.s - 500) < 1e-6);
  }
  const f = C.frameOf([[37, 5], [4, 5]], world, 800, 500);
  assert.ok(Math.abs(f.at(4, 5).x - f.at(37, 5).x - 7 * f.s) < 1e-6, "7 tiles apart, over the seam");
  assert.ok(f.at(37, 6).y < f.at(37, 5).y, "north is up");
});

test("outlines: one loop a shape, holes of their own, corners that only touch apart", () => {
  const grid = (rows) => C.outlines(rows[0].length, rows.length, (i, j) => rows[j][i] === "#");
  assert.deepEqual(grid(["#"]).map((l) => l.length), [4]);
  assert.deepEqual(grid(["###", "#.#", "###"]).map((l) => l.length).sort((a, b) => a - b), [4, 12]);
  assert.deepEqual(grid(["#.", ".#"]).map((l) => l.length), [4, 4]);
  assert.deepEqual(grid([".#", "#."]).map((l) => l.length), [4, 4]);
  assert.deepEqual(grid(["..", ".."]), []);
});

test("routes on one road stand apart whichever way they run; a straight line between far cities is whole", () => {
  const f = C.frameOf([[10, 10], [18, 10]], world, 800, 500);
  const seg = [[10, 10], [11, 10], [12, 10], [13, 10]];
  const m = C.routeLines([{ id: 1, segments: [seg] }, { id: 2, segments: [[...seg].reverse()] }, { id: 3, segments: [[[10, 14], [18, 14]]] }], f, 6);
  const y = (id) => m.get(id)[0][1].y;
  assert.ok(Math.abs(Math.abs(y(1) - y(2)) - 6) < 1e-6);
  assert.equal(m.get(3).length, 1);
  assert.equal(m.get(3)[0].length, 2);
});

test("routes on one road keep their sides round its bends", () => {
  const road = [[10, 10], [11, 10], [12, 9], [13, 8], [14, 8], [14, 7], [13, 6], [14, 5], [15, 6], [16, 7], [17, 7]];
  const f = C.frameOf(road, world, 800, 500);
  const m = C.routeLines([{ id: 1, segments: [road] }, { id: 2, segments: [[...road].reverse()] }], f, 6);
  const [a, b] = [m.get(1)[0], [...m.get(2)[0]].reverse()];
  const sides = a.slice(1, -1).map((p, i) => {
    const [u, v] = [f.at(...road[i]), f.at(...road[i + 2])];
    return Math.sign((v.x - u.x) * (b[i + 1].y - p.y) - (v.y - u.y) * (b[i + 1].x - p.x));
  });
  assert.equal(new Set(sides).size, 1, sides.join());
});

test("the straight line of a closed route goes the short way, and the cut stays off it", () => {
  const line = C.straight([38, 5], [12, 5], world);
  assert.equal(line.length, 15);
  assert.deepEqual([line[0], line[2], line.at(-1)], [[38, 5], [0, 5], [12, 5]]);
  assert.deepEqual(C.straight([3, 3], [3, 3], flat), [[3, 3], [3, 3]]);
  const f = C.frameOf([...line, [25, 5]], world, 800, 500);
  assert.equal(C.routeLines([{ id: 0, segments: [line] }], f).get(0).length, 1);
});

test("a route round the whole world is broken at the frame's cut", () => {
  const ring = Array.from({ length: 40 }, (_, i) => [(i + 20) % 40, 10]);
  const f = C.frameOf(ring, world, 800, 500);
  const lines = C.routeLines([{ id: 1, segments: [ring] }], f).get(1);
  for (const l of lines) for (let i = 1; i < l.length; i++) assert.ok(Math.abs(l[i].x - l[i - 1].x) < 1.01 * f.s);
  assert.equal(lines.reduce((t, l) => t + l.length, 0), 40);
});

test("a curve keeps its ends; the point halfway along", () => {
  const pts = [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 10, y: 10 }];
  const r = C.rounded(pts);
  assert.deepEqual([r[0], r.at(-1)], [pts[0], pts[2]]);
  assert.ok(r.length > 3);
  assert.deepEqual(C.along([pts], 0.5), { x: 10, y: 0 });
  assert.equal(C.along([], 0.5), null);
});

test("labels: the first free spot, inside the picture; an optional one without room is left out", () => {
  const at = { x: 50, y: 50 };
  const [a, b, c] = C.placeLabels([{ w: 20, h: 10, spots: [at] }, { w: 20, h: 10, spots: [at, { x: 50, y: 70 }] }, { w: 20, h: 10, spots: [at], optional: true }], [], 100, 100);
  assert.deepEqual(a, { x: 40, y: 45, w: 20, h: 10 });
  assert.equal(b.y, 65);
  assert.equal(c, null);
  const [edge] = C.placeLabels([{ w: 20, h: 10, spots: [{ x: 0, y: 0 }] }], [], 100, 100);
  assert.deepEqual([edge.x, edge.y], [2, 2]);
});
