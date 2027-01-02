// node --test: a blocking decision's option notes (app/decision_view.js): its refusal first (red),
// then its effect's first line.
import test from "node:test";
import assert from "node:assert/strict";
import { optionNotes } from "../app/decision_view.js";

test("a refused option shows its reason first, then its effect's first line", () => {
  const form = { reason: "No leader of the Bannor is free to rule it.", help: "Nothing is lost. Passes now to a new Bannor Dominion of yours." };
  assert.deepEqual(optionNotes(form), [
    { warn: true, text: "No leader of the Bannor is free to rule it." },
    { warn: false, text: "Nothing is lost. Passes now to a new Bannor Dominion of yours." },
  ]);
  assert.deepEqual(optionNotes({ help: "Worth 40[NEWLINE]More" }), [{ warn: false, text: "Worth 40" }]);
  assert.deepEqual(optionNotes({ reason: "", help: "" }), []);
  assert.deepEqual(optionNotes(null), []);
});
