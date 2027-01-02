// node --test: the tech tree's layout (app/empire.js `treeLayout`): columns by prerequisite
// depth, rows in a band per tech lane, a tech near its prerequisites; and Inspiration's marks and
// line (`inspiredFor`, `inspiredMarkText`, `inspirationText`).
import test from "node:test";
import assert from "node:assert/strict";
import { treeLayout, treeRelated, unlockRow, ruleChangeLine, workersChangeLine, inspiredLeft, inspiredFor, inspiredMarkText, inspirationText } from "../app/empire.js";
import {
  civUnitOf,
  civBuildingOf,
  prereqChain,
  baseResearch,
  researchOrder,
  inspectorLayout,
  techUnlocksFromData,
  techMatchesSearch,
  entityRefs,
  entitySubtitle,
  entityStats,
  unlockMeta,
  upgradeFor,
  pediaQuote,
} from "../app/tech_inspector.js";
import { S, ownUpgrades } from "../app/state.js";

const tech = (id, depth, and = [], or = []) => ({ tech: id, depth, and, or });
const lane = (id, techs, capstones = []) => ({ lane: id, techs, capstones });

// Two lanes: lane 10 (techs 2, 4, 6), lane 11 (techs 3, 5, 6; 6 is its capstone); 0, 1, 7 in none.
const TECHS = [
  tech(0, 0),
  tech(1, 0),
  tech(2, 1, [0]),
  tech(3, 1, [1]),
  tech(4, 2, [2]),
  tech(5, 2, [3]),
  tech(6, 3, [4], [5]),
  tech(7, 3, [4]),
  tech(8, 0),
  tech(9, 4, [6, 7]),
  tech(12, 2, [0]),
  tech(13, 2, [2, 3]),
];
const LANES = [lane(10, [2, 4, 6]), lane(11, [3, 5, 6], [6])];

/** Checks what holds for any layout of `techs`. */
function check(techs, lanes) {
  const L = treeLayout(techs, lanes);
  const byId = new Map(techs.map((x) => [x.tech, x]));
  // Every tech has a lane and a row inside that lane's band.
  for (const x of techs) {
    const ln = L.lanes[L.lane.get(x.tech)];
    assert.ok(ln, `tech ${x.tech} has a lane`);
    const r = L.row.get(x.tech);
    assert.ok(r >= ln.top && r < ln.top + ln.rows, `tech ${x.tech} in its band`);
  }
  // A prerequisite is in an earlier column.
  for (const x of techs) for (const p of [...x.and, ...x.or]) if (byId.has(p)) assert.ok(byId.get(p).depth < x.depth);
  // No two techs share a cell.
  const cells = new Set(techs.map((x) => `${x.depth}:${L.row.get(x.tech)}`));
  assert.equal(cells.size, techs.length);
  // The bands follow each other without overlapping.
  let top = 0;
  for (const ln of L.lanes) {
    assert.equal(ln.top, top);
    assert.ok(ln.rows >= 1);
    top += ln.rows;
  }
  assert.equal(L.rows, top);
  return L;
}

test("lanes: a lane's techs, a capstone, the neighbours' lane, General", () => {
  const L = check(TECHS, LANES);
  const laneOf = (t) => L.lanes[L.lane.get(t)].lane;
  // In one lane: that lane; in two: the one it is a capstone of.
  assert.deepEqual([2, 4].map(laneOf), [10, 10]);
  assert.deepEqual([3, 5, 6].map(laneOf), [11, 11, 11]);
  // In none: the lane of most of its prerequisites and successors (7: after 4, before 9 which
  // follows 6 and 7; 0 leads to 2 and 12, 12 follows 0).
  assert.equal(laneOf(7), 10);
  assert.equal(laneOf(0), 10);
  assert.equal(laneOf(12), 10);
  assert.equal(laneOf(1), 11);
  // A tie (13: one prerequisite in each lane) goes to the lower lane; a tech whose neighbours
  // get their lane in the same round takes the lane of those that had one (9: 6's).
  assert.equal(laneOf(13), 10);
  assert.equal(laneOf(9), 11);
  assert.equal(laneOf(8), null);
  assert.equal(L.columns, 5);
  // General sits in the middle.
  assert.equal(L.lanes[1].lane, null);
});

test("a chain runs straight; a lone column is centred on its prerequisites", () => {
  const L = check(
    [tech(0, 0), tech(1, 1, [0]), tech(2, 1, [0]), tech(3, 1, [0]), tech(4, 2, [3]), tech(5, 3, [4])],
    [],
  );
  assert.equal(L.lanes.length, 1);
  assert.equal(L.lanes[0].rows, 3);
  // 0 alone in its column sits in the middle of the three it leads to; 4 and 5 follow 3.
  assert.equal(L.row.get(0), 1);
  assert.equal(L.row.get(4), L.row.get(3));
  assert.equal(L.row.get(5), L.row.get(3));
});

test("deterministic, and empty", () => {
  const a = treeLayout(TECHS, LANES);
  const b = treeLayout([...TECHS].reverse(), LANES);
  assert.deepEqual([...a.row].sort((x, y) => x[0] - y[0]), [...b.row].sort((x, y) => x[0] - y[0]));
  assert.deepEqual(a.lanes, b.lanes);
  assert.deepEqual(treeLayout([], []), { row: new Map(), lane: new Map(), lanes: [], columns: 0, rows: 0 });
  // Without lanes everything is General.
  const g = check(TECHS, []);
  assert.deepEqual(g.lanes.map((l) => l.lane), [null]);
});

test("a tech's path (all its prerequisites) and the techs it leads to", () => {
  const all = [tech(0, 0), tech(1, 0), tech(2, 1, [1]), tech(3, 1, [0]), tech(4, 2, [], [2, 3]), tech(5, 3, [4])];
  const byId = new Map(all.map((x) => [x.tech, x]));
  const { path, next } = treeRelated(byId, 4);
  assert.deepEqual([...path].sort(), [0, 1, 2, 3, 4]);
  assert.deepEqual([...next], [5]);
  assert.deepEqual([...treeRelated(byId, 5).next], []);
});

// Inspiration: the `techs` query's `inspiration` ({techs: [{tech, has, left, turns, chain}], next}).
const INSP = {
  techs: [
    { tech: 4, has: false, left: 300, turns: 3, chain: [2, 4] },
    { tech: 6, has: false, left: 900, turns: null, chain: [2, 3, 5, 6] },
    { tech: 1, has: true, left: 0, turns: null, chain: [] },
  ],
  percent: 200,
  next: 75,
  reminders: [],
};
const NAMES = { 1: "Fishing", 2: "Mining", 3: "Mysticism", 4: "Bronze Working", 5: "Lore", 6: "Sorcery" };
const name = (t) => NAMES[t];

test("Inspiration: the techs still to research, a tech's mark", () => {
  assert.deepEqual(inspiredLeft(INSP).map((x) => x.tech), [4, 6]);
  assert.deepEqual(inspiredLeft(null), []);
  // A target (whether or not its chain lists it), a tech on the way to two, one to none.
  assert.deepEqual(inspiredFor(INSP, 4), { target: true, toward: [] });
  assert.deepEqual(inspiredFor(INSP, 6), { target: true, toward: [] });
  assert.deepEqual(inspiredFor(INSP, 2), { target: false, toward: [4, 6] });
  assert.deepEqual(inspiredFor(INSP, 5), { target: false, toward: [6] });
  // A known Inspired tech marks nothing.
  assert.deepEqual(inspiredFor(INSP, 1), { target: false, toward: [] });
  assert.equal(inspiredMarkText(inspiredFor(INSP, 4), name), "★ Inspired");
  assert.equal(inspiredMarkText(inspiredFor(INSP, 2), name), "Inspired: on the way to Bronze Working, Sorcery");
  assert.equal(inspiredMarkText(inspiredFor(INSP, 0), name), null);
});

test("Inspiration's line: the techs with their turns and the next draw; the next draw alone before one", () => {
  assert.equal(inspirationText(INSP, name), "Inspired: Bronze Working (3 turns), Sorcery · Next draw: turn 75");
  assert.equal(inspirationText({ techs: [], next: 25 }, name), "Next Inspired draw: turn 25");
  assert.equal(inspirationText({ techs: [{ tech: 1, has: true, turns: null, chain: [] }], next: 125 }, name), "Next Inspired draw: turn 125");
});

// This game's governors: the civics preview's line of who will run the cities.
test("the civics preview says who will run the cities", () => {
  assert.equal(ruleChangeLine({ rule_change: "governed", cities: 7 }), "Your 7 cities will be run by governors.");
  assert.equal(ruleChangeLine({ rule_change: "governed", cities: 1 }), "Your city will be run by a governor.");
  assert.equal(ruleChangeLine({ rule_change: "stay", cities: 7 }), "Your cities stay governed until you take them back.");
  assert.equal(workersChangeLine({ rule_change: "governed", cities: 7 }), "Your workers will be automated.");
  assert.equal(workersChangeLine({ rule_change: "stay", cities: 7 }), "Your workers stay automated until you give them orders.");
});

// Tech tree right-hand details sidebar & recursive entity inspector (app/tech_inspector.js).
const INSPECTOR_TABLES = {
  CivilizationType: [
    { name: "Default", units: [], buildings: [] },
    { name: "Amurites", units: [[0, 1], [1, -1]], buildings: [[0, 1]] },
  ],
  UnitClassType: [{ default_unit: 0 }, { default_unit: 2 }],
  BuildingClassType: [{ default_building: 0 }],
  TechType: [
    { name: "Ancient Chants", and: [], or: [] },
    { name: "Mysticism", and: [], or: [0] },
    { name: "Knowledge of the Ether", and: [1], or: [] },
  ],
  UnitType: [
    { name: "Adept", class: 0, tech: 2, prereq_building_class: 0, prereq_bonuses: [0], free_promotions: [0], abilities: [0], upgrades_to: [2] },
    { name: "Amurite Adept", class: 0, tech: 2, prereq_building_class: 0, prereq_bonuses: [0], free_promotions: [0], abilities: [0], upgrades_to: [2] },
    { name: "Mage", class: 1, tech: 2, prereq_techs: [], upgrades_to: [] },
  ],
  BuildingType: [
    { name: "Mage Guild", class: 0, tech: 2, prereq_bonus: 0, free_promotion: 0, wonder: 0 },
    { name: "Cave of Ancestors", class: 0, tech: 2, prereq_bonus: 0, free_promotion: 0, wonder: 0 },
  ],
  BuildType: [{ name: "Build Mana Node", tech: 2, improvement: 0 }],
  ImprovementType: [{ name: "Mana Node", bonuses: [0], tech_yields: [2] }],
  CivicType: [{ name: "God King", tech: 1, improvements: [0] }],
  ReligionType: [{ name: "Runes of Kilmorph", tech: 1, free_unit_class: 0 }],
  BonusType: [{ name: "Mana", tech_reveal: 2, tech_trade: 2 }],
  PromotionType: [{ name: "Channeling I", tech: 2, prereqs: [], next_level: 1 }, { name: "Channeling II", prereqs: [0] }],
  SpellType: [{ name: "Haste", tech: 2, prereq_promotions: [0], add_promotion: 1 }],
  ProjectType: [{ name: "Rites of Oghma", tech: 2, cost: 400, max_global: 1 }],
};

test("civUnitOf and civBuildingOf apply civ overrides including disabled (-1) classes", () => {
  assert.equal(civUnitOf(INSPECTOR_TABLES, 0, 0), 0);
  assert.equal(civUnitOf(INSPECTOR_TABLES, 1, 0), 1);
  assert.equal(civUnitOf(INSPECTOR_TABLES, 1, 1), null);
  assert.equal(civBuildingOf(INSPECTOR_TABLES, 0, 0), 0);
  assert.equal(civBuildingOf(INSPECTOR_TABLES, 1, 0), 1);
});

test("prereqChain orders missing AND/OR prerequisites as the rules queue them", () => {
  const byId = new Map([
    [0, { tech: 0, has: true, cost: 40, and: [], or: [] }],
    [1, { tech: 1, has: false, cost: 90, and: [], or: [] }],
    [2, { tech: 2, has: false, cost: 50, and: [], or: [] }],
    [3, { tech: 3, has: false, cost: 120, and: [0], or: [1, 2] }],
    [4, { tech: 4, has: false, cost: 200, and: [3], or: [] }],
  ]);
  // Picks cheaper OR (tech 2), skips already-known tech 0.
  assert.deepEqual(prereqChain(byId, 4), [2, 3, 4]);
  // Joining a queue that holds tech 1, the path through it is the cheapest, and it is not queued
  // again; an order that replaces the queue passes it over.
  byId.get(1).queued = 0;
  assert.deepEqual(prereqChain(byId, 4, { queued: true }), [3, 4]);
  assert.deepEqual(prereqChain(byId, 4), [2, 3, 4]);
  assert.deepEqual(prereqChain(byId, 0), []);
  // The OR prerequisite is chosen by its whole path, not its own cost: 6 (60) needs 5 (100).
  byId.set(5, { tech: 5, has: false, cost: 100, and: [], or: [] });
  byId.set(6, { tech: 6, has: false, cost: 60, and: [5], or: [] });
  byId.set(7, { tech: 7, has: false, cost: 10, and: [], or: [6, 1] });
  assert.deepEqual(prereqChain(byId, 7), [1, 7]);
  // One no order takes is passed over, while another is open.
  byId.get(1).barred = true;
  assert.deepEqual(prereqChain(byId, 7), [5, 6, 7]);
  byId.get(6).barred = true;
  assert.deepEqual(prereqChain(byId, 7), [1, 7]);
});

test("a tech card's buttons: how many techs, how long, and the place in the queue", () => {
  const entry = (tech, cost, and, more = {}) => ({ tech, cost, and, or: [], has: false, researching: false, queued: null, can_research: false, turns: null, progress: 0, research_mods: { total: 100 }, ...more });
  const byId = new Map([
    entry(0, 40, [], { has: true }),
    entry(1, 90, [0], { can_research: true, turns: 9, researching: true, queued: 0 }),
    entry(2, 50, [0], { can_research: true, turns: 4 }),
    entry(3, 100, [2], { research_mods: { total: 200 }, progress: 10 }),
    entry(4, 60, [1, 3]),
    entry(5, 60, [0], { can_research: true, turns: 6 }),
  ].map((x) => [x.tech, x]));
  const order = (id, opts = {}) => researchOrder(byId, id, { rate: 10, queueLength: 1, ...opts });
  // Known, or being researched: nothing to order.
  assert.equal(order(0), null);
  assert.equal(order(1), null);
  // One tech: the server's own turns.
  assert.deepEqual(order(2), { techs: 1, turns: 4, place: 2 });
  // Two: 4 turns for the first (research carried over in them) and 90 / 20.
  assert.deepEqual(order(3), { techs: 2, turns: 9, place: 3 });
  // Researching it drops the queue and starts with tech 1; queueing it counts only what is missing.
  assert.deepEqual(order(4), { techs: 4, turns: 25, place: 4 });
  // In the queue: no place to take.
  byId.get(2).queued = 1;
  assert.equal(order(2, { queueLength: 2 }).place, null);
  assert.equal(order(3, { queueLength: 2 }).place, 3);
  // No research, or a first tech that cannot be researched yet: the count alone.
  assert.equal(order(3, { rate: 0 }).turns, null);
  byId.get(2).can_research = false;
  assert.deepEqual(order(3), { techs: 2, turns: null, place: 2 });
  // One the rules bar (another state religion's; a religion's, for the agnostic), or needing one.
  byId.get(5).barred = true;
  assert.equal(order(5), null);
  byId.set(6, entry(6, 80, [5]));
  assert.equal(order(6), null);
  // Of two alternative prerequisites the other one is taken.
  byId.set(7, { ...entry(7, 80, []), or: [5, 2] });
  assert.equal(order(7).techs, 2);
});

test("the research a turn without the current tech's multipliers", () => {
  assert.equal(baseResearch(20, { research_mods: { total: 200 } }), 10);
  assert.equal(baseResearch(16, { research_mods: { total: 125 } }), 13);
  assert.equal(baseResearch(7, null), 7);
  assert.equal(baseResearch(0, null), 0);
});

test("inspectorLayout keeps 2 panes side-by-side on wide screens and collapses older ones to spines", () => {
  assert.deepEqual(inspectorLayout(1, 1600), { maxExpanded: 2, firstExpandedIdx: 0 });
  assert.deepEqual(inspectorLayout(2, 1600), { maxExpanded: 2, firstExpandedIdx: 0 });
  assert.deepEqual(inspectorLayout(4, 1600), { maxExpanded: 2, firstExpandedIdx: 2 });
  assert.deepEqual(inspectorLayout(3, 1200), { maxExpanded: 1, firstExpandedIdx: 2 });
});

test("techUnlocksFromData respects civ overrides and techMatchesSearch matches unlocks and help", () => {
  const un0 = techUnlocksFromData(2, INSPECTOR_TABLES, 0);
  assert.deepEqual(un0.units, [0, 2]);
  assert.deepEqual(un0.buildings, [0]);
  assert.deepEqual(un0.builds, [0]);
  assert.deepEqual(un0.bonuses, [0]);
  assert.deepEqual(un0.projects, [0]);
  assert.deepEqual(un0.promotions, [0]);
  assert.deepEqual(un0.spells, [0]);

  const un1 = techUnlocksFromData(2, INSPECTOR_TABLES, 1);
  assert.deepEqual(un1.units, [1]);
  assert.deepEqual(un1.buildings, [1]);

  const tx = { tech: 2, help: "Enables magical nodes" };
  assert.equal(techMatchesSearch(tx, "ether", INSPECTOR_TABLES, 1), true);
  assert.equal(techMatchesSearch(tx, "amurite adept", INSPECTOR_TABLES, 1), true);
  assert.equal(techMatchesSearch(tx, "haste", INSPECTOR_TABLES, 1), true);
  assert.equal(techMatchesSearch(tx, "magical nodes", INSPECTOR_TABLES, 1), true);
  assert.equal(techMatchesSearch(tx, "bronze working", INSPECTOR_TABLES, 1), false);
});

test("the inspector lists a civic, ritual or spell of one civilization only for it", () => {
  const tables = {
    ...INSPECTOR_TABLES,
    CivicType: [...INSPECTOR_TABLES.CivicType, { name: "Crusade", tech: 2, civ: 1 }],
    ProjectType: [...INSPECTOR_TABLES.ProjectType, { name: "Elegy", tech: 2, civ: 1 }],
    SpellType: [...INSPECTOR_TABLES.SpellType, { name: "Upgrade Archer", tech: 2, civ: 1 }],
  };
  const of = (civId) => {
    const un = techUnlocksFromData(2, tables, civId);
    return [un.civics, un.projects, un.spells];
  };
  assert.deepEqual(of(0), [[], [0], [0]]);
  assert.deepEqual(of(1), [[1], [0, 1], [0, 1]]);
  assert.equal(techMatchesSearch({ tech: 2 }, "upgrade archer", tables, 0), false);
  assert.equal(techMatchesSearch({ tech: 2 }, "upgrade archer", tables, 1), true);
});

test("a ritual any of several techs allows is listed on each, and lists them all", () => {
  const tables = { ...INSPECTOR_TABLES, ProjectType: [...INSPECTOR_TABLES.ProjectType, { name: "Ascension", tech: 2, or_techs: [1] }] };
  assert.deepEqual(techUnlocksFromData(1, tables, 0).projects, [1]);
  assert.deepEqual(techUnlocksFromData(2, tables, 0).projects, [0, 1]);
  const refs = (id) => entityRefs("ProjectType", id, tables, 0).map((g) => [g.title, g.items.map((i) => i.id)]);
  assert.deepEqual(refs(0), [["Unlocked by", [2]]]);
  assert.deepEqual(refs(1), [["Unlocked by (any one of)", [2, 1]]]);
});

test("the server's unlocks are the inspector's lists, rituals too", () => {
  // Genesis has no civilization of its own: only the server knows whom the rules bar from it.
  assert.deepEqual(techUnlocksFromData(2, INSPECTOR_TABLES, 0, { units: [0], buildings: [], projects: [] }).projects, []);
  const x = { tech: 2, has: true, unlocks: { units: [2], buildings: [], projects: [0] } };
  const refs = entityRefs("TechType", 2, INSPECTOR_TABLES, 0, new Map([[2, x]]));
  const of = (title) => (refs.find((g) => g.title === title)?.items ?? []).map((i) => i.id);
  assert.deepEqual([of("Unlocks units"), of("Unlocks buildings"), of("Rituals & projects")], [[2], [], [0]]);
  assert.equal(techMatchesSearch({ tech: 2, unlocks: { projects: [] } }, "oghma", INSPECTOR_TABLES, 0), false);
  // A known tech's card on the tree shows no unlocks.
  assert.equal(unlockRow(x), null);
});

test("a resource's pane tells the buildings that provide it from those that need it", () => {
  const T = INSPECTOR_TABLES;
  const tables = {
    ...T,
    BuildingClassType: [0, 1, 2, 3].map((i) => ({ default_building: i })),
    BuildingType: [
      { name: "Brewery", class: 0, free_bonuses: [0] },
      { name: "Forge", class: 1, prereq_bonus: 0 },
      { name: "Tower", class: 2, prereq_bonuses: [0, 1], prereq_bonuses_needed: 2 },
      { name: "Palace", class: 3, free_bonuses: [1, 0] },
    ],
    BonusType: [{ name: "Ale" }, { name: "Iron" }],
  };
  const refs = (kind, id, title) => (entityRefs(kind, id, tables, 0).find((g) => g.title === title)?.items ?? []).map((i) => i.id);
  assert.deepEqual(refs("BonusType", 0, "Provided by"), [0, 3]);
  assert.deepEqual(refs("BonusType", 0, "Used by buildings"), [1, 2]);
  assert.deepEqual(refs("BuildingType", 3, "Provides resource"), [1, 0]);
  assert.deepEqual(refs("BuildingType", 2, "Requires resources (any 2 of)"), [0, 1]);
});

test("a unit's pane says that any one of its alternative resources is enough", () => {
  const tables = {
    ...INSPECTOR_TABLES,
    UnitType: [{ name: "Crusader", prereq_bonuses: [0, 1] }, { name: "Cannon", prereq_bonuses: [1] }],
    BonusType: [{ name: "Copper" }, { name: "Iron" }],
  };
  const groups = (id) =>
    entityRefs("UnitType", id, tables, 0).filter((g) => g.title.startsWith("Requires resource")).map((g) => [g.title, g.items.map((i) => i.id)]);
  assert.deepEqual(groups(0), [["Requires resource (any one of)", [0, 1]]]);
  assert.deepEqual(groups(1), [["Requires resource", [1]]]);
});

test("only a world ritual is called one, and only its spell a world spell", () => {
  const before = S.data;
  try {
    S.data = {
      tables: {
        ProjectType: [{ name: "Genesis", max_global: 1 }, { name: "Ritual: Sanctuary", world_ritual: true }, { name: "Elegy", max_team: 1 }, { name: "The Draw" }],
        SpellType: [{ name: "Sanctuary", world: true }, { name: "Condottieri", once: true }, { name: "Haste", once: false }],
      },
    };
    assert.deepEqual([0, 1, 2, 3].map((i) => entitySubtitle("ProjectType", i)), ["Ritual (1 per game)", "World Ritual", "Team Ritual", "Ritual"]);
    assert.deepEqual([0, 1, 2].map((i) => entitySubtitle("SpellType", i)), ["World Spell", "Card Spell", "Spell"]);
  } finally {
    S.data = before;
  }
});

test("the inspector lists the resources only this tech lets a team connect", () => {
  const tables = {
    ...INSPECTOR_TABLES,
    BonusType: [
      ...INSPECTOR_TABLES.BonusType,
      { name: "Incense", tech_reveal: null, tech_trade: 1, tech_free: null },
      { name: "Silk", tech_reveal: null, tech_trade: 2, tech_free: null },
      { name: "Fire Mana", tech_reveal: null, tech_trade: 1, tech_free: 0 },
    ],
    ImprovementType: [{ name: "Plantation", bonuses: [1, 2] }],
  };
  assert.deepEqual(techUnlocksFromData(1, tables, 0).connects, [1]);
  // Tech 2 has the build that connects Silk, and reveals Mana.
  assert.deepEqual(techUnlocksFromData(2, tables, 0).connects, []);
  assert.equal(techMatchesSearch({ tech: 1 }, "incense", tables, 0), true);
  const group = entityRefs("TechType", 1, tables, 0).find((g) => g.title === "Lets you connect");
  assert.deepEqual(group?.items, [{ kind: "BonusType", id: 1 }]);
});

test("entityRefs produces recursive forward and reverse cross-references across entity kinds", () => {
  const unitRefs = entityRefs("UnitType", 1, INSPECTOR_TABLES, 1);
  const flat = (groups) => groups.flatMap((g) => g.items.map((it) => `${it.kind}:${it.id}`));
  assert.ok(flat(unitRefs).includes("TechType:2"));
  assert.ok(flat(unitRefs).includes("BuildingType:1"));
  assert.ok(flat(unitRefs).includes("BonusType:0"));
  assert.ok(flat(unitRefs).includes("PromotionType:0"));
  assert.ok(flat(unitRefs).includes("SpellType:0"));

  // Recurse into the building -> reverse-links back to the civ's unit and forward to resource/promotion.
  const bldgRefs = entityRefs("BuildingType", 1, INSPECTOR_TABLES, 1);
  assert.ok(flat(bldgRefs).includes("UnitType:1"));
  assert.ok(flat(bldgRefs).includes("BonusType:0"));
  assert.ok(flat(bldgRefs).includes("PromotionType:0"));

  // Recurse into promotion -> next level + spells enabled + units with it free.
  const promoRefs = entityRefs("PromotionType", 0, INSPECTOR_TABLES, 1);
  assert.ok(flat(promoRefs).includes("PromotionType:1"));
  assert.ok(flat(promoRefs).includes("SpellType:0"));
  assert.ok(flat(promoRefs).includes("UnitType:1"));

  // Recurse into spell -> tech, promotion, and granted promotion.
  const spellRefs = entityRefs("SpellType", 0, INSPECTOR_TABLES, 1);
  assert.ok(flat(spellRefs).includes("TechType:2"));
  assert.ok(flat(spellRefs).includes("PromotionType:0"));
  assert.ok(flat(spellRefs).includes("PromotionType:1"));
});

test("entityRefs leaves out what nobody can have, and lists an aura as one", () => {
  const T = INSPECTOR_TABLES;
  const tables = {
    ...T,
    UnitClassType: [...T.UnitClassType, { default_unit: 3 }, { default_unit: 4 }],
    UnitType: [
      ...T.UnitType,
      { name: "Gaelan", class: 2, hidden: true, upgrades_to: [2], free_promotions: [0] },
      { name: "Illusionist", class: 3, upgrades_to: [2], free_promotions: [0] },
    ],
    SpellType: [...T.SpellType, { name: "Loyalty", prereq_promotions: [0], aura: true }, { name: "Resurrection", prereq_promotions: [0], hidden: true }, { name: "Create Puppet", prereq_promotions: [0], civ: 1 }],
    BonusType: [...T.BonusType, { name: "Fire Mana", tech_free: 2 }],
    ImprovementType: [{ name: "Mana Node", bonuses: [0, 1] }],
  };
  const refs = (kind, id, title) => (entityRefs(kind, id, tables, 0).find((g) => g.title === title)?.items ?? []).map((i) => i.id);
  assert.deepEqual(refs("UnitType", 2, "Upgrades from"), [0, 4]);
  assert.deepEqual(refs("PromotionType", 0, "Free on units"), [0, 4]);
  assert.deepEqual(refs("PromotionType", 0, "Enables spells"), [0]);
  assert.deepEqual(refs("PromotionType", 0, "Auras"), [1]);
  // A sphere needs no node; another resource names what connects it.
  assert.deepEqual(refs("BonusType", 1, "Connected by"), []);
  assert.equal(refs("BonusType", 0, "Connected by").length, 1);
});

test("the inspector's costs and turns are this game's, and a Town grows for the Kuriotates alone", () => {
  const tables = {
    UnitType: [{ name: "Warrior", cost: 25 }],
    BuildType: [{ name: "Build a Fort", time: 800, improvement: 0 }],
    ImprovementType: [
      { name: "Fort", defense: 10, upgrade: null, upgrade_time: 0 },
      { name: "Village", defense: 0, upgrade: 2, upgrade_time: 40 },
      { name: "Town", defense: 0, upgrade: 3, upgrade_time: 60 },
      { name: "Enclave", defense: 0, upgrade: null, upgrade_time: 0, civ: 1 },
      { name: "Pirate Cove", defense: 10, water: true, upgrade: null, upgrade_time: 0 },
    ],
    CivicType: [{ name: "Despotism", anarchy: 1 }],
  };
  const live = { UnitType: [16], BuildType: [6], ImprovementType: [0, 26, 40, 0, 0], CivicType: [2] };
  const before = { data: S.data, view: S.view };
  try {
    S.data = { tables };
    S.view = { me: { civ: 0 } };
    const stat = (kind, id, label, l = live) => entityStats(kind, id, null, l).find(([k]) => k === label)?.[1];
    assert.equal(stat("UnitType", 0, "Cost"), "16");
    assert.equal(stat("BuildType", 0, "Work"), "6t");
    assert.equal(stat("BuildType", 0, "Work", null), "8t");
    assert.equal(stat("ImprovementType", 1, "Grows"), "26t");
    assert.equal(stat("CivicType", 0, "Anarchy"), "2t");
    // A Fort's defense counts against missiles alone; a Pirate Cove's for ships.
    assert.equal(stat("BuildType", 0, "Vs. missiles"), "+10%");
    assert.equal(stat("ImprovementType", 4, "Defense"), "+10%");
    // The Enclave is the Kuriotates' (civilization 1 here).
    assert.equal(stat("ImprovementType", 2, "Grows"), undefined);
    assert.equal(upgradeFor(tables, 1, 0), 2);
    assert.equal(upgradeFor(tables, 2, 0), null);
    assert.equal(entityRefs("ImprovementType", 2, tables, 0).some((g) => g.title === "Upgrades to"), false);
    assert.deepEqual(entityRefs("ImprovementType", 2, tables, 1).find((g) => g.title === "Upgrades to")?.items, [{ kind: "ImprovementType", id: 3 }]);
    S.view = { me: { civ: 1 } };
    assert.equal(stat("ImprovementType", 2, "Grows"), "40t");
  } finally {
    Object.assign(S, before);
  }
});

test("a build's unlock card tells the yields of a river and of irrigation", () => {
  const before = S.data;
  try {
    S.data = {
      tables: {
        BuildType: [{ improvement: 0 }, { improvement: 1 }, { improvement: 2 }, { improvement: null, route: 0 }],
        ImprovementType: [
          { name: "Farm", yields: [0, 0, 0], irrigated_yields: [1, 0, 0] },
          { name: "Lumbermill", yields: [0, 1, 0], river_yields: [0, 0, 1] },
          { name: "Mine", yields: [0, 2, 0] },
        ],
      },
    };
    assert.deepEqual([0, 1, 2, 3].map((i) => unlockMeta("BuildType", i)), ["+1 Food if irrigated", "+1 Prod · +1 Comm by a river", "+2 Prod", "Connects cities & speeds travel"]);
  } finally {
    S.data = before;
  }
});

test("a placeholder pedia text is no lore quote", () => {
  for (const pedia of ["Needs text.", "No entry yet.", "No Pedia entry yet.", "No history yet.", "", null]) assert.equal(pediaQuote({ pedia }), null, String(pedia));
  assert.equal(pediaQuote({ pedia: "No entry yet speaks of the Nightmare." }), "No entry yet speaks of the Nightmare.");
  const rules = "Cools the land ([SPEED=growth:10] to [SPEED=growth:89] turns).";
  assert.equal(pediaQuote({ pedia: rules, strategy: rules }), null, "the rules text is no quote");
});

test("a unit with an upgrade_civ upgrades along that civilization's line, whoever looks at it", () => {
  // Class 0: Horseman, class 1: Horse Archer (the Kuriotates' own is the Centaur Archer).
  const tables = {
    CivilizationType: [
      { name: "Bannor", units: [], buildings: [] },
      { name: "Kuriotates", units: [[0, 2], [1, 3]], buildings: [] },
    ],
    UnitClassType: [{ default_unit: 0 }, { default_unit: 1 }],
    UnitType: [
      { name: "Horseman", class: 0, upgrades_to: [1] },
      { name: "Horse Archer", class: 1, upgrades_to: [] },
      { name: "Centaur", class: 0, upgrades_to: [3], upgrade_civ: 1 },
      { name: "Centaur Archer", class: 1, upgrades_to: [] },
    ],
  };
  const refs = (id, civ, title) => (entityRefs("UnitType", id, tables, civ).find((g) => g.title === title)?.items ?? []).map((i) => i.id);
  assert.deepEqual(refs(2, 0, "Upgrades to"), [3]);
  assert.deepEqual(refs(0, 0, "Upgrades to"), [1]);
  assert.deepEqual(refs(3, 1, "Upgrades from"), [2]);
  // The unit card's chips.
  const before = { data: S.data, view: S.view };
  try {
    S.data = { tables };
    S.view = { me: { civ: 0 } };
    assert.deepEqual(ownUpgrades(tables.UnitType[2]), [3]);
    assert.deepEqual(ownUpgrades(tables.UnitType[0]), [1]);
  } finally {
    Object.assign(S, before);
  }
});

test("a unit that cannot be upgraded to is in no upgrade list", () => {
  // Class 1's unit is the Axeman, and the Luchuirp's own the Wood Golem.
  const tables = {
    CivilizationType: [{ name: "Bannor", units: [] }, { name: "Luchuirp", units: [[1, 2]] }],
    UnitClassType: [{ default_unit: 0 }, { default_unit: 1 }],
    UnitType: [
      { name: "Warrior", class: 0, upgrades_to: [1] },
      { name: "Axeman", class: 1, upgrades_to: [] },
      { name: "Wood Golem", class: 1, upgrades_to: [], disable_upgrade_to: true },
    ],
  };
  const refs = (id, civ, title) => (entityRefs("UnitType", id, tables, civ).find((g) => g.title === title)?.items ?? []).map((i) => i.id);
  assert.deepEqual([refs(0, 0, "Upgrades to"), refs(1, 0, "Upgrades from")], [[1], [0]]);
  assert.deepEqual([refs(0, 1, "Upgrades to"), refs(2, 1, "Upgrades from")], [[], []]);
  const before = { data: S.data, view: S.view };
  try {
    S.data = { tables };
    S.view = { me: { civ: 1 } };
    assert.deepEqual(ownUpgrades(tables.UnitType[0]), []);
  } finally {
    Object.assign(S, before);
  }
});
