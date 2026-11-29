// node --test: the raid war's screens (app/raid_war_view.js, docs/RAIDS.md 13.14): which of
// Foreign affairs' buttons a row offers, its relation, the declaration's question in order, the
// End turn button's tooltip over the cap, and the command resent after a yes.
import test from "node:test";
import assert from "node:assert/strict";
import * as R from "../app/raid_war_view.js";

const raidWar = { side: "raider", label: "Raid war", state: "squads on their land 1 of 2 · theirs on yours 0 of 2 · quiet turns 3 of 8", over: false };

test("Declare war is offered at peace and in a raid war, not in a war", () => {
  assert.equal(R.offersWar({ can_declare_war: true, war: false }), true);
  assert.equal(R.offersWar({ can_declare_war: true, war: true, raid_war: raidWar }), true);
  assert.equal(R.offersWar({ can_declare_war: true, war: true, raid_war: null }), false);
  assert.equal(R.offersWar({ can_declare_war: false, war: false }), false);
  assert.equal(R.offersRaid({ raid_declare: { enabled: false, why: "A truce with Sabathiel holds until turn 14." } }), true);
  assert.equal(R.offersRaid({ raid_declare: null }), false);
});

test("the relation: a raid war with its state line, a war, peace and a truce", () => {
  assert.deepEqual(R.relation({ war: true, raid_war: raidWar }), { kind: "raid", state: raidWar.state, truce: null });
  assert.deepEqual(R.relation({ war: true, raid_war: null }), { kind: "war", state: null, truce: null });
  assert.deepEqual(R.relation({ war: false, raid_war: null, truce_until: 14 }), { kind: "peace", state: null, truce: "truce until turn 14" });
});

test("the raid's question: the head line, who is drawn in, the pacts, the memory", () => {
  const raid = {
    lines: ["Raid war on the Bannor."],
    drawn: "Drawn in, as raid wars: the Svartalfar.",
    pacts: "Their defensive pact partners may join them, as raid wars.",
    memory: "They remember it: attitude toward you -1 (fades).",
  };
  assert.deepEqual(R.raidQuestion(raid), [...raid.lines, raid.drawn, raid.pacts, raid.memory]);
  assert.deepEqual(R.raidQuestion({ ...raid, drawn: null, memory: null }), [...raid.lines, raid.pacts]);
  assert.equal(R.warEscalates({ raid_war: raidWar, war_escalates: "The raid war on the Bannor becomes a war." }), "The raid war on the Bannor becomes a war.");
  assert.equal(R.warEscalates({ raid_war: null, war_escalates: null }), null);
});

test("the End turn button's tooltip says the cap's question while it is crossed", () => {
  const line = "Ending the turn declares war on the Bannor: 3 squads on their land (a raid allows 2).";
  assert.equal(R.endTurnTitle({ raid_cap: [line] }, "End the turn"), `${line}\nEnd the turn`);
  assert.equal(R.endTurnTitle({ raid_cap: [] }, "End the turn"), "End the turn");
  assert.equal(R.endTurnTitle(null, "End the turn"), "End the turn");
});

test("a yes resends the end of the turn or the order with the war", () => {
  assert.deepEqual(R.answerYes({ c: "end_turn", force: true }, { kind: "raid_cap" }), { c: "end_turn", force: true, declare_war: true });
  assert.deepEqual(R.answerYes({ c: "end_turn" }, { kind: "raid_cap" }), { c: "end_turn", declare_war: true });
  assert.deepEqual(R.answerYes({ c: "move", units: [3], x: 4, y: 5, append: false }, { kind: "raid_city" }), { c: "move", units: [3], x: 4, y: 5, append: false, declare_war: true });
  assert.deepEqual(R.answerYes({ c: "engage", army: 2, to: [4, 5] }, { kind: "raid_city" }), { c: "engage", army: 2, to: [4, 5], declare_war: true });
  // A go-to mission is resent as it is (the server takes it as the move it is).
  assert.deepEqual(R.answerYes({ c: "mission", units: [3], mission: 0, data1: 4, data2: 5 }, { kind: "raid_city" }), { c: "mission", units: [3], mission: 0, data1: 4, data2: 5, declare_war: true });
  // A Pillage and a Bombard keep their mission and data (no move to (-1, -1)).
  const pillage = { c: "mission", units: [3], mission: 17, data1: -1, data2: -1, flags: 0, append: false, declare_war: null };
  assert.deepEqual(R.answerYes(pillage, { kind: "raid_pillage" }), { ...pillage, declare_war: true });
  const bombard = { c: "mission", units: [3], mission: 14, data1: -1, data2: -1, flags: 0, append: false };
  assert.deepEqual(R.answerYes(bombard, { kind: "raid_city" }), { ...bombard, declare_war: true });
});
