// node --test: the city screen's words and its queue's places (app/citywork.js).
import test from "node:test";
import assert from "node:assert/strict";
import { canPutFirst, orderPlace, raiseOutpostLine, removeWords, specialistOutput, withArticle } from "../app/citywork.js";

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

const [UNIT, BUILDING] = [0, 1];
const city = (queue, { stored = 0, governed = false } = {}) => ({ queue, production: { stored }, governance: { governed } });
const own = (order, type) => ({ order, type, empire: false });
const lead = (order, type) => ({ order, type, empire: true });

test("a build goes where the rules put it", () => {
  const idle = city([]);
  for (const how of ["now", "queue", "first"]) assert.deepEqual(orderPlace(idle, UNIT, 4, how), { at: 0, replaces: null });
  // Nothing stored: a click replaces the current build, except by the same unit.
  const fresh = city([own(UNIT, 4), own(BUILDING, 7)]);
  assert.deepEqual(orderPlace(fresh, BUILDING, 9, "now"), { at: 0, replaces: 0 });
  assert.deepEqual(orderPlace(fresh, UNIT, 4, "now"), { at: 2, replaces: null });
  assert.deepEqual(orderPlace(fresh, BUILDING, 9, "queue"), { at: 2, replaces: null });
  assert.deepEqual(orderPlace(fresh, UNIT, 4, "first"), { at: 0, replaces: null });
  // Production stored: the current build stays, behind the new one.
  const begun = city([own(UNIT, 4), own(BUILDING, 7)], { stored: 12 });
  assert.deepEqual(orderPlace(begun, BUILDING, 9, "now"), { at: 0, replaces: null });
  assert.deepEqual(orderPlace(begun, UNIT, 4, "now"), { at: 0, replaces: null });
});

test("lead orders stay ahead of a new order", () => {
  const muster = city([lead(UNIT, 4), own(BUILDING, 7), own(BUILDING, 8)]);
  assert.deepEqual(orderPlace(muster, BUILDING, 9, "now"), { at: 1, replaces: 1 });
  assert.deepEqual(orderPlace(muster, BUILDING, 9, "first"), { at: 1, replaces: null });
  assert.deepEqual(orderPlace(city([lead(UNIT, 4)]), BUILDING, 9, "now"), { at: 1, replaces: null });
  const governed = city([lead(UNIT, 4), own(BUILDING, 7)], { governed: true });
  for (const how of ["now", "queue", "first"]) assert.deepEqual(orderPlace(governed, UNIT, 5, how), { at: 1, replaces: null });
});

test("the orders that can be put first", () => {
  const can = (c) => c.queue.map((_, i) => canPutFirst(c, i));
  assert.deepEqual(can(city([own(UNIT, 4), own(BUILDING, 7), own(BUILDING, 8)])), [false, true, true]);
  assert.deepEqual(can(city([lead(UNIT, 4), own(BUILDING, 7), own(BUILDING, 8)])), [false, false, true]);
  assert.deepEqual(can(city([lead(UNIT, 4), own(BUILDING, 7), own(BUILDING, 8)], { governed: true })), [false, false, false]);
});
