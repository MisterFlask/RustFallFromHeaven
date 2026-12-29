// node --test: the stacks on the map, from app/stacks.js (each tile's head unit and its state, the
// state marks, the units' moves since the last view).
import test from "node:test";
import assert from "node:assert/strict";
import * as St from "../app/stacks.js";

test("the head of a stack and its state", () => {
  const info = { 1: { hero: false, combat: "MELEE", rating: 30 }, 2: { hero: true, combat: "MELEE", rating: 60 }, 3: { hero: false, combat: "NONE", rating: 0 } };
  const acts = ["ACTIVITY_AWAKE", "ACTIVITY_HOLD", "ACTIVITY_SLEEP", "ACTIVITY_HEAL", "ACTIVITY_SENTRY"];
  const ctx = (extra = {}) => ({ me: 0, selected: [], activity: (i) => acts[i], unitInfo: (t) => info[t], automated: () => false, facing: (id) => (id === 11 ? "left" : "right"), ...extra });
  // Own units: the first that can move; moves, mark, hero, count.
  const own = [
    { id: 10, owner: 0, type: 1, hp: 100, max_hp: 100, moves: 0, activity: 2, group: 1 },
    { id: 11, owner: 0, type: 2, hp: 50, max_hp: 100, moves: 60, activity: 0, group: 2 },
  ];
  let st = St.stackState(own, ctx());
  assert.equal(st.head.id, 11);
  assert.deepEqual(st.state, { own: true, selected: false, hp: 50, count: 2, hero: true, facing: "left", moves: true, mark: null });
  // The selected unit leads; a fortified fighter shows the shield, a sleeping worker the crescent.
  st = St.stackState(own, ctx({ selected: [10] }));
  assert.equal(st.head.id, 10);
  assert.equal(st.state.selected, true);
  assert.equal(st.state.moves, false);
  assert.equal(st.state.mark, "fortify");
  st = St.stackState([{ id: 12, owner: 0, type: 3, hp: 100, max_hp: 100, moves: 60, activity: 2, group: 3 }], ctx());
  assert.equal(st.state.mark, "sleep");
  // A promotion waiting takes precedence; automated groups show the gear.
  st = St.stackState([{ ...own[0], promo_ready: true }], ctx());
  assert.equal(st.state.mark, "promote");
  st = St.stackState([own[1]], ctx({ automated: () => true }));
  assert.equal(st.state.mark, "auto");
  // Foreign stacks: the strongest stands in front; no moves, no mark.
  const foreign = [
    { id: 20, owner: 1, type: 1, hp: 100, max_hp: 100 },
    { id: 21, owner: 1, type: 2, hp: 80, max_hp: 100 },
  ];
  st = St.stackState(foreign, ctx());
  assert.equal(st.head.id, 21);
  assert.equal(st.state.own, false);
  assert.equal(st.state.moves, undefined);
  assert.equal(st.state.mark, undefined);
  assert.equal(St.stackState([], ctx()), null);
});

test("the unit every map draws for a stack: stackHead rates units by their type's rating", () => {
  const data = { tables: { UnitType: [{ type: "UNIT_WORKER", rating: 0 }, { type: "UNIT_AXEMAN", rating: 50 }] } };
  assert.equal(St.unitRating(data, { type: 1 }), 50);
  assert.equal(St.unitRating(data, { type: 9 }), 0, "an unknown type");
  assert.equal(St.unitRating(null, { type: 1 }), 0, "no data yet");
  const units = [
    { id: 1, owner: 2, type: 0, moves: 60 },
    { id: 4, owner: 2, type: 1, moves: 60 },
    { id: 2, owner: 0, type: 0, moves: 0 },
    { id: 3, owner: 0, type: 0, moves: 60 },
  ];
  // Own units: the selection's first, else the first that can move.
  assert.equal(St.stackHead(units, 0, [], data).id, 3);
  assert.equal(St.stackHead(units, 0, [2], data).id, 2);
  // A foreign stack: its strongest unit, not the worker listed first.
  assert.equal(St.stackHead(units, 5, [], data).id, 4);
  assert.equal(St.stackHead([], 0, [], data), null);
});

test("a stack with squads: its head is the strongest squad's front unit, its figures that squad and the units in no squad", () => {
  const info = { 1: { combat: "MELEE", rating: 30 }, 2: { combat: "MELEE", rating: 60 }, 3: { combat: "NONE", rating: 0 } };
  const ctx = (extra = {}) => ({ me: 0, selected: [], activity: () => "ACTIVITY_AWAKE", unitInfo: (t) => info[t], automated: () => false, ...extra });
  // Rank 1 (the weaker squad): 30, 31; rank 0: 40 (middle row), 41 (front, lane 1), 42 (front, lane
  // 0, spent); a worker without a stand, the only unit that can move besides 30.
  const units = [
    { id: 30, owner: 0, type: 1, moves: 60, stand: { rank: 1, cell: 0 } },
    { id: 31, owner: 0, type: 1, moves: 0, stand: { rank: 1, cell: 1 } },
    { id: 40, owner: 0, type: 2, moves: 0, stand: { rank: 0, cell: 4 } },
    { id: 41, owner: 0, type: 2, moves: 0, stand: { rank: 0, cell: 1 } },
    { id: 42, owner: 0, type: 1, moves: 0, stand: { rank: 0, cell: 0, large: true } },
    { id: 50, owner: 0, type: 3, moves: 60 },
  ];
  // Unselected: the strongest squad's front unit (lowest rank, then cell), not the unit that can move.
  let st = St.stackState(units, ctx());
  assert.equal(st.head.id, 42);
  assert.deepEqual(St.stackFigures(units, st.head).map((u) => u.id), [42, 41, 40, 50], "rank 0 by cell, then the worker beside it");
  assert.equal(st.state.moves, true, "some own unit here can move");
  assert.equal(st.state.selected, false);
  // A unit of the weaker squad selected: it leads, and its squad is drawn, the worker beside it.
  st = St.stackState(units, ctx({ selected: [31] }));
  assert.equal(st.head.id, 31);
  assert.deepEqual(St.stackFigures(units, st.head).map((u) => u.id), [30, 31, 50]);
  assert.equal(st.state.moves, false, "the selected head's moves");
  // A selected unit without a stand (the worker among the soldiers): the strongest squad still
  // stands, the worker beside it (a settler and its escort show whichever is selected).
  st = St.stackState(units, ctx({ selected: [50] }));
  assert.equal(st.head.id, 50);
  assert.deepEqual(St.stackFigures(units, st.head).map((u) => u.id), [42, 41, 40, 50]);
  assert.equal(st.state.moves, true);
  // Nothing on the tile can move.
  const spent = units.map((u) => ({ ...u, moves: 0 }));
  assert.equal(St.stackState(spent, ctx()).state.moves, false);
  // The squad rule holds for a foreign tile too (before the strongest-unit rule).
  const foreign = [{ id: 60, owner: 1, type: 2, stand: { rank: 1, cell: 0 } }, { id: 61, owner: 1, type: 1, stand: { rank: 0, cell: 2 } }];
  assert.equal(St.stackState(foreign, ctx()).head.id, 61);
  // A tile without any stand: the own unit that can move leads, the others beside it.
  const plain = [{ id: 70, owner: 0, type: 1, moves: 0 }, { id: 71, owner: 0, type: 1, moves: 60 }];
  st = St.stackState(plain, ctx());
  assert.equal(st.head.id, 71);
  assert.deepEqual(St.stackFigures(plain, st.head).map((u) => u.id), [71, 70]);
  assert.equal(st.state.moves, true);
  assert.deepEqual(St.stackFigures([], null), []);
});

test("passengers keep the selected unit first across three boats without mixing owners or ships", () => {
  const crew = Array.from({ length: 11 }, (_, id) => ({ id, boats: true, owner: 1 }));
  const units = [{ id: 11, owner: 1 }, { id: 12, owner: 2, boats: true }, ...crew];
  assert.deepEqual(St.stackFigures(units, crew[10]).map((u) => u.id), [10, 0, 1, 2, 3, 4, 5, 6, 7]);
});

test("the units in no squad beside a stack's squad: at most LOOSE_FIGURES, only those that stand beside", () => {
  const squad = [
    { id: 1, owner: 0, stand: { rank: 0, cell: 1 } },
    { id: 2, owner: 0, stand: { rank: 0, cell: 0 } },
  ];
  const loose = [10, 11, 12, 13, 14].map((id) => ({ id, owner: 0 }));
  const ids = (us) => us.map((u) => u.id);
  // More than LOOSE_FIGURES workers: the first ones in the view's order, the squad by cell first.
  assert.equal(St.LOOSE_FIGURES, 3);
  assert.deepEqual(ids(St.stackFigures([...squad, ...loose], squad[1])), [2, 1, 10, 11, 12]);
  // The selected one among them always stands, first of them.
  assert.deepEqual(ids(St.stackFigures([...squad, ...loose], loose[4])), [2, 1, 14, 10, 11]);
  // A ship, or a unit it carries, does not stand beside the land units: drawn alone when it leads,
  // left out when it does not.
  const ship = { id: 20, owner: 0, sea: true };
  const cargo = { id: 21, owner: 0, transport: 20 };
  const beside = (u) => !u.sea && (u.transport === null || u.transport === undefined);
  assert.deepEqual(ids(St.stackFigures([...squad, ship, cargo, loose[0]], ship, beside)), [20]);
  assert.deepEqual(ids(St.stackFigures([...squad, ship, cargo, loose[0]], squad[1], beside)), [2, 1, 10]);
  assert.deepEqual(ids(St.stackFigures([...squad, cargo], cargo)), [21], "a carried unit (the default rule)");
  // A worker selected on a tile whose only squad does not stand beside it: the worker alone.
  const sunk = squad.map((u) => ({ ...u, sea: true }));
  assert.deepEqual(ids(St.stackFigures([...sunk, loose[0]], loose[0], beside)), [10]);
});

test("marks from Civ4's activities", () => {
  assert.equal(St.markOf("ACTIVITY_SLEEP", { canFight: true }), "fortify");
  assert.equal(St.markOf("ACTIVITY_SLEEP"), "sleep");
  assert.equal(St.markOf("ACTIVITY_SENTRY"), "sentry");
  assert.equal(St.markOf("ACTIVITY_HEAL"), "heal");
  assert.equal(St.markOf("ACTIVITY_AWAKE"), null);
  assert.equal(St.markOf("ACTIVITY_HEAL", { promote: true }), "promote");
});

test("unitMoves: net displacement of the units that changed tile, wrap-aware", () => {
  let { positions, moved } = St.unitMoves(new Map(), [{ id: 1, x: 5, y: 7 }, { id: 2, x: 0, y: 0 }], 20, true);
  assert.equal(moved.length, 0, "no previous positions: nothing moved");
  assert.deepEqual(positions.get(1), { x: 5, y: 7 });
  // A straight step east and a step north; a unit standing still is not moved.
  ({ positions, moved } = St.unitMoves(positions, [{ id: 1, x: 6, y: 8 }, { id: 2, x: 0, y: 0 }], 20, true));
  assert.deepEqual(moved, [{ id: 1, dx: 1, dy: 1 }]);
  // A step west across the seam (19 -> 0) is +1, not +19 - 0.
  ({ positions, moved } = St.unitMoves(positions, [{ id: 1, x: 6, y: 8 }, { id: 2, x: 19, y: 0 }], 20, true));
  assert.deepEqual(moved, [{ id: 2, dx: -1, dy: 0 }]);
  // A brand-new unit (id 3) is never "moved"; a vanished unit drops out of positions.
  ({ positions, moved } = St.unitMoves(positions, [{ id: 3, x: 1, y: 1 }], 20, true));
  assert.equal(moved.length, 0);
  assert.equal(positions.has(1), false);
  assert.deepEqual(positions.get(3), { x: 1, y: 1 });
});

test("a stack's force, its owner's relation and its threat", () => {
  assert.equal(St.stackForce([{ force: 400 }, {}, { force: 160 }]), 560);
  assert.equal(St.stackForce([]), 0);
  // Relations: own; enemy (a barbarian, or at war); ally (team, vassal, master, defensive pact); else peace.
  const players = new Map([
    [0, { id: 0, team: 0 }],
    [1, { id: 1, team: 1, war: true }],
    [2, { id: 2, team: 2, barbarian: true }],
    [3, { id: 3, team: 0 }],
    [4, { id: 4, team: 4, vassal_of_us: true }],
    [5, { id: 5, team: 5, our_master: true }],
    [6, { id: 6, team: 6, defensive_pact: true }],
    [7, { id: 7, team: 7 }],
  ]);
  const rel = (o) => St.relationOf(o, players, 0);
  assert.deepEqual([0, 1, 2, 3, 4, 5, 6, 7, 99].map(rel), ["own", "enemy", "enemy", "ally", "ally", "ally", "ally", "peace", "peace"]);
  assert.equal(St.relationOf(3, players, 0, 3), "peace", "the team given wins over the player's entry");
  // Threat: against the largest force of mine within 3 plots (step distance, x wraps).
  const mine = [{ x: 10, y: 10, force: 300 }, { x: 12, y: 10, force: 100 }];
  const at = (x, y, force, geo) => St.threatOf({ x, y, force }, mine, geo);
  assert.deepEqual(at(13, 13, 600), { level: 3, against: 300 });
  assert.deepEqual(at(13, 13, 599), { level: 2, against: 300 });
  assert.deepEqual(at(13, 13, 300), { level: 2, against: 300 });
  assert.deepEqual(at(13, 13, 150), { level: 1, against: 300 });
  assert.deepEqual(at(13, 13, 149), { level: 0, against: 300 });
  assert.deepEqual(at(15, 10, 200), { level: 3, against: 100 }, "only what is within range counts");
  assert.deepEqual(at(16, 10, 900), { level: 0, against: null }, "nothing of mine in range");
  assert.deepEqual(at(13, 13, 0), { level: 0, against: 300 }, "no force, no threat");
  // An empty city of mine counts, with force 0: any force is a threat of 3.
  assert.deepEqual(St.threatOf({ x: 1, y: 1, force: 10 }, [{ x: 2, y: 2, force: 0 }]), { level: 3, against: 0 });
  // Across the map's wrap: x 1 and x 38 are 3 apart on a 40-wide map.
  assert.equal(St.threatOf({ x: 1, y: 5, force: 50 }, [{ x: 38, y: 5, force: 100 }], { w: 40, wrap: true }).against, 100);
  assert.equal(St.threatOf({ x: 1, y: 5, force: 50 }, [{ x: 38, y: 5, force: 100 }], { w: 40, wrap: false }).against, null);
  assert.equal(St.THREAT_RANGE, 3);
  // The tier mark: the highest of the fighting units; a caravan or a worker has none.
  const tiers = { tables: { UnitType: { 1: { unit_combat: 2, tier: 1 }, 2: { unit_combat: 2, tier: 3 }, 3: { unit_combat: null, tier: 4 }, 4: { unit_combat: 0, tier: 5 }, 5: { unit_combat: null, attack: 150, tier: 4 } } } };
  assert.equal(St.stackTier(tiers, [{ type: 1 }, { type: 2 }, { type: 3 }]), 3);
  assert.equal(St.stackTier(tiers, [{ type: 4 }]), 4);
  assert.equal(St.stackTier(tiers, [{ type: 3 }]), 0);
  assert.equal(St.stackTier(tiers, [{ type: 5 }]), 4, "a golem has no combat class, and fights");
  // The player reads the comparison, never the force.
  assert.equal(St.threatRatio(1440, 300), "4.8× your strongest stack within 3 tiles");
  assert.equal(St.threatRatio(10, 3000), "under 0.1× your strongest stack within 3 tiles");
  assert.equal(St.threatRatio(10, 0), "no fighting units of yours within 3 tiles");
  // Mine: my units' force summed by plot, my cities at 0.
  const m = St.mineOf([{ owner: 0, x: 1, y: 1, force: 40 }, { owner: 0, x: 1, y: 1, force: 60 }, { owner: 1, x: 1, y: 1, force: 999 }, { owner: 0, x: 2, y: 1 }], [{ owner: 0, x: 5, y: 5 }, { owner: 1, x: 6, y: 6 }], 0);
  assert.deepEqual(m, [{ x: 1, y: 1, force: 100 }, { x: 2, y: 1, force: 0 }, { x: 5, y: 5, force: 0 }]);
  // Once a view: the same object while the view is the same, a new one for a new view.
  const state = { view: { me: { player: 0, team: 0 } }, units: new Map([[1, { owner: 0, x: 3, y: 3, force: 100 }]]), cities: new Map(), players, map: { w: 40, wrap_x: true } };
  const f = St.viewForces(state);
  assert.equal(St.viewForces(state), f);
  assert.equal(f.relation(1), "enemy");
  assert.deepEqual(f.threat(5, 5, 250), { level: 3, against: 100 });
  state.view = { ...state.view };
  assert.notEqual(St.viewForces(state), f);
});
