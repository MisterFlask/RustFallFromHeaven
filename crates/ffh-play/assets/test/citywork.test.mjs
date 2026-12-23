// node --test: the city screen's words for a click on a filled specialist slot (app/citywork.js).
import test from "node:test";
import assert from "node:assert/strict";
import { raiseOutpostLine, removeWords, specialistOutput, withArticle } from "../app/citywork.js";

const CITIZEN = 0;
const SAGE = 3;

test("a click on a filled slot says where the citizen goes", () => {
  // The governor off: a Sage becomes a Citizen, and only a Citizen goes to a plot.
  assert.equal(removeWords({ specialist: SAGE, forced: 0 }, false, CITIZEN, "Citizen"), "make them a Citizen");
  assert.equal(removeWords({ specialist: SAGE, forced: 1 }, false, CITIZEN, "Citizen"), "make them a Citizen");
  assert.equal(removeWords({ specialist: SAGE, forced: 0 }, false, CITIZEN, "Engineer"), "make them an Engineer");
  assert.equal(withArticle("Bard"), "a Bard");
  assert.equal(removeWords({ specialist: CITIZEN, forced: 0 }, false, CITIZEN, "Citizen"), "send back to a plot");
  // The governor on: the player's own choice goes back to it; its choice is taken away as above.
  assert.equal(removeWords({ specialist: SAGE, forced: 1 }, true, CITIZEN, "Citizen"), "let the governor decide");
  assert.equal(removeWords({ specialist: SAGE, forced: 0 }, true, CITIZEN, "Citizen"), "make them a Citizen");
  // No default specialist in the data: every one goes to a plot.
  assert.equal(removeWords({ specialist: SAGE, forced: 0 }, false, null, ""), "send back to a plot");
});

test("a specialist's output is the city's own row, the data's where it has none", () => {
  const data = { yields: [0, 1, 0], commerces: [0, 0, 0, 0], great_people: 3 };
  const c = { specialists: [{ specialist: 2, yields: [0, 1, 0], commerces: [0, 1, 2, 0] }] };
  assert.deepEqual(specialistOutput(c, 2, data), { yields: [0, 1, 0], commerces: [0, 1, 2, 0], great_people: 3 });
  assert.deepEqual(specialistOutput(c, 5, data), data);
  assert.equal(specialistOutput(c, 5, null), null);
});

test("the price of raising an outpost is the Normal speed's", () => {
  // Quick, the default speed, asks for less (F1885).
  assert.equal(raiseOutpostLine(150), "Raise to city: 150 gold at Normal speed (less on Quick, more on slower speeds). From then on it is a city.");
  assert.equal(raiseOutpostLine(undefined), "Raise to city: gold. From then on it is a city.");
});
