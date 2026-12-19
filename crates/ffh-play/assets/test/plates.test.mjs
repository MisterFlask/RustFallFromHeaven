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
  assert.deepEqual(P.plateTip("star", capital, { civ: "Svartalfar" }), { title: "Capital of the Svartalfar.", lines: [], reminders: [] });
  assert.equal(P.plateTip("star", capital, {}), null);
  assert.equal(P.plateTip("shield", capital, { civ: "Svartalfar" }), null, "no other mark");
});

test("the mark of a technology held with a city: a barbarian city that holds it is a Stronghold", () => {
  const ctx = { wonderName: "Elemental Foundry", wonderTier: "II", wonderHelp: "Allows the Elemental Foundry." };
  const held = P.plateTip("wonder", { id: 9, wonder: 3 }, ctx);
  assert.equal(held.title, "✦ Technology: Elemental Foundry");
  assert.deepEqual(held.lines.map((l) => l.text), ["Allows the Elemental Foundry.", "Held with this city"], "a civilization's city: no tier");
  assert.deepEqual(held.reminders, [{ keyword: "KEYWORD_HELD_WITH_CITY" }]);
  const stronghold = P.plateTip("wonder", { id: 9, wonder: 3, stronghold: true }, ctx);
  assert.equal(stronghold.title, held.title);
  assert.deepEqual(stronghold.lines.map((l) => l.text), ["Allows the Elemental Foundry.", "Held with this city", "Stronghold (tier II)"]);
  assert.deepEqual(stronghold.reminders, [{ keyword: "KEYWORD_STRONGHOLD" }, { keyword: "KEYWORD_HELD_WITH_CITY" }]);
  // The words the player is shown: the game's own (a technology), never the code's name for it,
  // and the rule is the keywords' reminder text, not a line here.
  for (const tip of [held, stronghold]) {
    const text = [tip.title, ...tip.lines.map((l) => l.text)].join(" ");
    assert.ok(!/wonder/i.test(text), text);
    assert.ok(!/controls this city|razed/i.test(text), text);
  }
});
