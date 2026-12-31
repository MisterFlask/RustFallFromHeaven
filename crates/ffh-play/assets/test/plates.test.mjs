// node --test: the marks on the cities' name plates and their tooltips, from app/plates.js (the
// box a renderer records for a capital's star; the mark under the pointer; the mark's tooltip
// text).
import test from "node:test";
import assert from "node:assert/strict";
import * as P from "../app/plates.js";

const capital = { id: 7, capital: true };

test("the mark under the pointer: the last drawn first, with a finger's slack", () => {
  const hits = [P.starHit(capital, 100, 50, 6), P.starHit({ id: 8 }, 104, 44, 6)];
  assert.equal(P.plateHitAt(hits, 104, 44).city, 8);
  assert.equal(P.plateHitAt(hits, 98, 52).city, 7);
  assert.equal(P.plateHitAt(hits, 85, 50), null);
  assert.equal(P.plateHitAt(hits, 89, 50, 6)?.city, 7);
  assert.equal(P.plateHitAt([], 0, 0), null);
  assert.equal(P.plateHitAt(undefined, 0, 0), null);
});

test("a capital's star: its civilization", () => {
  assert.deepEqual(P.plateTip("star", capital, { civ: "Svartalfar" }), { title: "Capital of the Svartalfar", lines: [], reminders: [] });
  assert.equal(P.plateTip("star", capital, {}), null);
  assert.equal(P.plateTip("shield", capital, { civ: "Svartalfar" }), null, "no other mark");
});

test("the mark of a city's Wonder: a barbarian city that holds one is a Stronghold", () => {
  const ctx = { wonderName: "Elemental Foundry", wonderTier: "II", wonderHelp: "Allows the Elemental Foundry." };
  const held = P.plateTip("wonder", { id: 9, wonder: 3 }, ctx);
  assert.equal(held.title, "✦ Wonder: Elemental Foundry");
  assert.deepEqual(held.lines.map((l) => l.text), ["Allows the Elemental Foundry."], "a civilization's city: no tier");
  assert.deepEqual(held.reminders, []);
  const stronghold = P.plateTip("wonder", { id: 9, wonder: 3, stronghold: true }, ctx);
  assert.equal(stronghold.title, held.title);
  assert.deepEqual(stronghold.lines.map((l) => l.text), ["Allows the Elemental Foundry.", "Stronghold (tier II)"]);
  assert.deepEqual(stronghold.reminders, [{ keyword: "KEYWORD_STRONGHOLD" }]);
  // The words the player is shown: a Wonder, never the code's name for it ("True Wonder"), and
  // the stronghold's rules are its keyword's reminder text, not lines here.
  for (const tip of [held, stronghold]) {
    const text = [tip.title, ...tip.lines.map((l) => l.text)].join(" ");
    assert.ok(!/true wonder|technology/i.test(text), text);
    assert.ok(!/only by capture|revolts/i.test(text), text);
  }
});

test("an enemy's capital of the war: the turns held, and the demand", () => {
  const hold = (state, turns, need = 6) => ({ state, turns, need, title: "Capital of the Bannor when the war began", lines: [`Held: ${turns} of ${need} turns.`], calc: ["Turns to hold: 5 + 1 city × 1 = 6."] });
  // Not held: no ribbon; the capital's crown says what holding it does.
  const target = { id: 7, capital: true, hold: { ...hold("target", 0), title: "Capital of the Bannor", lines: ["Hold it 6 turns to force their capitulation."] } };
  assert.equal(P.holdsCapital(target), false);
  assert.equal(P.holdsCapital({ id: 7, hold: hold("held", 0) }), true);
  assert.equal(P.holdsCapital({ id: 7, hold: null }), false);
  const crown = P.plateTip("star", target, { civ: "Bannor" });
  assert.equal(crown.title, "Capital of the Bannor");
  assert.deepEqual(crown.lines.map((l) => l.text), ["Hold it 6 turns to force their capitulation.", "Turns to hold: 5 + 1 city × 1 = 6."]);
  assert.deepEqual(P.holdMark(hold("held", 3)), { text: "3/6", filled: 3, of: 6, dim: false });
  assert.deepEqual(P.holdMark(hold("paused", 3)), { text: "3/6 · Paused", filled: 3, of: 6, dim: true });
  assert.deepEqual(P.holdMark(hold("held", 3), true), { text: "3/6", filled: 0, of: 0, dim: false }, "zoomed out: no bar");
  assert.equal(P.holdMark(hold("due", 6)).text, "Demand capitulation");
  assert.equal(P.holdHit({ id: 7, hold: hold("due", 6) }, 0, 0, 9, 9).due, true);
  assert.equal(P.holdHit({ id: 7, hold: hold("held", 3) }, 0, 0, 9, 9).due, false);
  const tip = P.plateTip("hold", { id: 7, hold: hold("held", 3) });
  assert.equal(tip.title, "Capital of the Bannor when the war began");
  assert.deepEqual(tip.lines.map((l) => l.text), ["Held: 3 of 6 turns.", "Turns to hold: 5 + 1 city × 1 = 6."]);
  assert.equal(P.plateTip("hold", { id: 7 }), null);
});
