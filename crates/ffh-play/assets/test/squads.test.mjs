// node --test: squads in words (app/squads.js; docs/ENGAGEMENTS.md, "Squads"): the numerals, a
// unit's best row and the board's words for a unit outside it, where a picked unit may go, the strip's groups; and the ground's new
// rules in the battle screens' words (app/battle_log.js).
import test from "node:test";
import assert from "node:assert/strict";
import { roman, squadName, bestRow, offRowText, stripGroups, commandGroups, commandSelection, groupSelection, selectedCommand, boardUnits, escortCandidates, moveTargets } from "../app/squads.js";
import * as L from "../app/battle_log.js";

const archer = { id: 7, engage_actions: [{ kind: "Shoot", n: 1 }, { kind: "Shoot", n: 2 }, { kind: "Shoot", n: 2 }] };
const warrior = { id: 8, engage_actions: [{ kind: "Strike", n: 2 }, { kind: "Strike", n: 1 }, { kind: "Strike", n: 1 }] };

test("a crowded Military State tile shows whole forces and a separate civilian group", () => {
  let next = 1;
  const make = (n, extra) => Array.from({ length: n }, () => ({ id: next++, ...extra }));
  const soldiers = make(8, { army: 0, type: 2, can_escort: true });
  for (const u of soldiers.slice(0, 4)) u.squad = { id: 51, dealt: true };
  const hero = { id: 0, type: 10, hero: true, squad: { id: 45, hero: 0 } };
  const tile = [...soldiers, ...make(4, { army: 2, can_escort: true }), ...make(1, { army: 3, can_escort: true }),
    ...make(1, { army: 4, can_escort: true }), ...make(9, { garrison: 0, can_escort: true }),
    ...make(4, { guard: true, garrison: 0 }), ...make(5, { type: 99 }), hero];
  const counts = (units) => commandGroups(units).map((g) => [g.key, g.units.length]);
  assert.deepEqual(counts(tile), [["army:0", 8], ["army:2", 4], ["army:3", 1], ["army:4", 1],
    ["garrison:0", 9], ["guards:0", 4], ["type:99", 5], ["hero:0", 1]]);
  assert.equal(escortCandidates(tile).length, 23);
  // The first and last came from different parts of the engine's deal.
  const board = [{ id: 45, hero: 0, cells: [1, null, 8, null, 0, null, null, null, null] }];
  const current = boardUnits(tile, board);
  const groups = commandGroups(current);
  assert.equal(new Set(groups.flatMap((g) => g.units.map((u) => u.id))).size, 33);
  assert.equal(groups.flatMap((g) => g.units).length, 33);
  assert.equal(groups.find((g) => g.key === "army:0").units.length, 6);
  const party = selectedCommand(groups, [8, 0, 1]);
  assert.equal(party.lead.id, 0);
  assert.deepEqual(party.units.map((u) => u.id), [0, 1, 8]);
  assert.equal(escortCandidates(current).length, 21);
  assert.deepEqual(groupSelection([0], current, true), [0, 1, 8]);
  assert.deepEqual(groupSelection([8], current, true), [8, 1, 0]);
  assert.deepEqual(groupSelection([1, 2, 3, 8], current, true), [2, 3]);
  assert.deepEqual(groupSelection([1, 2, 3, 8], current, false), [1, 2, 3, 8]);
  assert.deepEqual(groupSelection([0, 1, 2, 3, 8], current, true), [0, 1, 2, 3, 8]);
  assert.equal(selectedCommand(groups, [0]), undefined);
  assert.deepEqual(commandSelection([5], party.units, false), [0, 1, 8]);
  assert.deepEqual(commandSelection([5, 1], party.units, true), [5, 1, 0, 8]);
  assert.deepEqual(commandSelection([0, 1, 8, 9], party.units, true), [9]);
  // The map view can still show the old squad when release answers. Follow
  // the new board, so the soldier is immediately available for reassignment.
  const released = boardUnits(current, [{ id: 45, hero: 0, cells: [null, null, 8, null, 0] }]);
  assert.equal(escortCandidates(released).length, 22);
  assert.deepEqual(counts(released)[0], ["army:0", 7]);
});

test("squad numerals", () => {
  assert.deepEqual([1, 2, 3, 4, 9].map(roman), ["I", "II", "III", "IV", "IX"]);
  assert.equal(squadName({ num: 2 }), "Squad II");
});

test("a unit's best row and the words for a unit outside it", () => {
  assert.equal(bestRow(archer), 1, "ties: the first");
  assert.equal(bestRow(warrior), 0);
  assert.equal(bestRow({}), null);
  assert.equal(offRowText(archer, 2), null, "as many actions as its best row");
  assert.equal(offRowText(archer, 0), "Front: 1 shot. Best: Middle, 2 shots.");
  assert.equal(offRowText(warrior, 2), "Rear: 1 strike. Best: Front, 2 strikes.");
  assert.equal(offRowText({ engage_actions: [{ kind: "None", n: 0 }, { kind: "Bombard", n: 1 }, { kind: "Bombard", n: 2 }] }, 0), "Front: no action. Best: Rear, 2 bombards.");
});

/** Squad `id` of `cells` (`{cell: unit}`), its places the filled cells. */
const squad = (id, cells, more = {}) => {
  const c = Array.from({ length: 9 }, (_, i) => cells[i] ?? null);
  return { id, kind: "army", army: 1, city: null, hero: null, dealt: false, places: c.filter((x) => x !== null).length, max_places: 5, cells: c, ...more };
};
const soldiers = (...list) => {
  const m = new Map(list.map((u) => [u.id, { army: 1, garrison: null, army_unit: true, ...u }]));
  return (id) => m.get(id) ?? null;
};
/** A squad's cells as the board lights them: "." shut, "o" open, "s" a trade. */
const lit = (t, id) => (t.cells.get(id) ?? []).map((x) => (!x ? "." : x.swap === null ? "o" : "s")).join("").replace(/(...)(?=.)/g, "$1 ");

test("a picked unit's cells: its own squad, another, a full one", () => {
  const unitOf = soldiers({ id: 1 }, { id: 2 }, { id: 3 }, { id: 4 }, { id: 5 }, { id: 6 }, { id: 7 });
  const squads = [squad(10, { 0: 1, 1: 2 }), squad(11, { 1: 3, 2: 4, 3: 5, 4: 6, 5: 7 })];
  const t = moveTargets(squads, 1, unitOf);
  assert.equal(lit(t, 10), ".so ooo ooo", "not its own cell; the other unit trades places");
  assert.equal(lit(t, 11), ".ss sss ...", "full: only trades");
  assert.deepEqual(t.fresh, { cell: null });
  assert.equal(t.release, false);
  assert.equal(moveTargets([squad(10, { 0: 1 })], 1, unitOf).fresh, null, "a squad of its own already");
});

test("a large unit fills two cells: the pointer on either, never past the grid or over one small unit", () => {
  const unitOf = soldiers({ id: 1 }, { id: 2 }, { id: 3 });
  const squads = [squad(10, { 0: 1, 1: 1, 4: 2 }), squad(11, { 0: 3, 1: 3 })];
  const t = moveTargets(squads, 1, unitOf);
  assert.equal(lit(t, 10), "..o ... ooo");
  assert.deepEqual(t.cells.get(10)[2], { cell: 1, size: 2, swap: null }, "the last lane: the cell before it is sent");
  assert.deepEqual(t.cells.get(11)[1], { cell: 0, size: 2, swap: 3 });
  assert.equal(lit(moveTargets(squads, 2, unitOf), 10), "..o o.o ooo", "a small unit does not trade with a large one");
});

test("a caster's bound summons take places", () => {
  const unitOf = soldiers({ id: 1, summon: { spell: 0, type: 0, n: 2 } }, { id: 2 }, { id: 3 }, { id: 4 }, { id: 5 });
  const squads = [squad(10, { 0: 1 }, { places: 3 }), squad(11, { 0: 2, 1: 3, 2: 4 })];
  assert.equal(lit(moveTargets(squads, 1, unitOf), 11), "sss ... ...", "3 of 5 taken: no room for 3 more, room for a trade");
  assert.equal(lit(moveTargets(squads, 2, unitOf), 10), "soo ooo ooo");
  squads[1] = squad(11, { 0: 2, 1: 3, 2: 4, 3: 5 });
  assert.equal(lit(moveTargets(squads, 2, unitOf), 10), ".oo ooo ooo", "the caster's 3 places do not fit in place of 1");
});

test("an army's soldier joins only a hero, and trades places with nobody there", () => {
  const unitOf = soldiers({ id: 1 }, { id: 2, army: 2 }, { id: 3, army: null, army_unit: false, hero: true }, { id: 4 });
  const army = (u) => u.army === 1;
  const hero = squad(12, { 4: 3 }, { kind: "loose", army: null, hero: 3 });
  const squads = [squad(10, { 0: 1 }, { dealt: true }), squad(11, { 0: 2 }, { army: 2 }), hero];
  for (const id of [1, 4]) {
    const t = moveTargets(squads, id, unitOf, army);
    assert.deepEqual([...t.cells.keys()], [12], "in the army's line or waiting outside it");
    assert.equal(lit(t, 12), "ooo o.o ooo");
    assert.equal(t.fresh, null);
    assert.equal(t.release, false);
  }
  // Serving with the hero: any cell and any trade in that grid, or back to the army; no squad of
  // its own.
  const served = [{ ...hero, cells: [1, null, null, null, 3, null, null, null, null], places: 2 }, squads[1]];
  const t = moveTargets(served, 1, unitOf, army);
  assert.equal(lit(t, 12), ".oo oso ooo");
  assert.equal(t.cells.has(11), false);
  assert.equal(t.fresh, null);
  assert.equal(t.release, true);
  // A group's unit may join the hero too; the hero, of no group, any ordinary squad.
  assert.equal(lit(moveTargets(squads, 2, unitOf, army), 12), "ooo o.o ooo");
  assert.equal(lit(moveTargets(squads, 3, unitOf, army), 11), ".oo ooo ooo");
});

test("a companion starts a squad of its own by naming a cell, or is released", () => {
  const unitOf = soldiers({ ...archer, id: 1, army: 2 }, { id: 2, army: 2, engage_large: true }, { id: 3, army: null, army_unit: false, hero: true }, { id: 4, army: null, army_unit: false, hero: true });
  const army = () => false;
  const led = (cells) => [squad(12, cells, { kind: "loose", army: null, hero: 3 })];
  const t = (cells, id) => moveTargets(led(cells), id, unitOf, army);
  assert.deepEqual(t({ 4: 3, 0: 1 }, 1).fresh, { cell: 4 }, "the middle of its best row");
  assert.equal(t({ 4: 3, 0: 1 }, 1).release, true);
  assert.deepEqual(t({ 4: 3, 0: 2, 1: 2 }, 2).fresh, { cell: 0 }, "a large one from the first lane");
  assert.deepEqual(t({ 4: 3, 0: 1 }, 3).fresh, { cell: null }, "the hero");
  assert.equal(t({ 4: 3, 0: 1 }, 3).release, false, "no other hero leads it");
  assert.equal(t({ 4: 3, 0: 4 }, 4).release, true);
  assert.equal(t({ 4: 3 }, 3).fresh, null);
  // The rules' preferred row comes before the one with the most actions.
  const prefers = soldiers({ ...archer, id: 1, army: 2, engage_row_order: [2, 1, 0] }, { id: 3, army: null, army_unit: false, hero: true });
  assert.deepEqual(moveTargets(led({ 4: 3, 0: 1 }), 1, prefers, army).fresh, { cell: 7 });
});

test("guards hold their own squad", () => {
  const unitOf = soldiers({ id: 1, guard: true }, { id: 2 });
  const squads = [squad(10, { 0: 1 }, { kind: "guard", city: 4, army: null }), squad(11, { 0: 2 })];
  assert.equal(moveTargets(squads, 1, unitOf).cells.size, 0);
  assert.deepEqual([...moveTargets(squads, 2, unitOf).cells.keys()], [11]);
});

test("the strip's groups follow the squads, the units in none last", () => {
  const units = [{ id: 1 }, { id: 2 }, { id: 3 }, { id: 4 }];
  const squads = [
    { id: 10, num: 1, cells: [null, 2, null, null, 1, null, null, null, null] },
    { id: 11, num: 2, cells: [null, 3, null, null, null, null, null, null, null] },
    { id: 12, num: 3, cells: [null, 99, null, null, null, null, null, null, null] },
  ];
  const g = stripGroups(units, squads);
  assert.deepEqual(g.map((x) => [x.squad?.id ?? null, x.units.map((u) => u.id)]), [[10, [1, 2]], [11, [3]], [null, [4]]]);
});

test("the ground's squad-era rules in words", () => {
  const points = ["HillsAttacker", "HillsDefenderRanged", "ForestStab", "LargeDealt", "ChargeFirstRound", "Uphill"];
  const rule = (kind, n, side, kinds, first_round, units = "all") => ({ kind, attack: points.includes(kind) ? n : null, pct: points.includes(kind) ? null : n, side, kinds, first_round, units });
  const forest = { city: false, forest: true, hills: false, open: false, marsh: false, crossing: false, flanking: false, rules: [rule("ForestRanged", 50, null, ["Shoot", "Bombard"], false), rule("ForestStab", 10, null, ["Stab"], false), rule("LargeDealt", -5, null, null, false, "large")] };
  assert.deepEqual(L.groundRules(forest, null), ["Forest: arrows and stones deal half damage on both sides; stabs have +10 ATK; large units have −5 ATK; no flanking."]);
  const open = { city: false, forest: false, hills: false, open: true, marsh: false, crossing: true, flanking: true, rules: [rule("LargeDealt", 4, null, null, false, "large"), rule("Wading", 50, 0, null, true, "not_river"), rule("ChargeFirstRound", 10, null, ["Charge"], true)] };
  assert.deepEqual(L.groundRules(open, null), [
    "Open ground: large units have +4 ATK; cavalry flanks, and its first-round charges have +10 ATK.",
    "Wading: the attackers' units without river crossing deal 50% in round 1.",
  ]);
  const hills = { city: false, forest: false, hills: true, open: false, marsh: false, crossing: false, flanking: true, rules: [rule("HillsAttacker", -5, 0, null, false), rule("HillsDefenderRanged", 5, 1, ["Shoot", "Bombard"], false), rule("Trench", 60, 0, null, true), rule("Uphill", 10, 1, ["Charge"], true)] };
  assert.deepEqual(L.groundRules(hills, null), [
    "Hills: the attackers have −5 ATK; the defenders' arrows and stones have +5 ATK; cavalry flanks; no charge bonus for the attacker; the defenders' first-round charges have +10 ATK.",
    "Trench: the attackers deal 60% in round 1.",
  ]);
  // In a one-round battle the first round is the whole battle.
  assert.deepEqual(L.groundRules(hills, null, { rounds: 1 }), [
    "Hills: the attackers have −5 ATK; the defenders' arrows and stones have +5 ATK; cavalry flanks; no charge bonus for the attacker; the defenders' charges have +10 ATK.",
    "Trench: the attackers deal 60%.",
  ]);
  const marsh = { city: false, forest: false, hills: false, open: false, marsh: true, crossing: false, flanking: false, rules: [rule("LargeDealt", -5, null, null, false, "large")] };
  assert.deepEqual(L.groundRules(marsh, null), ["Marsh: large units have −5 ATK; no flanking."]);
  // Whose hits a rule changes: a large unit's, a unit's that does not cross rivers.
  assert.deepEqual(L.groundHit(open, 0, "Strike"), { attack: 0, pct: 100 });
  assert.deepEqual(L.groundHit(open, 0, "Strike", { large: true }), { attack: 4, pct: 100 });
  assert.deepEqual(L.groundHit(open, 0, "Strike", { firstRound: true }), { attack: 0, pct: 50 });
  assert.deepEqual(L.groundHit(open, 0, "Strike", { firstRound: true, river: true }), { attack: 0, pct: 100 });
  assert.deepEqual(L.groundHit(open, 1, "Strike", { firstRound: true }), { attack: 0, pct: 100 }, "the defender does not wade");
  // On hills only the defender's charges get the first-round bonus.
  assert.deepEqual(L.groundHit(hills, 0, "Charge", { firstRound: true }), { attack: -5, pct: 60 }, "the hills' points and the Trench's 60%");
  assert.deepEqual(L.groundHit(hills, 1, "Charge", { firstRound: true }), { attack: 10, pct: 100 });
  assert.equal(L.chargeRule(hills, 0), null);
  assert.equal(L.chargeRule(hills, 1)?.attack, 10);
});
