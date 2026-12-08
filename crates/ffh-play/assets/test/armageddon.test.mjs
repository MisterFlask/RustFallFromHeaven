// node --test: the Armageddon screen's sorting of the Armageddon deck (app/armageddon_view.js):
// what was played, what the player knows is coming, the slots face down, and the tooltip's next card.
import test from "node:test";
import assert from "node:assert/strict";
import { deckSections, slotName, nextCardLine } from "../app/armageddon_view.js";

const slot = (threshold, state, card = null) => ({ threshold, state, ...(card ? { card: card.key, name: card.name, help: "Effect.", stage: card.stage ?? 0, stages: card.stages ?? 1 } : state === "hidden" ? {} : { card: null }) });
const BROOD = { key: "DOOM_BROOD", name: "The Brood", stage: 0, stages: 2 };
const WILD = { key: "DOOM_WILD", name: "The Wild Awakens" };
const SPRING = { key: "DOOM_SPRING", name: "Volcanic Spring" };

// The server's order is the slots' order; the screen sorts by threshold whatever it is.
const SLOTS = [slot(40, "seen", SPRING), slot(10, "fired"), slot(20, "fired", WILD), slot(30, "revealed", BROOD), slot(60, "hidden"), slot(50, "hidden")];

test("the deck splits into played, known to come and face down, each by threshold", () => {
  const d = deckSections(SLOTS);
  assert.deepEqual(d.played.map((s) => s.threshold), [10, 20]);
  assert.deepEqual(d.ahead.map((s) => s.threshold), [30, 40]);
  assert.deepEqual(d.hidden, [50, 60]);
  assert.equal(d.next.threshold, 30);
});

test("every slot fired: nothing to come and no next card", () => {
  const d = deckSections([slot(20, "fired", WILD), slot(10, "fired")]);
  assert.deepEqual(d.ahead, []);
  assert.deepEqual(d.hidden, []);
  assert.equal(d.next, null);
  assert.equal(nextCardLine(d.next), null);
  assert.deepEqual(deckSections(undefined).played, []);
});

test("a slot's name: its card with its stage, No card, or Face down", () => {
  assert.equal(slotName(slot(30, "revealed", BROOD)), "The Brood (stage 1 of 2)");
  assert.equal(slotName(slot(20, "fired", WILD)), "The Wild Awakens");
  assert.equal(slotName(slot(10, "fired")), "No card");
  assert.equal(slotName(slot(50, "hidden")), "Face down");
});

test("the tooltip's next card names it only when the player knows it", () => {
  assert.equal(nextCardLine(slot(30, "revealed", BROOD)), "Next card: 30, The Brood (stage 1 of 2), revealed.");
  assert.equal(nextCardLine(slot(40, "seen", SPRING)), "Next card: 40, Volcanic Spring, seen ahead.");
  assert.equal(nextCardLine(slot(50, "hidden")), "Next card: 50, face down.");
});
