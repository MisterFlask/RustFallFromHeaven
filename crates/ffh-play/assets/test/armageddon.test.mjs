// node --test: the Armageddon events' pure helpers (app/armageddon_view.js).
import test from "node:test";
import assert from "node:assert/strict";
import { actLines, deckSections, doomNews, hiddenLine, nextEventLine, resultRows, startedEvents, stateText, tallyText } from "../app/armageddon_view.js";
import { popupQueue } from "../app/state.js";
import { plotNotes } from "../app/marks.js";

const TEXT = { name: "Blight", site: "Pool of Tears", place: "the Pool of Tears", help: "Effect.", cleansed: "It ends.", failed: "It lasts.", defiled: "Spared." };
const slot = (threshold, state, more = {}) => ({ threshold, state, act_turns: 3, final: threshold === 100, ...(state === "hidden" || state === "none" ? {} : TEXT), ...more });
const SLOTS = [slot(40, "running", { turns_left: 12, acts: [{ who: "Ethne", defile: false, left: 2 }] }), slot(20, "cleansed", { by: "Ethne" }), slot(30, "failed"), slot(50, "none"), slot(60, "seen"), slot(100, "hidden"), slot(80, "hidden"), slot(70, "hidden")];

test("the events split into under way, known to come, unknown and over, each by threshold", () => {
  const d = deckSections(SLOTS);
  const at = (l) => l.map((s) => s.threshold);
  assert.deepEqual([at(d.running), at(d.ahead), at(d.hidden), at(d.over)], [[40], [60], [70, 80, 100], [20, 30]]);
  assert.equal(d.next.threshold, 60);
  assert.equal(hiddenLine(d.hidden), "Unknown: 70, 80, and the last seal at 100.");
  assert.equal(hiddenLine(d.hidden.slice(1)), "Unknown: 80 and the last seal at 100.");
  assert.equal(hiddenLine([]), null);
  assert.equal(deckSections(undefined).next, null);
});

test("the tooltip's next event names it only when the player knows it", () => {
  assert.equal(nextEventLine(slot(60, "seen")), "Next seal fails at 60: Blight, at Pool of Tears.");
  assert.equal(nextEventLine(slot(70, "hidden")), "Next seal fails at 70: unknown.");
  assert.equal(nextEventLine(slot(100, "hidden")), "Next: the last seal, at 100.");
  assert.equal(nextEventLine(null), null);
});

test("where an event stands, who is at its site, and the tally", () => {
  assert.deepEqual(SLOTS.slice(0, 3).map(stateText), ["breaks in 12 turns", "restored by Ethne", "broken"]);
  assert.equal(stateText(slot(40, "failed", { by: "Os-Gabella" })), "broken by Os-Gabella");
  assert.deepEqual(actLines(SLOTS[0]), ["Ethne: restoring, 2 turns."]);
  assert.equal(tallyText({ cleansed: 3, failed: 1 }), "Restored 3, Broken 1");
});

test("a wild gate's tile names it and its owner's counts", () => {
  const gate = { kind: "wild_gate", label: "Wild Gate", owner: 3, x: 1, y: 2, turns_left: 4, plots: [[1, 2]], lines: ["Creatures: 1 of 2."] };
  const notes = plotNotes(1, 2, { area_effects: [gate] });
  assert.equal(notes.length, 2);
  assert.ok(notes[0].startsWith("Wild Gate (") && notes[1] === "Creatures: 1 of 2.");
  assert.deepEqual(plotNotes(2, 2, { area_effects: [gate] }), []);
});

test("an event under way says what to do and where; one that is over, its own results", () => {
  const labels = (s) => resultRows(s).map((r) => r.label);
  const how = (s) => resultRows(s).map((r) => r.how?.join("") ?? null);
  assert.deepEqual(labels(SLOTS[0]), ["To restore", "If it breaks", "To break"]);
  const defile = "Move a land combat unit to the Pool of Tears and order Break seal. It takes 3 turns, then the seal breaks at once.";
  assert.deepEqual(how(SLOTS[0]), ["Move a land combat unit to the Pool of Tears and order Restore seal. It takes 3 turns.", null, defile]);
  // The last seal says its own turns.
  assert.match(how(slot(100, "running", { act_turns: 10 }))[0], /It takes 10 turns\.$/);
  // One cleansed by a kill says what to kill in its own text.
  assert.deepEqual(how(slot(40, "running", { kill: true })), [null, null, defile]);
  assert.deepEqual(labels(SLOTS[1]), ["Restored"]);
  assert.deepEqual(labels(SLOTS[2]), ["Broken"]);
  assert.deepEqual(labels(slot(30, "failed", { by: "Os-Gabella" })), ["Broken", "Reward"]);
  assert.deepEqual(how(SLOTS[1]), [null]);
});

test("an event that starts opens one dialog; its other news are alerts", () => {
  const me = (state, player = 0) => ({ player, doom: { slots: [slot(40, state, { turns_left: 30 })] } });
  assert.deepEqual(startedEvents(me("hidden"), me("running")), [40]);
  assert.deepEqual(startedEvents(me("running"), me("running")), []);
  assert.deepEqual(startedEvents(me("hidden", 1), me("running")), []);
  assert.deepEqual(startedEvents(null, me("running")), []);
  assert.deepEqual(popupQueue({}, new Set(), 5, [], [40]).map((p) => p.key), ["doom:40"]);
  const log = [{ kind: "doom", verb: "started", t: 5 }, { kind: "doom", verb: "act", t: 4 }, { kind: "doom", verb: "failed", t: 5 }, { kind: "ritual", verb: "began", t: 5 }];
  assert.deepEqual(doomNews(log, { fresh: false, turn: 5 }).map((e) => e.verb), ["act", "failed"]);
  assert.deepEqual(doomNews(log, { fresh: true, turn: 5 }).map((e) => e.verb), ["failed"]);
});

test("the map's notes at a site and at a tile it has named", () => {
  const view = { area_effects: [{ kind: "doom_event", label: "Volcanic Spring", owner: null, x: 1, y: 1, turns_left: 1, plots: [[1, 1]] }, { kind: "doom_target", label: "Volcanic Spring", owner: null, x: 1, y: 1, turns_left: 3, plots: [[4, 4]] }] };
  assert.deepEqual(plotNotes(1, 1, view), ["Volcanic Spring: the seal breaks in 1 turn."]);
  assert.deepEqual(plotNotes(4, 4, view), ["Volcanic Spring: strikes here if the seal breaks, in 3 turns."]);
});

test("a corrupted seal is named so, and who corrupts is told to", () => {
  const s = { state: "failed", by: "Hannah", corrupted: true, failed: "Blight.", defiled: "A Great Bard." };
  assert.equal(stateText(s), "corrupted by Hannah");
  assert.deepEqual(resultRows(s).map((r) => [r.label, r.text]), [["Corrupted", "Blight."], ["Reward", "A Great Bard."]]);
  const running = { state: "running", place: "the Pool of Tears", act_turns: 3, corrupts: true, cleansed: "c", failed: "f", defile_reward: "Your reward: A Great Bard." };
  const row = resultRows(running).find((r) => r.cls === "defile");
  assert.equal(row.label, "To corrupt");
  assert.match(row.how.join(""), /order Corrupt seal/);
  assert.deepEqual(actLines({ acts: [{ who: "Hannah", defile: true, corrupt: true, left: 2 }] }), ["Hannah: corrupting, 2 turns."]);
});
