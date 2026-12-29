// Shares in the crusade and loan screens (app/crusade.js): the player reads what part of a call or of
// an army a strength is, never the rules' number.

import test from "node:test";
import assert from "node:assert/strict";
import { share, troopsLabel } from "../app/crusade.js";

test("a strength is shown as a share", () => {
  assert.equal(share(100, 400), "25%");
  assert.equal(share(600, 400), "150%");
  assert.equal(share(1, 400), "under 1%");
  assert.equal(share(0, 400), "0%");
  assert.equal(share(5, 0), "0%", "of nothing");
});

test("a loan's label says what borrowed troops are worth against your own army", () => {
  const k = { lend: false, units: [], strength: 200, mission: "attack", target: 1, duration: 10 };
  assert.match(troopsLabel(k, [{ strength: 500 }, { strength: 300 }]), /worth 25% of your army's strength, attacking/);
  assert.match(troopsLabel(k, []), /worth 50% of a healthy Axeman's strength/);
  assert.match(troopsLabel({ ...k, lend: true, units: [1, 2] }, []), /^Troops: 2 of your units, attacking/);
});
