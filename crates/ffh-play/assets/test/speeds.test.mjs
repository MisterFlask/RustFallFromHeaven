// The words of the resources that speed a build up (speeds.js).
import test from "node:test";
import assert from "node:assert/strict";
import { speedText } from "../app/speeds.js";

test("a resource's state is told in words", () => {
  assert.equal(speedText("Wheat", { percent: 50, state: "connected" }), "+50% production with Wheat. Connected.");
  assert.equal(speedText("Cow", { percent: 50, state: "borders" }), "+50% production with Cow. In your borders, not connected.");
  assert.equal(speedText("Marble", { percent: 100, state: "none" }), "+100% production with Marble. Not connected.");
});
