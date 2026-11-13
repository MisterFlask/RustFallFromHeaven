// node --test: the city works' words and marks (docs/WORKS.md), from app/marks.js and
// app/citywork.js: the view's work sites, the plot tooltip's line, the map tag's text, the city
// screen's crews row in each state, and the city screen overlay's site. No coordinates in any text.
import test from "node:test";
import assert from "node:assert/strict";
import { S } from "../app/state.js";
import * as M from "../app/marks.js";
import { citySite } from "../app/citywork.js";

S.data = { kinds: ["BuildType"], tables: { BuildType: [{ type: "BUILD_ROAD", name: "Road" }, { type: "BUILD_MINE", name: "Mine" }] } };

const site = (o) => ({ city: 4, city_name: "Prespur", x: 12, y: 34, build: 1, name: "Mine", label: "Mine on Copper", turns: 5, percent: 40, ...o });

test("the work sites list: the view's, or none", () => {
  assert.deepEqual(M.workSites(null), []);
  assert.deepEqual(M.workSites({}), []);
  assert.deepEqual(M.workSites({ work_sites: null }), []);
  const v = { work_sites: [site(), site({ city: 5, x: 1, y: 2 })] };
  assert.deepEqual(M.workSites(v).map((s) => s.city), [4, 5]);
  // An entry without a plot is not drawn.
  assert.deepEqual(M.workSites({ work_sites: [site({ x: undefined })] }), []);
});

test("plotNotes: a work site's line", () => {
  const v = { work_sites: [site()] };
  assert.deepEqual(M.plotNotes(12, 34, v), ["Work crews of Prespur: Mine. 5 turns."]);
  assert.deepEqual(M.plotNotes(12, 34, { work_sites: [site({ turns: 1 })] }), ["Work crews of Prespur: Mine. 1 turn."]);
  assert.deepEqual(M.plotNotes(12, 34, { work_sites: [site({ turns: null })] }), ["Work crews of Prespur: Mine. Stopped."]);
  assert.deepEqual(M.plotNotes(13, 34, v), []);
  assert.deepEqual(M.plotNotes(12, 34, {}), []);
  // Without the server's name: the build type's.
  assert.deepEqual(M.plotNotes(12, 34, { work_sites: [site({ name: undefined, label: undefined })] }), ["Work crews of Prespur: Mine. 5 turns."]);
});

test("the map tag: the build and its turns", () => {
  assert.equal(M.workTagText(site()), "Mine · 5");
  assert.equal(M.workTagText(site({ turns: null })), "Mine");
  assert.equal(M.workTagText(site({ name: undefined, build: 0, turns: 3 })), "Road · 3");
  assert.equal(M.workFrac(site({ percent: 40 })), 0.4);
  assert.equal(M.workFrac(site({ percent: 140 })), 1);
  assert.equal(M.workFrac(site({ percent: undefined })), null);
});

test("the city screen's crews row in each state", () => {
  assert.equal(M.crewsRow(undefined), null);
  const b = { build: 1, x: 12, y: 34, turns: 5, percent: 50, label: "Mine on Copper", name: "Mine" };
  const building = M.crewsRow({ rate: 50, state: "building", build: b });
  assert.equal(building.label, "Mine on Copper");
  assert.equal(building.sub, "Work crews · 5 turns · work rate 50");
  assert.equal(building.frac, 0.5);
  assert.equal(building.build, b);
  assert.equal(M.crewsRow({ rate: 50, state: "building", build: { ...b, turns: 1 } }).sub, "Work crews · 1 turn · work rate 50");
  assert.equal(M.crewsRow({ rate: 0, state: "building", build: { ...b, turns: null } }).sub, "Work crews · stopped · work rate 0");
  // Without the label: the build type's name, no place.
  assert.equal(M.crewsRow({ rate: 50, state: "building", build: { build: 1, x: 1, y: 1, turns: 2 } }).label, "Mine");
  for (const [state, text] of [
    ["choosing", "Work crews: next build chosen at end of turn"],
    ["idle", "Work crews: nothing to build"],
    ["stopped", "Work crews: stopped (disorder)"],
  ]) {
    const r = M.crewsRow({ rate: 50, state, build: null });
    assert.deepEqual([r.state, r.label, r.sub, r.frac, r.build], [state, text, null, null, null]);
  }
  // An older server sends no state: derived from the build and the rate.
  assert.equal(M.crewsRow({ rate: 50, build: b }).state, "building");
  assert.equal(M.crewsRow({ rate: 50, build: null }).label, "Work crews: nothing to build");
  assert.equal(M.crewsRow({ rate: 0, build: null }).label, "Work crews: stopped (disorder)");
  // No text shows a coordinate.
  for (const r of [building, M.crewsRow({ rate: 0, build: null })]) assert.doesNotMatch(`${r.label} ${r.sub ?? ""}`, /12|34/);
});

test("the city screen overlay's site: its own, else the view's", () => {
  const own = site({ city: 4 });
  assert.equal(citySite({ id: 4, work: own }, {}), own);
  const v = { work_sites: [site({ city: 5 }), site({ city: 4, name: "Farm" })] };
  assert.equal(citySite({ id: 4, work: null }, v).name, "Farm");
  assert.equal(citySite({ id: 6 }, v), null);
});
