// node --test: the Armageddon events' pure helpers (app/armageddon_view.js).
import test from "node:test";
import assert from "node:assert/strict";
import { actLines, deckSections, doomNews, hiddenLine, nextEventLine, resultRows, startedEvents, stateText, tallyText } from "../app/armageddon_view.js";
import { popupQueue } from "../app/state.js";
import { plotNotes } from "../app/marks.js";

const TEXT = { name: "Blight", site: "Pool of Tears", place: "the Pool of Tears", help: "Effect.", cleansed: "It ends.", failed: "It lasts.", defiled: "Spared." };
const slot = (threshold, state, more = {}) => ({ threshold, state, final: threshold === 100, ...(state === "hidden" || state === "none" ? {} : TEXT), ...more });
const SLOTS = [slot(40, "running", { turns_left: 12, acts: [{ who: "Ethne", defile: false, left: 2 }] }), slot(20, "cleansed", { by: "Ethne" }), slot(30, "failed"), slot(50, "none"), slot(60, "seen"), slot(100, "hidden"), slot(80, "hidden"), slot(70, "hidden")];

test("the events split into under way, known to come, unknown and over, each by threshold", () => {
  const d = deckSections(SLOTS);
  const at = (l) => l.map((s) => s.threshold);
  assert.deepEqual([at(d.running), at(d.ahead), at(d.hidden), at(d.over)], [[40], [60], [70, 80, 100], [20, 30]]);
  assert.equal(d.next.threshold, 60);
  assert.equal(hiddenLine(d.hidden), "Unknown: 70, 80, and the final event at 100.");
  assert.equal(hiddenLine(d.hidden.slice(1)), "Unknown: 80 and the final event at 100.");
  assert.equal(hiddenLine([]), null);
  assert.equal(deckSections(undefined).next, null);
});

test("the tooltip's next event names it only when the player knows it", () => {
  assert.equal(nextEventLine(slot(60, "seen")), "Next event at 60: Blight, at Pool of Tears.");
  assert.equal(nextEventLine(slot(70, "hidden")), "Next event at 70: unknown.");
  assert.equal(nextEventLine(slot(100, "hidden")), "Next: the final event at 100.");
  assert.equal(nextEventLine(null), null);
});

test("where an event stands, who is at its site, and the tally", () => {
  assert.deepEqual(SLOTS.slice(0, 3).map(stateText), ["12 turns left", "cleansed by Ethne", "failed"]);
  assert.equal(stateText(slot(40, "failed", { by: "Os-Gabella" })), "defiled by Os-Gabella");
  assert.deepEqual(actLines(SLOTS[0]), ["Ethne: cleansing, 2 turns."]);
  assert.equal(tallyText({ cleansed: 3, failed: 1 }), "Cleansed 3, Failed 1");
});

test("an event under way says what to do and where; one that is over, its own results", () => {
  const labels = (s) => resultRows(s).map((r) => r.label);
  const how = (s) => resultRows(s, 3).map((r) => r.how?.join("") ?? null);
  assert.deepEqual(labels(SLOTS[0]), ["To cleanse", "If not cleansed", "To defile"]);
  const defile = "Move a land combat unit to the Pool of Tears and order Defile. It takes 3 turns, then the event fails at once.";
  assert.deepEqual(how(SLOTS[0]), ["Move a land combat unit to the Pool of Tears and order Cleanse. It takes 3 turns.", null, defile]);
  // One cleansed by a kill says what to kill in its own text.
  assert.deepEqual(how(slot(40, "running", { kill: true })), [null, null, defile]);
  assert.deepEqual(labels(SLOTS[1]), ["Cleansed"]);
  assert.deepEqual(labels(SLOTS[2]), ["Failed"]);
  assert.deepEqual(labels(slot(30, "failed", { by: "Os-Gabella" })), ["Failed", "Defiled"]);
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
  assert.deepEqual(plotNotes(1, 1, view), ["Volcanic Spring: 1 turn left."]);
  assert.deepEqual(plotNotes(4, 4, view), ["Volcanic Spring: strikes here if it fails, in 3 turns."]);
});
