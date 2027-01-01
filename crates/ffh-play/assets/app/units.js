// Units (design §5.1 "Units"): the selection, the stack list, the actions panel from the `group`
// query, moving and attacking with the path and combat previews, Shift waypoints, interface
// modes (go-to, route-to, range attack: pick a plot), grouping, and cycling over the ready groups.

import * as api from "./api.js";
import { S, emit, on, dname, unitLabel, tname, tidx, me, unitsAt, ownUnitsAt, cityAt, plotClickStep, immobileUnits, playerName, readyGroups, selectableGroups, nextSelectableGroup, cycleGroups, selectableGroupsOnPlot, option, moves, turns, info, observing, eventKind, pricedHelp } from "./state.js";
import * as K from "./hotkeys.js";
import { h, fill, toast, toastNode, coarse, errorText } from "./dom.js";
import { ask, openModal } from "./modals.js";
import { run, actionCommand, sending } from "./commands.js";
import { plotDistance, plotIndex, humanize } from "./tiles.js";
import { render as markup } from "./markup.js";
import { look, iconEl, unitIcon, barEl, pix, typeIcon, promotionIcon, uiIcon } from "./look.js";
import { isoSkin, hd2dSkin, isoIcon, spellIconName, actionIcon, portrait, isoBar, focusOn, unitFigure, updateInsets } from "./isoui.js";
import { choiceHelp, effectsOf, infoTip, partsList } from "./infotips.js";
import { exploreShort, exploreFull } from "./explore.js";
import { battleTerrain, openPlan, preferredRow, flashBattle, engageBrief, keywordReminders } from "./engagements.js";
import { unitCard } from "./unit_card.js";
import { openPromotions, promoteUnit, promotionBadge, readyToPromote } from "./promotions.js";
import { portLine, seaLineWarns } from "./sea.js";
import { addHelp } from "./help.js";
import { plotNotes } from "./marks.js";
import { choicesOnPlots, placePrompt } from "./ritual_rows.js";
import { choosePlacement } from "./place.js";
import { withCalc, calcTip } from "./calc.js";
import { remindersNode } from "./keywords.js";
import { forceLabel, stackForce, viewForces, THREAT_RANGE } from "./stacks.js";
import { unitRows, stackGroups, tileDefense } from "./plot_tip.js";
import { raidTone } from "./raids.js";
import { guardTipText } from "./guard_view.js";
import { openEstablish, openRefit } from "./trade.js";
import { caravanTipLines } from "./trade_view.js";
import { squadBoard, readOnlyGrid, squadName, roman, stripGroups, setSquadUnitTip, commandGroups, selectedCommand, commandSelection, groupSelection, boardUnits, escortCandidates, putDown } from "./squads.js";
import { openMuster, confirmDropPoolMuster, heroService } from "./armies.js";

// ---- The sea's rules, in the help display (docs/NAVAL.md, sections 3 and 10) ------------------

addHelp({
  id: "sea",
  group: "Playing",
  order: 5,
  title: "The sea",
  body: () => {
    // The numbers are the served defines (`S.data.defines`); one not served leaves its sentence
    // without the number.
    const d = S.data?.defines ?? {};
    const q = (k, text, without) => (typeof d[k] === "number" ? text(d[k]) : without);
    const pct = (k, without) => q(k, (v) => `${v}%`, without);
    const range = me()?.sea_range;
    // The civilizations whose units in boats move more (`embarked_moves_change`: the Lanun).
    const civs = S.data?.tables?.CivilizationType ?? [];
    const more = civs.map((c, i) => [i, c.embarked_moves_change]).filter(([, m]) => m);
    const boatsMore = more.map(([i, m]) => ` (the ${dname("CivilizationType", i)}: ${m === 1 ? "one" : m} more)`).join("");
    return [
      h("h4", "Range"),
      h(
        "ul",
        h("li", `Range: ${q("sea_range", (v) => `${v} tiles`, "a number of tiles")} of water from a port (a city next to water) of yours, of your vassals or master, or of a team with open borders with you; techs add to it.${range !== null && range !== undefined ? ` Yours: ${range}.` : ""}`),
        h("li", `Out of range, at the start of your turn: ${q("sea_attrition_percent", (v) => `-${v}% HP`, "lost HP")} for a ship or a unit in boats, no healing. It can kill. Carried units take none.`),
        h("li", "No range while you have no city. Barbarians and animals have none."),
        h("li", "The Sea layer (Ctrl+4) darkens the water out of your range and draws its edge; it is on while a ship or a unit in boats is selected."),
      ),
      h("h4", "Boats"),
      h(
        "ul",
        h("li", `After you research Sailing, land units board small boats automatically when they enter water without a transport. They can cross ${q("embarked_moves", (v) => `${v} water tile${v === 1 ? "" : "s"} per turn`, "a limited number of water tiles per turn")}${boatsMore}.`),
        h("li", `In boats: ${q("embarked_strength", (v) => `strength ${v}`, "a fixed strength")} with no modifier, cannot attack or enter a tile with an enemy, does not heal, fortify, cast, build or found. It can move, wait or be deleted.`),
        h("li", "A group in boats is supplied while in range of a port."),
      ),
      h("h4", "Wear"),
      h(
        "ul",
        h("li", `A warship counts its turns outside a port of yours. After ${q("sea_wear_free_turns", (v) => String(v), "some turns")}: ${q("sea_wear_percent", (v) => `-${v}% strength`, "less strength")} per turn${q("sea_wear_max_percent", (v) => `, at most -${v}%`, "")}. A turn started in a port clears it.`),
      ),
      h("h4", "Seas"),
      h(
        "ul",
        h("li", "Water is divided into named seas. The Sea layer draws their borders dotted, their names, and a badge with each sea's state and the two strengths (yours to the enemy's): Held by you, Held by an enemy, Contested, Open, Patrolled by a team at peace with you, Out of range. Click a name or badge for the sea's panel; the Seas screen (menu) lists every sea you have seen."),
        h("li", "Only ships you see are counted."),
      ),
      h("h4", "Patrol and control"),
      h(
        "ul",
        h("li", "Patrol: a warship on a sea tile outside a city takes the order; it ends the ship's moves, and ends when the ship moves or takes another order. Barbarian ships do not patrol."),
        h("li", "A side's strength in a sea: the sum of its warships' strength on Patrol there (damage and wear included). Ships passing through count for nothing."),
        h("li", `A sea is held by an enemy (closed to you) while it has strength above 0 there and at least ${pct("sea_hold_percent", "a set multiple")} of yours. You hold it at ${pct("sea_hold_percent", "that multiple")} of every enemy's strength there, or as soon as you patrol where no enemy does.`),
      ),
      h("h4", "Blockade"),
      h(
        "ul",
        h("li", "In a sea held by an enemy: your cities cannot work its tiles and no trade of yours passes over it; your outposts' lanes through it are cut."),
        h("li", "A coastal city is blockaded when every sea it touches is held by an enemy: an anchor mark on its banner (red when it is also besieged), and the city panel says who holds the water."),
      ),
      h("h4", "Interception"),
      h(
        "ul",
        h("li", `A group that enters a tile of a sea where an enemy has ships on Patrol is attacked there, once, by that enemy's strongest ship on Patrol in the sea whose odds are at least ${pct("intercept_min_odds", "a set minimum")}; then it moves on if it lives. Each ship intercepts once per turn. The path preview says where you would be intercepted.`),
      ),
      h("h4", "Ports under siege"),
      h(
        "ul",
        h("li", `A besieged city whose harbour is open is relieved by sea: its units heal at ${pct("port_siege_heal_percent", "a part")} of the city's part of healing. Besieged and blockaded: no healing from the city.`),
      ),
      h("h4", "Shore fire"),
      h(
        "ul",
        h("li", `In a battle on a land tile, each side's warships that can bombard and stand on water next to it fire once before ${d.engagement_rounds === 1 ? "the battle" : "round 1"}: ${q("shore_fire_ships", (v) => `at most ${v} a side, `, "a limited number a side, ")}the strongest first, once per turn each. A shot never takes a unit below 1 HP. The battle preview and report list them.`),
      ),
    ];
  },
});

/** An 8 px icon of the ui set, or the glyph before the art loaded. */
const icon8 = (name, glyph, title) => iconEl(`icon8/${name}`, { title }) ?? glyph;

/** A unit's owner as the art draws it (the map's heraldry), or null. */
const ownerLook = (p) => mapView?.art?.owners?.get(p) ?? null;

let mapView = null;
let panel = null;
/** The last `group` query reply, the units it answers (`groupFor`, as `unitsKey`), the key of
 *  the latest request (units, view version, turn) and that request while it runs. Only a reply
 *  for the selected units is used (`reply()`): the previous selection's actions are neither
 *  drawn nor sent while the new selection's reply is on its way (P5 review). */
let group = null;
let groupFor = "";
let groupKey = "";
let groupPending = null;
/** An interface mode: `{kind: "target", action, waypoints?}` (`waypoints`: go-to waypoints
 *  were added with Shift, the mode ends when Shift is released). */
let mode = null;
/** After a command on the selection: the plot the selection was on (C++ `getOriginalPlot`),
 *  to move on from once the group no longer waits for orders (`updateSelection`); else null. */
let advance = null;
/** An attack whose outcome is inferred from the view diff (the server sends no combat result):
 *  the target tile, the attacker's plot, and the defenders'/attackers' HP before the attack,
 *  snapshotted when the command is applied (S.units is still pre-combat then) and consumed in
 *  `viewChanged` to flash the struck tile. Null when the last command was not an attack. */
let pendingCombat = null;
/** Shift-right-click waypoints, held while Shift is down and sent when it is released
 *  (`flushWaypoints`): `{units, points: [[x, y]]}` or null. The exe sends each one at once but
 *  no AutoMoves while Shift is down (CvGame::updateTestEndTurn `if (!gDLL->shiftKey())`), and
 *  the session runs the AutoMoves rule right after a command that leaves nothing ready, so the
 *  client holds them instead (P5 review). */
let waypoints = null;
/** Touch: the plot a first tap previewed a move to, as `units@x,y` (a second tap there sends
 *  the move: a finger has neither hover nor a right button), else null. */
let armed = null;
/** A finger or a controller: the selection and plot whose city the last click on the selection's
 *  own plot opened, as `units@x,y` (`plotClickStep`'s `cityShown`), else null. */
let cityStep = null;
/** Hover previews: the plot, and the replies. */
let hover = null;
let hoverTimer = null;
/** The count of hovers, so that a reply to an older one is known (`loadPreview`). */
let hovers = 0;
let preview = { path: null, combat: null, plot: null };

/** A selection's units as a key. */
function unitsKey(units) {
  return (units ?? []).join(",");
}

/** The `group` reply when it answers the selected units, else null. */
function reply() {
  return group && S.sel && groupFor === unitsKey(S.sel.units) ? group : null;
}

export function initUnits(view, panelEl) {
  mapView = view;
  panel = panelEl;
  // The squad board's units show the unit card as their tooltip.
  setSquadUnitTip((u) => cardOf({ ...(reply()?.units?.find((d) => d.id === u.id) ?? {}), ...u }));
  // While Ctrl (Cmd) is down every chip shows what a Ctrl-click on it does (`pickToggle`). Read from
  // the pointer's events too: the page can miss the key's release.
  const ctrl = (on) => document.body.classList.toggle("ctrl-held", on);
  for (const t of ["keydown", "keyup", "pointermove"]) document.addEventListener(t, (ev) => ctrl(ev.ctrlKey || ev.metaKey), { capture: true, passive: true });
  window.addEventListener("blur", () => ctrl(false));
  on("applied", (c, reply) => {
    // A promotion isn't an order to move on, even for a squad out of moves.
    if (c?.c === "do_command" && tname("CommandType", c.command) === "COMMAND_PROMOTION") advance = null;
    else if (c?.units && S.sel && c.units.some((u) => S.sel.units.includes(u))) advance = { x: S.sel.x, y: S.sel.y };
    // Engagement combat: the battle the command launched (several units may fall at once, and
    // the selected ones may not have fought) flashes from its report, not from the HP diff.
    if (reply?.r?.battle) {
      pendingCombat = null;
      flashBattle(mapView, reply.r.battle);
      return;
    }
    if (pendingCombat) {
      pendingCombat.applied = true;
      // The view that shows the attack's result is at least this new.
      pendingCombat.version = reply?.status?.view_version;
    }
  });
  on("refused", () => {
    pendingCombat = null;
  });
  // Another screen asks for a plot on the map (governors.js: the city of an empire order):
  // `plots` are outlined, a click calls `pick(x, y)`, Esc cancels.
  on("map-pick", ({ plots, pick, label }) => setMode({ kind: "target", action: { kind: "army", label }, plots, pick }));
  on("sending", (c) => {
    // Combat carries no result, so snapshot an attack before it is sent (S.units is pre-combat)
    // and infer the outcome from the diff in viewChanged. The new view can arrive before the
    // command's reply, so the snapshot is taken here, not on "applied". An attack is a move onto
    // a tile with a foreign unit (the same gate the combat-odds preview uses). Under engagement
    // combat a land attack on land is a battle, whose flash comes from its report in the reply
    // ("applied"): no snapshot, or a view that arrives first would flash the HP diff as well.
    pendingCombat = null;
    if (c?.c === "move" && typeof c.x === "number" && typeof c.y === "number" && !battleTerrain(c.units, c.x, c.y)) {
      const mep = me()?.player;
      const defenders = unitsAt(c.x, c.y).filter((u) => u.owner !== mep);
      if (defenders.length) {
        pendingCombat = {
          tx: c.x,
          ty: c.y,
          ax: S.sel?.x,
          ay: S.sel?.y,
          defenders: defenders.map((u) => ({ id: u.id, hp: u.hp })),
          attackers: (c.units ?? []).map((id) => S.units.get(id)).filter(Boolean).map((u) => ({ id: u.id, hp: u.hp })),
          applied: false,
        };
      }
    }
  });
}

/** Flashes the struck tile when a snapshotted attack (`pendingCombat`) resolved: a defender lost
 *  (death) or was hurt (hit), else the attacker if it took the loss. Best-effort: a view that
 *  shows no change yet keeps the snapshot until the command's reply has come and a view as new
 *  as the reply's status (a view fetched before the attack can arrive after its reply); after
 *  that, an unmatched snapshot just clears. */
function flashCombat() {
  const pc = pendingCombat;
  if (!pc || !mapView) {
    pendingCombat = null;
    return;
  }
  try {
    const gone = (id) => !S.units.has(id);
    const hpNow = (id) => S.units.get(id)?.hp;
    const defDied = pc.defenders.some((d) => gone(d.id));
    const defHit = !defDied && pc.defenders.some((d) => hpNow(d.id) < d.hp);
    const atkDied = pc.attackers.some((a) => gone(a.id));
    const atkHit = !atkDied && pc.attackers.some((a) => hpNow(a.id) < a.hp);
    if (defDied) mapView.flashTile(pc.tx, pc.ty, "death");
    else if (defHit) mapView.flashTile(pc.tx, pc.ty, "hit");
    else if (atkDied && pc.ax != null) mapView.flashTile(pc.ax, pc.ay, "death");
    else if (atkHit && pc.ax != null) mapView.flashTile(pc.ax, pc.ay, "hit");
    else if (!pc.applied) return; // not resolved in this view yet
    else if (typeof pc.version === "number" && (S.view?.view_version ?? pc.version) < pc.version) return; // an older view
  } catch {
    /* a flash is never worth a thrown handler */
  }
  pendingCombat = null;
}

// ---------------------------------------------------------------------------------------------
// Selection

/** Selects own units `ids` (on one plot), or nothing. */
export function select(ids, { center = false } = {}) {
  // Waypoints of other units are sent before the selection changes.
  if (waypoints && unitsKey(waypoints.units) !== unitsKey(ids)) flushWaypoints();
  const units = (ids ?? []).map((id) => S.units.get(id)).filter((u) => u && u.owner === me()?.player);
  if (units.length === 0) {
    S.sel = null;
  } else {
    const { x, y } = units[0];
    S.sel = { units: units.filter((u) => u.x === x && u.y === y).map((u) => u.id), x, y };
    if (center) mapView.reveal(x, y);
  }
  setMode(null);
  advance = null;
  armed = null;
  // Another selection's panel starts at its top (a phone's card scrolls).
  panel?.parentElement?.scrollTo?.({ top: 0 });
  S.sel ? clearPreview() : rehover();
  syncOverlay();
  refreshGroup();
  emit("selection");
}

/** The ids of the units that selecting group `g` selects ([] for a group that is gone). */
function groupUnits(g) {
  const grp = S.groups.get(g);
  if (!grp) return [];
  const first = S.units.get(grp.units[0]);
  const tile = first ? ownUnitsAt(first.x, first.y) : [];
  return groupSelection(grp.units, tile, me()?.military_state);
}

/** Selects group `g` (all its units). */
export function selectGroup(g, opts) {
  if (S.groups.has(g)) select(groupUnits(g), opts);
}

export function clearSelection() {
  select([]);
}

/** The groups the cycle selects (C++ `readyToSelect()`, every unit can move), as a Set. */
function selectableSet() {
  return new Set(selectableGroups().filter((g) => S.groups.has(g)));
}

/** C++ `CvGame::cycleSelectionGroups(bClear, bForward)` (W, Enter, Next; P6): the next group in
 *  the player's group cycle (`view.group_cycle`, C++ `m_groupCycle`) after the selection's that
 *  the cycle selects (`readyToSelect()`: every unit can move), going round; with no selection,
 *  the selectable group nearest the centre of the map view (`findSelectionGroup` at the look-at
 *  plot). When the search went round and a group has orders to continue, the exe sends
 *  AutoMoves (they move now). */
export function selectNext({ forward = true } = {}) {
  const cur = currentGroup();
  if (cur === null) {
    const near = mapView?.center?.() ?? null;
    const dist = near && S.map ? (ax, ay, bx, by) => plotDistance(S.map, ax, ay, bx, by) : null;
    const g = nextSelectableGroup(-1, near, dist);
    if (g === null || g === undefined) return false;
    selectGroup(g, { center: true });
    return true;
  }
  const { group, wrapped } = cycleGroups(S.view?.group_cycle ?? selectableGroups(), selectableSet(), cur, forward);
  if (wrapped && S.view?.has_auto_unit) autoMoves();
  if (group === null) return false;
  selectGroup(group, { center: true });
  return true;
}

/** The end-turn gate's "Select a unit": a group the gate counted (`readyGroups`: some unit can
 *  move). The cycle (`selectNext`) is tried first; it skips a stack in which one unit has used
 *  its moves and the group already selected, so when it leaves no waiting group selected, the
 *  first waiting group (after the current one, else the current one) is selected and centred.
 *  The gate counted it, so the click must show it. */
export function selectReady() {
  const ready = readyGroups().filter((g) => S.groups.has(g));
  if (selectNext() && ready.includes(currentGroup())) return true;
  if (!ready.length) return false;
  const cur = currentGroup();
  const g = ready.find((x) => x !== cur) ?? ready[0];
  selectGroup(g, { center: true });
  return true;
}

/** C++ `CvGame::updateSelectionList` (after a command, P6): once the selected group no longer
 *  waits for orders (`readyToSelect(true)`: no unit can move, `readyGroups`), the next
 *  selectable group (`readyToSelect()`) on the plot it started from, then on its plot, then the
 *  next in the group cycle (`cycleSelectionGroups`, AutoMoves on a wrap), and no selection when
 *  none is selectable; nothing when the player turned unit cycling off
 *  (PLAYEROPTION_NO_UNIT_CYCLING). */
function updateSelection(origin) {
  if (option("PLAYEROPTION_NO_UNIT_CYCLING")) return false;
  const cur = currentGroup();
  for (const p of [origin, S.sel ? { x: S.sel.x, y: S.sel.y } : null]) {
    if (!p) continue;
    const g = selectableGroupsOnPlot(p.x, p.y, cur)[0];
    if (g !== undefined) {
      selectGroup(g, { center: true });
      return true;
    }
  }
  if (cur === null) {
    // The selected units are gone (killed, joined a city): the selectable group nearest the
    // plot they were on (C++ `findSelectionGroup` at the look-at plot).
    const dist = origin && S.map ? (ax, ay, bx, by) => plotDistance(S.map, ax, ay, bx, by) : null;
    const g = nextSelectableGroup(-1, origin, dist);
    if (g === null || g === undefined) return false;
    selectGroup(g, { center: true });
    return true;
  }
  const { group, wrapped } = cycleGroups(S.view?.group_cycle ?? selectableGroups(), selectableSet(), cur);
  if (wrapped && S.view?.has_auto_unit) autoMoves();
  if (group === null || group === cur) {
    S.sel = null;
    syncOverlay();
    refreshGroup();
    emit("selection");
    return false;
  }
  selectGroup(group, { center: true });
  return true;
}

/** CvMessageControl::sendAutoMoves (a cycle that went round with orders waiting). */
function autoMoves() {
  setTimeout(async () => {
    for (let i = 0; sending() && i < 200; i++) await new Promise((r) => setTimeout(r, 20));
    if (S.status?.phase === "human") run({ c: "auto_moves" }, { quiet: true });
  }, 0);
}

/** The group the selection is (its first unit's). */
function currentGroup() {
  if (!S.sel) return null;
  return S.units.get(S.sel.units[0])?.group ?? null;
}

/** Called when a new view arrived: keeps the selection on the units that still exist (they may
 *  have moved), or moves on to the next ready group after a command finished with it. */
export function viewChanged() {
  if (pendingCombat) flashCombat();
  if (S.sel) {
    const alive = S.sel.units.map((id) => S.units.get(id)).filter((u) => u && u.owner === me()?.player);
    if (alive.length === 0) {
      S.sel = null;
    } else {
      const { x, y } = alive[0];
      S.sel = { units: alive.filter((u) => u.x === x && u.y === y).map((u) => u.id), x, y };
    }
  }
  if (advance) {
    const origin = advance;
    advance = null;
    const g = currentGroup();
    if (!S.sel || g === null || !readyGroups().includes(g)) updateSelection(origin) || (S.sel && refreshGroup());
    else refreshGroup();
  } else {
    refreshGroup();
  }
  clearPreview();
  syncOverlay();
}

/** A click on plot (x, y): picks the plot in an interface mode, else selects the units there
 *  (again on the same plot: the next group there), else opens the city or shows the plot.
 *
 *  A pointer with one button (a finger: `ev.pointerType` "touch"; a controller's A: "pad",
 *  gamepad.js) has neither a right button to move by nor a double click to open a city by, so:
 *  * with units selected, a tap on any plot but theirs is the right-click's move, in two taps:
 *    the first shows the way (path, turns, attack odds: the tooltip, after the map showed the
 *    plot's preview), a second tap on the same plot goes. A plot holding units of ours is such a
 *    plot too on our turn (a stack is joined, a city entered); its tooltip has a button that
 *    selects them instead (`showTip`). (A controller's A there is the move at once: gamepad.js
 *    `act` sends the right-click when `goes` says so.)
 *  * a move that cannot be is not offered: a selection that cannot move (`immobile`) takes each
 *    tap as the click it is, and where the preview found no path to units or a city of ours the
 *    second tap is the click on them (`noWayToOurs`).
 *  * on the selection's own plot a city of ours opens after the plot's last group
 *    (`plotClickStep`). */
export function click(x, y, ev) {
  const touch = ev?.pointerType === "touch";
  if (mode) {
    pickPlot(x, y, ev);
    if (touch) mapView.clearHover();
    return;
  }
  // An observed game has no units of yours: a click shows the plot (its stack, its events).
  if (observing()) {
    if (S.sel) {
      S.sel = null;
      rehover();
    }
    syncOverlay();
    emit("selection");
    renderPlotInfo(x, y);
    return;
  }
  const own = ownUnitsAt(x, y);
  const here = !!S.sel && S.sel.x === x && S.sel.y === y;
  if (touch && S.sel && !here && !immobile() && (!own.length || S.status?.phase === "human")) {
    const key = `${unitsKey(S.sel.units)}@${x},${y}`;
    if (armed !== key) {
      armed = key;
      return;
    }
    armed = null;
    if (!noWayToOurs(x, y)) {
      mapView.clearHover();
      moveTo(x, y);
      return;
    }
  }
  armed = null;
  if (own.length) {
    if (touch) mapView.clearHover();
    if (ev?.shiftKey) return select(own.map((u) => u.id));
    const step = ownPlotStep(x, y, oneButton(ev));
    if (step.city) {
      cityStep = `${unitsKey(S.sel.units)}@${x},${y}`;
      emit("open-city", step.city.id);
    } else selectGroup(step.group);
    return;
  }
  const city = cityAt(x, y);
  if (city && city.owner === me()?.player) {
    emit("open-city", city.id);
    return;
  }
  // (The units selected until this click: the plot panel's lair or goody hut odds are theirs.)
  const before = S.sel?.units ?? null;
  if (S.sel) {
    S.sel = null;
    rehover();
  }
  syncOverlay();
  emit("selection");
  renderPlotInfo(x, y, before);
}

/** Whether pointer event `ev` is of a pointer with one button (`click`). */
function oneButton(ev) {
  return ev?.pointerType === "touch" || ev?.pointerType === "pad";
}

/** Whether the selection cannot move at all (state.js `immobileUnits`). Its move is offered
 *  nowhere: no path preview, no first tap of a finger's two, no Go of a controller's A. */
function immobile() {
  return immobileUnits((S.sel?.units ?? []).map((id) => S.units.get(id)).filter(Boolean));
}

/** Whether the selection's previewed move to (x, y) found no path (the `path` query answered so
 *  for the hovered plot: an army held in an invested city, a plot out of reach) while the plot
 *  holds units or a city of ours: the press of a pointer with one button there is then the click
 *  on them, the move being none. False until the preview has answered. */
function noWayToOurs(x, y) {
  if (!hover || hover.x !== x || hover.y !== y || !preview.path || preview.path.ok) return false;
  const city = cityAt(x, y);
  return ownUnitsAt(x, y).length > 0 || (!!city && city.owner === me()?.player);
}

/** Whether a controller's A on plot (x, y) is the selection's move there (gamepad.js `act`, and
 *  its legend's Go): units selected, our turn, another plot than theirs, and a move that can be
 *  (`immobile`, `noWayToOurs`). Else A is the click. */
export function goes(x, y) {
  if (!S.sel || observing() || S.status?.phase !== "human" || (S.sel.x === x && S.sel.y === y)) return false;
  return !immobile() && !noWayToOurs(x, y);
}

/** What a click on plot (x, y), which holds units of ours, selects (state.js `plotClickStep`):
 *  `{group}`, or `{city}` (the city of ours there, opened instead) for a pointer with one button
 *  (`one`) on the selection's own plot after its last group. */
function ownPlotStep(x, y, one) {
  const groups = [...new Set(ownUnitsAt(x, y).map((u) => u.group))];
  const here = !!S.sel && S.sel.x === x && S.sel.y === y;
  const c = one && here ? cityAt(x, y) : null;
  const city = c && c.owner === me()?.player ? c : null;
  const step = plotClickStep(groups, readyGroups(), here ? currentGroup() : null, { city: !!city, cityShown: !!S.sel && cityStep === `${unitsKey(S.sel.units)}@${x},${y}` });
  return step.city ? { city } : step;
}

/** What a controller's A on the selection's own plot (x, y) does next, for its legend (pad.js
 *  `prompts`): "city" (opens our city there), "next" (selects the plot's next group) or "same"
 *  (nothing else there to select); null on any other plot. */
export function hereStep(x, y) {
  if (!S.sel || S.sel.x !== x || S.sel.y !== y) return null;
  const step = ownPlotStep(x, y, true);
  return step.city ? "city" : step.group !== currentGroup() ? "next" : "same";
}

/** Selects the units of ours on plot (x, y), as a click with nothing selected does (the button
 *  of a finger's move preview onto them, `showTip`). */
function selectAt(x, y) {
  const groups = [...new Set(ownUnitsAt(x, y).map((u) => u.group))];
  if (!groups.length) return;
  mapView.clearHover();
  selectGroup(plotClickStep(groups, readyGroups(), null).group);
}

/** A right-click on (x, y): move the selection there (Shift: add a waypoint). Under engagement
 *  combat a move onto enemies attacks at once in the rules' formation; Shift on a plot next to the
 *  selection where an army or a stack would fight a battle now (the `combat` query says so), with
 *  no waypoints laid, opens the battle plan instead. Shift clicks go in order (`shiftChain`): one
 *  that asks the engine first does not let a later waypoint overtake it. */
export function rightClick(x, y, ev) {
  if (mode) {
    setMode(null);
    return;
  }
  if (!S.sel || observing()) return;
  if (!ev?.shiftKey) return moveTo(x, y);
  const units = S.sel.units;
  shiftChain = shiftChain.then(async () => {
    if (!S.sel || unitsKey(S.sel.units) !== unitsKey(units)) return;
    const laying = waypoints && unitsKey(waypoints.units) === unitsKey(units);
    // (The attack is not waited for: a war it asks to declare must not hold later clicks.)
    if (!laying && (await battleNow(x, y))) moveTo(x, y, { plan: true });
    else addWaypoint(x, y);
  }).catch((e) => console.warn("right-click:", e));
}

/** The Shift right-clicks in order (`rightClick`). */
let shiftChain = Promise.resolve();

/** Moves the selection to (x, y) now, replacing its orders (waypoints not sent yet are
 *  dropped: the move replaces them). Under engagement combat a move onto enemies starts the
 *  battle at once, in the rules' formation; with `plan`, an attack of an army or a stack opens the
 *  battle plan instead. */
export async function moveTo(x, y, { plan = false } = {}) {
  if (!S.sel) return;
  if (waypoints && unitsKey(waypoints.units) === unitsKey(S.sel.units)) clearWaypoints();
  if (S.sel.x === x && S.sel.y === y) return;
  if (plan && (await planAttack(x, y))) return;
  if (!S.sel) return;
  // Every army of the selection that goes, one of several too: its muster ends with the move.
  const whole = selectionArmy(S.sel);
  for (const army of S.view?.armies ?? []) {
    if (army.id !== whole && !army.units.every((u) => S.sel?.units.includes(u))) continue;
    if (!army.commissioned || army.station?.kind !== "muster" || !((army.muster?.progress ?? 0) > 0)) continue;
    if (!(await confirmDropPoolMuster(army.name, army.muster.progress, "Move army and end muster?", "Move & drop muster"))) return;
  }
  if (!S.sel) return;
  await run({ c: "move", units: S.sel.units, x, y, append: false });
}

// ---------------------------------------------------------------------------------------------
// Shift waypoints

/** Adds waypoint (x, y) for the selection (Shift is down). */
export function addWaypoint(x, y) {
  if (!S.sel || S.status?.phase !== "human") return;
  if (!waypoints || unitsKey(waypoints.units) !== unitsKey(S.sel.units)) {
    flushWaypoints();
    waypoints = { units: [...S.sel.units], points: [] };
  }
  waypoints.points.push([x, y]);
  mapView?.setOverlay({ waypoints: waypoints.points });
  renderPanel();
}

/** The waypoints not sent yet (for the tests and the panel). */
export function pendingWaypoints() {
  return waypoints ? { units: [...waypoints.units], points: waypoints.points.map((p) => [...p]) } : null;
}

/** Drops the waypoints not sent yet (Esc). Returns whether there were any. */
export function clearWaypoints() {
  const had = !!waypoints;
  waypoints = null;
  mapView?.setOverlay({ waypoints: null });
  if (had) renderPanel();
  return had;
}

/** Shift was released (or the window lost the focus): sends the waypoints, each a `move` with
 *  `append`, as the exe sent them, waiting for the control point between them (the first may
 *  let the AutoMoves rule run the game on). A refused or cancelled one drops the rest. Once
 *  sent, the selection moves on when the group no longer waits for orders (the `applied`
 *  rule). */
export async function flushWaypoints() {
  const w = waypoints;
  clearWaypoints();
  if (!w?.points.length) return;
  let st = S.status;
  for (const [x, y] of w.points) {
    if (!(await atControl(st))) return;
    for (let i = 0; sending() && i < 500; i++) await new Promise((r) => setTimeout(r, 20));
    const r = await run({ c: "move", units: w.units, x, y, append: true });
    if (!r?.r?.applied) return;
    st = r.status ?? S.status;
  }
}

/** Waits (long-polling from status `st`) until the player has control again; false when the
 *  game left the player's turn (over, crashed, no game). */
async function atControl(st) {
  for (let i = 0; st && i < 1000; i++) {
    if (st.phase === "human") return true;
    if (st.phase !== "running" && st.phase !== "decision") return false;
    try {
      st = await api.wait(st.version, 20000);
    } catch {
      return false;
    }
  }
  return false;
}

/** Sends the action (a `group` query action); a `target` action first asks for a plot, a spell
 *  cast at a distance for its target (`castTargeted`). An action of other units than the selected
 *  ones (a reply that came late) is not sent. */
export async function doAction(a) {
  if (!a.enabled) return;
  if (a.kind === "army" && a.army === "merge") {
    // (Either the selected one stays, or its units are the ones that move.)
    if (a.cmd?.army !== selectionArmy(S.sel) && !a.cmd?.units?.some((u) => S.sel?.units.includes(u))) return;
  } else if (a.cmd?.units && unitsKey(a.cmd.units) !== unitsKey(S.sel?.units)) return;
  // A multi-selection's combined offers are never player orders.
  if (a.kind === "promotion") return openPromotions(S.sel?.units ?? []);
  if (["cast_at", "break_ice", "doom_act"].includes(a.cmd?.c) && !(S.sel?.units ?? []).includes(a.cmd.unit)) return;
  if (a.kind === "spell" && a.target_kind) return castTargeted(a);
  // Trade (docs/TRADE.md 3.2): Establish route opens its dialog (trade.js), which sends the order.
  if (a.kind === "trade") return a.trade === "refit" ? openRefit(a.unit, a.route) : openEstablish(a.unit);
  // Muster (docs/MUSTER.md): open the Muster dialog right from the unit panel.
  if (a.kind === "army" && a.army === "muster") return openMuster(a.army_id, () => refreshGroup());
  if (a.kind === "army" && (a.pool_progress ?? 0) > 0) {
    const id = selectionArmy(S.sel);
    const name = a.loses ?? (id !== null ? armyById(id)?.name : null) ?? "This group";
    const [title, label] =
      a.army === "decommission"
        ? ["Dissolve army?", "Dissolve & drop muster"]
        : a.army === "merge"
          ? ["Merge and end muster?", "Merge & drop muster"]
          : ["End muster?", "End muster"];
    if (!(await confirmDropPoolMuster(name, a.pool_progress, title, label))) return;
  }
  if (a.kind === "target") {
    if (!a.any && (a.targets ?? []).length === 0) {
      toast("No target in range.", "error");
      return;
    }
    // Break ice with one target breaks it at once; with several, the plot is picked.
    if (a.cmd?.c === "break_ice" && a.targets.length === 1) return run(actionCommand(a, a.targets[0][0], a.targets[0][1]));
    setMode({ kind: "target", action: a });
    return;
  }
  await run(a.cmd);
}

/** A key press for the selection's actions (P6: Civ4's hotkeys, from the XML through
 *  `/api/data`): pressed just after the selection changed, it waits for the selection's own
 *  actions (P5 review: not the previous selection's), then runs the enabled action bound to the
 *  key with the highest hotkey priority (`hotkeys.js`). Resolves with whether one ran. */
export async function hotkeyEvent(ev) {
  const e = { code: ev.code, key: ev.key, shiftKey: ev.shiftKey, altKey: ev.altKey, ctrlKey: ev.ctrlKey, metaKey: ev.metaKey };
  for (let i = 0; i < 3 && S.sel && !reply() && groupPending; i++) await groupPending;
  const r = reply();
  if (!r?.actions) return false;
  const a = K.actionForKey(r.actions, e, S.data);
  if (!a) return false;
  await doAction(a);
  return true;
}

/** The selection's actions (the `group` reply held; none while it is on its way). */
export function currentActions() {
  return reply()?.actions ?? [];
}

/** Enters an interface mode, `{kind: "target", action}` (pick a plot for the action); null
 *  leaves it. */
export function setMode(m) {
  const was = mode;
  mode = m;
  // A placement's prompt stays up while its plot pick lasts.
  placeToast?.remove();
  placeToast = m?.place ? showPlacePrompt(m) : null;
  // A spell cast at a distance outlines the plots of its targets (`plots`).
  const targets = m?.kind === "target" ? (m.plots ?? (m.action.any ? null : m.action.targets)) : null;
  // The route-to mode's path preview is drawn in ochre (docs/ART.md 11.7).
  mapView?.setOverlay({ targets: targets ?? (m ? [] : null), routeTo: m?.kind === "target" && m.action.mode === "INTERFACEMODE_ROUTE_TO" });
  document.body.classList.toggle("picking", !!m);
  // What a click on the plot pointed at does has changed.
  if (was !== mode) rehover();
  emit("mode", m);
}

export function currentMode() {
  return mode;
}

/** Whether action `a` is the go-to interface mode (INTERFACEMODE_GO_TO: a `move`). */
export function isGoTo(a) {
  return a?.kind === "target" && a.mode === "INTERFACEMODE_GO_TO" && a.cmd?.c === "move";
}

/** Whether a click in interface mode `m` moves the selection to the plot clicked (go-to, route-to,
 *  an air strike or rebase: a move there), so that the way there is shown; not a spell's target, a
 *  bombardment's, or another screen's pick. */
function modeMoves(m) {
  const a = m.action;
  return !m.pick && !m.cast && (isGoTo(a) || ["INTERFACEMODE_ROUTE_TO", "INTERFACEMODE_AIRSTRIKE", "INTERFACEMODE_REBASE"].includes(a?.mode));
}

/** A plot picked in an interface mode. Go-to with Shift held adds a waypoint: C++ sends a
 *  go-to pick through `selectionListMove(pPlot, bAlt, bShift, bCtrl)`, which pushes
 *  MISSION_MOVE_TO with `bShift` as append (and keeps it through the DECLAREWARMOVE popup); the
 *  waypoints are held like Shift-right-click's and sent when Shift is released, and the mode
 *  stays on meanwhile so that more can be added (P6 review). */
async function pickPlot(x, y, ev) {
  const m = mode;
  // A pick for another screen (governors.js: the city of an empire order).
  if (m.pick) {
    setMode(null);
    return m.pick(x, y);
  }
  if (m.place) return pickPlace(m, x, y);
  if (m.cast) return pickCast(m, x, y);
  if (!S.sel) {
    setMode(null);
    return;
  }
  const a = m.action;
  if (!a.any && !(a.targets ?? []).some(([tx, ty]) => tx === x && ty === y)) {
    setMode(null);
    toast("Not a valid target.", "error");
    return;
  }
  if (ev?.shiftKey && isGoTo(a)) {
    m.waypoints = true;
    addWaypoint(x, y);
    return;
  }
  setMode(null);
  if (isGoTo(a)) await moveTo(x, y);
  else await run(actionCommand(a, x, y));
}

// ---------------------------------------------------------------------------------------------
// Spells cast at a distance (docs/CARDS.md, section 3)

/** The `cast_at` command of spell action `a` at target `t` (an entry of its `targets`). */
function castCommand(a, t) {
  return { ...a.cmd, target: t.target };
}

/** The distinct plots `[x, y]` of targets `targets` (those picked on the map). */
function targetPlots(targets) {
  const seen = new Set();
  const out = [];
  for (const t of targets) {
    if (!Array.isArray(t.at) || seen.has(`${t.at[0]},${t.at[1]}`)) continue;
    seen.add(`${t.at[0]},${t.at[1]}`);
    out.push([t.at[0], t.at[1]]);
  }
  return out;
}

/** Asks which of `targets` (`{target, label, info?}`) action `a` is cast at: a list of their names,
 *  each with its help when it is an info table's entry (a trait, a building, ...). Resolves with
 *  the target, or null. */
export function chooseTarget(a, targets, title = null) {
  const m = openModal({
    title: title ?? actionLabel(a),
    tag: "cast-target",
    wide: true,
    body: [
      h(
        "div.options",
        targets.map((t) => {
          const help = choiceHelp(t.info, t.label);
          return h(
            "button.option",
            { "data-target": JSON.stringify(t.target), tip: t.info ? infoTip(t.info[0], t.info[1]) : null, onclick: () => m.close(t) },
            h("span", t.label),
            help ? h("small", markup(help)) : null,
          );
        }),
      ),
    ],
    buttons: [{ label: "Cancel", value: null }],
  });
  return m.done;
}

/** Casts spell action `a`, one cast at a distance (`target_kind`, `targets`: the action carries
 *  its valid targets): a plot, city or unit is picked on the map, its plots outlined (`world`: a
 *  world action, picked without a selection); a player or one of the spell's options from a list.
 *  Options on plots (each carries `at`: Wellspring's plot and mana) are picked in two steps: the
 *  plot on the map, then the option there from a list. The cast is `cast_at` at the pick (a card
 *  spell then asks to confirm). */
export async function castTargeted(a, { world = false } = {}) {
  if (!a.enabled) return;
  const targets = a.targets ?? [];
  if (!targets.length) {
    toast(a.why ?? "No valid target now.", "error");
    return;
  }
  const onPlots = choicesOnPlots(a);
  if (a.target_kind === "player" || (a.target_kind === "choice" && !onPlots)) {
    const t = await chooseTarget(a, targets);
    if (t) await castAt(a, t);
    return;
  }
  setMode({ kind: "target", action: a, cast: true, world, plots: targetPlots(targets) });
  if (onPlots) toast(`${actionLabel(a)}: pick an outlined tile on the map, then its option. Esc cancels.`, "info", 6000);
  else if (world || !S.sel) toast(`${actionLabel(a)}: pick its target on the map (the outlined tiles). Esc cancels.`, "info", 6000);
}

/** Casts action `a` at target `t`; a target with a question (`confirm`: Name the Tithe's war) is
 *  asked about first, Cancel focused, and the cast then needs no other confirmation. */
async function castAt(a, t) {
  if (!t.confirm) return run(castCommand(a, t));
  const ok = await ask(t.confirm.title, t.confirm.text, [
    { label: t.confirm.ok, value: true, primary: true, danger: true },
    { label: "Cancel", value: null },
  ], { tag: "cast-confirm" });
  if (ok) await run({ ...castCommand(a, t), confirmed: true });
}

/** A plot picked for a spell cast at a distance: its target there (several there: which one). */
async function pickCast(m, x, y) {
  const here = (m.action.targets ?? []).filter((t) => Array.isArray(t.at) && t.at[0] === x && t.at[1] === y);
  setMode(null);
  if (!here.length) {
    toast("Not a valid target.", "error");
    return;
  }
  // An option on a plot (Wellspring's mana) is always chosen from the list, under the spell's name.
  const options = m.action.target_kind === "choice";
  const t = here.length === 1 && !options ? here[0] : await chooseTarget(m.action, here, options ? actionLabel(m.action) : `${actionLabel(m.action)}: which one?`);
  if (t) await castAt(m.action, t);
}

// ---------------------------------------------------------------------------------------------
// World spells the player places (`place_on_charge`: Wellspring; docs/HUMAN.md)

/** The prompt of the placement under way (a toast), or null. */
let placeToast = null;

/** The prompt of placement mode `m`, kept up until the pick ends. (Escape closes the pick; the
 *  turn does not end before the placement, docs/CARDS.md "World rituals".) */
function showPlacePrompt(m) {
  const a = m.action;
  const text = placePrompt(a, { completed: m.completed, touch: touchy() });
  return toastNode(h("div.toast.info.place-prompt", { role: "status" }, h("span", text)), 24 * 3600 * 1000);
}

/** Opens the placement of world action `a` (`a.place`: its cast pending): the map in plot pick,
 *  its valid plots marked, and the prompt (`completed`: its ritual completed). Escape closes it;
 *  the top bar's button and End turn open it again. */
export function openPlacement(a, { completed = false } = {}) {
  if (!a?.place) return;
  if (!a.enabled || !(a.targets ?? []).length) {
    toast(a.why ?? "No valid tile now.", "error");
    return;
  }
  // An empire's action, not a unit's: the selection is let go (the panel shows the prompt).
  if (S.sel) select([]);
  setMode({ kind: "target", action: a, cast: true, world: true, place: true, completed, plots: targetPlots(a.targets) });
}

/** A plot picked for a placement: its menu (`place_menu`), then the node placed (`place`). A plot
 *  that is not marked keeps the pick; the menu's Cancel goes back to it. */
async function pickPlace(m, x, y) {
  const a = m.action;
  if (!(a.targets ?? []).some((t) => Array.isArray(t.at) && t.at[0] === x && t.at[1] === y)) {
    toast("Not a marked tile.", "error");
    return;
  }
  setMode(null);
  let menu;
  try {
    menu = await api.query("place_menu", { spell: a.spell, x, y });
  } catch (e) {
    toast(errorText(e), "error");
    return;
  }
  const r = await choosePlacement(menu);
  if (r === "back") return openPlacement(a, { completed: m.completed });
  if (r) await run({ c: "place", spell: a.spell, target: r.target });
}

/** Shift was released (or the window lost the focus): the held waypoints are sent, and a go-to
 *  mode that added them ends. */
export function shiftReleased() {
  if (mode?.waypoints) setMode(null);
  // After the Shift right-clicks still being answered (`rightClick`'s battle check), so their
  // waypoints go with the others; the sends themselves are not waited for.
  let flushed;
  shiftChain = shiftChain.then(() => {
    flushed = flushWaypoints();
  });
  return shiftChain.then(() => flushed);
}

/** Merges the units here into one group (`join_group` of each into the first's). */
export async function groupAll() {
  if (!S.sel) return;
  const own = ownUnitsAt(S.sel.x, S.sel.y);
  if (!own.length) return;
  const head = S.sel.units.find((id) => own.some((u) => u.id === id)) ?? own[0].id;
  const headGroup = S.units.get(head)?.group;
  for (const u of own) {
    if (u.group !== headGroup) await run({ c: "join_group", unit: u.id, head }, { quiet: true });
  }
  select(own.map((u) => u.id));
}

/** Splits the selection: each selected unit its own group. */
export async function splitAll() {
  if (!S.sel) return;
  const ids = [...S.sel.units];
  if (!ids.length) return;
  for (const u of ids) await run({ c: "join_group", unit: u, head: null }, { quiet: true });
  select([ids[0]]);
}

// ---------------------------------------------------------------------------------------------
// Previews: the path and the attack odds under the mouse.

// `loaded`: the queries for the hovered plot have settled (answered or failed).
function clearPreview() {
  preview = { path: null, combat: null, plot: null, loaded: false };
  mapView?.setOverlay({ path: null, odds: null, plan: null, aiming: false });
  mapView?.setAim(null);
}

/** The preview of the plot pointed at made again, the pointer resting there: the selection was
 *  dropped, or the interface mode changed. */
function rehover() {
  const at = hover && mapView?.restingPlot();
  if (at) hoverAt(at.x, at.y);
  else clearPreview();
}

/** The plot under the mouse, or null. */
export function hoveredPlot() {
  return hover;
}

/** The mouse is over (x, y) (null: left the map). */
export function hoverAt(x, y) {
  hovers++;
  hover = x === null ? null : { x, y };
  // The preview is gone (the finger panned, tapped elsewhere): so is the move it offered.
  if (x === null) armed = null;
  clearTimeout(hoverTimer);
  preview = { path: null, combat: null, plot: null, loaded: false };
  // (The pointer keeps its shape until the path answers: no blink from plot to plot.)
  const aiming = !!hover && pathExpected(x, y);
  mapView.setOverlay({ path: null, odds: null, plan: null, aiming });
  if (!aiming) mapView.setAim(null);
  if (!hover) return;
  showTip();
  hoverTimer = setTimeout(() => loadPreview(x, y), 90);
}

async function loadPreview(x, y) {
  const n = hovers;
  const still = () => hovers === n;
  const sel = S.sel;
  // The path and the odds are the selection's: a reply that comes after it changed is dropped.
  const whose = () => (S.sel ? `${unitsKey(S.sel.units)}@${S.sel.x},${S.sel.y}` : "");
  const from = whose();
  const mine = () => still() && whose() === from && pathExpected(x, y);
  const jobs = [];
  if (S.status?.phase === "human" || S.status?.phase === "decision") {
    jobs.push(
      // (The selection: the odds of a lair or goody hut there are for its first unit.)
      api.query("plot", sel ? { x, y, units: sel.units } : { x, y }).then((r) => still() && (preview.plot = r)).catch(() => {}),
    );
  }
  if (pathExpected(x, y)) {
    jobs.push(
      api.query("path", { units: sel.units, x, y }).then((r) => {
        if (!mine()) return;
        preview.path = r;
        mapView.setOverlay({ path: r });
        mapView.setAim(!r?.ok ? "invalid" : r.attack || r.declare_war_team !== null ? "attack" : "move");
      }).catch(() => {}),
    );
    const foreign = unitsAt(x, y).some((u) => u.owner !== me()?.player);
    if (foreign) {
      jobs.push(
        api.query("combat", { units: sel.units, x, y }).then((r) => {
          if (!mine()) return;
          preview.combat = r;
          // The odds chip at the end of an attack path (permille; air strikes have none), and the
          // battle plan's disc beside it where there is a plan to open.
          const plan = attackPlot(x, y) && fightsNow(r) && planForce(sel, r) ? { x, y, open: () => planAttack(x, y).catch((e) => console.warn("battle plan:", e)) } : null;
          mapView.setOverlay({ odds: r?.valid && r.odds !== null && r.odds !== undefined ? r.odds : null, plan });
        }).catch(() => {}),
      );
    }
  }
  await Promise.all(jobs);
  if (!still()) return;
  preview.loaded = true;
  showTip();
}

/** A path preview is asked for (x, y): units selected that can move (`immobile`), the human's
 *  phase, another plot, no plot being picked for something else than a move (the condition under
 *  which loadPreview queries the path and the odds). */
function pathExpected(x, y) {
  return Boolean(S.sel && S.status?.phase === "human" && !(S.sel.x === x && S.sel.y === y) && !(mode && !modeMoves(mode)) && !immobile());
}

/** The force lines of the plot tooltip (stacks.js; the HD-2D stack tag's number and triangles):
 *  `Force: N.`, the total of the stack (`rows`: plot_tip.js unitRows, `{u, n, force}`), and for an
 *  enemy stack the strongest force of yours within range and the threat. What a force and a
 *  threat are is the keywords' reminder text, in the tooltip's side boxes (keywords.jsonc
 *  KEYWORD_FORCE, KEYWORD_THREAT; the Threat reminder's range and steps are stacks.js THREAT_RANGE
 *  and threatOf). [] for a stack without force. */
function forceLines(rows, x, y) {
  const total = rows.reduce((t, r) => t + r.force, 0);
  if (total <= 0) return [];
  const out = [h("div.tip-force", `Force: ${forceLabel(total)}.`)];
  const keys = ["KEYWORD_FORCE"];
  const forces = viewForces(S);
  const enemy = forces ? rows.filter((r) => forces.relation(r.u.owner) === "enemy").reduce((t, r) => t + r.force, 0) : 0;
  if (enemy > 0) {
    const t = forces.threat(x, y, enemy);
    if (t.against !== null) {
      out.push(h("div.tip-threat", `Your strongest force within ${THREAT_RANGE} tiles: ${forceLabel(t.against)}.`));
      const ratio = t.against > 0 ? `${forceLabel(enemy)} ÷ ${forceLabel(t.against)} = ${(enemy / t.against).toFixed(1)}` : `${forceLabel(enemy)} against 0`;
      out.push(h(`div.tip-threat${t.level >= 2 ? ".warn" : ""}`, `Threat: ${t.level} of 3 (${ratio}).`));
      keys.push("KEYWORD_THREAT");
    }
  }
  out.push(remindersNode(keywordReminders(keys)));
  return out.filter(Boolean);
}

/** Whether plot `p` (the plot query) has an improvement land units stand on in water (the Causeway). */
const landBridge = (p) => Boolean(info("ImprovementType", p.improvement)?.land_bridge);

/** The tooltip of the hovered plot: with units selected, first what happens if they go there (the
 *  path and the attack odds, once they arrive); then what the map arrays and the view say, and the
 *  plot query. */
function showTip() {
  if (!hover || !S.map) return mapView.hideTip();
  const { x, y } = hover;
  const i = plotIndex(S.map, x, y);
  if (i < 0) return mapView.hideTip();
  const m = S.map;
  const lines = actionLines(x, y);
  // A finger's move preview onto units of ours (`click`): the tap that would have selected them is
  // the move's first tap, so a button selects them. Under the move's own lines: a tooltip cut to its
  // room (map.js `placeTip`) loses its end.
  if (mapView?.touch && !mapView.pad && pathExpected(x, y) && ownUnitsAt(x, y).length) {
    lines.push(h("button.small.tip-select", { type: "button", onclick: () => selectAt(x, y) }, "Select these units"));
  }
  if (m.vis[i] === 0) {
    lines.push(h("div.tip-title", `(${x}, ${y}) unexplored`));
    return mapView.showTip(lines);
  }
  // Sea Ice (the Illians' Frozen Passage): named for itself, its rule from the plot query.
  const pq0 = preview.plot?.x === x && preview.plot?.y === y ? preview.plot : null;
  const iced = m.sea_ice?.[i] === 1;
  const terrain = iced ? (pq0?.sea_ice?.name ?? "Sea Ice") : dname("TerrainType", m.terrain[i]);
  const pt = tname("PlotType", m.plot_type[i]);
  const parts = [pt === "PLOT_PEAK" ? "Peak" : terrain];
  if (pt === "PLOT_HILLS") parts.push("Hills");
  if (m.feature[i] >= 0) parts.push(dname("FeatureType", m.feature[i]));
  lines.push(h("div.tip-title", parts.join(", "), h("span.dim", ` (${x}, ${y})${m.vis[i] === 1 ? " fogged" : ""}`)));
  const extra = [];
  // A unique improvement gets a block of its own below, with what it does.
  const imp = info("ImprovementType", m.improvement[i]);
  const unique = imp?.unique ? imp : null;
  // A sphere's mana on a plot of yours (docs/PORTING.md, "Mana needs no node"): whether it counts,
  // else the tech it waits for (the plot query's `mana_state`; the map's `mana_on` until it comes).
  if (m.bonus[i] >= 0) {
    const mine = m.owner[i] >= 0 && m.owner[i] === me()?.player && (info("BonusType", m.bonus[i])?.tech_free ?? null) !== null;
    const state = !mine ? null : pq0?.mana_state ?? (m.mana_on?.[i] === 1 ? "counts" : null);
    extra.push(state ? `${dname("BonusType", m.bonus[i])} (${state})` : dname("BonusType", m.bonus[i]));
  }
  // What the resource gives (its help: yields, happiness or health, what improves it).
  const bonusHelp = m.bonus[i] >= 0 ? effectsOf("BonusType", m.bonus[i]) : "";
  if (m.improvement[i] >= 0 && !unique) extra.push(dname("ImprovementType", m.improvement[i]));
  if (m.route[i] >= 0) extra.push(dname("RouteType", m.route[i]));
  if (m.river[i] > 0 && (m.river[i] & 3)) extra.push("River");
  if (extra.length) lines.push(h("div", extra.join(" · ")));
  // What a non-unique improvement with generated effects does (a den: its spawn, its clear gold).
  // (Not a Farm's or a Lumbermill's, which are yields alone: the plot's yields count them.)
  if (imp && !unique && imp.effects && !imp.irrigated_yields && !imp.river_yields) lines.push(h("div.tip-effects", markup(imp.effects)));
  if (bonusHelp) lines.push(h("div.tip-effects.tip-bonus", markup(bonusHelp)));
  // Their keywords' reminders in the side boxes (a lair's Band, a sphere's Mana).
  const reminders = [...(imp?.reminders ?? []), ...(bonusHelp ? info("BonusType", m.bonus[i])?.reminders ?? [] : [])];
  if (reminders.length) lines.push(remindersNode(reminders));
  if (iced && pq0?.sea_ice?.help) lines.push(h("div.tip-effects.tip-sea-ice", pq0.sea_ice.help));
  // The Rim's current (docs/NAVAL.md, 3.6).
  if (pq0?.rim) lines.push(h("div.tip-effects.tip-rim", pq0.rim));
  // A resource none of your landmasses holds (docs/NAVAL.md, 10; the plot query's `bonus_note`).
  const pq = preview.plot;
  if (pq && pq.x === x && pq.y === y && pq.bonus_note) lines.push(h("div.dim", pq.bonus_note));
  // What the terrain's own rules do (the cards' terrains: the Sky Falls' Crater).
  const terrainHelp = m.terrain[i] >= 0 ? effectsOf("TerrainType", m.terrain[i]) : "";
  if (terrainHelp) lines.push(h("div.tip-effects", markup(terrainHelp)));
  // Another player's land is named; yours is the normal case (the borders show it).
  if (m.owner[i] >= 0 && m.owner[i] !== me()?.player) lines.push(h("div.dim", `Owner: ${playerName(m.owner[i])}`));
  // Area effects over the plot and its tunnel (marks.js).
  for (const note of plotNotes(x, y)) lines.push(h("div", note));
  const p = preview.plot;
  // C++ plot help's line (the Ring of Carcer's).
  const minLevel = p && p.x === x && p.y === y && p.min_level > 0 ? h("div.warn", `Must be level ${p.min_level} to enter`) : null;
  if (unique) {
    lines.push(
      h(
        "div.tip-unique",
        h("div.tip-unique-name", dname("ImprovementType", m.improvement[i])),
        unique.effects ? h("div.tip-effects", markup(unique.effects)) : null,
        minLevel,
      ),
    );
  } else if (minLevel) lines.push(minLevel);
  // A lair or goody hut: the odds for the selection (view/explore.rs; the full table is in the
  // plot panel and on the Explore Lair action).
  if (p && p.x === x && p.y === y && p.explore) lines.push(h("div.tip-explore", markup(exploreShort(p.explore, dname))));
  if (p && p.x === x && p.y === y && p.yields) {
    const defense = tileDefense(p.defense, { water: pt === "PLOT_OCEAN", city: !!p.city, bridge: landBridge(p) });
    const words = `Yields ${p.yields[0]} food, ${p.yields[1]} production, ${p.yields[2]} commerce · defense ${defense.long} · move cost ${p.move_cost}`;
    lines.push(
      look.art || isoSkin()
        ? h(
            "div.tip-yields",
            p.yields.map((v, j) => h("span.yield-n", { title: dname("YieldType", j) }, uiIcon("yield", j, 8), String(v))),
            h("span.yield-n", uiIcon("icon", "defense", 8), defense.short),
            h("span.yield-n", uiIcon("icon", "moves", 8), String(p.move_cost)),
            h("span.sr", words),
          )
        : h("div", words),
    );
  }
  const city = cityAt(x, y);
  if (city) {
    lines.push(h("div.tip-city", `${city.capital ? "★ " : ""}${city.name}`, h("span.dim", ` (${playerName(city.owner)}${city.size !== null && city.size !== undefined ? `, size ${city.size}` : ""}${guardTipText(city)})`), city.besieged ? h("span.bad", " besieged") : null));
    // The Endless Winter's city (docs/ARMAGEDDON_ENDING.md): where it stands, the rule in the side box.
    if (city.winter) {
      lines.push(h("div.tip-winter", h("b", "❄ Endless Winter"), `: ${city.winter}`));
      lines.push(remindersNode(keywordReminders(["KEYWORD_ENDLESS_WINTER"])));
    }
    // The Wonder the city holds (docs/CARDS.md, section 1). A barbarian city that holds one (the
    // view's `stronghold`) names that keyword and its tier, which is the stronghold's (its
    // garrison), with the keyword's rule in the side box.
    if (city.wonder !== null && city.wonder !== undefined) {
      lines.push(h("div.tip-wonder", `✦ Wonder: ${dname("TechType", city.wonder)}`));
      const tier = city.wonder_band ? ` (tier ${["I", "II", "III"][Math.min(2, Math.max(0, city.wonder_band - 1))]})` : "";
      if (city.stronghold) {
        lines.push(h("div.tip-stronghold", h("span.kw", "Stronghold"), tier));
        lines.push(remindersNode(keywordReminders(["KEYWORD_STRONGHOLD"])));
      }
    }
    if (city.siege) lines.push(h(`div.tip-siege${city.siege.state === "starvation" ? ".bad" : ".warn"}`, `Siege turn ${city.siege.turn}. ${city.siege.text}`));
    // An enemy's capital of the war (docs/VASSALS.md, section 7): the hold towards its capitulation.
    if (city.hold) lines.push(h("div.tip-hold", `${city.hold.title}. ${city.hold.lines.join(" ")}`));
    // Raids (docs/RAIDS.md, section 8): contested, overrun or stripped (its text names the state).
    if (city.raid) lines.push(h(`div.tip-raid.${raidTone(city.raid)}`, city.raid.text));
    // A ritual under way (the view's `ritual`): its plot is seen by every player.
    if (city.ritual) lines.push(h("div.tip-ritual", `Ritual in progress: ${city.ritual}. This tile is revealed to all players.`));
    // The Sea layer (docs/NAVAL.md section 10): a port of yours names the range it gives.
    const port = mapView?.layer === "sea" ? portLine(city, me()?.sea_range) : null;
    if (port) lines.push(h("div.tip-sea", port));
    // Named seas (docs/NAVAL.md 10): a blockaded harbour, always; an open one on the Sea layer.
    if (city.harbour && (city.harbour.state === "blockaded" || mapView?.layer === "sea")) lines.push(h(`div.tip-sea${city.harbour.state === "blockaded" ? ".warn" : ""}`, city.harbour.text));
  }
  const units = unitsAt(x, y);
  if (units.length) {
    // The units once (plot_tip.js): each owner's on one wrapped line, alike units (owner, type,
    // name, level, health) as one entry with a count, the owner named only on a plot that is not
    // all yours, a level above 1 and health below 100% in parentheses. Their stats and promotions
    // are on the unit cards of the squad board (a click on a plot of another player's: the plot
    // panel's Squads…).
    const known = new Map((p && p.x === x && p.y === y ? (p.units ?? []) : []).map((u) => [u.id, u]));
    const rows = unitRows(units, known);
    const { groups, rest } = stackGroups(rows, { me: me()?.player, nameOf: unitLabel, ownerName: playerName });
    const named = (e) => [e.name, e.n > 1 ? ` ×${e.n}` : "", e.meta ? h("span.dim", ` (${e.meta})`) : null];
    for (const g of groups) {
      const label = g.label !== null ? h("span.dim", `${g.label}: `) : null;
      if (g.entries.length) lines.push(h("div.tip-units", label, g.entries.flatMap((e, j) => [j ? " · " : null, ...named(e)])));
      g.own.forEach(({ row: { u }, ...e }, j) =>
        lines.push(
          h(
            "div.tip-unit",
            // An owner with only units of their own lines: the label opens the first.
            !g.entries.length && j === 0 ? label : null,
            ...named(e),
            // A hero's Wounds (one for each time it died and returned).
            u.wounds ? h("div.warn", u.wounds.text) : null,
            // Trade (docs/TRADE.md 9): a caravan's route and what killing it brings.
            u.caravan ? h("div.tip-caravan", caravanTipLines(u).join(" ")) : null,
          ),
        ),
      );
    }
    if (rest) lines.push(h("div.dim", `and ${rest} more`));
    lines.push(...forceLines(rows, x, y));
    // Another player's stack: a click (A, with a controller) opens the tile panel, whose Squads…
    // shows its squads. Not said to a finger or a controller with units selected that can move:
    // the tap and A are their move there (`click`).
    const one = !!(mapView?.pad || mapView?.touch);
    if (units.some((u) => u.owner !== me()?.player) && !ownUnitsAt(x, y).length && !(one && S.sel && !immobile())) lines.push(h("div.dim.tip-squads-hint", `${mapView?.pad ? "A" : mapView?.touch ? "Tap" : "Click"}: Squads… in the tile panel`));
  }
  // The located messages of the latest turn here (combats, cities taken): what happened on
  // this plot while the AIs moved.
  const recent = (S.messages ?? []).filter((m) => Array.isArray(m.at) && m.at[0] === x && m.at[1] === y && m.t >= latestEventTurn());
  for (const m of recent.slice(-4)) lines.push(h(`div.tip-event.ev-${eventKind(m)}`, `${m.player !== null && m.player !== undefined ? `${playerName(m.player)}: ` : ""}${m.text}`));
  mapView.showTip(lines);
}

/** A small mouse with its right button lit: the button that sends the selection. */
function rightButton() {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  for (const [k, v] of Object.entries({ class: "mouse-right", viewBox: "0 0 12 16", role: "img", "aria-label": "Right-click" })) svg.setAttribute(k, v);
  for (const [cls, d] of [
    ["lit", "M6 1h.5A4.5 4.5 0 0 1 11 5.5V7H6z"],
    ["body", "M5.5 1h1A4.5 4.5 0 0 1 11 5.5v5A4.5 4.5 0 0 1 6.5 15h-1A4.5 4.5 0 0 1 1 10.5v-5A4.5 4.5 0 0 1 5.5 1zM6 1v6M1 7h10"],
  ]) {
    const p = document.createElementNS(ns, "path");
    p.setAttribute("class", cls);
    p.setAttribute("d", d);
    svg.append(p);
  }
  return svg;
}

/** The first lines of the plot tooltip with units selected: what happens if they go to (x, y).
 *  The path (or why there is none), the attack odds, the sieges it ends and the sea legs. Until the path query answers, a placeholder line holds the place, so the box does not
 *  jump when it arrives. */
function actionLines(x, y) {
  const out = [];
  const path = preview.path;
  if (!path && !preview.loaded && pathExpected(x, y)) out.push(h("div.tip-path.pending", "Move: …"));
  if (path && S.sel) {
    // An army held in an invested city (docs/SIEGES.md): it moves only to attack.
    if (!path.ok) out.push(h("div.warn.tip-held", path.held ?? (path.needs_sailing ? "Research Sailing to cross water in boats." : "No path")));
    else {
      const bits = [`${turns(path.turns)}`];
      if (path.attack) bits.push("attack");
      if (path.declare_war_team !== null) bits.push("declares war");
      if (path.approximate) bits.push("approximate");
      // (A mouse's button for it, drawn: not while a plot is picked, which that button cancels. With
      // a controller the legend says what A does; a finger taps the disc at the path's end.)
      out.push(h("div.tip-path", `Move: ${bits.join(", ")}`, mode || mapView.pad || mapView.touch ? null : rightButton()));
    }
  }
  const c = preview.combat;
  if (c?.valid) out.push(combatLines(c, { x, y }));
  if (path && S.sel) {
    // The sieges the move would end (docs/SIEGES.md).
    for (const siege of path.ends_sieges ?? []) out.push(h(`div.tip-siege${siege.starving ? ".bad" : ".warn"}`, siege.text));
    // The sea (docs/NAVAL.md section 10): where the path goes in boats, and out of range.
    for (const t of path.sea?.lines ?? []) out.push(h(`div.tip-sea${seaLineWarns(t) ? ".warn" : ""}`, t));
  }
  return out;
}

/** The first turn whose located messages are this turn's events: observed, the turn that just
 *  ended (the status's); in a human game, also the previous turn (the others moved then). */
export function latestEventTurn() {
  const t = S.status?.turn ?? 0;
  return observing() ? t : t - 1;
}

/** Labels of CombatDetails members (C++ `setCombatPlotHelp`). */
const MODIFIERS = {
  extra_combat_percent: "strength bonus",
  plot_defense_modifier: "terrain defence",
  fortify_modifier: "fortified",
  city_defense_modifier: "city defence",
  hills_attack_modifier: "hills attack",
  hills_defense_modifier: "hills defence",
  feature_attack_modifier: "feature attack",
  feature_defense_modifier: "feature defence",
  terrain_attack_modifier: "terrain attack",
  terrain_defense_modifier: "terrain defence (unit)",
  city_attack_modifier: "city attack",
  domain_defense_modifier: "domain defence",
  city_barbarian_defense_modifier: "city defence vs barbarians",
  class_defense_modifier: "vs unit class",
  class_attack_modifier: "vs unit class",
  combat_modifier_t: "combat modifier",
  combat_modifier_a: "combat modifier",
  domain_modifier_a: "domain",
  domain_modifier_t: "domain",
  animal_combat_modifier_a: "vs animals",
  animal_combat_modifier_t: "vs animals",
  animal_combat_modifier_ta: "animal",
  animal_combat_modifier_aa: "animal",
  barbarian_combat_modifier_tb: "barbarian",
  barbarian_combat_modifier_ab: "barbarian",
  river_attack_modifier: "across a river",
  amphib_attack_modifier: "amphibious",
  kamikaze_modifier: "kamikaze",
  // The sea (docs/NAVAL.md 3.4): a warship's wear.
  sea_wear: "wear at sea",
};

/** A side's combat modifiers as `[label, percent]` rows (`partsList`). */
function modifierList(d) {
  return Object.entries(MODIFIERS)
    .filter(([k]) => d?.[k])
    .map(([k, label]) => [label, d[k]]);
}

/** The attack preview of plot `at` ({x, y}): odds, strengths, the modifiers of both sides; under
 *  engagement combat the battle first. */
export function combatLines(c, at = null) {
  const pct = (v) => `${(v / 10).toFixed(1)}%`;
  const str = (v) => (v / 100).toFixed(2);
  const att = S.units.get(c.attacker);
  const box = h("div.tip-combat");
  if (c.engagement) {
    // Engagement combat: a battle of the units that can attack from here against the defenders
    // there (`on_arrival`: of the selected units that could fight there, once they are next to it
    // and can attack; the battle is fought with whoever stands there then); the engine's estimate
    // of it comes later (the duel's odds below are the strongest pair's, a rough guide).
    const foes = `${c.defenders} defender${c.defenders === 1 ? "" : "s"}`;
    if (c.on_arrival) {
      const next = !!(at && S.sel && S.map) && plotDistance(S.map, S.sel.x, S.sel.y, at.x, at.y) === 1;
      box.append(h("div.battle", `Battle ${next ? "once they can attack" : "on arrival"}: ${c.pool} of yours could fight, against ${foes}`));
    } else {
      box.append(h("div.battle", `Battle: ${c.pool} of yours can fight, against ${foes}`));
    }
    if (c.odds === undefined || c.odds === null) {
      for (const t of c.plunder ?? []) box.append(h("div.tip-plunder", t));
      if (c.declare_war_team !== null && c.declare_war_team !== undefined) box.append(h("div.warn", "Attacking declares war"));
      return box;
    }
  }
  box.append(h(`div.odds${c.odds !== null && c.odds < 500 ? ".bad" : ""}`, c.odds === null ? "Air strike" : `${c.engagement ? "Duel odds (strongest pair)" : "Odds"} ${pct(c.odds)}`, c.withdraw ? h("span.dim", ` · retreat ${pct(c.withdraw)}`) : null));
  box.append(h("div", `${att ? dname("UnitType", att.type) : "Attacker"} ${str(c.attacker_strength)} vs ${dname("UnitType", c.defender_type)} ${str(c.defender_strength)}`, h("span.dim", ` (${playerName(c.defender_owner)})`)));
  // The attacker is yours: its bonuses in green, the defender's in red.
  const mods = partsList([
    { head: "Attacker", rows: modifierList(c.attacker_details) },
    { head: "Defender", rows: modifierList(c.defender_details), sense: -1 },
  ], { unit: "%" });
  if (mods) box.append(h("div.mods", mods));
  // The sea (docs/NAVAL.md 3.2): a defender in boats has strength 1 and no modifier.
  if (c.defender_in_boats) box.append(h("div.dim", `Defender in boats: strength ${c.embarked_strength ?? 1}, no modifiers.`));
  // Trade (docs/TRADE.md 9): the caravans there, what killing them brings.
  for (const t of c.plunder ?? []) box.append(h("div.tip-plunder", t));
  if (c.declare_war_team !== null) box.append(h("div.warn", "Attacking declares war"));
  return box;
}

// ---------------------------------------------------------------------------------------------
// The panel

function syncOverlay() {
  mapView?.setOverlay({ sel: S.sel ? { x: S.sel.x, y: S.sel.y } : null, units: S.sel?.units ?? [] });
  syncReach();
}

/** The selection and view the map's reach was asked for (`units@view:turn`, "" for none). */
let reachKey = "";

/** Asks where the selection goes this turn (`reach` query) and hands it to the map
 *  (`overlay.reach`), once per selection and view: null with no selection of the viewer's, or
 *  when the query is refused; a reply for an older selection or view is dropped. */
function syncReach() {
  const mine = S.sel && !observing() && S.sel.units.every((id) => S.units.get(id)?.owner === me()?.player);
  const units = mine ? [...S.sel.units] : [];
  const at = units.length ? `${unitsKey(units)}@${S.sel.x},${S.sel.y}` : "";
  const key = at ? `${at}@${S.view?.view_version}:${S.view?.turn}` : "";
  if (key === reachKey) return;
  // The same units on the same plot keep their marks until the new view's reply (no blink).
  const same = at && reachKey.startsWith(`${at}@`);
  reachKey = key;
  if (!same) mapView?.setOverlay({ reach: null });
  if (!key) return;
  api.query("reach", { units }).then(
    (r) => {
      if (key !== reachKey) return;
      // (`x`, `y`: the selection's plot the reach was asked for; the map draws it only while the
      // selection stands there, so a game switched without a view change leaves no stale marks.)
      mapView?.setOverlay({ reach: Array.isArray(r?.plots) ? { plots: r.plots, attacks: r.attacks ?? [], x: S.sel?.x, y: S.sel?.y } : null });
    },
    () => key === reachKey && mapView?.setOverlay({ reach: null }),
  );
}

/** Re-reads the selection's actions (`group` query) and redraws the panel. Until the reply for
 *  newly selected units arrives the panel shows "…" and the hotkeys wait (a reply for the same
 *  units at an older view stays shown meanwhile). */
export async function refreshGroup() {
  if (!S.sel) {
    group = null;
    groupFor = "";
    groupKey = "";
    groupPending = null;
    renderPanel();
    return;
  }
  const units = [...S.sel.units];
  const uk = unitsKey(units);
  const key = `${uk}@${S.view?.view_version}:${S.view?.turn}`;
  if (key === groupKey && (groupPending || (group && groupFor === uk))) {
    renderPanel();
    return groupPending ?? undefined;
  }
  groupKey = key;
  if (groupFor !== uk) {
    group = null;
    groupFor = "";
  }
  renderPanel();
  const pending = (async () => {
    let r;
    try {
      r = await api.query("group", { units });
    } catch (e) {
      r = { error: errorText(e) };
    }
    if (key !== groupKey) return;
    group = r;
    groupFor = uk;
    groupPending = null;
    renderPanel();
  })();
  groupPending = pending;
  return pending;
}

function actionLabel(a) {
  switch (a.kind) {
    // Cleanse or Defile (docs/ARMAGEDDON_EVENTS.md).
    case "doom":
      return a.label;
    case "mission": {
      const m = tname("MissionType", a.mission);
      if (m === "MISSION_BUILD") return dname("BuildType", a.data1);
      if (m === "MISSION_FOUND" && a.outpost) return "Found outpost";
      if (m === "MISSION_SPREAD") return `Spread ${dname("ReligionType", a.data1)}`;
      if (m === "MISSION_JOIN") return `Join as ${dname("SpecialistType", a.data1)}`;
      if (m === "MISSION_CONSTRUCT") return `Build ${dname("BuildingType", a.data1)}`;
      if (m === "MISSION_LEAD") return `Lead ${dname("UnitType", S.units.get(a.data1)?.type)}`;
      if (m === "MISSION_DISCOVER") return "Add research to a technology";
      if (m === "MISSION_HURRY") return "Hurry production";
      if (m === "MISSION_TRADE") return "Trade mission";
      if (m === "MISSION_GREAT_WORK") return "Great work";
      if (m === "MISSION_GOLDEN_AGE") return "Start a golden age";
      return dname("MissionType", a.mission);
    }
    case "target":
      // (This game's own orders carry their label: Break ice.)
      return a.label ?? humanize(a.mode.replace(/^INTERFACEMODE_/, "MODE_"));
    case "command":
      return dname("CommandType", a.command);
    case "load":
      return "Load";
    case "automate":
      return AUTOMATE_LABELS[tname("AutomateType", a.automate)] ?? dname("AutomateType", a.automate);
    case "spell":
      return a.label ?? dname("SpellType", a.spell);
    case "promotion":
      return dname("PromotionType", a.promotion);
    case "army":
    case "trade":
      return a.label;
    case "upgrade": {
      const u = info("UnitType", a.unit);
      return `Upgrade: ${dname("UnitType", a.unit)} (${a.price ? `${a.price} gold` : "free"}${u ? `; ${ratingShort(u)}, ${u.moves} move${u.moves === 1 ? "" : "s"}` : ""})`;
    }
  }
  return a.kind;
}

function hotkeyOf(a) {
  return K.label(K.bindings(a, S.data)[0]);
}

const typeOf = (a) => (a.kind === "mission" ? tname("MissionType", a.mission) : a.kind === "command" || a.kind === "load" ? tname("CommandType", a.command) : "");
const GREAT_PERSON = ["MISSION_JOIN", "MISSION_CONSTRUCT", "MISSION_DISCOVER", "MISSION_HURRY", "MISSION_TRADE", "MISSION_GREAT_WORK", "MISSION_GOLDEN_AGE", "MISSION_LEAD", "MISSION_INFILTRATE"];
const RELIGION = ["MISSION_SPREAD", "MISSION_SPREAD_CORPORATION"];
const CARGO = ["COMMAND_LOAD", "COMMAND_LOAD_UNIT", "COMMAND_UNLOAD", "COMMAND_UNLOAD_ALL"];
/** The automate buttons (Civ4's TXT_KEY_ACTION_AUTOMATE_*, not in FfH's text files). */
const AUTOMATE_LABELS = {
  AUTOMATE_BUILD: "Automate: improve all cities",
  AUTOMATE_NETWORK: "Automate: build the trade network",
  AUTOMATE_CITY: "Automate: improve this city",
  AUTOMATE_EXPLORE: "Explore (automated)",
  AUTOMATE_RELIGION: "Automate: spread the religion",
};

/** The actions panel's sections; each lists its actions in the action list's order
 *  (`iOrderPriority`, C++ `SetGlobalActionInfo`), but for Delete (`sectionActions`). */
const SECTIONS = [
  ["Orders", (a) => (a.kind === "mission" && ![...GREAT_PERSON, ...RELIGION, "MISSION_BUILD"].includes(typeOf(a))) || a.kind === "target" || a.kind === "doom" || (a.kind === "command" && !CARGO.includes(typeOf(a)))],
  ["Build", (a) => typeOf(a) === "MISSION_BUILD"],
  ["Great person", (a) => GREAT_PERSON.includes(typeOf(a))],
  ["Religion", (a) => RELIGION.includes(typeOf(a))],
  ["Cargo", (a) => a.kind === "load" || CARGO.includes(typeOf(a))],
  ["Army", (a) => a.kind === "army"],
  ["Trade", (a) => a.kind === "trade"],
  ["Automation", (a) => a.kind === "automate"],
  ["Spells", (a) => a.kind === "spell"],
  ["Upgrades", (a) => a.kind === "upgrade"],
];

/** Deleting units: a danger button (docs/ART.md 11.4: delete, raze, declare war). */
const isDelete = (a) => a.kind === "command" && tname("CommandType", a.command) === "COMMAND_DELETE";

/** The actions of a section (`test`) in the action list's order, except that Delete goes last:
 *  its order priority puts it first, under the pointer or the finger that meant another order. */
function sectionActions(actions, test) {
  const list = K.sortActions(actions.filter(test), S.data);
  return [...list.filter((a) => !isDelete(a)), ...list.filter(isDelete)];
}

/** An action's help text (markup): a spell's, a promotion's, a build's or a mission's; first, for
 *  a disabled action of any kind that says why (`why`: a card's missing needs, no valid target, a
 *  refused Raid order), the reason; then, for an order that declares war
 *  (`war`: a Pillage or a Bombard in a raid war, docs/RAIDS.md 13.14), its line (`help`) as a
 *  warning. */
function helpOf(a) {
  const why = !a.enabled && a.why ? `[COLOR_NEGATIVE_TEXT]${a.why}[COLOR_REVERT]` : "";
  const war = declaresWar(a) ? `[COLOR_WARNING_TEXT]${a.help}[COLOR_REVERT]` : "";
  return [why, war, ownHelp(a)].filter(Boolean).join("[NEWLINE]");
}

/** The reminder boxes of the keywords a spell's help marks (`[KW=..]`: Rantine's
 *  Stronghold) or a promotion's (the Breacher's Cleave), from the data's `reminders` of the entry;
 *  the tooltip's side boxes. Null for any other kind. */
const actionReminders = (a) =>
  a.kind === "spell" ? remindersNode(info("SpellType", a.spell)?.reminders) : a.kind === "promotion" ? remindersNode(info("PromotionType", a.promotion)?.reminders) : a.kind === "doom" ? remindersNode(a.reminders) : null;

/** Whether order `a` declares war (`war`: the team; `help`: `Declares war on the Bannor.`). */
const declaresWar = (a) => a.war !== undefined && a.war !== null && !!a.help;

/** An action's own help text (markup), without its reason. */
function ownHelp(a) {
  // A spell's, promotion's and upgrade's help: the data's `effects` (the server's help texts).
  if (a.kind === "spell") {
    // For the Discover action the card's own help (what it is and gives).
    const card = a.card !== undefined && a.card !== null ? effectsOf("TechType", a.card) : "";
    // Explore Lair: the odds for the selected units (view/explore.rs).
    const explore = a.explore ? exploreFull(a.explore, dname) : "";
    // Bind or Release a bound summon (docs/ENGAGEMENTS.md, "Summons"): its line first.
    return [a.bind ?? "", card, pricedHelp(effectsOf("SpellType", a.spell) || a.help || "", a.price), explore].filter(Boolean).join("[NEWLINE]");
  }
  if (a.kind === "promotion") return effectsOf("PromotionType", a.promotion);
  if (a.kind === "upgrade") return effectsOf("UnitType", a.unit);
  if (a.kind === "army" || a.kind === "trade") return a.help ?? "";
  if (a.kind === "mission" && tname("MissionType", a.mission) === "MISSION_BUILD") return info("BuildType", a.data1)?.help ?? "";
  if (a.kind === "mission") return (declaresWar(a) ? null : a.help) ?? info("MissionType", a.mission)?.help ?? "";
  if (a.kind === "command") return info("CommandType", a.command)?.help ?? "";
  // (This game's own orders carry their help: Break ice.)
  if (a.kind === "target" || a.kind === "doom") return (a.help ?? "").replaceAll("\n", "[NEWLINE]");
  return "";
}

const actionType = (a) =>
  a.kind === "mission" ? tname("MissionType", a.mission) : a.kind === "target" ? a.mode : a.kind === "command" || a.kind === "load" ? tname("CommandType", a.command) : a.kind === "automate" ? tname("AutomateType", a.automate) : a.kind === "spell" ? tname("SpellType", a.spell) : a.kind === "promotion" ? tname("PromotionType", a.promotion) : a.kind === "upgrade" ? tname("UnitType", a.unit) : a.kind === "army" ? a.army : a.kind === "trade" ? `trade_${a.trade}` : a.kind === "doom" ? a.doom : "";

/** The kinds the isometric card lists as labelled buttons rather than icon tiles (their icons
 *  would all look alike), with the icon each label carries. */
const LISTED = ["spell", "promotion", "upgrade", "army", "trade", "doom"];
const ARMY_ICONS = { form: "units", split: "units", join: "units", absorb: "units", garrison: "defense", disband: "disband", upgrade: "upgrade", raid: "plunder", stop_raid: "cancel", escort_caravan: "commerce", stop_escort: "cancel", muster: "production", end_muster: "cancel", commission: "civics", decommission: "cancel" };
const listedIcon = (a) => (a.kind === "spell" ? spellIconName(a.spell) : a.kind === "promotion" ? "promote" : a.kind === "army" ? (ARMY_ICONS[a.army] ?? "units") : a.kind === "trade" ? "commerce" : a.kind === "doom" ? (a.doom === "defile" ? "plunder" : "heal") : "upgrade");

/** Whether the card lists action `a` as a labelled button: spells, promotions, upgrades and army
 *  actions, and on
 *  a touch screen every order (a finger cannot point at a tile to read what it does). */
const listedAction = (a) => LISTED.includes(a.kind) || coarse();

function actionButton(a) {
  const key = hotkeyOf(a);
  // (A disabled order that says why shows the reason as its tooltip, whatever its kind; so does
  // an order that declares war, its line.)
  const help = LISTED.includes(a.kind) || (!a.enabled && a.why) || declaresWar(a) ? helpOf(a) : "";
  // A build's turns, and its gold cost when it has one.
  const extra = a.turns !== undefined ? ` (${turns(a.turns)}${a.cost > 0 ? `, ${a.cost} gold` : ""})` : "";
  if (isoSkin()) return isoAction(a, key, extra);
  const btn = h(
    `button.action${isDelete(a) ? ".danger" : ""}`,
    {
      disabled: !a.enabled,
      "data-kind": a.kind,
      "data-type": actionType(a),
      // The help as a rich tooltip (its bullets and colours kept), else the key as the title.
      title: help ? null : key ? `[${key}]` : null,
      tip: a.kind === "upgrade" ? upgradeTip(a, actionLabel(a) + extra, key) : help ? [h("div.tip-title", actionLabel(a), key ? h("kbd", key) : null), h("div.tip-effects", markup(help)), calcTip(a.calc), actionReminders(a)] : null,
      onclick: () => doAction(a),
    },
    a.kind === "promotion" ? promotionIcon(a.promotion, { u: 1 }) : null,
    actionLabel(a) + extra,
    key ? h("kbd", key) : null,
  );
  return btn;
}

/** An upgrade order's tooltip: the Unit Card of the type it upgrades to, with the reason it cannot
 *  be done now (`why`) and its calculation under it, and the order (`label`, `key`) as its hint. */
function upgradeTip(a, label, key) {
  const why = !a.enabled && a.why ? h("div.tip-requires", markup(a.why)) : null;
  const retrain = a.retrain ? h("div.tip-effects", "Incompatible training will be replaced. Choose again after upgrading.") : null;
  const extra = [why, retrain, calcTip(a.calc)].filter(Boolean);
  return infoTip("UnitType", a.unit, { hint: key ? `${label} [${key}]` : label, extra: extra.length ? extra : null });
}

/** The isometric card's action: an icon tile (or, for spells, promotions and upgrades, a
 *  labelled button) whose description (name, key and help) the card's description box shows
 *  while it is pointed at or focused. A labelled button's help (what the spell, the promotion, the
 *  unit upgraded to does: many lines) is a rich tooltip instead: in the box, which is as large as
 *  its largest description, it would push the labelled buttons out of the card. */
function isoAction(a, key, extra) {
  const listed = listedAction(a);
  const hd2d = hd2dSkin();
  const foundCity = hd2d && actionType(a) === "MISSION_FOUND" && !a.outpost;
  const label = (foundCity ? "Found City" : actionLabel(a)) + extra;
  const help = helpOf(a);
  // A finger cannot point at an order to read it: on a touch screen the orders say what they are.
  // (A disabled order that says why: the reason alone, as the card's box holds two lines.)
  const boxHelp = !a.enabled && a.why ? `[COLOR_NEGATIVE_TEXT]${a.why}[COLOR_REVERT]` : help;
  if (!coarse() && !hd2d) descs.set(a, description(a, label, key, listed ? "" : boxHelp));
  const show = () => describe(a);
  const tileTip =
    hd2d && !listed
      ? () =>
          [
            h("div.tip-title", label, key ? h("kbd", key) : null, a.enabled ? null : h("span.dim", " (not now)")),
            !a.enabled && a.why ? h("div.tip-requires", markup(a.why)) : null,
            help && (a.enabled || !a.why) ? h("div.tip-effects", markup(help)) : null,
            calcTip(a.calc),
          ].filter(Boolean)
      : null;
  const tip =
    listed && a.kind === "upgrade"
      ? upgradeTip(a, label, key)
      : listed && help
        ? [h("div.tip-title", label, key ? h("kbd", key) : null), h("div.tip-effects", markup(help)), calcTip(a.calc), actionReminders(a)]
        : tileTip;
  return h(
    `button.action${listed ? ".listed" : ".tile"}${isDelete(a) ? ".danger" : ""}${foundCity ? ".found-city" : ""}`,
    {
      disabled: !a.enabled,
      "data-kind": a.kind,
      "data-type": actionType(a),
      title: tip ? null : `${label}${key ? ` [${key}]` : ""}`,
      // (A calculation, `calc`: the Raid order's take, under the help.)
      tip,
      "aria-label": label,
      onclick: () => doAction(a),
      onmouseenter: hd2d ? null : show,
      onfocus: hd2d ? null : show,
      onmouseleave: hd2d ? null : () => describe(null),
      onblur: hd2d ? null : () => describe(null),
    },
    !listed ? actionIcon(a, 40) : LISTED.includes(a.kind) ? isoIcon(listedIcon(a), { px: 16 }) : actionIcon(a, 32),
    listed || foundCity ? h("span", label) : null,
    !listed && key ? h("kbd", key) : null,
  );
}

/** The card's description box shows the action pointed at (its name, key, turns and help), else
 *  the selection's state (its first child). It holds them all from the start, stacked in one
 *  cell (iso.css), so it is as large as the largest and pointing at an order moves nothing in
 *  the card. `descs`: each action's description, made by `isoAction` as the card is built. */
const descs = new Map();

function description(a, label, key, help) {
  return h(
    "div.iso-desc-one",
    h("div.iso-desc-title", label, key ? h("kbd", key) : null, a.enabled ? null : h("span.dim", " (not now)")),
    help ? h(!a.enabled && a.why ? "div.iso-desc-text.why" : "div.iso-desc-text", markup(help)) : null,
  );
}

/** Shows action `a`'s description in the card's box (null: the selection's state). */
function describe(a) {
  const box = panel?.querySelector(".iso-desc");
  if (!box) return;
  const shown = (a && descs.get(a)) || box.firstElementChild;
  for (const c of box.children) c.classList.toggle("shown", c === shown);
}

/** A great person's card (docs/CARDS.md) as a badge: its name, its help in the tooltip. */
function cardBadge(u) {
  if (u.card === null || u.card === undefined) return null;
  return h("span.badge.card", { tip: infoTip("TechType", u.card, { title: `Card: ${dname("TechType", u.card)}` }) }, `card: ${dname("TechType", u.card)}`);
}

/** A caster's bound summon (docs/ENGAGEMENTS.md, "Summons"; the view's `summon`): its unit and
 *  count, "fallen" until the owner's next turn; its tooltip the summon spell's help. */
function summonBadge(u, prefix = "summon: ") {
  const s = u.summon;
  if (!s) return null;
  const n = s.n > 1 ? ` ×${s.n}` : "";
  const what = s.type !== null && s.type !== undefined ? dname("UnitType", s.type) : dname("SpellType", s.spell);
  const text = `${prefix}${what}${n}${s.lost ? " (fallen)" : ""}`;
  const title = `${what}${n}. ${s.lost ? "Fallen. Returns at the start of your next turn." : "Each attack by this caster commands all surviving bound summons."}`;
  return h(s.lost ? "span.badge.summon.warn" : "span.badge.summon", { tip: infoTip("SpellType", s.spell, { title }) }, text);
}

/** The promotions with Wounded first (a hero's long row of seals may not all show). */
function woundsFirst(promotions) {
  const w = tidx("PromotionType", "PROMOTION_WOUNDED");
  return [...promotions.filter((p) => p === w), ...promotions.filter((p) => p !== w)];
}

/** Promotion `p`'s seal for unit `u` (its tooltip the promotion's help); Wounded carries the
 *  unit's count of Wounds (each counts: ffh-core's unit/fallen.rs). */
function sealEl(p, u, size) {
  const n = p === tidx("PromotionType", "PROMOTION_WOUNDED") ? u?.wounds?.n ?? 0 : 0;
  return h("span.seal", { "data-promotion": p, tip: infoTip("PromotionType", p) }, promotionIcon(p, { u: size }), n > 1 ? h("b.seal-count", `×${n}`) : null);
}

/** The card the lead unit holds, for the panel (the `group` query's `card_detail`): its name, suit
 *  and band, its needs with the ones the team knows, and whether it can be discovered now (else
 *  why not); its help in the tooltip. Null without a card. */
function cardLine(u) {
  const c = u?.card_detail;
  if (!c) return null;
  const need = (n) => `${dname("TechType", n.tech)} (${n.known ? "known" : "not known"})`;
  const needs = [
    c.needs?.length ? c.needs.map(need).join(", ") : null,
    c.needs_one_of?.length ? `one of ${c.needs_one_of.map(need).join(", ")}` : null,
  ].filter(Boolean);
  const e = info("TechType", c.tech);
  const suit = c.suit !== null && c.suit !== undefined ? dname("UnitClassType", c.suit).replace(/^Great /, "") : null;
  const band = c.band !== null && c.band !== undefined ? ["I", "II", "III"][Math.min(2, c.band)] : null;
  // The needs line says what is missing; another reason (the team knows the card) gets a line.
  const missing = (c.needs ?? []).some((n) => !n.known) || ((c.needs_one_of ?? []).length > 0 && !c.needs_one_of.some((n) => n.known));
  return h(
    "div.card-line",
    { tip: infoTip("TechType", c.tech, { title: `Card: ${dname("TechType", c.tech)}`, hint: c.discoverable ? "Discover it with the great person's Discover action." : c.why }) },
    h("b", `Card: ${dname("TechType", c.tech)}`),
    suit || band ? h("span.dim", ` (${[suit, band ? `band ${band}` : null].filter(Boolean).join(", ")})`) : null,
    needs.length ? h(`div.small${missing ? ".warn" : ""}`, `Needs: ${needs.join("; ")}`) : null,
    c.discoverable ? h("div.small.good", "Can be discovered now.") : !missing && c.why ? h("div.small.warn", c.why) : null,
    e?.help && !isoSkin() ? h("div.small.dim", markup(e.help)) : null,
  );
}

/** "automated" (the AI moves the unit's group: Stop automation gives it back) or "AI control"
 *  (an FfH AI-controlled unit, e.g. enraged), else null. */
function automationBadge(u) {
  const grp = u.group !== null && u.group !== undefined ? S.groups.get(u.group) : null;
  if (!grp) return null;
  if (grp.automated !== null && grp.automated !== undefined) {
    const label = AUTOMATE_LABELS[tname("AutomateType", grp.automated)] ?? "Automated";
    // A worker under a governed civic (docs/EMPIRE.md, section 6): the rule, not Stop automation.
    const how = grp.automation_locked ?? "Stop automation to take it back.";
    return h("span.badge.auto", { title: `${label}: the AI moves this unit. ${how}` }, "automated");
  }
  return grp.ai_control ? h("span.badge.auto", { title: "AI-controlled (FfH): the AI moves this unit" }, "AI control") : null;
}

/** This game's armies (docs/ARMIES.md): the army in the view's `armies`, or null. */
export function armyById(id) {
  return id === null || id === undefined ? null : (S.view?.armies ?? []).find((a) => a.id === id) ?? null;
}

/** Whether unit `u`'s group is an army (Military State): the game forms its squads. */
const inArmy = (u) => !!armyById(u.army)?.commissioned;

/** The unit's group or army (its name), "garrison", or "waypoint" (on
 *  its way to a city's waypoint: in no army and no garrison); null without armies or for a unit
 *  outside them (heroes, summons, animals, ships, workers). */
function armyBadge(u) {
  // A city guard (docs/SIEGES.md): its body is its city's guard squad.
  if (u.guard) {
    const c = cityAt(u.x, u.y);
    return h("span.badge.guard", { title: c ? `${c.name} guards` : "City guards" }, "guard");
  }
  if (u.waypoint) return h("span.badge.waypoint", { title: `Waypoint: ${u.waypoint}` }, "waypoint");
  const a = armyById(u.army);
  if (a) return h("span.badge.army", { title: a.commissioned ? `${a.name} (army)` : a.name }, a.name);
  if (u.garrison !== null && u.garrison !== undefined) return h("span.badge.garrison", { title: `In the garrison of ${S.cities.get(u.garrison)?.name ?? "the city"}` }, "garrison");
  return null;
}

/** The strip selects a whole command. Its card shows the members, and Roster
 *  keeps individual selection, promotions and split selections available. */
function namedCommands(units) {
  const groups = commandGroups(units);
  const order = { army: 0, hero: 1, garrison: 2, guards: 3, type: 4, cargo: 5 };
  for (const g of groups) {
    const u = g.lead;
    const name = g.kind === "type" ? dname("UnitType", u.type) : unitLabel(u);
    const army = g.kind === "army" ? armyById(g.id) : null;
    const city = cityAt(u.x, u.y)?.name;
    g.label = g.kind === "army" ? army?.name ?? "Group"
      : g.kind === "hero" ? name
      : g.kind === "garrison" ? "Garrison"
      : g.kind === "guards" ? "Guards"
      : g.kind === "cargo" ? "Cargo"
      : name === "Worker" && g.units.length > 1 ? "Workers" : name;
    g.title = city && (g.kind === "guards" || g.kind === "garrison") ? `${city} ${g.label.toLowerCase()}` : g.label;
    g.order = army?.commissioned ? -1 : order[g.kind];
  }
  return groups.sort((a, b) => a.order - b.order || a.label.localeCompare(b.label, "en", { numeric: true }));
}

function commandButton(group, selected) {
  const { units, lead, label, title } = group;
  const n = units.length;
  const marked = units.filter((u) => selected.has(u.id)).length;
  const hurt = units.filter((u) => u.hp < u.max_hp).length;
  const movable = units.filter((u) => u.moves > 0).length;
  const count = `${n} ${n === 1 ? "unit" : "units"}`;
  const force = stackForce(units);
  const summary = [count, force ? `Force ${forceLabel(force)}` : "", hurt ? `${hurt} wounded` : ""].filter(Boolean).join(" · ");
  const pick = (ev) => select(commandSelection(S.sel.units, units, ev.ctrlKey || ev.metaKey));
  const button = h(
    "button.command-group",
    {
      "data-command": group.key,
      class: [group.kind, marked ? (marked === n ? "selected" : "partial") : ""].join(" "),
      "aria-pressed": marked === n ? "true" : marked ? "mixed" : "false",
      "aria-label": `${title}, ${summary}`,
      tip: () => [title, h("div", summary), marked && marked < n ? h("div", `${marked} selected`) : null],
      onclick: pick,
    },
    h("span.command-art",
      unitFigure(lead.type, lead.owner, 36, 42, lead.look) ?? unitIcon(lead.type, ownerLook(lead.owner)),
      h("span.command-count", String(n)),
      group.kind !== "guards" ? h(`span.chip-moves.${!movable ? "spent" : movable < n ? "part" : "full"}`) : null,
    ),
    h("span.command-name", group.kind === "hero" && label.length > 10 ? label.split(" ")[0] : label),
  );
  return unitTile(button, pickToggle(title, marked === n, pick));
}

/** Tile `el` with its corner buttons over it (a waiting promotion's, `pickToggle`'s); `el` itself
 *  without any. */
function unitTile(el, ...corners) {
  return corners.some(Boolean) ? h("span.unit-tile", el, corners) : el;
}

/** What a Ctrl-click on a tile does, as a button in its corner: "+" adds `name` to the selection,
 *  "−" (`selected`) takes it out. `pick(ev)` is the tile's own click handler, called with Ctrl.
 *  It shows while the tile is hovered or has the keyboard's focus, and on every tile while Ctrl is
 *  held (style.css `.pick-toggle`). None on a touch screen. */
function pickToggle(name, selected, pick) {
  if (touchy()) return null;
  return h(
    "button.pick-toggle",
    {
      "data-pick": selected ? "remove" : "add",
      "aria-label": selected ? `Take ${name} out of the selection` : `Add ${name} to the selection`,
      title: selected ? "Take out of the selection" : "Add to the selection",
      onclick: (ev) => {
        ev.stopPropagation();
        pick({ ctrlKey: true });
      },
      // The map binds these keys (as on the force's members, `commandSummary`).
      onkeydown: (ev) => {
        if (ev.key === "Enter" || ev.key === " " || ev.key === "Tab") ev.stopPropagation();
      },
    },
    selected ? "−" : "+",
  );
}

/** Marks (or clears, `on` false) the chips of `chip`'s strip that a click on it selects: unit `u`'s
 *  group. */
function showWouldPick(chip, u, on) {
  const ids = new Set(on ? groupUnits(u.group) : []);
  for (const el of chip.closest(".iso-strip")?.querySelectorAll(".unit-chip[data-unit]") ?? []) el.classList.toggle("would-pick", ids.has(Number(el.dataset.unit)));
}

/** Show every member of the selection, including soldiers outside the current
 *  battle line. Portraits inspect individuals without changing who gets orders. */
function commandSummary(units) {
  const force = stackForce(units);
  const healthy = units.filter((u) => u.hp >= u.max_hp).length;
  const left = Math.min(...units.map((u) => u.moves ?? 0));
  const line = (icon, label, value) =>
    h("div.command-stat", { title: label }, isoIcon(icon, { px: 18 }), h("span.label", label), h("b", value));
  return h("div.iso-gallery.command-summary",
    h("div.command-members", {
      role: "group", "aria-label": "Inspect selected units",
      // Use native button navigation and activation here. The map binds
      // these keys to cycling groups, skipping orders and ending the turn.
      onkeydown: (ev) => {
        if (ev.key === "Tab" || (!ev.shiftKey && (ev.key === "Enter" || ev.key === " "))) ev.stopPropagation();
      },
    }, units.map((u) => unitChip(u, { portrait: true, inspectOnly: true, px: 35 }))),
    h("div.command-stats",
      force ? line("strength", "Force", forceLabel(force)) : null,
      units.every((u) => u.guard) ? null : line("moves", "Moves left", moves(left)),
      line("hp", "Healthy", `${healthy}/${units.length}`),
    ),
  );
}

function openRoster(units) {
  const selected = new Set(S.sel.units);
  const choose = (members, ev) => {
    m.close(null);
    select(commandSelection(selected, members, ev.ctrlKey || ev.metaKey));
  };
  const m = openModal({
    title: `Roster · ${units.length} units`, tag: "roster", wide: true,
    buttons: [{ label: "Close", value: null }],
  });
  const redraw = () => {
    if (m.closed) return;
    const groups = namedCommands(units.map((u) => S.units.get(u.id)).filter(Boolean));
    m.setBody(h("div.command-roster",
      groups.map((group) => h("section.roster-group",
        h("button.link.roster-title", { onclick: (ev) => choose(group.units, ev) }, `${group.title} · ${group.units.length}`),
        h("div.roster-members", group.units.map((u) => {
          const name = unitLabel(u);
          return h("div.roster-member", { class: selected.has(u.id) ? "selected" : "", "data-unit": u.id },
            h("button.roster-pick", {
              "aria-pressed": String(selected.has(u.id)),
              tip: () => shortTip(u),
              onclick: (ev) => choose([u], ev),
            },
              unitFigure(u.type, u.owner, 34, 34, u.look) ?? unitIcon(u.type, ownerLook(u.owner)),
              h("span", h("b", name), h("small", `Level ${u.level ?? 1} · ${u.hp}/${u.max_hp} HP`)),
            ),
            pickToggle(name, selected.has(u.id), (ev) => choose([u], ev)),
            promotionBadge(u, redraw),
            h("button.roster-info", { "aria-label": `Inspect ${name}`, title: "Unit card", onclick: () => openUnitCard(u.id, redraw) }, "i"),
          );
        })),
      )),
    ));
  };
  redraw();
}

/** A squad's number is useful only where the player can arrange it: not in an army. */
function squadBadge(u) {
  if (!u.squad || u.squad.dealt) return null;
  if (u.squad.hero != null) {
    const hero = S.units.get(u.squad.hero);
    return h("span.badge.squad", hero ? dname("UnitType", hero.type) : "Hero squad");
  }
  return h("span.badge.squad", { title: `${squadName(u.squad)}: ${u.squad.auto ? "Auto" : "Hand-set"}` }, roman(u.squad.num));
}

/** Squads: the squad board of a plot in a dialog (the `group` query's `squads`), re-read after each
 *  change. `of`: units on it, `{units, x, y}` (the selection's). */
export async function openSquads(of = S.sel) {
  if (!of) return;
  let units = [...of.units];
  const { x, y } = of;
  const active = !!me()?.military_state && selectedCommand(commandGroups(ownUnitsAt(x, y)), units);
  const m = openModal({ title: "Squads", tag: "squads", wide: true, body: [h("p.dim", "…")], buttons: [{ label: "Close", value: null }], help: "squads", onEscape: () => putDown(m.el) });
  const load = async () => {
    let r;
    try {
      r = await api.query("group", { units });
    } catch (e) {
      if (!m.closed) m.setBody(h("p.warn", errorText(e)));
      return;
    }
    if (m.closed) return;
    const details = new Map((r.units ?? []).map((u) => [u.id, u]));
    const unitOf = (id) => (S.units.get(id) || details.get(id) ? { ...(S.units.get(id) ?? {}), ...(details.get(id) ?? {}) } : null);
    const roster = boardUnits(ownUnitsAt(x, y), r.squads);
    const army = roster.some(inArmy);
    const recruits = army ? namedCommands(escortCandidates(roster).filter(inArmy)) : [];
    // Keep the selection on the same command while its head count changes. If
    // the last member joined a hero, follow them into the new formation.
    if (active && S.sel?.x === x && S.sel.y === y && unitsKey(units) === unitsKey(S.sel.units)) {
      const groups = commandGroups(roster);
      const now = groups.find((g) => g.key === active.key) ?? groups.find((g) => g.units.some((u) => u.id === active.lead.id));
      const next = now?.units.map((u) => u.id);
      if (next && unitsKey(units) !== unitsKey(next)) {
        units = next;
        select(units);
      }
    }
    m.setBody(r.squads?.length ? squadBoard(r.squads, { unitOf, changed: load, army, recruits }) : h("p.dim", "No squads here."));
  };
  await load();
  return m;
}

/** Squads: the squads of every stack on plot (x, y), read-only (the plot query with `squads`), in
 *  a dialog: each owner's squads under its name, each unit's card as its tooltip. */
export async function openPlotSquads(x, y) {
  let r;
  try {
    r = await api.query("plot", { x, y, squads: true });
  } catch (e) {
    return openModal({ title: `Squads at (${x}, ${y})`, tag: "plot-squads", body: [h("p.warn", errorText(e))], buttons: [{ label: "Close", value: null }], help: "squads" });
  }
  // (Wide when the squads would not fit two to a row.)
  const many = (r.squads ?? []).reduce((n, o) => n + o.squads.length, 0) > 2;
  const m = openModal({ title: `Squads at (${x}, ${y})`, tag: "plot-squads", wide: many, body: [h("p.dim", "…")], buttons: [{ label: "Close", value: null }], help: "squads" });
  const details = new Map((r.units ?? []).map((u) => [u.id, u]));
  const unitOf = (id) => (S.units.get(id) || details.get(id) ? { ...(S.units.get(id) ?? {}), ...(details.get(id) ?? {}) } : null);
  const owners = r.squads ?? [];
  m.setBody(
    owners.length
      ? owners.flatMap((o) => [h("h4.sq-owner", playerName(o.player)), squadBoard(o.squads, { unitOf, readOnly: true })])
      : h("p.dim", r.vis === 2 ? "No squads here." : "The tile is not in sight."),
  );
  return m;
}

/** Squads: dragging a unit of the strip or the gallery onto another squad's group moves it there
 *  (`squad_move`, the first free cell of its best row); a press that moves less than 6 px stays a
 *  click (the click after a drag is swallowed: it neither selects nor opens a card). */
function wireStripDrag(strip) {
  let drag = null;
  let swallow = false;
  const groupAt = (x, y) => document.elementFromPoint(x, y)?.closest?.(".strip-squad[data-squad]") ?? null;
  strip.addEventListener("pointerdown", (e) => {
    const chip = e.target.closest(".unit-chip[data-unit]");
    const from = chip?.closest(".strip-squad[data-squad]");
    if (!chip || !from || e.button > 0) return;
    drag = { unit: Number(chip.dataset.unit), from: from.dataset.squad, x: e.clientX, y: e.clientY, on: false, ghost: null, chip, over: null };
  });
  strip.addEventListener("pointermove", (e) => {
    if (!drag) return;
    if (!drag.on && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6) {
      drag.on = true;
      drag.chip.setPointerCapture?.(e.pointerId);
      const fig = drag.chip.querySelector(".figure");
      drag.ghost = h("div.sq-ghost", fig ? fig.cloneNode(true) : null);
      document.body.append(drag.ghost);
    }
    if (!drag.on) return;
    drag.ghost.style.left = `${e.clientX}px`;
    drag.ghost.style.top = `${e.clientY}px`;
    const g = groupAt(e.clientX, e.clientY);
    const over = g && g.dataset.squad !== drag.from ? g : null;
    if (over !== drag.over) {
      drag.over?.classList.remove("drop");
      drag.over = over;
      over?.classList.add("drop");
    }
  });
  const end = async (e, cancel) => {
    if (!drag) return;
    const d = drag;
    drag = null;
    d.ghost?.remove();
    d.over?.classList.remove("drop");
    if (!d.on) return;
    swallow = true;
    setTimeout(() => (swallow = false), 0);
    if (cancel || !d.over) return;
    if (await run({ c: "squad_move", unit: d.unit, squad: Number(d.over.dataset.squad), cell: null })) refreshGroup();
  };
  strip.addEventListener("pointerup", (e) => end(e, false));
  strip.addEventListener("pointercancel", (e) => end(e, true));
  strip.addEventListener(
    "click",
    (e) => {
      if (!swallow) return;
      swallow = false;
      e.stopPropagation();
      e.preventDefault();
    },
    true,
  );
}

/** Engagement combat (docs/ENGAGEMENTS.md): the row the unit prefers and what it does there as a
 *  badge (the row's tooltip is the unit card); null without engagements (or a sea or air unit). */
function roleBadge(u) {
  const row = preferredRow(u);
  if (!row) return null;
  return h("span.badge.role", row);
}

/** The lead unit's battle numbers (engagement combat): the row it prefers and what it does there,
 *  ATK, DEF and battle HP, the unit card as its tooltip; null without engagements (or for a sea or
 *  air unit). */
function engageLine(u) {
  const row = u ? preferredRow(u) : "";
  if (!row) return null;
  return h("div.engage-line", { tip: () => cardOf(u) }, h("b", row), h("span.dim", ` · ${engageBrief(u)}`));
}

/** The unit's state as the card's chips: a promotion waiting, its automation, army, summon's
 *  turns, cargo, what it is doing, its siege, its great person's card. */
function stateChips(u) {
  const act = activityOf(u);
  return [
    readyToPromote(u) ? h("span.badge.promo", "Promotion ready") : null,
    automationBadge(u),
    armyBadge(u),
    u.summon_turns ? h("span.badge", `${u.summon_turns} turns left`) : null,
    summonBadge(u),
    // The Break ice order under way (`Breaking ice: 2 turns.`).
    u.breaking_ice ? h("span.badge.breaking-ice", u.breaking_ice) : null,
      u.doom_act ? h("span.badge.doom-act-badge", u.doom_act) : null,
    u.cargo?.length ? h("span.badge", `${u.cargo.length} aboard`) : null,
    u.transport !== null && u.transport !== undefined ? h("span.badge", "aboard") : null,
    act ? h("span.badge", humanize(act)) : null,
    u.siege?.turn > 0 ? h("span.badge.warn", `${u.siege.label}: no healing`) : u.besieged ? h("span.badge.warn", "besieged: no city healing") : null,
    cardBadge(u),
  ].filter(Boolean);
}

/** Unit `u`'s card (unit_card.js) as a tooltip, with its state's chips. */
function cardOf(u) {
  return unitCard(u, { chips: stateChips(u), figure: unitFigure(u.type, u.owner, 56, 56, u.look) ?? unitIcon(u.type, ownerLook(u.owner)) });
}

/** The selection's army in one line: its size, its standing order, whether it is held; the Military
 *  screen [F5] has the rest. Null unless every selected unit is in one army. `patrol`: the card says
 *  below that its ships are on Patrol, so the fleet's order to patrol is not said here as well. */
function armyLine({ patrol = false } = {}) {
  // A selection of a city's guards (docs/SIEGES.md): their body, `Vallus guards · 4 units`.
  const sel = (S.sel?.units ?? []).map((id) => S.units.get(id)).filter(Boolean);
  if (sel.length && sel.every((u) => u.guard)) {
    const c = cityAt(sel[0].x, sel[0].y);
    return h("div.army-line.guard-line", h("b", c ? `${c.name} guards` : "City guards"), h("span.dim", ` · ${sel.length} unit${sel.length === 1 ? "" : "s"}`));
  }
  const ids = (S.sel?.units ?? []).map((id) => S.units.get(id)?.army);
  const a = ids.length && ids.every((x) => x === ids[0]) ? armyById(ids[0]) : null;
  if (!a) return null;
  const n = a.units.length;
  const fleet = a.domain === "sea";
  const places = a.places ?? n;
  const cap = a.commission_places ?? null;
  const overCap = a.commissioned && cap !== null && (a.upkeep_places ?? places) > cap;
  // The skin's card has the army's name and its count as its title when the whole army is selected.
  const compact = isoSkin() && sel.length > 1 && selectionArmy(S.sel) === a.id;
  const kind = a.station?.kind;
  // Muster (docs/MUSTER.md): a land army mustering in a city.
  const muster = !fleet && kind === "muster" ? h(`div.${a.station.paused ? "warn" : "dim"}.muster-station-line`, a.station.text) : null;
  const facts = [
    compact ? heroService(a.units, true) : h("span.dim", `${n} ${fleet ? "ship" : "unit"}${n === 1 ? "" : "s"}`),
    a.commissioned && cap !== null
      ? h(
          `span.army-places${overCap ? ".warn" : ".dim"}`,
          { title: overCap ? `Over the ${cap}-place army cap: extra soldiers count toward the upkeep curve.` : `Army covers up to ${cap} places (a large unit counts 2).` },
          `${places}/${cap} places`,
        )
      : null,
    // A land army's Raid (docs/RAIDS.md, 8).
    !fleet && kind === "raid" ? h("span.warn.raid-station-line", a.station.text) : null,
    a.disband_to ? h("span.dim", `disbanding to ${a.disband_to}`) : null,
    a.waypoint_units?.length ? h("span.dim", `on the way: ${a.waypoint_units.length}`) : null,
  ].filter(Boolean);
  return h(
    "div.army-line", { class: compact ? "compact" : "" },
    compact ? null : h("b", a.name),
    // Military State (docs/MUSTER.md, section 5).
    !compact && a.commissioned ? h("span.badge.commissioned", { title: "The game forms this army’s squads at each battle." }, "Army") : null,
    facts.map((f, i) => [i || !compact ? h("span.dim", " · ") : null, f]),
    compact ? muster : null,
    compact && !facts.length && !muster ? null : "\u2002",
    h("button.link.small", { onclick: () => emit("open-screen", "armies"), title: "The Military screen [F5]" }, "Military screen"),
    // Then a line each. A fleet's standing order (docs/NAVAL.md, 7.2):
    fleet && a.station?.text && !(patrol && kind === "patrol") ? h("div.dim.fleet-station-line", a.station.text) : null,
    // Trade (docs/TRADE.md 4.4): a land army's Escort of a caravan, and why it waits.
    !fleet && kind === "escort" ? h("div.dim.escort-station-line", a.station.text) : null,
    kind === "escort" && a.station.wait ? h("div.warn.escort-wait", a.station.wait) : null,
    compact ? null : muster,
    // Held in an invested city (docs/SIEGES.md).
    a.held ? h("div.warn.army-held", a.held) : null,
  );
}

/** The selection's sea lines (docs/NAVAL.md section 10; the `group` query's units' `sea.lines`):
 *  range, wear, in boats, each once, in the selection's order; a line about a loss in amber.
 *  Null when no selected unit has any. */
function seaLines(units) {
  const seen = new Set();
  const out = [];
  for (const u of units) {
    for (const t of u?.sea?.lines ?? []) {
      if (seen.has(t)) continue;
      seen.add(t);
      const loss = t.startsWith("Out of range") || (t.startsWith("Wear:") && !t.startsWith("Wear: none"));
      out.push(h(`div.sea-line${loss ? ".warn" : ".dim"}`, t));
    }
  }
  return out.length ? h("div.sea-lines", out) : null;
}

/** Army orders and muster confirmations also apply to the direct command
 *  without its companions. Only launch an attack with the army's movement
 *  group if the selection actually includes everyone in that group. */
function selectionArmy(sel, { attack = false } = {}) {
  const ids = (sel?.units ?? []).map((id) => S.units.get(id)?.army);
  const a = ids.length && ids.every((x) => x === ids[0]) ? armyById(ids[0]) : null;
  // (A fleet fights the duel, not in battles: docs/NAVAL.md, 7.1.)
  if (!a || a.domain === "sea") return null;
  if (a.units.length === sel.units.length && a.units.every((u) => sel.units.includes(u))) return a.id;
  if (attack || !me()?.military_state) return null;
  return a.units.every((id) => sel.units.includes(id) === (S.units.get(id)?.squad?.hero == null)) ? a.id : null;
}

/** Engagement combat: whether (x, y) is a plot next to the selection holding units of others,
 *  where the selection's attack would be a battle (`battleTerrain`: land units on land): an attack
 *  there may be one. */
function attackPlot(x, y) {
  if (!S.sel || !S.map || !battleTerrain(S.sel.units, x, y)) return false;
  if (plotDistance(S.map, S.sel.x, S.sel.y, x, y) !== 1) return false;
  return unitsAt(x, y).some((u) => u.owner !== me()?.player);
}

/** Engagement combat: the `combat` query's answer for the selection on (x, y) when moving there
 *  is a battle the selection can fight now (`engagement`, `valid` and not `on_arrival`: it meets
 *  defenders it is at war with or would declare war on, and some unit can attack now), else
 *  null. Asks only for a plot `attackPlot` admits. */
async function battleNow(x, y) {
  if (!attackPlot(x, y)) return null;
  let c;
  try {
    c = await api.query("combat", { units: [...S.sel.units], x, y });
  } catch {
    return null;
  }
  return fightsNow(c) ? c : null;
}

/** Whether `combat` reply `c` is a battle the selection can fight now (`battleNow`). */
const fightsNow = (c) => !!c?.engagement && c.valid && !c.on_arrival;

/** The force a battle plan opens with for selection `sel`'s attack that `combat` reply `c` is for: its
 *  army, or its units when several can attack there; null when there is nothing to plan. */
function planForce(sel, c) {
  const army = selectionArmy(sel, { attack: true });
  return army !== null ? { army } : (c.pool ?? 0) >= 2 ? { units: sel.units } : null;
}

/** Engagement combat (docs/ENGAGEMENTS.md): when moving the selection onto (x, y) attacks it with
 *  a battle and the force is a choice (an army, or several units that can attack there), opens
 *  the battle plan with the rules' auto formation (Attack sends `engage` with the formation) and returns true;
 *  else false (the move goes as it is: a lone unit's attack, a duel, no defender). */
async function planAttack(x, y) {
  if (S.status?.phase !== "human" || !S.sel) return false;
  const sel = { units: [...S.sel.units] };
  const c = await battleNow(x, y);
  const force = c && planForce(sel, c);
  if (!force) return false;
  mapView?.clearHover?.();
  await openPlan(force, { x, y });
  return true;
}

/** A click on a unit of the stack (a row of the list, an icon of the card's strip): its group;
 *  with Ctrl, that unit added to the selection or taken out of it. */
function pickUnit(u, ev) {
  if (ev.ctrlKey || ev.metaKey) {
    const set = new Set(S.sel?.units ?? []);
    set.has(u.id) ? set.delete(u.id) : set.add(u.id);
    select([...set]);
  } else {
    selectGroup(u.group);
  }
}

/** What a unit is doing as the strip's corner mark shows it (the group's activity). */
const ACTIVITY_ICONS = { ACTIVITY_SLEEP: "sleep", ACTIVITY_HEAL: "heal", ACTIVITY_SENTRY: "sentry", ACTIVITY_INTERCEPT: "sentry", ACTIVITY_PATROL: "sentry", ACTIVITY_MISSION: "goto", ACTIVITY_PLUNDER: "seapatrol" };

/** The unit's activity when it is not awake (sleeping, fortified, healing, ...), else null. */
function activityOf(u) {
  const a = u.activity !== null && u.activity !== undefined ? tname("ActivityType", u.activity) : null;
  return a && a !== "ACTIVITY_AWAKE" ? a : null;
}

/** Whether the unit's group is automated or under AI control. */
function automated(u) {
  const grp = u.group !== null && u.group !== undefined ? S.groups.get(u.group) : null;
  return !!grp && ((grp.automated !== null && grp.automated !== undefined) || !!grp.ai_control);
}

/** One unit of the isometric card (Civ4's unit buttons over its bottom panel): the unit's figure,
 *  its health under it, a pip for its moves (green: all left, amber: some, dark red: none) and a
 *  corner mark (a promotion waiting, else automated or what it is doing); a unit aboard a
 *  transport dashed. `portrait`: a tile of the card's gallery (the selected units: the figure on
 *  the painted meadow; a click opens its card, Ctrl-click removes it unless `inspectOnly`), else a
 *  chip of the strip (the plot's units, `selected` lit: a click selects its group, whose chips a
 *  hover outlines (`showWouldPick`); Ctrl-click adds it to the selection or takes a lit one out).
 *  What Ctrl-click does is also a button in its corner (`pickToggle`). Its tooltip is short
 *  (`shortTip`); the whole card is the gallery's dialog. */
function unitChip(u, { portrait = false, px = portrait ? 48 : 34, selected = false, inspectOnly = false } = {}) {
  const name = unitLabel(u);
  const pick = portrait ? (ev) => pickTile(u, ev, inspectOnly) : (ev) => pickUnit(u, ev);
  const would = portrait ? undefined : (on) => (ev) => showWouldPick(ev.currentTarget, u, on);
  const act = activityOf(u);
  const badge = promotionBadge(u);
  const mark = badge ? null : automated(u)
      ? isoIcon("automate", { px: 16, cls: "chip-mark" })
      : act && ACTIVITY_ICONS[act]
        ? isoIcon(ACTIVITY_ICONS[act], { px: 16, cls: "chip-mark" })
        : null;
  const mv = u.moves === undefined ? null : u.moves <= 0 ? "spent" : u.moves < u.max_moves ? "part" : "full";
  const frac = u.hp / Math.max(1, u.max_hp);
  const label = inspectOnly ? `Inspect ${name}${u.level != null ? `, level ${u.level}` : ""}, ${u.hp} of ${u.max_hp} health`
    : portrait ? `${name}: its unit card` : name;
  const chip = h(
    `button.unit-chip${portrait ? ".portrait" : ""}`,
    {
      "data-unit": u.id,
      class: [u.transport !== null && u.transport !== undefined ? "cargo" : "", selected ? "selected" : ""].filter(Boolean).join(" ") || undefined,
      "aria-label": badge ? `${label}, promotion ready` : label,
      "aria-pressed": portrait ? undefined : selected ? "true" : "false",
      tip: () => shortTip(u),
      onclick: pick,
      onmouseenter: would?.(true),
      onmouseleave: would?.(false),
      onfocus: would?.(true),
      onblur: would?.(false),
    },
    unitFigure(u.type, u.owner, px, px, u.look) ?? h("span.chip-abbr", name.slice(0, 2)),
    mv ? h(`span.chip-moves.${mv}`) : null,
    mark,
    u.cargo?.length ? h("span.chip-count", { title: "Units on board" }, String(u.cargo.length)) : null,
    h("span.chip-hp", h(`span${frac * 4 < 1 ? ".low" : frac < 1 ? ".hurt" : ""}`, { style: { width: `${Math.round(100 * Math.max(0, Math.min(1, frac)))}%` } })),
  );
  return unitTile(chip, badge, inspectOnly ? null : pickToggle(name, portrait || selected, pick));
}

/** A unit's fighting numbers in short (the view's `attack`, `defense`, `strength`;
 *  docs/UNIT_STATS.md, "Ratings"): a ship's strength (and defence when it differs) with ⚔, a land
 *  unit's "ATK 40 · DEF 40"; "" without them or for a unit that does not fight. */
export function ratingShort(u) {
  const sd = u.defense_strength ?? u.strength_defense;
  if (u.strength !== undefined) return `${u.strength}${sd !== undefined && sd !== u.strength ? `/${sd}` : ""}⚔`;
  if (u.attack || u.defense) return `ATK ${u.attack ?? 0} · DEF ${u.defense ?? 0}`;
  return "";
}

/** The short tooltip of a unit on the selection's card (a tile, a chip, the portrait): its name;
 *  its level, its moves and, when it is hurt, its health. The whole card is the dialog a tile or
 *  the portrait opens (`openUnitCard`). */
function shortTip(u) {
  const hurt = u.max_hp && u.hp < u.max_hp ? `${Math.round((100 * u.hp) / u.max_hp)}% health` : null;
  const line = [u.level !== undefined ? `Level ${u.level}` : null, u.moves !== undefined ? `${moves(u.moves)}/${moves(u.max_moves)} moves` : null, hurt].filter(Boolean).join(" · ");
  return [h("div.tip-title", h("b", unitLabel(u))), line ? h("div.dim.tip-unit-line", line) : null,
    readyToPromote(u) ? h("div.promotion-ready", "Promotion ready") : null];
}

/** Ctrl/Cmd can remove a unit from a regular gallery. Inspecting a force's
 *  members always keeps the selection intact. */
function pickTile(u, ev, inspectOnly) {
  if (!inspectOnly && (ev.ctrlKey || ev.metaKey)) {
    select((S.sel?.units ?? []).filter((id) => id !== u.id));
    return;
  }
  const portrait = ev.currentTarget;
  const card = openUnitCard(u.id);
  if (inspectOnly && ev.detail === 0) card.done.then(() => portrait.focus({ preventScroll: true }));
}

/** Unit `id`'s card (unit_card.js) in a dialog, closed by Close, Escape or ×: its state's chips,
 *  its figure, each promotion's help as a tooltip, its keywords' reminders in a column of their
 *  own (beside the card on a wide window, under it on a narrow one). The details are the `group`
 *  reply's when it has the unit, else a `group` query's for it alone. */
export function openUnitCard(id, changed) {
  const base = S.units.get(id);
  const m = openModal({ title: base ? unitLabel(base) : "Unit", tag: "unit-card", className: "unit-card-modal", body: [h("p.dim", "…")], buttons: [{ label: "Close", primary: true, value: null }] });
  const show = (d) => {
    if (m.closed) return;
    const u = { ...(S.units.get(id) ?? {}), ...(d ?? {}) };
    if (u.type === undefined) return m.setBody(h("p.dim", "The unit is gone."));
    const [card, reminders] = unitCard(u, { chips: stateChips(u), figure: unitFigure(u.type, u.owner, 56, 56, u.look) ?? unitIcon(u.type, ownerLook(u.owner)), inDialog: true });
    m.setBody(h("div.uc-dialog", card, reminders));
    if (readyToPromote(u)) {
      m.setButtons([{ label: "Promote", primary: true, onClick: () => {
        // Keep the card on cancel. Once trained, return to the underlying squad.
        promoteUnit(u, () => { m.close("promoted"); changed?.(); });
      } }, { label: "Close", value: null }]);
      m.el.querySelector(".modal-buttons button:last-child")?.focus({ preventScroll: true });
    }
  };
  const have = reply()?.units?.find((d) => d.id === id);
  if (have) show(have);
  else
    api.query("group", { units: [id] }).then(
      (r) => show((r?.units ?? []).find((d) => d.id === id)),
      (e) => m.closed || m.setBody(h("p.warn", errorText(e))),
    );
  return m;
}

function unitRow(u, selected) {
  const busy = u.activity !== null && u.activity !== undefined && tname("ActivityType", u.activity) !== "ACTIVITY_AWAKE";
  const row = h(
    "div.unit-row",
    {
      "data-unit": u.id,
      class: [selected ? "selected" : "", u.transport !== null && u.transport !== undefined ? "cargo" : ""].filter(Boolean).join(" "),
      tip: () => cardOf(u),
      onclick: (ev) => pickUnit(u, ev),
    },
    h(
      "span.unit-name",
      u.transport !== null && u.transport !== undefined ? h("span.dim", "↳ ") : null,
      u.unit_combat !== undefined && u.unit_combat !== null && !isoSkin() ? typeIcon("unitcombat", u.unit_combat, 8, { title: dname("UnitCombatType", u.unit_combat) }) : null,
      unitLabel(u),
      promotionBadge(u),
      automationBadge(u),
      armyBadge(u),
      squadBadge(u),
      roleBadge(u),
      u.summon_turns ? h("span.badge", { title: "A summoned unit: turns left" }, `${u.summon_turns}t`) : null,
      summonBadge(u),
      u.breaking_ice ? h("span.badge.breaking-ice", u.breaking_ice) : null,
      u.doom_act ? h("span.badge.doom-act-badge", u.doom_act) : null,
      u.cargo?.length ? h("span.badge", { title: "Units on board" }, `${u.cargo.length} aboard`) : null,
      cardBadge(u),
    ),
    look.art || isoSkin()
      ? h(
          "span.unit-stats",
          // A ship's strength; a land unit's battle numbers are in its row badge.
          u.strength !== undefined ? h("span.stat-n", pix(String(u.strength)), icon8("strength", "⚔", "Strength")) : null,
          barEl(u.hp / Math.max(1, u.max_hp), u.hp * 4 < u.max_hp ? "hp_low" : "hp", { w: 14, title: `${Math.round((100 * u.hp) / u.max_hp)}% health` }),
          u.moves !== undefined ? h("span.stat-n", pix(`${moves(u.moves)}/${moves(u.max_moves)}`), icon8("moves", "➜", "Moves")) : null,
          u.level !== undefined ? h("span.stat-n", { title: `Level ${u.level}` }, pix(`L${u.level}`)) : null,
          busy ? h("span.dim", ` ${humanize(tname("ActivityType", u.activity))}`) : null,
        )
      : h(
          "span.unit-stats",
          `${u.strength ?? ""}${u.strength !== undefined ? "⚔ " : ""}`,
          `${Math.round((100 * u.hp) / u.max_hp)}% `,
          u.moves !== undefined ? `${moves(u.moves)}/${moves(u.max_moves)}➜ ` : "",
          u.level !== undefined ? `L${u.level}` : "",
          busy ? h("span.dim", ` ${humanize(tname("ActivityType", u.activity))}`) : null,
        ),
    pickToggle(unitLabel(u), selected, (ev) => pickUnit(u, ev)),
  );
  return row;
}

/** Whether the hints speak of taps: the last pointer on the map was a finger, or the device's
 *  main pointer is one. */
function touchy() {
  return !!mapView?.touch || coarse();
}

/** The side panel for the selection. */
export function renderPanel() {
  if (!panel) return;
  // A world spell's target picked on the map, with no selection: the pick's hint.
  if (!S.sel && mode?.world) {
    delete panel.dataset.plot;
    const say = mode.place ? placePrompt(mode.action, { completed: mode.completed, touch: touchy() }) : `Pick a target: ${actionLabel(mode.action)} (Esc cancels).`;
    fill(panel, h("div.mode-hint", h("span", say), mode.place ? null : h("button.small", { onclick: () => setMode(null), title: "Cancel targeting [Esc]" }, "Cancel")));
    return;
  }
  if (!S.sel) {
    delete panel.dataset.selPlot;
    // The isometric map's card shows only with a selection or a tile (the map stays clear).
    if (!panel.dataset.plot) {
      const hint = observing()
        ? `${touchy() ? "Tap" : "Click"} a tile to inspect its stack (AI roles and unit orders) and this turn's battles there; ⚑ flags it for a bug report.`
        : mapView?.pad
          ? "A: select the unit or open the city under the cursor. With units selected, move the cursor to preview the path and press A to move. Y: unit orders."
          : touchy()
          ? "Tap a unit or city. With units selected, tap a tile to preview the path; tap again to move."
          : "Select a unit or city. Right-click a tile to move selected units.";
      fill(panel, isoSkin() ? [] : h("p.dim", hint));
    }
    return;
  }
  delete panel.dataset.plot;
  const { x, y } = S.sel;
  const own = ownUnitsAt(x, y);
  // Only a reply for the selected units: the previous selection's actions are not drawn under
  // the new selection's header while its reply is on its way.
  const r = reply();
  const details = new Map((r?.units ?? []).map((u) => [u.id, u]));
  const foreign = unitsAt(x, y).filter((u) => u.owner !== me()?.player);
  const g = currentGroup();
  const grp = g !== null ? S.groups.get(g) : null;
  const lead = S.units.get(S.sel.units[0]) ?? own[0];
  const head = h(
    "div.panel-head",
    lead ? h("span.unit-head", { tip: infoTip("UnitType", lead.type) }, unitIcon(lead.type, ownerLook(lead.owner))) : null,
    h("h3", own.length === 1 ? unitLabel(own[0]) : `${S.sel.units.length} of ${own.length} units`),
    h("span.dim", ` (${x}, ${y})`),
    h("button.close.deselect", { title: "Deselect [Esc]", "aria-label": "Deselect", onclick: () => clearSelection() }, "×"),
  );
  // Transports with their cargo under them (the units in a transport are listed after it).
  const ids = new Set(own.map((u) => u.id));
  const ordered = [];
  for (const u of own.filter((u) => u.transport === null || u.transport === undefined || !ids.has(u.transport))) {
    ordered.push(u);
    for (const c of own.filter((c) => c.transport === u.id)) ordered.push(c);
  }
  const list = h("div.unit-list", ordered.map((u) => unitRow({ ...u, ...(details.get(u.id) ?? {}) }, S.sel.units.includes(u.id))));
  const tools = h(
    "div.row",
    h("button", { onclick: () => select(own.map((u) => u.id)), disabled: own.length < 2, title: "Select all units here" }, "All"),
    h("button", { onclick: groupAll, disabled: own.length < 2, title: "Combine all units here into one group. An army stays an army." }, "Group"),
    h("button", { onclick: splitAll, disabled: S.sel.units.length < 2, title: "Split selected units into separate groups" }, "Split"),
    h("button", { onclick: () => selectNext(), title: "Next unit awaiting orders [Tab]" }, "Next"),
  );
  const eligible = S.sel.units.filter((id) => readyToPromote(S.units.get(id)));
  if (eligible.length) {
    tools.append(h("button.promote", { onclick: () => openPromotions(eligible), title: "Choose one unit to promote" }, `Promote (${eligible.length})`));
  }
  if (me()?.military_state && own.length > 1) {
    tools.append(h("button.roster-open", { onclick: () => openRoster(ordered), title: "Inspect or select units individually" }, "Roster…"));
  }
  if (!observing() && r?.squads?.some((s) => !s.dealt)) {
    tools.append(h("button.squads-open", { onclick: () => openSquads(), title: "Arrange the squads here" }, "Squads…"));
  }
  const city = cityAt(x, y);
  if (city && city.owner === me()?.player) {
    tools.append(h("button", { onclick: () => emit("open-city", city.id), title: "Open city screen (or double-click)" }, `Open ${city.name}`));
  }
  const status = [];
  // Engagement combat: the lead unit's role, A, Dv and battle HP.
  const engage = engageLine(lead ? { ...lead, ...(details.get(lead.id) ?? {}) } : null);
  if (engage && !isoSkin()) status.push(engage);
  const sea = seaLines(S.sel.units.map((id) => details.get(id)));
  const army = armyLine({ patrol: !!sea?.textContent.includes("On Patrol:") });
  if (army) status.push(army);
  // Bound summons (docs/ENGAGEMENTS.md, "Summons"): the selected casters' summons.
  const summons = S.sel.units.map((id) => S.units.get(id)).filter((u) => u?.summon);
  if (summons.length) status.push(h("div.summon-line", "Bound summon: ", summons.map((u) => summonBadge(u, ""))));
  // Waypoints (docs/ARMIES.md): a selected unit on its way ("Waypoint: the 2nd Army (3 turns)").
  const wpLine = S.sel.units.map((id) => details.get(id)?.waypoint_line).find(Boolean);
  if (wpLine) status.push(h("div.waypoint-line", { title: "Giving any manual order cancels the waypoint." }, wpLine.text));
  // A hero's Wounds: the line, its calculation in the tooltip.
  const wounded = lead ? (details.get(lead.id) ?? lead).wounds ?? lead.wounds : null;
  if (wounded) status.push(withCalc(h("div.warn.wounds-line", wounded.text), wounded.calc));
  // A great person's card (docs/CARDS.md).
  const card = cardLine(lead ? { ...lead, ...(details.get(lead.id) ?? {}) } : null);
  if (card) status.push(card);
  // The sea (docs/NAVAL.md section 10): range, wear, in boats.
  if (sea) status.push(sea);
  // The Break ice order under way (`Breaking ice: 2 turns.`).
  const breaking = S.sel.units.map((id) => (details.get(id) ?? S.units.get(id))?.breaking_ice).find(Boolean);
  if (breaking) status.push(h("div.breaking-ice-line", breaking));
  // What a unit does at an Armageddon event's site (`Cleansing the Blight: 2 turns.`).
  const acting = S.sel.units.map((id) => (details.get(id) ?? S.units.get(id))?.doom_act).find(Boolean);
  if (acting) status.push(h("div.doom-act-line", acting));
  // Trade (docs/TRADE.md 9): a Caravan's route, where it is bound, its plunder; no orders.
  const tradeInfo = lead ? details.get(lead.id)?.trade : null;
  if (tradeInfo?.lines?.length) status.push(h("div.trade-lines", tradeInfo.lines.map((t, i) => h(`div${i ? ".trade-line" : ".trade-route-line"}`, t))));
  // (A unit on its way: its waypoint line says where its go-to leads.)
  if (grp?.missions?.length && !wpLine) status.push(h("div.dim", `Orders: ${grp.missions.map((m) => dname("MissionType", m.m)).join(", ")}`));
  // (A city's guards, docs/SIEGES.md, are never ready and never busy: they take no orders.)
  const guardsOnly = S.sel.units.length > 0 && S.sel.units.every((id) => S.units.get(id)?.guard);
  if (guardsOnly) status.push(h("div.dim", "City guards can't be given orders."));
  else if (grp && !grp.ready) status.push(h("div.dim", grp.busy ? "Busy" : "Done for this turn"));
  const actions = [];
  if (r?.error) actions.push(h("p.warn", r.error));
  else if (!r?.actions) actions.push(h("p.dim", "…"));
  else {
    for (const [title, test] of SECTIONS) {
      const list = sectionActions(r.actions, test);
      if (!list.length) continue;
      const more = title === "Spells" ? h("button.link.small", { onclick: () => openSpells(), title: "Every spell with its description" }, "details") : null;
      actions.push(h("div.section", h("h4", title, more ? " " : null, more), h("div.actions", list.map(actionButton))));
    }
  }
  const others = foreign.length ? h("div.section", h("h4", "Others here"), foreign.map((u) => h("div.dim", `${unitLabel(u)} (${ownerText(u)})`))) : null;
  const what = mode?.cast ? "a target" : "a tile";
  const pick = mode?.place ? placePrompt(mode.action, { completed: mode.completed, touch: touchy() }) : mapView?.pad ? (isGoTo(mode?.action) ? "Go To: choose the destination." : `${mode && actionLabel(mode.action)}: choose ${what}.`) : touchy() ? (isGoTo(mode?.action) ? "Tap a tile to move there." : `Tap ${what}: ${mode && actionLabel(mode.action)}.`) : isGoTo(mode?.action) ? "Click a tile to move there (Shift: add waypoints; Esc cancels)." : `Choose ${what}: ${mode && actionLabel(mode.action)} (Esc cancels).`;
  // One hint at a time: waypoints being laid say more than the go-to mode they are laid in.
  const way = waypoints && unitsKey(waypoints.units) === unitsKey(S.sel.units)
    ? h("p.mode-hint", `${waypoints.points.length === 1 ? "1 waypoint" : `${waypoints.points.length} waypoints`}: release Shift to confirm (Esc cancels).`)
    : null;
  const hint = mode && !way ? h("div.mode-hint", h("span", pick), h("button.small", { onclick: () => setMode(null), title: "Cancel targeting [Esc]" }, "Cancel")) : null;
  // The lead unit's promotions as their seals (docs/ART.md 11.5), with the level as pips.
  const leadDetails = details.get(S.sel.units[0]);
  const seals = look.art && leadDetails?.promotions?.length
    ? h("div.seals", woundsFirst(leadDetails.promotions).map((p) => sealEl(p, leadDetails, isoSkin() ? 2 : 1)))
    : null;
  if (isoSkin()) return renderCard({ own, ordered, r, details, lead, promotions: leadDetails?.promotions, tools, status, hint, way, others, x, y });
  const prevList = panel.querySelector(".unit-list");
  const prevScroll = prevList && panel.dataset.selPlot === `${x},${y}` ? prevList.scrollTop : 0;
  panel.dataset.selPlot = `${x},${y}`;
  fill(panel, head, hint, way, list, seals, tools, status, actions, others);
  if (prevScroll) list.scrollTop = prevScroll;
}

/** The selection as the isometric map's card (the reference's unit panel), kept low so the map
 *  keeps the screen. One unit selected: its portrait (a click opens its card in a dialog,
 *  `openUnitCard`), its name and its numbers two by two with its promotions' seals under them.
 *  Several selected: a gallery of their portraits, grouped by squad (a click on one opens its
 *  card). Then the stack's buttons over its orders as icon tiles, over a description of the one
 *  pointed at (spells, promotions and upgrades as labelled buttons under them). The plot's units of
 *  ours are a strip of icons over the card (Civ4's): all of them, the selected ones lit, whatever
 *  is selected. On a small screen the strip stays in the card, under the gallery, without the
 *  gallery's units (iso.css). */
function renderCard({ own, ordered, r, details, lead, promotions, tools, status, hint, way, others, x, y }) {
  const city = cityAt(x, y);
  if (city && city.owner === me()?.player) focusOn(city.id);
  const one = S.sel.units.length === 1;
  const d = lead && one ? { ...lead, ...(details.get(lead.id) ?? {}) } : null;
  // Each number by its icon; the label (shown on a wide screen only where there is room) is the
  // line's tooltip as well.
  const stat = (icon, label, value, title, cls = "", tip = null) =>
    h(`div.iso-statline${cls}`, tip ? { tip } : { title: title ?? label }, isoIcon(icon, { px: 32 }), h("span.label", label), value);
  const plate = d
    ? h(
        "div.iso-plate",
        // A ship's strength (land units have none: their battle line follows).
        d.strength !== undefined ? stat("strength", "Strength", h("span.value", String(d.strength))) : null,
        d.moves !== undefined ? stat("moves", "Movement", h("span.value", `${moves(d.moves)}/${moves(d.max_moves)}`)) : null,
        d.max_hp ? stat("hp", "Health", isoBar(d.hp / Math.max(1, d.max_hp), { w: 64, kind: d.hp * 4 < d.max_hp ? "low" : "hp" }), `Health: ${Math.round((100 * d.hp) / d.max_hp)}%`) : null,
        d.level !== undefined ? stat("xp", "Level", h("span.value", `${d.level}${d.xp !== undefined && d.xp_needed ? ` (${d.xp}/${d.xp_needed})` : ""}`), d.xp !== undefined && d.xp_needed ? `Level ${d.level}: ${d.xp} of the ${d.xp_needed} experience the next promotion needs` : null) : null,
        // Engagement combat: the row it prefers and what it does there, ATK, DEF and battle HP
        // (the rest on the unit card: the portrait opens it).
        preferredRow(d) ? stat("strength", "Battle", h("span.value.engage", preferredRow(d), h("span.dot", " · "), h("span.engage-nums", engageBrief(d))), null, ".engage-stat") : null,
        d.siege?.turn > 0 ? h(`div.siege-status${d.siege.state === "starvation" ? ".bad" : ".warn"}`, { tip: d.siege.text }, `${d.siege.label} · no healing`) : null,
      )
    : null;
  // The unit's promotions as their seals (docs/ART.md 11.5).
  const seals = d && look.art && promotions?.length ? h("div.seals", woundsFirst(promotions).map((p) => sealEl(p, d, 2))) : null;
  // The plot's units, transports with their cargo after them: the selected ones in the card's
  // gallery (several) or its portrait (one), the others in the strip.
  // In Military State each strip button selects one command, regardless of
  // which soldiers the engine will field at the next battle.
  const military = !!me()?.military_state;
  const commands = military ? namedCommands(ordered) : [];
  const selectedIds = new Set(S.sel.units);
  const active = selectedCommand(commands, selectedIds);
  const withDetails = (u) => ({ ...u, ...(details.get(u.id) ?? {}) });
  const grouped = (units, chip) => {
    const groups = r?.squads?.length ? stripGroups(units, r.squads) : null;
    if (!groups) return { nodes: units.map(chip), squads: false };
    const nodes = groups.map(({ squad, units }) => {
      const hero = squad?.hero != null ? S.units.get(squad.hero) : null;
      const name = hero ? dname("UnitType", hero.type) : squad ? squadName(squad) : null;
      const label = squad ? h("span.strip-num", {
        title: hero ? `${name} · Hand-set` : `${name} (${squad.body}) · ${squad.auto ? "Auto" : "Hand-set"}`,
      }, hero ? name : roman(squad.num)) : null;
      return h(
        "div.strip-squad",
        { "data-squad": squad?.id ?? undefined, class: squad ? "" : "none" },
        label,
        h("div.strip-units", units.map(chip)),
      );
    });
    return { nodes, squads: true };
  };
  const selected = ordered.filter((u) => selectedIds.has(u.id));
  // A group's or garrison's card shows its squads (they can be arranged); an army's, a mixed
  // selection's and the guards' all members together.
  const showMembers = military && !one && !(active && (active.kind === "hero" || ((active.kind === "army" || active.kind === "garrison") && !active.units.some(inArmy))));
  const tilesFor = (u) => unitChip(withDetails(u), { portrait: true, px: selected.length > 12 ? 34 : 48 });
  let gallery = null;
  if (!one && selected.length) {
    const layout = active?.kind === "hero" && r?.squads?.find((s) => s.hero === active.id);
    if (layout) {
      const grid = readOnlyGrid(layout, (id) => S.units.get(id), (u) => unitChip(withDetails(u), { portrait: true, px: 32 }));
      gallery = h("div.iso-gallery.hero-summary", { role: "group", "aria-label": `${active.title} · formation` }, grid);
    } else if (showMembers) {
      gallery = commandSummary(selected.map(withDetails));
    } else {
      const portraits = active?.kind === "hero" ? { nodes: active.units.map(tilesFor), squads: false } : grouped(selected, tilesFor);
      gallery = h("div.iso-gallery", { class: selected.length > 12 ? "dense" : "", role: "group", "aria-label": "The selected units" }, portraits.nodes);
      if (portraits.squads) wireStripDrag(gallery);
    }
  }
  let strip = null;
  if (ordered.length > 1) {
    if (military) {
      strip = h("div.iso-strip.command-strip", { role: "group", "aria-label": "Forces and units here" },
        commands.map((g) => commandButton(g, selectedIds)));
    } else {
      const chips = grouped(ordered, (u) => unitChip(withDetails(u), { selected: selectedIds.has(u.id) }));
      strip = h("div.iso-strip", { role: "group", "aria-label": "The units here" }, h("span.strip-label", one ? "Here" : "Not selected"), chips.nodes);
      if (chips.squads) wireStripDrag(strip);
    }
  }
  const selArmyId = selectionArmy(S.sel);
  const selArmy = selArmyId !== null ? armyById(selArmyId) : null;
  // (`selectionArmy` is null for a fleet.)
  const atSea = tname("DomainType", info("UnitType", lead?.type)?.domain) === "DOMAIN_SEA";
  const tiles = [];
  const listed = [];
  descs.clear();
  if (r?.error) tiles.push(h("p.warn", r.error));
  else if (!r?.actions) tiles.push(h("p.dim", "…"));
  else {
    // The tiles run on without headings: Delete's tile ends the row (after the automation's).
    const del = r.actions.filter((a) => isDelete(a) && !listedAction(a));
    for (const [title, test] of SECTIONS) {
      const acts = sectionActions(r.actions, test);
      if (!acts.length) continue;
      const tl = acts.filter((a) => !listedAction(a) && !del.includes(a));
      const ls = acts.filter((a) => listedAction(a));
      if (tl.length) tiles.push(h("div.iso-tiles", { "data-section": title, title: null }, tl.map(actionButton)));
      if (ls.length) {
        const heading = title === "Army" ? (atSea ? "Fleet" : selArmy?.commissioned ? "Army" : "Group") : title;
        const more = title === "Spells" ? h("button.link.small", { onclick: () => openSpells(), title: "Every spell with its description" }, "details") : null;
        listed.push(h("div.iso-listed", h("h4", heading, more ? " " : null, more), h("div.actions", ls.map(actionButton))));
      }
    }
    if (del.length) tiles.push(h("div.iso-tiles", { "data-section": "Delete", title: null }, del.map(actionButton)));
  }
  // If every selected unit belongs to one Army or Squad, surface its header (name, badge, places,
  // and standing order) right at the top of the HD-2D card rather than buried in `.iso-desc`.
  const armyStatus = status.find((el) => el?.classList?.contains("army-line")) ?? null;
  const descStatus = armyStatus ? status.filter((el) => el !== armyStatus) : status;
  let state = [hint, way, ...[descStatus].flat()].filter(Boolean);
  // On a touch screen or in HD-2D (where order tiles use floating tooltips), the box shows only an
  // active state (a plot pick, waypoint, or done for the turn), reclaiming card height when idle.
  const touch = coarse();
  const hd2d = hd2dSkin();
  if (!state.length && !touch && !hd2d) state = [h("div.iso-desc-text.dim", "Hover an order to inspect it. Right-click a tile to move.")];
  const desc = state.length ? h("div.iso-desc", h("div.iso-desc-one.shown", state), hd2d ? null : [...descs.values()]) : null;
  // One unit: its name (and where the portrait is hidden, a link to its card); several: its army/squad
  // name if the selection is one group, else how many.
  const name = d ? unitLabel(d) : active?.title ?? selArmy?.name ?? `${S.sel.units.length} of ${own.length} units`;
  const multiCount = !d && (active || selArmy) ? h("span.dim", active ? ` · ${selected.length}` : ` · ${S.sel.units.length} of ${own.length} units`) : null;
  const open = d ? () => openUnitCard(d.id) : null;
  const detailsLink = d ? h("button.link.small.unit-details", { title: "Its unit card", onclick: open }, "details") : null;
  // On a phone the full tool row follows the orders, sometimes a long scroll
  // below the formation. Put the selected force's most useful action by its name.
  const quick = military && active?.kind === "hero" && !observing()
    ? h("button.link.small.command-shortcut", { onclick: () => openSquads(), "aria-label": "Arrange hero squads" }, "Arrange…")
    : military && ordered.length > 1
      ? h("button.link.small.command-shortcut", { onclick: () => openRoster(ordered) }, "Roster…") : null;
  const face = d ? portrait(d.type, d.owner, { look: d.look, tip: () => shortTip(d), onOpen: open }) : null;
  const badge = d && promotionBadge(d);
  fill(
    panel,
    h(
      "div.iso-card",
      badge ? h("div.promotion-tile.promotion-face", face, badge) : face,
      h(
        "div.iso-card-mid",
        { class: gallery ? "has-gallery" : undefined },
        h("h3.iso-name", h("span.iso-name-text", h("span", name, multiCount), h("span.dim.coords", `(${x}, ${y})`)), detailsLink, quick, h("button.close.deselect", { title: "Deselect [Esc]", "aria-label": "Deselect", onclick: () => clearSelection() }, "×")),
        military && gallery ? [gallery, active?.kind === "guards" ? null : armyStatus] : [armyStatus, plate, seals, gallery],
        strip,
        others,
      ),
      // The orders (tiles, then the listed ones) in an area of their own above the description
      // box: on a wide screen it scrolls by itself, and the box below it never covers an order.
      h("div.iso-card-right", h("div.iso-tools", tools), h("div.iso-scroll", tiles.length ? h("div.iso-orders", tiles) : null, listed.length ? h("div.iso-listed-all", listed) : null), desc),
    ),
  );
  // The strip stands over the card: the map's clear part (isoui.js) is measured with it.
  updateInsets();
}


/** The selection's spells with their help (the spell's XML help, as the button's tooltip has
 *  it): castable ones cast on a click. */
export function openSpells() {
  const r = reply();
  const list = K.sortActions((r?.actions ?? []).filter((a) => a.kind === "spell"), S.data);
  const skin = isoSkin();
  const m = openModal({
    title: "Spells",
    tag: "spells",
    wide: true,
    body: [
      h(
        "div.options",
        list.map((a) => {
          const e = info("SpellType", a.spell);
          const notes = [a.global ? "world spell (once per game)" : null, a.causes_war ? "may declare war" : null, e?.range ? `range ${e.range}` : null].filter(Boolean).join(", ");
          return h(
            `button.option${skin ? ".spell-option" : ""}`,
            { disabled: !a.enabled, "data-spell": a.spell, onclick: async () => (m.close("cast"), await doAction(a)) },
            skin ? isoIcon(spellIconName(a.spell), { px: 32 }) : null,
            h("span.spell-name", dname("SpellType", a.spell), notes ? h("span.dim", ` (${notes})`) : null),
            helpOf(a) ? h("small", markup(helpOf(a))) : null,
          );
        }),
      ),
    ],
    buttons: [{ label: "Close", value: null }],
  });
  return m;
}

/** The side panel for a tile without units of ours. */
/** A unit's owner for people; a crusade Host's unit also names who lent it (docs/CRUSADE.md). */
function ownerText(u) {
  const lent = u.lent_by !== null && u.lent_by !== undefined ? `, lent by ${u.lent_by === me()?.player ? "you" : playerName(u.lent_by)}` : "";
  return `${playerName(u.owner)}${lent}`;
}

async function renderPlotInfo(x, y, selUnits = S.sel?.units ?? null) {
  panel.dataset.plot = `${x},${y}`;
  fill(panel, h("div.panel-head", h("h3", `Tile (${x}, ${y})`)), h("p.dim", "…"));
  let p;
  try {
    p = await api.query("plot", selUnits?.length ? { x, y, units: selUnits } : { x, y });
  } catch (e) {
    return fill(panel, h("p.warn", errorText(e)));
  }
  if (panel.dataset.plot !== `${x},${y}`) return;
  if (p.vis === 0) return fill(panel, h("div.panel-head", h("h3", `Tile (${x}, ${y})`)), h("p.dim", "Unexplored."));
  const rows = [
    ["Terrain", [p.sea_ice ? p.sea_ice.name : dname("TerrainType", p.terrain), p.hills ? "Hills" : null, p.feature !== null ? dname("FeatureType", p.feature) : null].filter(Boolean).join(", ")],
    ["Rule", p.sea_ice ? p.sea_ice.help : null],
    ["Bonus", p.bonus !== null ? `${dname("BonusType", p.bonus)}${p.mana_state ? ` (${p.mana_state})` : ""}${p.bonus_note ? ` (${p.bonus_note})` : ""}` : null],
    ["Improvement", p.improvement !== null ? dname("ImprovementType", p.improvement) : null],
    ["Route", p.route !== null ? dname("RouteType", p.route) : null],
    ["Owner", p.owner !== null ? playerName(p.owner) : null],
    ["City", p.city ? `${p.city.name} (${playerName(p.city.owner)})` : null],
    ["Yields", p.yields ? `${p.yields[0]} / ${p.yields[1]} / ${p.yields[2]}` : null],
    ["Defense", p.defense !== undefined ? tileDefense(p.defense, { city: !!p.city, bridge: landBridge(p) }).long : null],
    ["Move cost", p.move_cost],
  ].filter(([, v]) => v !== null && v !== undefined);
  const list = p.units ?? [];
  const role = (u) => (u.ai_type ? humanize(u.ai_type.replace(/^UNITAI_/, "")) : null);
  const orders = (u) => (u.missions?.length ? u.missions.map((m) => humanize(m.replace(/^MISSION_/, ""))).join(" › ") : null);
  const units = list.map((u) =>
    h(
      "div.plot-unit",
      `${unitLabel(u)} (${ownerText(u)})${ratingShort(u) ? ` ${ratingShort(u)}` : ""} ${Math.round((100 * u.hp) / u.max_hp)}%`,
      u.level > 1 ? h("span.dim", ` L${u.level}`) : null,
      role(u) || orders(u) ? h("div.dim.small", [role(u) ? `AI: ${role(u)}` : null, orders(u) ? `orders: ${orders(u)}` : null].filter(Boolean).join(" · "), ` · #${u.id}${u.group !== undefined && u.group !== null ? ` g${u.group}` : ""}`) : null,
    ),
  );
  // The stack at a glance: how many, how many can fight, by owner.
  const fighters = list.filter((u) => (u.rating ?? 0) > 0);
  const owners = [...new Set(list.map((u) => u.owner))];
  const strongest = fighters.reduce((b, u) => (!b || u.rating > b.rating ? u : b), null);
  const summary = list.length
    ? h(
        "p.stack-summary",
        `${list.length} unit${list.length > 1 ? "s" : ""}`,
        fighters.length !== list.length ? `, ${fighters.length} can fight` : "",
        strongest ? ` · strongest ${dname("UnitType", strongest.type)} ${ratingShort(strongest)}` : "",
        owners.length > 1 ? ` · ${owners.map((o) => `${playerName(o)} ${list.filter((u) => u.owner === o).length}`).join(", ")}` : "",
      )
    : null;
  const recent = (S.messages ?? []).filter((m) => Array.isArray(m.at) && m.at[0] === x && m.at[1] === y && m.t >= latestEventTurn());
  const events = recent.length
    ? h("div.section", h("h4", "Events here this turn"), recent.map((m) => h(`div.small.ev-${eventKind(m)}`, `${m.player !== null && m.player !== undefined ? `${playerName(m.player)}: ` : ""}${m.text}`)))
    : null;
  const vassalPin =
    !S.spectating && !observing() && (S.view?.vassals_count ?? 0) > 0 && p.city
      ? (() => {
          const myId = S.view?.me?.id;
          const cOwner = S.players.get(p.city.owner);
          const ownBloc = p.city.owner === myId || !!cOwner?.vassal_of_us;
          const pin = (kind, label) =>
            h(
              "button.small",
              {
                "data-vassal-pin": `${kind}:${p.city.id}`,
                title: `Set all vassals' waypoint to ${label}`,
                onclick: async () => {
                  if (await run({ c: "vassal_waypoint", kind, target: p.city.id })) toast(`Vassals waypoint: ${label}`);
                },
              },
              label,
            );
          return h(
            "div.section.plot-vassal-pin",
            h("h4", "Vassals waypoint"),
            ownBloc ? pin("defend", `Defend ${p.city.name}`) : [pin("assault", `Assault ${p.city.name}`), " ", pin("raid", `Raid ${p.city.name}`)],
          );
        })()
      : null;
  const flag = S.spectating || observing() ? h("button#flag-plot", { onclick: () => emit("flag-plot", x, y), title: "Record this tile for a bug report: turn, units, game settings, and replay commands [F]" }, "⚑ Flag this tile…") : null;
  fill(
    panel,
    h("div.panel-head", h("h3", `Tile (${x}, ${y})`), p.vis === 1 ? h("span.dim", " fogged") : null),
    h("table.kv", rows.map(([k, v]) => h("tr", h("th", k), h("td", String(v))))),
    summary,
    units.length
      ? h(
          "div.section",
          h("h4", "Units", p.vis === 2 ? h("button.small.plot-squads", { onclick: () => openPlotSquads(x, y), title: "Every stack's squads here: the grid and each unit's card" }, "Squads…") : null),
          units,
        )
      : null,
    p.explore ? h("div.section.plot-explore", h("h4", p.explore.kind === "hut" ? "Goody hut odds" : "Explore Lair odds"), h("div.small", markup(exploreFull(p.explore, dname)))) : null,
    vassalPin,
    events,
    flag,
  );
}
