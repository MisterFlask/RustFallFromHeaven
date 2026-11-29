// node --test: what the page says of a held city (app/held_view.js, app/raids.js; docs/VASSALS.md
// 5.9): its line, the banner's label, and a decision option's notes (the refusal first, in red).
import test from "node:test";
import assert from "node:assert/strict";
import { heldLine, optionNotes } from "../app/held_view.js";
import { plateTag } from "../app/raids.js";

const held = { label: "Held", text: "Held for a Bannor vassal", passes: "Passes when the war with the Bannor ends.", reminders: [] };

test("a held city's line: what it is held for, then when it passes", () => {
  assert.equal(heldLine(held), "Held for a Bannor vassal. Passes when the war with the Bannor ends.");
  assert.equal(heldLine(null), "");
  assert.equal(heldLine(undefined), "");
});

test("the banner says Held first, before a siege's and a raid's labels", () => {
  assert.equal(plateTag({ held }), " · Held");
  assert.equal(plateTag({ held, siege: { label: "Invested" } }), " · Held · Invested");
  assert.equal(plateTag({ held: null }), "");
});

test("a refused option shows its reason first, in red, then its effect's first line", () => {
  const hold = { reason: "No leader of the Bannor is free to rule it.", help: "Nothing is lost. Makes nothing while held." };
  assert.deepEqual(optionNotes(hold), [
    { warn: true, text: "No leader of the Bannor is free to rule it." },
    { warn: false, text: "Nothing is lost. Makes nothing while held." },
  ]);
  assert.deepEqual(optionNotes({ help: "Worth 40[NEWLINE]More" }), [{ warn: false, text: "Worth 40" }]);
  assert.deepEqual(optionNotes({ reason: "", help: "" }), []);
});
