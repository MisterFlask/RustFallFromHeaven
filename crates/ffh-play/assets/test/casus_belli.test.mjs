// node --test: casus belli's screens (app/casus_belli_view.js, docs/RAIDS.md section 14): the row's
// lines in order, the keyword split, the questions' lines, the declaration's line, nulls.
import test from "node:test";
import assert from "node:assert/strict";
import * as C from "../app/casus_belli_view.js";

const ours = { cause: "raided", text: "Casus belli: raided (while the raid war lasts)", until: null };
const theirs = { cause: "raided", text: "Their casus belli: raided (until turn 140)", until: 140 };
const standing = { name: "defending", percent: 50, text: "Defending: war weariness 50%" };

test("the row's lines: ours, theirs, then the standing", () => {
  assert.deepEqual(C.rowLines({ casus_belli: { ours, theirs }, standing }), [
    { text: ours.text, keyword: true },
    { text: theirs.text, keyword: true },
    { text: standing.text, keyword: false },
  ]);
  assert.deepEqual(C.rowLines({ casus_belli: { ours: null, theirs }, standing: null }), [{ text: theirs.text, keyword: true }]);
  assert.deepEqual(C.rowLines({ casus_belli: null, standing }), [{ text: standing.text, keyword: false }]);
  assert.deepEqual(C.rowLines({ casus_belli: null, standing: null }), []);
  assert.deepEqual(C.rowLines(null), []);
});

test("the keyword's name is split out for its chip", () => {
  assert.deepEqual(C.splitKeyword(ours.text, "Casus belli"), ["", "Casus belli", ": raided (while the raid war lasts)"]);
  assert.deepEqual(C.splitKeyword(theirs.text, "Casus belli"), ["Their ", "casus belli", ": raided (until turn 140)"]);
  assert.equal(C.splitKeyword(standing.text, "Casus belli"), null);
  assert.equal(C.splitKeyword(null, "Casus belli"), null);
});

test("the questions' lines, in order", () => {
  const lines = ["No casus belli: war weariness 100%.", "Your defensive pacts end."];
  assert.deepEqual(C.questionLines({ declare_standing: lines }), lines);
  assert.deepEqual(C.questionLines({ declare_standing: [] }), []);
  assert.deepEqual(C.questionLines({}), []);
  assert.deepEqual(C.confirmLines({ kind: "raid_city", standing: ["Casus belli (raided): war weariness 50%.", "Their defensive pacts do not apply."] }), ["Casus belli (raided): war weariness 50%.", "Their defensive pacts do not apply."]);
  assert.deepEqual(C.confirmLines({ kind: "declare_war" }), []);
  assert.deepEqual(C.confirmLines(null), []);
});

test("the line of a war declared on you", () => {
  const line = "Declared with a casus belli (raided). You are defending: war weariness 50%.";
  assert.equal(C.declaredOnYou({ declared_on_us: line }), line);
  assert.equal(C.declaredOnYou({ declared_on_us: null }), null);
  assert.equal(C.declaredOnYou(undefined), null);
});
