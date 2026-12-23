// node --test: the city screen's words for a click on a filled specialist slot (app/citywork.js).
import test from "node:test";
import assert from "node:assert/strict";
import { removeWords } from "../app/citywork.js";

const CITIZEN = 0;
const SAGE = 3;

test("a click on a filled slot says where the citizen goes", () => {
  // The governor off: a Sage becomes a Citizen, and only a Citizen goes to a plot.
  assert.equal(removeWords({ specialist: SAGE, forced: 0 }, false, CITIZEN, "Citizen"), "make them a Citizen");
  assert.equal(removeWords({ specialist: SAGE, forced: 1 }, false, CITIZEN, "Citizen"), "make them a Citizen");
  assert.equal(removeWords({ specialist: CITIZEN, forced: 0 }, false, CITIZEN, "Citizen"), "send back to a plot");
  // The governor on: the player's own choice goes back to it; its choice is taken away as above.
  assert.equal(removeWords({ specialist: SAGE, forced: 1 }, true, CITIZEN, "Citizen"), "let the governor decide");
  assert.equal(removeWords({ specialist: SAGE, forced: 0 }, true, CITIZEN, "Citizen"), "make them a Citizen");
  // No default specialist in the data: every one goes to a plot.
  assert.equal(removeWords({ specialist: SAGE, forced: 0 }, false, null, ""), "send back to a plot");
});
