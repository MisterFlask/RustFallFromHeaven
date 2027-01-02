// The client's state and the pure helpers over it (tested by assets/test/state.test.mjs; no
// DOM). The server computes everything: this holds what it sent (status, view, map, static
// data) with lookups, the selection, and what the player has set aside this turn.

import { humanize, plotIndex, setPlayerColors } from "./tiles.js";
import { assignColors } from "./flags.js";
import { setSpeed, setTurnPercent } from "./markup.js";

export const S = {
  /** `/api/data`: `{kinds, tables: {Kind: [{type, name, ...}]}}`. */
  data: null,
  /** `/api/setup`: the new-game lists. */
  setup: null,
  /** The last status (design §4.3). */
  status: null,
  /** The last view and map (design §4.4) and lookups built from them. */
  view: null,
  map: null,
  units: new Map(),
  groups: new Map(),
  cities: new Map(),
  players: new Map(),
  /** The owners of the units in the view, by name (the view's `owners`): `{id, leader, civ}`,
   *  `leader` null for the barbarians. */
  owners: new Map(),
  unitsAt: new Map(),
  /** The selection: own units on one plot, `{units: [ids], x, y}` or null. */
  sel: null,
  /** Messages `{i, t, text, player, at?}` read with the `log` query (`at`: the plot it is
   *  about), and the next index. */
  messages: [],
  /** This game's flags (`session flags`; tools.js). */
  flags: [],
  /** The spectator mode is on (tools.js). */
  spectating: false,
  logNext: 0,
  /** The turn report of the current turn (`report` query). */
  report: null,
  /** Deferred popups set aside this turn ("Later"), by key. */
  dismissed: new Set(),
  /** The teams whose capitulation the player chose not to demand (`Fight on`): not asked again while
   *  it stays due. */
  fightOn: new Set(),
  /** The turn the dismissals belong to. */
  dismissedTurn: null,
};

// ---------------------------------------------------------------------------------------------
// Events: a tiny bus between the modules.

const listeners = new Map();

export function on(ev, fn) {
  if (!listeners.has(ev)) listeners.set(ev, new Set());
  listeners.get(ev).add(fn);
  return () => listeners.get(ev).delete(fn);
}

export function emit(ev, ...args) {
  for (const fn of listeners.get(ev) ?? []) {
    try {
      fn(...args);
    } catch (e) {
      console.error(`listener of ${ev}:`, e);
    }
  }
}

// ---------------------------------------------------------------------------------------------
// Static data: type names and display names by index.

const typeIndex = new Map();

export function setData(data) {
  S.data = data;
  typeIndex.clear();
  for (const [kind, list] of Object.entries(data?.tables ?? {})) {
    list.forEach((e, i) => typeIndex.set(`${kind}:${e.type}`, i));
  }
}

/** Entry `i` of table `kind` (`UnitType`, ...), or null. */
export function info(kind, i) {
  if (i === null || i === undefined || i < 0) return null;
  return S.data?.tables?.[kind]?.[i] ?? null;
}

/** The display name of entry `i` of `kind` ("Warrior"), or "-" for none. */
export function dname(kind, i) {
  if (i === null || i === undefined || i < 0) return "-";
  const e = info(kind, i);
  return e ? e.name || humanize(e.type) : `${kind} ${i}`;
}

/** A named recruit keeps its unit type visible beside its given name. */
export function unitLabel(u) {
  const type = dname("UnitType", u.type);
  return u.name && u.look?.sex ? `${u.name} · ${type}` : u.name || type;
}

/** The type name of entry `i` of `kind` ("UNIT_WARRIOR"). */
export function tname(kind, i) {
  return info(kind, i)?.type ?? null;
}

/** The index of a type name in `kind`, or -1. */
export function tidx(kind, type) {
  return typeIndex.get(`${kind}:${type}`) ?? -1;
}

/** The order kinds of the production queue (OrderType index -> the table its data indexes). */
export const ORDER_KINDS = ["UnitType", "BuildingType", "ProjectType", "ProcessType"];

export function orderName(order, type) {
  return dname(ORDER_KINDS[order] ?? "UnitType", type);
}

// ---------------------------------------------------------------------------------------------
// The view and the map, with lookups.

export function plotKey(x, y) {
  return `${x},${y}`;
}

export function setView(view) {
  S.view = view;
  setTurnPercent(view?.turn_percent);
  setSpeed(view?.speed);
  S.units = new Map();
  S.groups = new Map();
  S.cities = new Map();
  S.players = new Map();
  S.owners = new Map();
  S.unitsAt = new Map();
  if (!view) return;
  for (const u of view.units) {
    S.units.set(u.id, u);
    const k = plotKey(u.x, u.y);
    if (!S.unitsAt.has(k)) S.unitsAt.set(k, []);
    S.unitsAt.get(k).push(u);
  }
  for (const g of view.groups) S.groups.set(g.id, g);
  for (const c of view.cities) S.cities.set(c.id, c);
  for (const p of view.players) S.players.set(p.id, p);
  for (const o of view.owners ?? []) S.owners.set(o.id, o);
  // Each player's colour: its civilization's own (flags.js), another for a second player of it.
  const civOf = (p) => (typeof p.civ === "number" ? tname("CivilizationType", p.civ) : p.civ ?? null)?.replace(/^CIVILIZATION_/, "").toLowerCase() ?? null;
  const colorEntry = (p, id) => ({ id, civ: civOf(p), barbarian: !!p.barbarian, wild: p.wild ?? null });
  const colors = view.players.map((p) => colorEntry(p, p.id));
  // players_brief omits the player being followed. Include them when allocating
  // flag colours so observing a new arrival doesn't change its uniform and borders.
  if (view.me?.player != null && view.me.civ != null && !S.players.has(view.me.player)) {
    colors.push(colorEntry(view.me, view.me.player));
  }
  setPlayerColors(assignColors(colors));
  emit("view", view);
}

export function setMap(map) {
  S.map = map;
}

/** The human's player id and team (observing: the player the view follows). */
export function me() {
  return S.view?.me ?? null;
}

/** A spell's help with the gold it costs the caster's owner (`price`, sent for a conversion:
 *  Ingenuity halves it) in place of the base cost; as it is without a price. */
export function pricedHelp(text, price) {
  return price === undefined || price === null ? text : text.replace(/\bCosts -?\d+ gold\b/, `Costs ${price} gold`);
}

/** Unit type `t`'s upgrade targets as the viewer's civilization's own units of those classes (the
 *  Khazad's Archer is the Dwarven Slinger), without the classes it has none of and the units nothing
 *  upgrades to (the Luchuirp's golems); a type with an `upgrade_civ` (the Centaur) upgrades to that
 *  civilization's units, whoever owns it. As they are when the server sends no civilization units. */
export function ownUpgrades(t) {
  const list = t.upgrades_to ?? [];
  const units = info("CivilizationType", t.upgrade_civ ?? me()?.civ)?.units;
  if (!Array.isArray(units)) return list;
  const own = new Map(units.map(([cls, u]) => [cls, u]));
  return list
    .map((u) => {
      const cls = info("UnitType", u)?.class;
      return own.has(cls) ? own.get(cls) : u;
    })
    .filter((u) => u != null && u >= 0 && !info("UnitType", u)?.disable_upgrade_to);
}

/** An observed game (an AI-only game watched by a spectator; `status.observe`): nothing is
 *  ordered, only turns are played, and `me()` is the civilization the view follows. */
export function observing(status = S.status) {
  return !!status?.observe;
}

/** The commands an observed game takes: they play turns. */
export const OBSERVER_COMMANDS = ["autoplay", "end_turn"];

/** The kind of a located log entry for its map marker, as the engine marks it (`mark`):
 *  "loss" (a unit of the viewer's died, a battle lost), "kill" (its unit destroyed another, a
 *  battle won), "retreat" (fled or withdrew), "city" (a city captured or razed), else "event". */
export function eventKind(m) {
  return m?.mark ?? "event";
}

/** The map markers of the latest located messages: one per plot (the strongest kind there),
 *  `{x, y, kind, texts}`, for the messages of turn `from` on. */
export function eventMarkers(messages, from) {
  const rank = { city: 4, loss: 3, kill: 2, retreat: 1, event: 0 };
  const byPlot = new Map();
  for (const m of messages) {
    if (!Array.isArray(m.at) || m.t < from) continue;
    const key = `${m.at[0]},${m.at[1]}`;
    const kind = eventKind(m);
    const cur = byPlot.get(key);
    if (!cur) byPlot.set(key, { x: m.at[0], y: m.at[1], kind, texts: [m.text] });
    else {
      cur.texts.push(m.text);
      if (rank[kind] > rank[cur.kind]) cur.kind = kind;
    }
  }
  return [...byPlot.values()];
}

/** The units the viewer sees on a plot. */
export function unitsAt(x, y) {
  return S.unitsAt.get(plotKey(x, y)) ?? [];
}

/** The viewer's own units on a plot. */
export function ownUnitsAt(x, y) {
  const h = me()?.player;
  return unitsAt(x, y).filter((u) => u.owner === h);
}

/** Whether a selection of `units` (the view's units of ours) cannot move at all: a city guard
 *  among them (the server refuses the selection's move), or none with any movement. Its move is
 *  offered nowhere (units.js `click`, `goes`). */
export function immobileUnits(units) {
  return units.length > 0 && (units.some((u) => !!u.guard) || units.every((u) => u.max_moves === 0));
}

/** What a click on a plot holding units of ours selects (units.js `click`): `{group}`, or `{city: true}` (open our city there instead). `groups`: the
 *  plot's groups in order; `ready`: the groups that wait for orders; `current`: the selected
 *  group when the selection stands on this plot, else null. The selection elsewhere: the first
 *  group that waits, else the first. On the selection's plot: the group after the current one,
 *  round and round. With `city` (a city of ours is there and the pointer has no double click to
 *  open it by: a finger, a controller) the city comes after the last group; with several groups,
 *  the step after the city (`cityShown`: the last step here opened it) is the first group again. */
export function plotClickStep(groups, ready, current, { city = false, cityShown = false } = {}) {
  const i = current === null || current === undefined ? -1 : groups.indexOf(current);
  if (i < 0) return { group: groups.find((g) => ready.includes(g)) ?? groups[0] };
  if (i === groups.length - 1 && city && !(cityShown && groups.length > 1)) return { city: true };
  return { group: groups[(i + 1) % groups.length] };
}

/** The city on a plot (from the map's `city` array, then the view's list), or null. */
export function cityAt(x, y) {
  if (S.map) {
    const i = plotIndex(S.map, x, y);
    const id = i >= 0 ? S.map.city[i] : -1;
    if (id >= 0) return S.cities.get(id) ?? null;
  }
  for (const c of S.cities.values()) if (c.x === x && c.y === y) return c;
  return null;
}

/** A player's name: "you", the leader's name of a met player or of one whose units are in sight,
 *  or "Player N". */
export function playerName(p) {
  const m = me();
  if (m && p === m.player) return m.name ?? "you";
  return S.players.get(p)?.name ?? S.owners.get(p)?.leader ?? `Player ${p}`;
}

/** The lines the map labels a stack of `p`'s with: its leader and its civilization ("Cassiel",
 *  "Grigori"), the barbarians' civilization alone; [] for an owner the view does not name. */
export function ownerLines(p) {
  const o = S.owners.get(p);
  return o ? [o.leader, o.civ].filter(Boolean) : [];
}

/** Whether `p` is a wild faction: the Barbarians, the Animals, the Devils or the Seal Guardians. */
export function isBarbarian(p) {
  return S.players.get(p)?.barbarian ?? false;
}

/** Whether the players' entry `p` is a civilization: not the barbarians, nor a crusade's Host, an army
 *  that borrows its target's civilization (docs/CRUSADE.md), living or gone. */
export function isCivilization(p) {
  return !p.barbarian && !p.host;
}

/** Whether Foreign affairs lists the players' entry `p`: the civilizations, and a crusade's Host while
 *  its crusade lasts. */
export function inForeignAffairs(p) {
  return isCivilization(p) || (!!p.host && p.alive);
}

/** A team's name: its members' names, or "Team N". */
export function teamName(t) {
  const m = me();
  if (m && t === m.team) return "your team";
  const names = [...S.players.values()].filter((p) => p.team === t).map((p) => p.name);
  return names.length ? names.join(" & ") : `Team ${t}`;
}

/** Civilization `civ`'s people, plural, for "the ...": "Calabimites" (its nation is `dname`). */
export function civPeople(civ) {
  return info("CivilizationType", civ)?.people ?? dname("CivilizationType", civ);
}

/** Another team by its civilizations, as the server's sentences name it: "the Calabimites". */
export function teamCivs(t) {
  const civs = [...S.players.values()].filter((p) => p.team === t && p.civ !== null && p.civ !== undefined).map((p) => `the ${civPeople(p.civ)}`);
  return civs.length ? new Intl.ListFormat("en").format([...new Set(civs)]) : teamName(t);
}

/** The leader of team `t` among the players met (the first alive), or null. */
export function teamLeader(t) {
  const players = [...S.players.values()].filter((p) => p.team === t);
  return players.find((p) => p.alive) ?? players[0] ?? null;
}

/** The groups waiting for orders (`pending.ready_groups`: C++ `readyToMove(bAny = true)`, some
 *  unit can move), in the server's order: what the end-turn gate counts and what
 *  `updateSelectionList` asks of the selected group ("does it still wait"). */
export function readyGroups() {
  return S.view?.pending?.ready_groups ?? [];
}

/** The groups Civ4's cycle selects (the view's `selectable`: C++ `readyToSelect()`, whose
 *  default `bAny = false` needs every unit able to move), in the server's order (the player's
 *  groups). A stack in which one unit has used its moves waits (`readyGroups`) but is skipped
 *  by W, Enter, the plot cycle and the nearest-group search, as in Civ4 (P6 review). */
export function selectableGroups() {
  return (S.view?.groups ?? []).filter((g) => g.selectable).map((g) => g.id);
}

/** The next selectable group after `current` (the first one when `current` is not selectable
 *  or none), or, given a plot and `dist`, the one nearest to it (C++ `CvMap::findSelectionGroup`
 *  with `bReadyToSelect`: the first of the nearest in the player's group order). `skip` lists
 *  groups to leave out. */
export function nextSelectableGroup(current, near = null, dist = null, skip = []) {
  const all = selectableGroups();
  const ready = all.filter((g) => g !== current && !skip.includes(g) && S.groups.has(g));
  if (ready.length === 0) return null;
  if (!near || !dist) {
    const after = all.indexOf(current);
    if (after >= 0) {
      const later = all.slice(after + 1).find((g) => ready.includes(g));
      if (later !== undefined) return later;
    }
    return ready[0];
  }
  let best = null;
  let bestD = Infinity;
  for (const g of ready) {
    const head = S.units.get(S.groups.get(g).head);
    if (!head) continue;
    const d = dist(near.x, near.y, head.x, head.y);
    if (d < bestD) {
      bestD = d;
      best = g;
    }
  }
  return best ?? ready[0];
}

/** C++ `CvPlayer::cycleSelectionGroups(pUnit, bForward)` (P6: Civ4's group cycle): the first
 *  selectable group (`ready`, a Set: `readyToSelect()`) after `current`'s place in the
 *  player's group cycle (`cycle`, the view's `group_cycle`), going round. `wrapped` when the
 *  search went past the end of the cycle (or started there, `current` being last or not in
 *  it) or came back to `current`: the exe then sends AutoMoves when a group has orders to
 *  continue (CvGame::cycleSelectionGroups). Returns `{group, wrapped}` (`group` null when none
 *  waits). */
export function cycleGroups(cycle, ready, current, forward = true) {
  const n = cycle.length;
  if (n === 0) return { group: null, wrapped: true };
  const at = current === null || current === undefined ? -1 : cycle.indexOf(current);
  let wrapped = false;
  let start;
  if (at < 0) {
    // No selection, or a group not in the cycle: from the head (C++: the node is NULL).
    start = forward ? 0 : n - 1;
    wrapped = current !== null && current !== undefined;
  } else {
    start = forward ? at + 1 : at - 1;
    if (start >= n || start < 0) {
      start = forward ? 0 : n - 1;
      wrapped = true;
    }
  }
  for (let k = 0; k < n; k++) {
    const raw = forward ? start + k : start - k;
    if (raw >= n || raw < 0) wrapped = true;
    const g = cycle[((raw % n) + n) % n];
    if (ready.has(g)) {
      if (g === current) wrapped = true;
      return { group: g, wrapped };
    }
  }
  return { group: null, wrapped: true };
}

/** The selectable groups on plot (x, y), in the plot's unit order (C++ `cyclePlotUnits(..,
 *  bAuto)`, which tests `readyToSelect()`): the own units' groups there, without `skip`. */
export function selectableGroupsOnPlot(x, y, skip = null) {
  const ready = new Set(selectableGroups());
  const out = [];
  for (const u of ownUnitsAt(x, y)) {
    if (u.group !== skip && ready.has(u.group) && !out.includes(u.group)) out.push(u.group);
  }
  return out;
}

/** C++ `CvGame::cycleCities(bForward)` for Home / End (CONTROL_NEXTCITY / PREVCITY): with a
 *  city selected (`current`, an id), the next / previous of `cities` (the player's, in its
 *  order), going round; with none, the city at the look-at plot (the exe's
 *  `selectLookAtCity(true)`, not in the DLL source: here the one nearest `near` by `dist`, the
 *  first of the nearest; the first city without a plot). Null when there is no city. */
export function cycleCity(cities, current, forward = true, near = null, dist = null) {
  if (!cities.length) return null;
  const i = current === null || current === undefined ? -1 : cities.findIndex((c) => c.id === current);
  if (i >= 0) return cities[(i + (forward ? 1 : -1) + cities.length) % cities.length];
  if (!near || !dist) return cities[0];
  let best = cities[0];
  let bestD = Infinity;
  for (const c of cities) {
    const d = dist(near.x, near.y, c.x, c.y);
    if (d < bestD) {
      bestD = d;
      best = c;
    }
  }
  return best;
}

/** C++ `CvGame::updateTestEndTurn`'s end-turn message ("press Enter to end the turn"): the turn
 *  is the human's and no group waits, `!hasReadyUnit(bAny)` with `bAny` when a unit is selected
 *  and unit cycling is on (`readyGroups`, else `selectableGroups`: a selected stack with a unit
 *  that can still move keeps the message off). Enter and Space end the turn only then
 *  (CvGame::canDoControl CONTROL_ENDTURN / _ALT); otherwise Enter cycles (CONTROL_CYCLEUNIT). */
export function endTurnMessage(selected = !!S.sel) {
  if (S.status?.phase !== "human") return false;
  const any = selected && !option("PLAYEROPTION_NO_UNIT_CYCLING");
  return !(any ? readyGroups() : selectableGroups()).some((g) => S.groups.has(g));
}

/** The PlayerOptionType index of an option, and whether the human has it on (`me.options`). */
export function option(name) {
  const i = tidx("PlayerOptionType", name);
  return i >= 0 && !!me()?.options?.[i];
}

// ---------------------------------------------------------------------------------------------
// Deferred popups (design §2.3, §5.1): what the player answers at a control point, in C++
// order: events, votes, elections, Armageddon events that started, crusade calls, discoveries, research, idle cities. A popup set aside ("Later") stays aside for the
// rest of the turn; the end-turn gate still counts it.

/** Only new knowledge on the same side. A new game or load starts with a baseline view.
 *  Moving the queue (or switching research) is not a discovery. */
export function newDiscoveries(before, after) {
  if (!before?.tech_counts || !after?.tech_counts || before.player !== after.player || before.team !== after.team) return [];
  const gained = [];
  for (const [id, count] of Object.entries(after.tech_counts)) {
    for (let level = (before.tech_counts[id] ?? 0) + 1; level <= count; level++) gained.push({ tech: Number(id), level });
  }
  // If a discovery also gave a free tech, show the research that earned it first.
  const current = gained.findIndex((d) => d.tech === before.research?.tech);
  if (current > 0) gained.unshift(...gained.splice(current, 1));
  return gained;
}

/** Keys of the deferred popups. */
export function popupKey(p, turn) {
  switch (p.kind) {
    case "specialty":
      return `specialty:${p.specialty.city}:${JSON.stringify(p.specialty.options)}`;
    case "event":
      return `event:${p.event.triggered}`;
    case "vote":
      return `vote:${p.vote.vote}`;
    case "election":
      return `election:${p.election.selection}`;
    case "doom":
      return `doom:${p.threshold}`;
    case "capitulation":
      return `capitulation:${p.due.team}`;
    case "crusade":
      return `crusade:${p.call.crusade}`;
    case "discovery":
      return `discovery:${p.tech}:${p.level}`;
    case "research":
      return `research:${turn}`;
    case "city":
      return `city:${p.city}:${turn}`;
  }
  return "?";
}

/** The deferred popups to show now: `[{kind, key, ...}]`. */
export function popupQueue(pending, dismissed, turn, discoveries = [], doomStarts = [], fightOn = new Set()) {
  if (!pending) return [];
  const out = [];
  for (const specialty of pending.specialties ?? []) out.push({ kind: "specialty", specialty });
  for (const e of pending.events ?? []) out.push({ kind: "event", event: e });
  for (const v of pending.votes ?? []) out.push({ kind: "vote", vote: v });
  for (const e of pending.elections ?? []) out.push({ kind: "election", election: e });
  for (const due of pending.capitulations ?? []) if (!fightOn.has(due.team)) out.push({ kind: "capitulation", due });
  for (const threshold of doomStarts) out.push({ kind: "doom", threshold });
  for (const c of pending.crusade_calls ?? []) out.push({ kind: "crusade", call: c });
  for (const discovery of discoveries) out.push({ kind: "discovery", ...discovery });
  if (pending.research_needed) out.push({ kind: "research" });
  for (const c of pending.idle_cities ?? []) out.push({ kind: "city", city: c });
  return out.map((p) => ({ ...p, key: popupKey(p, turn) })).filter((p) => !dismissed.has(p.key));
}

/** Starts a turn's dismissals afresh when the turn changes. */
export function resetDismissed(turn) {
  if (S.dismissedTurn !== turn) {
    S.dismissed = new Set();
    S.dismissedTurn = turn;
  }
}

/** Forgets every dismissal: another game (new, loaded, or started elsewhere) shows its deferred
 *  popups again, also at the same turn (C++ saves the popup queue with the player). */
export function clearDismissed() {
  S.dismissed = new Set();
  S.dismissedTurn = null;
  S.fightOn = new Set();
}

/** The label of a vote choice (`PlayerVoteTypes`: YES -2, NO -3, ABSTAIN -4, NEVER -5, or a
 *  team id in a team vote). */
export function voteChoiceLabel(choice, team = teamName) {
  switch (choice) {
    case -2:
      return "Yes";
    case -3:
      return "No";
    case -4:
      return "Abstain";
    case -5:
      return "Never (defy)";
    default:
      return choice >= 0 ? `Vote for ${team(choice)}` : `Choice ${choice}`;
  }
}

/** The answer to the transport picker (`confirm load_unit`): `do_command COMMAND_LOAD_UNIT` with
 *  `data1` = the transport's owner and `data2` = its id, as the LOADUNIT popup sends it
 *  (CvDLLButtonPopup.cpp `OnOkClicked`). A transport may be a teammate's: its owner comes from
 *  the view. */
export function loadUnitCommand(units, transport) {
  const owner = S.units.get(transport)?.owner ?? me()?.player ?? -1;
  return { c: "do_command", units, command: tidx("CommandType", "COMMAND_LOAD_UNIT"), data1: owner, data2: transport, alt: false, confirmed: false };
}

/** A trade item for people (`{item, data, name?}` of the `trade` query, design §4.6): the
 *  resource, city (by its name), team, civic or religion it names, or the item's own
 *  name; gold with its amount. */
export function tradeItemLabel(it) {
  // The view's own text for an item (a raid war's peace).
  if (it.label) return it.label;
  const type = tname("TradeableItem", it.item) ?? "";
  const n = it.data ?? 0;
  switch (type) {
    case "TRADE_GOLD":
      return n > 0 ? `${n} gold` : "Gold";
    case "TRADE_GOLD_PER_TURN":
      return n > 0 ? `${n} gold per turn` : "Gold per turn";
    case "TRADE_RESOURCES":
      return dname("BonusType", n);
    case "TRADE_CITIES":
      return it.name ?? S.cities.get(n)?.name ?? `City ${n}`;
    case "TRADE_CIVIC":
      return dname("CivicType", n);
    case "TRADE_RELIGION":
      return dname("ReligionType", n);
    case "TRADE_PEACE":
      return `Make peace with ${teamName(n)}`;
    case "TRADE_WAR":
      return `Declare war on ${teamName(n)}`;
    case "TRADE_EMBARGO":
      return `Stop trading with ${teamName(n)}`;
  }
  return dname("TradeableItem", it.item);
}

/** Trade items that go on both sides of a deal (C++ `CvDeal::isDual`): peace treaty, open
 *  borders, defensive pact, permanent alliance. */
export const DUAL_ITEMS = ["TRADE_PEACE_TREATY", "TRADE_OPEN_BORDERS", "TRADE_DEFENSIVE_PACT", "TRADE_PERMANENT_ALLIANCE"];

/** Why trade item `it` cannot go into a deal, or null: its own refusal (`denial`, a DenialType),
 *  or, for an item that goes on both sides (DUAL_ITEMS), its twin's on the other side (`other`,
 *  that side's table): the deal would hold both and be refused (P6 review: the AI's refusal of,
 *  say, open borders is on its own side only). `{denial, twin}`, `twin` when the refusal is the
 *  other side's. */
export function tradeRefusal(it, other) {
  const refused = (x) => x && x.denial !== null && x.denial !== undefined;
  if (refused(it)) return { denial: it.denial, twin: false };
  if (DUAL_ITEMS.includes(tname("TradeableItem", it.item))) {
    const twin = (other ?? []).find((o) => o.item === it.item);
    if (refused(twin)) return { denial: twin.denial, twin: true };
  }
  return null;
}

/** The lines of the end-turn gate (`confirm end_turn`). */
export function gateLines(c) {
  const out = [];
  const n = (k, one, many) => (k === 1 ? one : many.replace("%", k));
  if (c.events) out.push(n(c.events, "an event is waiting for your answer", "% events are waiting for your answer"));
  if (c.votes) out.push(n(c.votes, "a vote is open", "% votes are open"));
  if (c.elections) out.push(n(c.elections, "an election waits for your choice", "% elections wait for your choice"));
  if (c.crusade_calls) out.push(n(c.crusade_calls, "a crusade call waits for your answer", "% crusade calls wait for your answer"));
  if (c.research) out.push("no research is chosen");
  if (c.ready_units) out.push(n(c.ready_units, "a unit is waiting for orders", "% units are waiting for orders"));
  return out;
}

/** "3 turns", "1 turn", "-" (null or negative). */
export function turns(n) {
  if (n === null || n === undefined || n < 0) return "-";
  return n === 1 ? "1 turn" : `${n} turns`;
}

/** The city's food_turns is the remaining food when growth has stopped. */
export function cityGrowthText(c) {
  if (c.outpost) return "—";
  if (c.food_difference < 0) return "Starving";
  if (c.food_difference === 0) return "Not growing";
  return c.food_turns > 0 ? turns(c.food_turns) : "—";
}

/** A score for people: the score is a share of the world in basis points (docs/SCORE.md), shown
 *  as a percentage: 1341 -> "13.4%". */
export function scoreText(bp) {
  if (bp === null || bp === undefined) return "-";
  return `${(bp / 100).toFixed(1)}%`;
}

/** The fair share of `n` alive civilizations as a percentage ("20.0%"). */
export function fairShareText(n) {
  return n > 0 ? `${(100 / n).toFixed(1)}%` : "-";
}

/** The gold rate by its parts (`me.gold_parts`): income `[[what, gold]]`, costs `[[what, gold,
 *  calc?]]` and the net they make (the gold rate while research is flexible). Null without parts.
 *  The soldiers' upkeep curve (docs/MUSTER.md, section 4) is a line of its own (`soldiers past
 *  the allowance`), taken out of the units' line, with its calculation as a third element. */
export function goldBreakdown(gp) {
  if (!gp) return null;
  const vassalGold = Math.floor((gp.vassal_tribute_gold_x100 ?? 0) / 100);
  const citiesGold = Math.max(0, gp.income - vassalGold);
  const income = [["from your cities' commerce", citiesGold]];
  if (vassalGold > 0 || (gp.vassal_tribute_x100 ?? 0) > 0) {
    income.push(["from Tributaries", vassalGold, gp.vassal_tribute_calc ?? null]);
  }
  if (gp.deals > 0) income.push(["from deals", gp.deals]);
  const costs = [];
  const curve = gp.soldiers ?? 0;
  if (gp.units - curve || gp.unit_support_calc) {
    const label = `units (${gp.units_count}, ${gp.units_free} of them free${gp.military_count ? `; ${gp.military_count} military, ${gp.military_free} free` : ""})`;
    costs.push([label, gp.units - curve, gp.unit_support_calc ?? null]);
  }
  if (curve) costs.push(["soldiers past the allowance", curve, gp.soldiers_calc ?? null]);
  if (gp.supply) costs.push([`supply of ${gp.supply_units} unit${gp.supply_units === 1 ? "" : "s"} outside your borders`, gp.supply]);
  if (gp.maintenance) costs.push(["city maintenance", gp.maintenance]);
  if (gp.deals < 0) costs.push(["deals", -gp.deals]);
  if (gp.inflation) costs.push([`inflation (+${gp.inflation_rate}% on the costs)`, gp.inflation]);
  const sum = (l) => l.reduce((n, [, g]) => n + g, 0);
  return { income, costs, net: sum(income) - sum(costs) };
}

/** Moves for people: C++ counts 60 per move (`MOVE_DENOMINATOR`). */
export function moves(m) {
  const whole = Math.floor(m / 60);
  const rest = m % 60;
  if (rest === 0) return `${whole}`;
  const frac = rest % 20 === 0 ? `${rest / 20}/3` : rest % 30 === 0 ? "1/2" : `${rest}/60`;
  return whole ? `${whole} ${frac}` : frac;
}

/** The name of a save as `load` takes it, from a crash report's or status's path:
 *  ".../GAME/auto/T0012.ffhsave" -> "GAME/auto/T0012"; ".../GAME/name.ffhsave" -> "GAME/name". */
export function saveNameOfPath(path) {
  if (!path) return null;
  const parts = String(path).split(/[\\/]/).filter(Boolean);
  const file = parts.pop()?.replace(/\.ffhsave$/, "");
  if (!file) return null;
  const dir = parts.pop();
  if (dir === "auto") {
    const game = parts.pop();
    return game ? `${game}/auto/${file}` : null;
  }
  return dir ? `${dir}/${file}` : null;
}
