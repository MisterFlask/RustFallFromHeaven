// node --test: the client state's lookups and the pure helpers (app/state.js): names from the
// data tables, the view's indices, the deferred popups' order, vote labels, the end-turn gate,
// Civ4's group cycle, the waiting groups on a plot, options, trade items, save names.
import test from "node:test";
import assert from "node:assert/strict";
import * as St from "../app/state.js";
import { playerColor } from "../app/tiles.js";
import { CHARGES, CIV_FLAGS, drawFlag } from "../app/flags.js";

test("the city list distinguishes turns to grow from food left when growth has stopped", () => {
  const city = { food_difference: 2, food_turns: 1 };
  assert.equal(St.cityGrowthText(city), "1 turn");
  assert.equal(St.cityGrowthText({ ...city, food_turns: 4 }), "4 turns");
  assert.equal(St.cityGrowthText({ food_difference: 0, food_turns: 25 }), "Not growing");
  assert.equal(St.cityGrowthText({ food_difference: -2, food_turns: 25 }), "Starving");
  assert.equal(St.cityGrowthText({ ...city, outpost: { lane: "open" } }), "—");
});

test("a conversion's help shows its owner's price", () => {
  const help = "[ICON_BULLET]Costs 40 gold[NEWLINE][ICON_BULLET]Another line";
  assert.equal(St.pricedHelp(help, 20), "[ICON_BULLET]Costs 20 gold[NEWLINE][ICON_BULLET]Another line");
  assert.equal(St.pricedHelp(help, undefined), help);
});

test("a crusade's Host is no civilization, and is in Foreign affairs only while its crusade lasts", () => {
  const civ = { barbarian: false, host: false, alive: true };
  const fallen = { ...civ, alive: false };
  const host = { ...civ, host: true };
  const ended = { ...host, alive: false };
  const barbarians = { ...civ, barbarian: true };
  assert.deepEqual([civ, fallen, host, ended, barbarians].map(St.isCivilization), [true, true, false, false, false]);
  assert.deepEqual([civ, fallen, host, ended, barbarians].map(St.inForeignAffairs), [true, true, true, false, false]);
});

const data = {
  kinds: ["UnitType", "TechType", "OrderType", "BuildingType"],
  tables: {
    UnitType: [{ type: "UNIT_WARRIOR", name: "Warrior" }, { type: "UNIT_SETTLER", name: "" }],
    TechType: [{ type: "TECH_X", name: "Ex" }],
    BuildingType: [{ type: "BUILDING_PALACE", name: "Palace" }],
  },
};

const view = {
  view_version: 3,
  turn: 7,
  me: { player: 0, team: 0, name: "Cardith" },
  players: [
    { id: 1, team: 1, name: "Basium", barbarian: false },
    { id: 2, team: 1, name: "Hyborem", barbarian: false },
    { id: 7, team: 7, name: "Barbarian", barbarian: true },
  ],
  owners: [
    { id: 2, leader: "Hyborem", civ: "Infernal" },
    { id: 6, leader: "Cassiel", civ: "Grigori" },
    { id: 7, leader: null, civ: "Barbarians" },
  ],
  cities: [{ id: 4, owner: 0, x: 3, y: 3, name: "Home", capital: true }],
  units: [
    { id: 10, owner: 0, type: 0, x: 3, y: 3, group: 100 },
    { id: 11, owner: 0, type: 1, x: 3, y: 3, group: 101 },
    { id: 12, owner: 0, type: 0, x: 9, y: 3, group: 102 },
    { id: 13, owner: 0, type: 0, x: 4, y: 4, group: 103 },
    { id: 20, owner: 1, type: 0, x: 3, y: 3 },
  ],
  groups: [
    { id: 100, head: 10, units: [10], selectable: true },
    { id: 101, head: 11, units: [11], selectable: false },
    { id: 102, head: 12, units: [12], selectable: true },
    { id: 103, head: 13, units: [13], selectable: true },
  ],
  pending: { events: [], votes: [], research_needed: false, idle_cities: [], ready_groups: [100, 102, 103] },
};

test("names from the data tables", () => {
  St.setData(data);
  assert.equal(St.dname("UnitType", 0), "Warrior");
  assert.equal(St.dname("UnitType", 1), "Settler"); // no text: the type name, humanized
  assert.equal(St.dname("UnitType", -1), "-");
  assert.equal(St.dname("UnitType", null), "-");
  assert.equal(St.dname("UnitType", 99), "UnitType 99");
  assert.equal(St.tname("UnitType", 1), "UNIT_SETTLER");
  assert.equal(St.tidx("TechType", "TECH_X"), 0);
  assert.equal(St.tidx("TechType", "TECH_Y"), -1);
  assert.equal(St.orderName(1, 0), "Palace");
});

test("the battle badge fits the same full-size charge as the map flag", () => {
  for (const [name, charge] of [["scaled_kingdom", "pyramid"], ["brood", "spindle"], ["scorched_host", "cockade"]]) {
    const f = CIV_FLAGS[name];
    assert.ok(f.battle);
    assert.equal(f.charge, charge);
    const ink = CHARGES[charge].join("").split("#").length - 1;
    for (const compact of [false, true]) {
      let dots = 0;
      const g = {
        canvas: { height: compact ? 96 : 116 },
        fillRect(x, y, w, h) {
          if (this.fillStyle !== f.ink) return;
          dots++;
          assert.ok(x >= 0 && x + w <= 40 && y >= 0 && y + h <= (compact ? 52 : 116));
        },
      };
      drawFlag(g, name, null, { compact });
      assert.equal(dots, ink);
    }
  }
});

test("the Armageddon banners keep their colours when following a different player", () => {
  const names = ["scorched_host", "scaled_kingdom", "brood"];
  const civs = names.map((name) => ({ type: "CIVILIZATION_" + name.toUpperCase() }));
  St.setData({ tables: { CivilizationType: civs } });
  for (const player of [0, 1, 2]) {
    const players = civs.map((_, id) => ({ id, civ: id })).filter((p) => p.id !== player);
    players.push({ id: 3, barbarian: true, wild: "guardians" });
    St.setView({ ...view, me: { player, civ: player }, players });
    assert.equal(playerColor(3), CIV_FLAGS.guardians.color);
    assert.deepEqual(names.map((_, id) => playerColor(id)), names.map((name) => CIV_FLAGS[name].color));
  }
  St.setData(data);
  St.setView(null);
});

test("view lookups", () => {
  St.setData(data);
  St.setView(view);
  assert.equal(St.unitsAt(3, 3).length, 3);
  assert.deepEqual(St.ownUnitsAt(3, 3).map((u) => u.id), [10, 11]);
  assert.equal(St.cityAt(3, 3).name, "Home");
  assert.equal(St.cityAt(1, 1), null);
  assert.equal(St.playerName(0), "Cardith");
  assert.equal(St.playerName(2), "Hyborem");
  assert.equal(St.playerName(5), "Player 5");
  // A player not met whose units are in sight: named by the view's owners.
  assert.equal(St.playerName(6), "Cassiel");
  // The map's owner labels: leader and civilization, the barbarians' civilization alone.
  assert.deepEqual(St.ownerLines(2), ["Hyborem", "Infernal"]);
  assert.deepEqual(St.ownerLines(7), ["Barbarians"]);
  assert.deepEqual(St.ownerLines(5), []);
  assert.equal(St.teamName(1), "Basium & Hyborem");
  assert.equal(St.teamName(0), "your team");
  assert.equal(St.teamName(9), "Team 9");
  assert.ok(St.isBarbarian(7));
  St.setView(null);
  assert.equal(St.S.units.size, 0);
});

test("cycling over the selectable groups: next in order, or the nearest", () => {
  St.setView(view);
  assert.equal(St.nextSelectableGroup(-1), 100);
  assert.equal(St.nextSelectableGroup(100), 102);
  assert.equal(St.nextSelectableGroup(103), 100);
  const dist = (ax, ay, bx, by) => Math.abs(ax - bx) + Math.abs(ay - by);
  assert.equal(St.nextSelectableGroup(100, { x: 3, y: 3 }, dist), 103);
  assert.equal(St.nextSelectableGroup(100, { x: 3, y: 3 }, dist, [103]), 102);
  const only100 = view.groups.map((g) => ({ ...g, selectable: g.id === 100 }));
  St.setView({ ...view, groups: only100 });
  assert.equal(St.nextSelectableGroup(100), null);
});

test("a partly moved stack waits but the cycle skips it (readyToSelect() is canAllMove)", () => {
  // 103 has a unit with moves left and one without: `pending.ready_groups` (readyToMove(bAny =
  // true)) holds it, the view's `selectable` (readyToSelect(), bAny = false) does not.
  const partly = view.groups.map((g) => (g.id === 103 ? { ...g, selectable: false } : g));
  St.setView({ ...view, groups: partly });
  assert.deepEqual(St.readyGroups(), [100, 102, 103]);
  assert.deepEqual(St.selectableGroups(), [100, 102]);
  const dist = (ax, ay, bx, by) => Math.abs(ax - bx) + Math.abs(ay - by);
  // The nearest group to (4, 4) is 103, but findSelectionGroup takes the nearest selectable one.
  assert.equal(St.nextSelectableGroup(-1, { x: 4, y: 4 }, dist), 100);
  assert.equal(St.nextSelectableGroup(102), 100);
  assert.deepEqual(St.selectableGroupsOnPlot(4, 4), []);
  const cycle = [100, 101, 102, 103];
  const sel = new Set(St.selectableGroups());
  assert.deepEqual(St.cycleGroups(cycle, sel, 102), { group: 100, wrapped: true });
  St.setView(view);
});

test("Civ4's group cycle: the next waiting group after the selection's place, going round (CvPlayer::cycleSelectionGroups)", () => {
  const cycle = [5, 1, 9, 3];
  const ready = new Set([1, 3, 9]);
  assert.deepEqual(St.cycleGroups(cycle, ready, 1), { group: 9, wrapped: false });
  assert.deepEqual(St.cycleGroups(cycle, ready, 9), { group: 3, wrapped: false });
  assert.deepEqual(St.cycleGroups(cycle, ready, 3), { group: 1, wrapped: true });
  assert.deepEqual(St.cycleGroups(cycle, ready, 1, false), { group: 3, wrapped: true });
  assert.deepEqual(St.cycleGroups(cycle, ready, 3, false), { group: 9, wrapped: false });
  // A selected group that does not wait (5) still has its place in the cycle.
  assert.deepEqual(St.cycleGroups(cycle, ready, 5), { group: 1, wrapped: false });
  // No selection: from the head, no wrap; a group not in the cycle: from the head, a wrap.
  assert.deepEqual(St.cycleGroups(cycle, ready, null), { group: 1, wrapped: false });
  assert.deepEqual(St.cycleGroups(cycle, ready, 42), { group: 1, wrapped: true });
  // Only the selected group waits: it again (a wrap); none waits: nothing.
  assert.deepEqual(St.cycleGroups(cycle, new Set([9]), 9), { group: 9, wrapped: true });
  assert.deepEqual(St.cycleGroups(cycle, new Set(), 9), { group: null, wrapped: true });
  assert.deepEqual(St.cycleGroups([], ready, null), { group: null, wrapped: true });
  // W again and again visits every waiting group before any one again (the P5 review's case:
  // never back and forth between the two nearest).
  let cur = 1;
  const seen = [];
  for (let k = 0; k < 6; k++) {
    cur = St.cycleGroups(cycle, ready, cur).group;
    seen.push(cur);
  }
  assert.deepEqual(seen, [9, 3, 1, 9, 3, 1]);
});

test("the waiting groups on a plot (updateSelectionList), player options", () => {
  St.setData({ ...data, tables: { ...data.tables, PlayerOptionType: [{ type: "PLAYEROPTION_ADVISOR_POPUPS" }, { type: "PLAYEROPTION_NO_UNIT_CYCLING" }] } });
  St.setView({ ...view, me: { ...view.me, options: [false, true] } });
  assert.deepEqual(St.selectableGroupsOnPlot(3, 3), [100]); // 101 does not wait
  assert.deepEqual(St.selectableGroupsOnPlot(3, 3, 100), []);
  assert.deepEqual(St.selectableGroupsOnPlot(4, 4), [103]);
  assert.deepEqual(St.selectableGroupsOnPlot(0, 0), []);
  assert.ok(St.option("PLAYEROPTION_NO_UNIT_CYCLING"));
  assert.ok(!St.option("PLAYEROPTION_ADVISOR_POPUPS"));
  assert.ok(!St.option("PLAYEROPTION_NOT_THERE"));
  St.setData(data);
});

test("Enter ends the turn only when the end-turn message is up (CvGame::updateTestEndTurn, canDoControl)", () => {
  St.setData({ ...data, tables: { ...data.tables, PlayerOptionType: [{ type: "PLAYEROPTION_ADVISOR_POPUPS" }, { type: "PLAYEROPTION_NO_UNIT_CYCLING" }] } });
  St.setView({ ...view, me: { ...view.me, options: [false, false] } });
  St.S.status = { phase: "running" };
  assert.ok(!St.endTurnMessage(false)); // not the human's turn
  St.S.status = { phase: "human" };
  assert.ok(!St.endTurnMessage(false)); // groups wait: Enter cycles
  // Only a partly moved stack (103) waits: hasReadyUnit(bAny) is true with a selection (the
  // message stays off) and false without one (canAllMove).
  const partly = view.groups.map((g) => ({ ...g, selectable: false }));
  St.setView({ ...view, me: { ...view.me, options: [false, false] }, groups: partly, pending: { ...view.pending, ready_groups: [103] } });
  assert.ok(!St.endTurnMessage(true));
  assert.ok(St.endTurnMessage(false));
  // With unit cycling off, bAny is false even with a selection.
  St.setView({ ...view, me: { ...view.me, options: [false, true] }, groups: partly, pending: { ...view.pending, ready_groups: [103] } });
  assert.ok(St.endTurnMessage(true));
  // Nothing waits.
  St.setView({ ...view, me: { ...view.me, options: [false, false] }, groups: partly, pending: { ...view.pending, ready_groups: [] } });
  assert.ok(St.endTurnMessage(true));
  assert.ok(St.endTurnMessage(false));
  St.S.status = null;
  St.setData(data);
  St.setView(view);
});

test("Home / End: the next / previous city, else the one nearest the look-at plot (cycleCities)", () => {
  const cities = [{ id: 2, x: 0, y: 0 }, { id: 5, x: 10, y: 0 }, { id: 9, x: 20, y: 0 }];
  const dist = (ax, ay, bx, by) => Math.abs(ax - bx) + Math.abs(ay - by);
  assert.equal(St.cycleCity(cities, 2).id, 5);
  assert.equal(St.cycleCity(cities, 9).id, 2);
  assert.equal(St.cycleCity(cities, 2, false).id, 9);
  assert.equal(St.cycleCity(cities, 5, false).id, 2);
  // No city selected (or one no longer ours): the city nearest the look-at plot.
  assert.equal(St.cycleCity(cities, null, true, { x: 18, y: 1 }, dist).id, 9);
  assert.equal(St.cycleCity(cities, 77, false, { x: 9, y: 1 }, dist).id, 5);
  assert.equal(St.cycleCity(cities, null).id, 2);
  assert.equal(St.cycleCity([], 2), null);
});

test("trade items for people", () => {
  St.setData({
    ...data,
    tables: {
      ...data.tables,
      TradeableItem: ["TRADE_GOLD", "TRADE_GOLD_PER_TURN", "TRADE_MAPS", "TRADE_CITIES", "TRADE_PEACE", "TRADE_OPEN_BORDERS"].map((type) => ({ type })),
    },
  });
  St.setView(view);
  assert.equal(St.tradeItemLabel({ item: 0, data: 120 }), "120 gold");
  assert.equal(St.tradeItemLabel({ item: 0, data: 0 }), "Gold");
  assert.equal(St.tradeItemLabel({ item: 1, data: 3 }), "3 gold per turn");
  assert.equal(St.tradeItemLabel({ item: 2, data: 0 }), "Maps");
  assert.equal(St.tradeItemLabel({ item: 3, data: 4 }), "Home");
  assert.equal(St.tradeItemLabel({ item: 3, data: 9, name: "Their city" }), "Their city");
  assert.equal(St.tradeItemLabel({ item: 4, data: 1 }), "Make peace with Basium & Hyborem");
  assert.ok(St.DUAL_ITEMS.includes("TRADE_OPEN_BORDERS"));
  St.setData(data);
});

test("an item on both sides is refused when either side refuses it (the trade screen greys both)", () => {
  St.setData({ ...data, tables: { ...data.tables, TradeableItem: ["TRADE_GOLD", "TRADE_MAPS", "TRADE_OPEN_BORDERS"].map((type) => ({ type })) } });
  const ours = [{ item: 0, data: 0, denial: null, max: 10 }, { item: 1, data: 0, denial: null }, { item: 2, data: 0, denial: null }];
  const theirs = [{ item: 0, data: 0, denial: null, max: 5 }, { item: 1, data: 0, denial: 7 }, { item: 2, data: 0, denial: 4 }];
  // Our open borders: their twin refuses it.
  assert.deepEqual(St.tradeRefusal(ours[2], theirs), { denial: 4, twin: true });
  assert.deepEqual(St.tradeRefusal(theirs[2], ours), { denial: 4, twin: false });
  // Maps are not on both sides: their refusal of their maps does not touch ours.
  assert.equal(St.tradeRefusal(ours[1], theirs), null);
  assert.deepEqual(St.tradeRefusal(theirs[1], ours), { denial: 7, twin: false });
  assert.equal(St.tradeRefusal(ours[0], theirs), null);
  // No twin listed: only the item's own refusal counts.
  assert.equal(St.tradeRefusal(ours[2], []), null);
  St.setData(data);
});

test("discoveries precede research and still appear when the queue continues", () => {
  const before = { player: 0, team: 1, tech_counts: { 3: 1 }, research: { tech: 7 } };
  const after = { ...before, tech_counts: { 3: 1, 5: 1, 7: 1 }, research: null };
  assert.deepEqual(St.newDiscoveries(null, after), []); // first view, including a loaded game
  assert.deepEqual(St.newDiscoveries(before, { ...after, player: 2 }), []);
  assert.deepEqual(St.newDiscoveries(before, { ...after, team: 2 }), []);
  assert.deepEqual(St.newDiscoveries(after, after), []);
  assert.deepEqual(St.newDiscoveries(before, { ...before, research: null }), []);
  const gained = St.newDiscoveries(before, after);
  const queue = (needed) => St.popupQueue({ research_needed: needed }, new Set(), 12, gained).map((p) => p.key);
  assert.deepEqual(queue(true), ["discovery:7:1", "discovery:5:1", "research:12"]);
  assert.deepEqual(queue(false), ["discovery:7:1", "discovery:5:1"]);
  assert.deepEqual(St.newDiscoveries(before, { ...before, tech_counts: { 3: 2 } }), [{ tech: 3, level: 2 }]);
});

test("deferred popups in C++ order, and set aside per turn", () => {
  const pending = {
    events: [{ triggered: 5 }],
    votes: [{ vote: 2 }],
    elections: [{ selection: 7 }],
    research_needed: true,
    idle_cities: [4, 8],
  };
  const q = St.popupQueue(pending, new Set(), 12);
  assert.deepEqual(q.map((p) => p.kind), ["event", "vote", "election", "research", "city", "city"]);
  assert.deepEqual(q.map((p) => p.key), ["event:5", "vote:2", "election:7", "research:12", "city:4:12", "city:8:12"]);
  const later = St.popupQueue(pending, new Set(["event:5", "election:7", "research:12", "city:8:12"]), 12);
  assert.deepEqual(later.map((p) => p.key), ["vote:2", "city:4:12"]);
  // A new turn asks again for research and cities.
  assert.equal(St.popupQueue(pending, new Set(["research:12"]), 13).filter((p) => p.kind === "research").length, 1);
  assert.deepEqual(St.popupQueue(null, new Set(), 1), []);
  // Crusade calls (docs/CRUSADE.md) come after the elections, keyed by crusade.
  const calls = St.popupQueue({ ...pending, crusade_calls: [{ crusade: 3 }] }, new Set(), 12);
  assert.deepEqual(calls.map((p) => p.key).slice(2, 5), ["election:7", "crusade:3", "research:12"]);
  assert.equal(calls[3].call.crusade, 3);
  // A capitulation that can be demanded (docs/VASSALS.md, section 7): every turn, until `Fight on`.
  const due = { capitulations: [{ team: 2 }, { team: 4 }] };
  assert.deepEqual(St.popupQueue(due, new Set(), 12).map((p) => p.key), ["capitulation:2", "capitulation:4"]);
  assert.deepEqual(St.popupQueue(due, new Set(), 13, [], [], new Set([2])).map((p) => p.key), ["capitulation:4"]);
  St.resetDismissed(3);
  St.S.dismissed.add("x");
  St.resetDismissed(3);
  assert.ok(St.S.dismissed.has("x"));
  St.resetDismissed(4);
  assert.equal(St.S.dismissed.size, 0);
  // Another game at the same turn asks again (P5 review).
  St.S.dismissed.add("research:4");
  St.clearDismissed();
  St.resetDismissed(4);
  assert.equal(St.S.dismissed.size, 0);
});

test("vote choices, the end-turn gate, moves and turns", () => {
  St.setView(view);
  assert.equal(St.voteChoiceLabel(-2), "Yes");
  assert.equal(St.voteChoiceLabel(-3), "No");
  assert.equal(St.voteChoiceLabel(-4), "Abstain");
  assert.equal(St.voteChoiceLabel(-5), "Never (defy)");
  assert.equal(St.voteChoiceLabel(1), "Vote for Basium & Hyborem");
  assert.deepEqual(St.gateLines({ events: 2, votes: 0, research: true, ready_units: 1 }), [
    "2 events are waiting for your answer",
    "no research is chosen",
    "a unit is waiting for orders",
  ]);
  assert.deepEqual(St.gateLines({ events: 0, votes: 1, research: false, ready_units: 0 }), ["a vote is open"]);
  assert.deepEqual(St.gateLines({ events: 0, votes: 0, elections: 2, research: false, ready_units: 0 }), ["2 elections wait for your choice"]);
  assert.deepEqual(St.gateLines({ events: 0, votes: 0, research: false, ready_units: 0, crusade_calls: 1 }), ["a crusade call waits for your answer"]);
  assert.equal(St.moves(120), "2");
  assert.equal(St.moves(80), "1 1/3");
  assert.equal(St.moves(40), "2/3");
  assert.equal(St.moves(0), "0");
  assert.equal(St.turns(1), "1 turn");
  assert.equal(St.turns(4), "4 turns");
  assert.equal(St.turns(-1), "-");
  assert.equal(St.turns(null), "-");
});

test("the transport picker's answer names the transport's owner and id (LOADUNIT OnOkClicked)", () => {
  St.setData({ kinds: [], tables: { ...data.tables, CommandType: [{ type: "COMMAND_LOAD" }, { type: "COMMAND_LOAD_UNIT" }] } });
  // Unit 20 is another player's (a teammate's transport): the owner comes from the view.
  St.setView(view);
  assert.deepEqual(St.loadUnitCommand([12], 20), { c: "do_command", units: [12], command: 1, data1: 1, data2: 20, alt: false, confirmed: false });
  assert.deepEqual(St.loadUnitCommand([12], 11), { c: "do_command", units: [12], command: 1, data1: 0, data2: 11, alt: false, confirmed: false });
});

test("save names from paths", () => {
  assert.equal(St.saveNameOfPath("/x/saves/game-3/auto/T0012.ffhsave"), "game-3/auto/T0012");
  assert.equal(St.saveNameOfPath("C:\\saves\\game-3\\auto\\start.ffhsave"), "game-3/auto/start");
  assert.equal(St.saveNameOfPath("/x/saves/game-3/before-war.ffhsave"), "game-3/before-war");
  assert.equal(St.saveNameOfPath(null), null);
  assert.equal(St.saveNameOfPath("auto/T1.ffhsave"), null);
});

test("the gold rate by its parts adds up; scores are shares", async () => {
  const { goldBreakdown, scoreText, fairShareText } = await import("../app/state.js");
  const gp = { income: 20, deals: -3, units: 4, units_count: 9, units_free: 5, military_count: 2, military_free: 1, supply: 1, supply_units: 2, maintenance: 6, civics: 2, inflation: 1, inflation_rate: 8, research_fixed: false };
  const b = goldBreakdown(gp);
  assert.equal(b.net, 20 - 3 - 4 - 1 - 6 - 2 - 1);
  assert.deepEqual(b.income, [["from your cities' commerce", 20]]);
  assert.equal(b.costs.find(([w]) => w === "deals")[1], 3);
  assert.equal(goldBreakdown(null), null);
  assert.equal(goldBreakdown({ ...gp, deals: 4, units: 0, supply: 0, inflation: 0 }).income.length, 2);
  // Support is already in the unit bill. Keep the calculation even at zero ordinary cost.
  const support = ["2 ordinary charges covered."];
  const covered = goldBreakdown({ ...gp, soldiers: 4, unit_support_calc: support });
  assert.equal(covered.net, b.net);
  assert.deepEqual(covered.costs.find(([w]) => w.startsWith("units")).slice(1), [0, support]);
  assert.equal(covered.costs.find(([w]) => w === "soldiers past the allowance")[1], 4);
  assert.equal(scoreText(1341), "13.4%");
  assert.equal(scoreText(10000), "100.0%");
  assert.equal(fairShareText(5), "20.0%");
});

test("observed games: the status flag, and the commands they take", () => {
  assert.equal(St.observing({ observe: true }), true);
  assert.equal(St.observing({ observe: false }), false);
  assert.equal(St.observing(null), false);
  assert.deepEqual(St.OBSERVER_COMMANDS, ["autoplay", "end_turn"]);
});

test("located messages make one map marker per plot, the strongest kind there", () => {
  // The kind is the engine's mark, never read from the wording.
  assert.equal(St.eventKind({ text: "Axeman died attacking Longbowman", mark: "loss" }), "loss");
  assert.equal(St.eventKind({ text: "Bannor City was captured by the Sheaim", mark: "city" }), "city");
  assert.equal(St.eventKind({ text: "Axeman destroyed Warrior" }), "event");
  assert.equal(St.eventKind(null), "event");
  const msgs = [
    { t: 9, at: [1, 1], text: "Axeman destroyed Warrior", mark: "kill" },
    { t: 10, at: [2, 3], text: "Axeman destroyed Warrior", mark: "kill" },
    { t: 10, at: [2, 3], text: "Warrior died attacking Axeman", mark: "loss" },
    { t: 10, at: [5, 5], text: "Horseman withdrew from Archer", mark: "retreat" },
    { t: 10, text: "no plot" },
  ];
  const m = St.eventMarkers(msgs, 10);
  assert.deepEqual(
    m.map((e) => [e.x, e.y, e.kind, e.texts.length]),
    [
      [2, 3, "loss", 2],
      [5, 5, "retreat", 1],
    ],
  );
});

test("a click on a plot of ours: the group that waits, the next group, and for one button the city after the last", () => {
  const step = St.plotClickStep;
  // The selection elsewhere: the first group that waits for orders, else the first.
  assert.deepEqual(step([7, 8, 9], [8, 9], null), { group: 8 });
  assert.deepEqual(step([7, 8, 9], [], null), { group: 7 });
  // On the selection's plot: round the groups (a mouse: no city, it has the double click).
  assert.deepEqual(step([7, 8, 9], [8], 7), { group: 8 });
  assert.deepEqual(step([7, 8, 9], [8], 9), { group: 7 });
  assert.deepEqual(step([7], [], 7), { group: 7 });
  // A group that is not on the plot is no current one.
  assert.deepEqual(step([7, 8], [], 5), { group: 7 });
  // A finger, a controller: our city after the last group, then the first group again.
  assert.deepEqual(step([7, 8, 9], [], 8, { city: true }), { group: 9 });
  assert.deepEqual(step([7, 8, 9], [], 9, { city: true }), { city: true });
  assert.deepEqual(step([7, 8, 9], [], 9, { city: true, cityShown: true }), { group: 7 });
  // One group: the city every time (nothing else to select there).
  assert.deepEqual(step([7], [], 7, { city: true }), { city: true });
  assert.deepEqual(step([7], [], 7, { city: true, cityShown: true }), { city: true });
  // The city is not offered from elsewhere: the first tap there selects.
  assert.deepEqual(step([7, 8], [], null, { city: true }), { group: 7 });
});

test("a selection that cannot move: a city guard among it, or no unit with any movement", () => {
  const no = St.immobileUnits;
  assert.equal(no([{ max_moves: 0 }]), true);
  assert.equal(no([{ max_moves: 0 }, { max_moves: 0 }]), true);
  // A unit that moved this turn still has its movement: its move is an order for later turns.
  assert.equal(no([{ max_moves: 2, moves: 0 }]), false);
  assert.equal(no([{ max_moves: 0 }, { max_moves: 1 }]), false);
  // A city guard takes no move, and neither does a selection with one.
  assert.equal(no([{ max_moves: 1, guard: true }]), true);
  assert.equal(no([{ max_moves: 1 }, { max_moves: 1, guard: true }]), true);
  assert.equal(no([]), false);
});
