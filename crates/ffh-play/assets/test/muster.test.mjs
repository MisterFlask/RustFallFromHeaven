// node --test: Muster dialog pending-pick validation and turn estimates (app/armies.js;
// docs/MUSTER.md, sections 6 and 10).
import test from "node:test";
import assert from "node:assert/strict";
import { musterPendingState } from "../app/armies.js";

test("live commission place cap and large-unit places in musterPendingState", () => {
  const r = {
    pool: true,
    places_used: 14,
    places_cap: 16,
    need: 40,
    ahead_cost: 0,
    pool_rate: 20,
    options: [
      { type: 1, places: 1, cost: 30, class: 10, class_room: null, refusal: null },
      { type: 2, places: 2, cost: 60, class: 11, class_room: null, refusal: null },
    ],
  };
  const s0 = musterPendingState(r, []);
  assert.equal(s0.totalPlaces, 14);
  assert.equal(s0.fullCap, false);
  assert.equal(s0.optionRefusal(r.options[0]), null);
  assert.equal(s0.optionRefusal(r.options[1]), null);

  // Picking one 1-place unit leaves 1 place: 1-place fits, 2-place large unit does not.
  const s1 = musterPendingState(r, [1]);
  assert.equal(s1.totalPlaces, 15);
  assert.equal(s1.optionRefusal(r.options[0]), null);
  assert.match(s1.optionRefusal(r.options[1]), /16 places/);
  assert.equal(s1.poolTurns, 4); // (40 + 30) / 20 = 3.5 -> 4 turns

  // Picking a second 1-place unit fills 16/16: both options disabled.
  const s2 = musterPendingState(r, [1, 1]);
  assert.equal(s2.totalPlaces, 16);
  assert.equal(s2.fullCap, true);
  assert.equal(s2.overCap, false);
  assert.ok(s2.optionRefusal(r.options[0]));
  assert.ok(s2.optionRefusal(r.options[1]));
});

test("unit-class room and older pool musters ahead in musterPendingState", () => {
  const r = {
    pool: true,
    places_used: 4,
    places_cap: 20,
    need: 20,
    ahead_cost: 80,
    pool_rate: 25,
    options: [
      { type: 5, places: 1, cost: 50, class: 99, class_room: 2, refusal: null },
    ],
  };
  const s1 = musterPendingState(r, [5]);
  assert.equal(s1.optionRefusal(r.options[0]), null);
  // (80 ahead + 20 need + 50 pending) / 25 = 6 turns.
  assert.equal(s1.poolTurns, 6);

  const s2 = musterPendingState(r, [5, 5]);
  assert.match(s2.optionRefusal(r.options[0]), /unit limit/i);
});
