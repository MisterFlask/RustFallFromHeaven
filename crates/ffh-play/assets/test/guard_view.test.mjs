// node --test: how a city's guards read in the client (app/guard_view.js): the HD-2D plate's
// pips, the city screen's chip and its tooltip lines, the plot tooltip's count, the Besieged
// chip's lines, the garrisons' guards entry.
import test from "node:test";
import assert from "node:assert/strict";
import * as G from "../app/guard_view.js";

const walls = { type: 7, name: "Wall Guard", alive: 3, of: 5, hp: [100, 40, 0], max_hp: 87, defense: 45, muster: { percent: 50, per_turn: 50, turns: 1, stopped: null, text: "Next guard: 1 turn." }, text: "Wall Guard: 3 of 5." };

test("a pip a guard place: the living by their HP left, the fallen as outlines", () => {
  assert.deepEqual(G.platePips({ guards: walls }), [
    { pct: 100, fallen: false },
    { pct: 40, fallen: false },
    { pct: 0, fallen: false },
    { pct: 0, fallen: true },
    { pct: 0, fallen: true },
  ]);
  assert.deepEqual(G.platePips({ guards: { ...walls, alive: 0, hp: [] } }).map((p) => p.fallen), [true, true, true, true, true]);
  assert.deepEqual(G.platePips({ guards: { ...walls, hp: [130, -5], of: 2 } }), [{ pct: 100, fallen: false }, { pct: 0, fallen: false }]);
  assert.deepEqual(G.platePips({}), []);
  assert.deepEqual(G.platePips(null), []);
});

test("Cataclysm's Sentinels draw on the same pips", () => {
  assert.deepEqual(G.platePips({ sentinels: [100, 0] }), [{ pct: 100, fallen: false }, { pct: 0, fallen: false }]);
  // A city with guards draws its guards, whatever else it sends.
  assert.equal(G.platePips({ guards: walls, sentinels: [100] }).length, 5);
});

test("a pip's colour: the Sentinel pips' by HP left, none for a fallen guard", () => {
  assert.equal(G.pipColour({ pct: 100, fallen: false }), "#c8b89a");
  assert.equal(G.pipColour({ pct: 51, fallen: false }), "#c8b89a");
  assert.equal(G.pipColour({ pct: 50, fallen: false }), "#d88a3a");
  assert.equal(G.pipColour({ pct: 1, fallen: false }), "#d88a3a");
  assert.equal(G.pipColour({ pct: 0, fallen: false }), "#5a1010");
  assert.equal(G.pipColour({ pct: 0, fallen: true }), null);
});

test("the city screen's chip and its tooltip lines", () => {
  assert.equal(G.guardChipText(walls), "Guards 3/5 · Wall Guard");
  assert.equal(G.guardChipText(null), "");
  assert.deepEqual(G.guardTipLines(walls), { head: "Wall Guard: 3 of 5.", muster: "Next guard: 1 turn." });
  assert.deepEqual(G.guardTipLines({ ...walls, muster: { stopped: "full", text: null } }).muster, null);
});

test("the plot tooltip's count", () => {
  assert.equal(G.guardTipText({ guards: walls }), ", Guards 3/5");
  assert.equal(G.guardTipText({ guards: null }), "");
  assert.equal(G.guardTipText({}), "");
});

test("the Besieged chip's lines", () => {
  assert.deepEqual(G.besiegedLines({ besiegers: 3, harbour: null }), ["Besieged by 3 enemy units next to the city.", "No healing from the city. Guards do not heal or return."]);
  assert.deepEqual(G.besiegedLines({ besiegers: 1, harbour: { state: "open" } }), ["Besieged by 1 enemy unit next to the city.", "City healing and guard muster run at half rate while the harbor stays open."]);
  assert.equal(G.besiegedLines({ besiegers: 2, harbour: { state: "blockaded" } })[1], "No healing from the city. Guards do not heal or return.");
});

test("the guards' own entry in a garrison", () => {
  const name = (t) => ({ 1: "Wall Guard", 2: "Town Guard" })[t];
  assert.equal(G.guardsEntry([1, 1, 1, 1, 1], name), "Guards: 5 Wall Guard");
  assert.equal(G.guardsEntry([2, 1, 1], name), "Guards: 2 Wall Guard, 1 Town Guard");
  assert.equal(G.guardsEntry([], name), null);
  assert.equal(G.guardsEntry(undefined, name), null);
});
