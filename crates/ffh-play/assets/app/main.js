// The browser client (design §5.1, §7 P5-P6): boots, follows the server's status (long-poll),
// refreshes the view and the map when they change (the map by tile deltas), and runs what the
// phase asks for: the map and the deferred popups on the player's turn, the blocking decision,
// the progress line during the AI turns, and the new-game, game-over, crash and stuck screens;
// the keys (Civ4's controls here, the selection's action hotkeys in units.js) and the menu's
// screens (city, techs, civics, religion, diplomacy, finances, tools).
//
// The server computes everything (legal actions, odds, turns, fog); the client renders it and
// sends commands (commands.js). The look (look.js) is the original pixel art the server embeds
// (docs/ART.md): the map's art renderer and the interface's bitmap type, frames and icons, loaded
// beside the game data; until it has loaded (or when it cannot, or with `?renderer=flat` for the
// map) the client draws as before. `window.ffh` exposes the state for the screenshot tools.

import * as api from "./api.js";
import { S, setData, setView, setMap, on, emit, resetDismissed, clearDismissed, newDiscoveries, popupQueue, endTurnMessage, cycleCity, observing, eventMarkers } from "./state.js";
import { MapView } from "./map.js";
import * as units from "./units.js";
import { openCity, ownCities, stepCityScreen } from "./city.js";
import { perkView } from "./perks.js";
import * as empire from "./empire.js";
import { openArmies } from "./armies.js";
import { battleMarkers, openReport, showBattles, battleShown, battlesToShow, battlesPending, pumpBattles, resetShownBattles, muteBattlesWhen } from "./engagements.js";
import { openGovernors } from "./governors.js";
import { openDiplomacy, openCapitulation, checkMoments, resetMoments } from "./diplo.js";
import * as crusade from "./crusade.js";
import * as seas from "./seas.js";
import * as trade from "./trade.js";
import { wantsTrade, autoTradeLayer } from "./trade_view.js";
import * as tools from "./tools.js";
import { applyMapDelta, plotDistance } from "./tiles.js";
import { wantsSea, autoSeaLayer } from "./sea.js";
import * as K from "./hotkeys.js";
import { initGamepad } from "./gamepad.js";
import { initOrientation, orientState } from "./orient.js";
import * as screens from "./screens.js";
import * as title from "./title.js";
import { openDebugMenu, showSituations } from "./debug_menu.js";
import { showDecision, modalOpen, closeTag, closeAll, onEscape, openTags, openModal } from "./modals.js";
import { renderTop, renderBottom, setTab, currentTab } from "./hud.js";
import { ritualAlerts, openRitualsPanel } from "./rituals.js";
import { doomAlerts, openDoomEvent } from "./armageddon.js";
import { startedEvents } from "./armageddon_view.js";
import { achievementsChanged, openAchievements } from "./achievements.js";
import { endTurn, sending } from "./commands.js";
import { h, $, toast, compactScreen, setErrorHook, errorText } from "./dom.js";
import { dname, turns, me, tname, info, cityGrowthText } from "./state.js";
import { look, loadLook, setLookData, rendererChoice, decorate, undecorate } from "./look.js";
import { setIsoSkin, isoSkin, hd2dSkin, renderCityPanel, settlementIcon, queueIcon, isoIcon } from "./isoui.js";
import { music } from "./music.js";
import { openFormVassal, openVassals } from "./vassals.js";

let mapView = null;
let syncing = false;
let again = false;
/** The game the view belongs to (journal or directory), and the view's key. */
let gameKey = null;
let viewKey = null;
/** The turn of the last control point (a new one starts the turn's report and popups). */
let lastTurn = null;
let popupsRunning = false;
const discoveries = [];
/** The Armageddon events that started since the last view (their thresholds): a dialog each. */
const doomStarts = [];
let overShown = null;
let stuckShown = null;
let connected = true;
/** Where the next new game's view opens instead of the capital (a war start's battle). */
let startAt = null;

// ---------------------------------------------------------------------------------------------
// Status and refresh

function onStatus(st) {
  if (!connected) {
    connected = true;
    toast("Connected.");
  }
  S.status = st;
  renderTop();
  sync();
}

function onDisconnect(e) {
  if (connected) {
    connected = false;
    console.warn("lost the server:", e?.message ?? e);
    toast("Lost the connection to the server; retrying…", "error");
  }
  const t = document.getElementById("phase-text");
  if (t) t.textContent = "disconnected; retrying…";
}

/** Reads the status at once (after a command: the long-poll may not have returned yet). */
async function refreshStatus() {
  try {
    const st = await api.status();
    if (st && (!S.status || st.version > (S.status.version ?? -1))) onStatus(st);
  } catch {
    /* the long-poll reports it */
  }
}

async function sync() {
  if (syncing) {
    again = true;
    return;
  }
  syncing = true;
  try {
    do {
      again = false;
      await syncOnce();
    } while (again);
  } catch (e) {
    console.warn("sync:", e);
  } finally {
    syncing = false;
  }
}

async function syncOnce() {
  const st = S.status;
  if (!st) return;
  const phase = st.phase;
  if (phase !== "crashed") closeTag("crash");
  if (phase !== "stuck") closeTag("stuck");
  if (phase !== "decision") showDecision(null);
  // The New game dialog opened from the title screen with no game goes once there is a game,
  // also one started by another client or a restarted server (P5 review); so does the game-over
  // screen once the game is no longer over.
  if (phase !== "no_game") {
    closeTag(screens.NEWGAME_REQUIRED);
  }
  if (phase !== "over") closeTag("over");
  // No game: the title screen (Continue, New game, Load game ...); a game: the title screen goes,
  // unless the player opened it over the game (Main menu).
  title.titlePhase(phase);
  if (phase === "no_game" || phase === "crashed") {
    clearGame();
    if (phase === "crashed") {
      closeAll(["crash", "load", "newgame"]);
      if (!openTags().includes("crash")) screens.crashScreen(st);
    }
    return;
  }
  // An observed game is watched: the spectator bar is up (paused after a load or a reload).
  if (observing(st) && !tools.spectating() && !["over", "crashed", "no_game", "stuck"].includes(phase)) tools.startSpectating({ playing: false });
  if (phase === "running") return;
  await refreshView(st);
  if (S.status !== st && S.status.phase !== phase) return; // a newer status is being handled
  if (phase === "decision" && st.decision) showDecision(st.decision, (option) => api.answer(st.decision.id, option));
  if (phase === "over") {
    const key = `${gameKey}|${st.turn}`;
    if (overShown !== key) {
      overShown = key;
      closeAll();
      screens.gameOver(st);
    }
  }
  if (phase === "stuck") {
    const key = `${gameKey}|${st.turn}`;
    if (stuckShown !== key) {
      stuckShown = key;
      screens.stuckScreen(st);
    }
  }
  if (phase === "human") await onControl(st);
}

/** Every error toast (a refusal, a failed request) is also kept under Messages, at the current
 *  turn: a client-side entry (`local`, kind "refusal"), never sent to the server. A new game or
 *  a reloaded log drops them with the server's messages. */
setErrorHook((text) => {
  const t = S.status?.turn;
  if (!S.view || t === null || t === undefined) return;
  S.messages.push({ i: null, t, text: `[COLOR_NEGATIVE_TEXT]Refused:[COLOR_REVERT] ${text}`, player: me()?.player ?? null, kind: "refusal", local: true });
  if (currentTab() === "messages") renderBottom();
});

function clearGame() {
  if (!S.view && !S.map) return;
  discoveries.length = 0;
  setView(null);
  setMap(null);
  S.sel = null;
  S.messages = [];
  S.logNext = 0;
  S.report = null;
  resetMoments();
  gameKey = null;
  viewKey = null;
  lastTurn = null;
  clearDismissed();
  units.clearWaypoints();
  mapView.map = null;
  mapView.chunks.clear();
  mapView.request();
  renderTop();
  renderBottom();
  units.renderPanel();
  renderCityPanel();
}

/** The dialogs that belong to one game (closed when another game arrives); the load, options,
 *  tools and crash dialogs stay. */
const GAME_DIALOGS = ["city", "decision", "election", "event", "doom-event", "vote", "promotions", "spells", "trade", "leader", "diplomacy", "cities", "civics", "finance", "religion", "discovery", "techtree", "inspect", "gate", "over", "stuck", "takeover", "save", "armies", "governors", "vassals", "form-vassal", "capitulation", "crusade", "crusade-lend", "crusades", "troops", "sea", "seas"];

/** Fetches the view (and the map when its revision changed) when the status says it changed. */
async function refreshView(st) {
  const gk = st.game?.journal ?? st.game?.dir ?? "memory";
  const vk = `${gk}|${st.view_version}|${st.turn}|${st.reveal}|${st.phase}`;
  if (vk === viewKey && gk === gameKey) return;
  const view = await api.get("/api/view");
  if (!view) return;
  const newGame = gk !== gameKey;
  if (newGame) {
    S.messages = [];
    S.logNext = 0;
    S.report = null;
    S.sel = null;
    lastTurn = null;
    resetMoments();
    // Another game (new, loaded, started elsewhere): its deferred popups are asked again,
    // also at the turn the last game's were set aside (P5 review); waypoints not sent yet
    // were the last game's.
    clearDismissed();
    units.clearWaypoints();
    // The last game's dialogs are about its cities, units and questions, which this game does
    // not have: close them. A deferred popup still open (the city just founded asking what to
    // build, when a game is loaded over it) asked the server about a city that is gone ("no
    // such object") and, open, held back the new game's own popups. The popup loop then
    // carries on with this game's queue.
    for (const tag of GAME_DIALOGS) closeTag(tag);
    // Its battles are new to this page.
    resetShownBattles();
  }
  // Remember discoveries even during a blocking decision or another open dialog. Don’t
  // replay a save’s existing knowledge or announce a spectator’s AI research.
  if (newGame || tools.spectating() || observing(st) || me()?.player !== view.me?.player || me()?.team !== view.me?.team) discoveries.length = doomStarts.length = 0;
  else {
    discoveries.push(...newDiscoveries(me(), view.me));
    doomStarts.push(...startedEvents(me(), view.me));
  }
  setView(view);
  achievementsChanged();
  if (newGame || st.turn !== 0 || view.cities.some((c) => c.owner === me()?.player)) mapView.endOpening();
  if (newGame || !S.map || st.map_rev !== S.map.map_rev) {
    // The tiles changed since the map held (`/api/map?since=R&epoch=E`, phase 6); the whole
    // map for a new game or when the delta does not fit (another epoch: a restarted server).
    let map = null;
    let changed = "all";
    if (!newGame && S.map?.epoch && S.map.rev) {
      const reply = await api.get(`/api/map?since=${S.map.rev}&epoch=${encodeURIComponent(S.map.epoch)}`);
      if (reply) {
        try {
          ({ map, changed } = applyMapDelta(S.map, reply));
        } catch (e) {
          console.warn("map delta:", e.message);
          map = null;
        }
      }
    }
    if (!map) map = await api.get("/api/map");
    if (map) {
      setMap(map);
      mapView.setMap(map, changed);
      if (newGame) centerOnStart();
    }
  }
  gameKey = gk;
  viewKey = vk;
  if (newGame) tools.loadFlags();
  await refreshLog();
  // A leader who contacted you (first contact, a war declared on you) speaks: not while
  // watching the AI play your side.
  if (!tools.spectating() && !observing()) checkMoments();
  updateMarkers();
  units.viewChanged();
  syncTradeLayer();
  syncSeaLayer();
  trade.viewChanged();
  empire.viewChanged();
  renderTop();
  renderBottom();
  renderCityPanel();
  mapView.request();
}

async function refreshLog() {
  const next = S.view?.log_next;
  if (next === null || next === undefined) return;
  if (next < S.logNext) {
    S.messages = [];
    S.logNext = 0;
  }
  if (next === S.logNext) return;
  try {
    const fresh = S.logNext === 0;
    const r = await api.query("log", { since: S.logNext });
    S.messages.push(...r.entries);
    if (S.messages.length > 2000) S.messages.splice(0, S.messages.length - 2000);
    S.logNext = r.next;
    // World rituals (docs/CARDS.md): their news as alerts (a game's log read the first time: this
    // turn's only).
    ritualAlerts(r.entries, { fresh });
    doomAlerts(r.entries, { fresh });
  } catch {
    /* busy inside a decision */
  }
}

/** The map's markers while watching the AI: where this turn's combats and captures happened
 *  (from the located messages) and this game's flags. */
function updateMarkers() {
  if (!mapView) return;
  const watching = tools.spectating() || observing();
  const events = watching ? eventMarkers(S.messages, units.latestEventTurn()) : [];
  const flags = (S.flags ?? []).filter((f) => Array.isArray(f.plot)).map((f) => ({ x: f.plot[0], y: f.plot[1], n: f.flag }));
  // Engagement combat: your battles of this turn and the last, a click opens one (not while
  // observing: the view's battles are the followed player's).
  const battles = !observing() ? battleMarkers() : [];
  mapView.setOverlay({ events, flags, battles });
}

function centerOnStart() {
  if (startAt) {
    mapView.centerOn(startAt.x, startAt.y, { animate: false });
    startAt = null;
    return;
  }
  const m = me();
  const cap = [...S.cities.values()].find((c) => c.owner === m?.player && c.capital);
  const u = S.view?.units.find((x) => x.owner === m?.player);
  if (!cap && S.status?.turn === 0 && !observing() && !tools.spectating() && !S.map?.reveal && (hd2dPending || mapView.renderer() === "hd2d")) {
    const settler = S.view.units.find((x) => x.owner === m?.player && tname("UnitType", x.type) === "UNIT_SETTLER");
    if (settler) {
      mapView.frameOpening(settler);
      return;
    }
  }
  if (cap) mapView.centerOn(cap.x, cap.y, { animate: false });
  else if (u) mapView.centerOn(u.x, u.y, { animate: false });
  else if (S.map) mapView.centerOn(S.map.w / 2, S.map.h / 2, { animate: false });
}

/** The player has control: at a new turn, the turn report and the first ready group; then the
 *  deferred popups. */
async function onControl(st) {
  if (st.turn !== lastTurn) {
    // A turn this page saw come (not the first control point after a load or a reload).
    const turnCame = lastTurn !== null;
    lastTurn = st.turn;
    resetDismissed(st.turn);
    try {
      S.report = await api.query("report");
    } catch {
      S.report = null;
    }
    // Engagement combat: the battles fought since the player's last turn began open the battle
    // screens, oldest first (those this page showed already, the player's own attacks, do not);
    // after a load or a reload they are only listed (the turn report's Battles, with Watch).
    const ids = battlesToShow(S.report?.engagements);
    if (turnCame) showBattles(ids);
    else ids.forEach(battleShown);
    if (S.report && ((S.report.lines?.length ?? 0) > 0 || (S.report.messages?.length ?? 0) > 0)) {
      setTab("report");
      // A folded panel (phones fold it): its tab says there is news.
      if (document.body.classList.contains("bottom-closed")) document.querySelector('#bottom-tabs button[data-tab="report"]')?.classList.add("unread");
    } else renderBottom();
    // Civ4 starts a turn on the first unit waiting for orders (not while spectating).
    const g = S.sel ? S.units.get(S.sel.units[0])?.group : null;
    if (!tools.spectating() && (!S.sel || !S.view.pending.ready_groups.includes(g))) {
      // The first close-up is the settler's. The HUD offset at this zoom can put
      // the nearest ready group on a neighbouring tile instead.
      const start = mapView.opening?.group;
      if (!S.sel && S.groups.get(start)?.selectable) units.selectGroup(start);
      else units.selectNext();
    }
  }
  runPopups();
}

/** Shows the deferred popups one at a time, in C++ order (events, votes, elections, the capitulations to demand, then the
 *  Armageddon events that started, crusade calls, discoveries, research, idle cities); "Later" sets one aside for the turn. */
async function runPopups() {
  if (popupsRunning) return;
  popupsRunning = true;
  try {
    for (;;) {
      // The spectator mode leaves the questions to the AI (it plays every turn).
      // The battle screens (engagement combat) hold the popups until they close, and the battles
      // waiting to show until they have shown.
      if (S.status?.phase !== "human" || modalOpen() || sending() || tools.spectating() || document.body.classList.contains("battle-open") || battlesPending()) break;
      // (`Fight on` lasts while the demand stays due: another war asks again.)
      for (const t of [...S.fightOn]) if (!S.view?.pending?.capitulations?.some((d) => d.team === t)) S.fightOn.delete(t);
      const q = popupQueue(S.view?.pending, S.dismissed, S.status.turn, discoveries, doomStarts, S.fightOn);
      if (!q.length) break;
      const p = q[0];
      // Asked once per turn: answered, or set aside until the end-turn gate reopens it.
      S.dismissed.add(p.key);
      if (p.kind === "specialty") await screens.openSpecialty(p.specialty);
      else if (p.kind === "event") await screens.openEvent(p.event);
      else if (p.kind === "vote") await screens.openVote(p.vote);
      else if (p.kind === "election") await screens.openElection(p.election);
      else if (p.kind === "capitulation") {
        const c = S.cities.get(p.due.city);
        if (c) mapView.reveal(c.x, c.y);
        await openCapitulation(p.due);
      } else if (p.kind === "crusade") await crusade.openCall(p.call);
      else if (p.kind === "doom") {
        doomStarts.shift();
        await openDoomEvent(p.threshold);
      } else if (p.kind === "discovery") {
        discoveries.shift();
        await empire.openDiscovery(p, q[1]?.kind === "research");
      } else if (p.kind === "research") await empire.openTechTree({ popup: true });
      else {
        mapView.reveal(S.cities.get(p.city)?.x ?? 0, S.cities.get(p.city)?.y ?? 0);
        await openCity(p.city, { popup: true });
      }
      await new Promise((r) => setTimeout(r, 30));
    }
  } finally {
    popupsRunning = false;
  }
  if (!S.sel && S.status?.phase === "human" && !modalOpen() && !tools.spectating()) units.selectNext();
}

// ---------------------------------------------------------------------------------------------
// Cities list

function citiesList() {
  const mine = ownCities();
  return openModal({
    title: "Your cities",
    tag: "cities",
    wide: true,
    body: [
      mine.length
        ? h(
            "table.scores",
            h("tr", h("th", "City"), h("th", "City perk"), h("th", "Size"), h("th", "Producing"), h("th", "Growth")),
            mine.map((c) =>
              h(
                "tr.clickable",
                { onclick: () => (closeTag("cities"), mapView.centerOn(c.x, c.y), openCity(c.id)) },
                h("td.city-name", h("span.city-entry", hd2dSkin() ? settlementIcon(c) : null, h("b", c.capital && !hd2dSkin() ? "★ " : null, c.name, c.capital && hd2dSkin() ? isoIcon("capital", { px: 16, cls: "capital", title: "Capital" }) : null, c.outpost ? h("span.dim", " outpost") : null))),
                h("td", c.perk ? perkView(c.perk) : (c.specialty ?? "—")),
                h("td.city-size", String(c.size)),
                h("td.city-order", c.production ? h("span.city-entry", hd2dSkin() ? queueIcon(c.production) : null, h("span", dname(["UnitType", "BuildingType", "ProjectType", "ProcessType"][c.production.order], c.production.type), h("span.dim", ` (${turns(c.production.turns)})`))) : c.outpost ? h("span", { class: c.outpost.lane === "open" ? "" : "warn" }, c.outpost.text ?? "") : h("span.warn", "nothing")),
                h("td.city-grows", { class: !c.outpost && c.food_difference < 0 ? "warn" : "" }, cityGrowthText(c)),
              ),
            ),
          )
        : h("p.dim", "No cities yet."),
    ],
    // Vassals (docs/VASSALS.md): a vassal of your own cities, an empire-wide action.
    buttons: [{ label: "Form a Dominion…", onClick: () => (closeTag("cities"), openFormVassal()) }, { label: "Close", value: null }],
  });
}

// ---------------------------------------------------------------------------------------------
// Keys

/** The screens of the menu and the F keys (Civ4's advisors: F1 cities, F2 finances, F3 civics,
 *  F4 diplomacy, F5 military (this game's armies), F6 technology, F7 religion; F9 this game's
 *  governors). */
function openScreen(name) {
  if (!S.view) return;
  switch (name) {
    case "cities":
      return citiesList();
    case "finance":
      return empire.openFinance();
    case "civics":
      return empire.openCivics();
    case "diplomacy":
      return openDiplomacy();
    case "techs":
      return empire.openTechTree();
    case "religion":
      return empire.openReligion();
    case "governors":
      return openGovernors({ openCity: (id) => openCity(id) });
    case "vassals":
      return openVassals({ centerOn: (x, y) => mapView.centerOn(x, y) });
    case "armies":
      return openArmies({ select: (ids) => units.select(ids), centerOn: (x, y) => mapView.centerOn(x, y) });
    case "research":
      return empire.openTechTree();
    case "crusades":
      return crusade.openCrusades();
    case "seas":
      return seas.openSeasScreen();
    case "trade":
      return trade.openTradeScreen();
  }
}

const F_KEYS = { F1: "cities", F2: "finance", F3: "civics", F4: "diplomacy", F5: "armies", F6: "techs", F7: "religion", F8: "vassals", F9: "governors" };

/** Sets the map's layer. A layer the player picks (`manual`) ends the Sea layer's automatic
 *  switch: it stays when the selection ends. */
function setLayer(layer, manual = true) {
  if (manual) {
    seaAuto = null;
    tradeAuto = null;
  }
  mapView.setLayer(layer);
  for (const b of document.querySelectorAll("#mapwrap .layers button")) b.classList.toggle("active", b.dataset.layer === mapView.layer);
}

/** The Sea layer's automatic switch (sea.js, `autoSeaLayer`; docs/NAVAL.md section 10): its memory
 *  (null, or the layer to go back to) and the selection it last answered (`seaKey`: its units and
 *  whether it wanted the layer), so a layer the player picks while a ship is selected stays until
 *  the selection changes. */
let seaAuto = null;
let seaKey = "";

/** On by itself while a ship or a unit in boats is selected; back to the previous layer when the
 *  selection ends. */
function syncSeaLayer() {
  if (!mapView) return;
  const sel = (S.sel?.units ?? []).map((id) => S.units.get(id)).filter(Boolean);
  const ship = (u) => tname("DomainType", info("UnitType", u.type)?.domain) === "DOMAIN_SEA";
  const wants = !!S.sel && wantsSea(sel, ship);
  const key = `${(S.sel?.units ?? []).join(",")}|${wants}`;
  if (key === seaKey) return;
  seaKey = key;
  const r = autoSeaLayer(mapView.layer, seaAuto, wants);
  seaAuto = r.auto;
  if (r.layer !== mapView.layer) setLayer(r.layer, false);
}

/** The Trade layer's automatic switch (trade_view.js `autoTradeLayer`; docs/TRADE.md section 9),
 *  as the Sea layer's: on by itself while a Caravan is selected or the Trade screen or the
 *  Establish dialog is open. It runs before the Sea layer's, so a ship selected after a Caravan
 *  hands the Sea layer the layer the Trade layer replaced. */
let tradeAuto = null;
let tradeKey = "";

function syncTradeLayer() {
  if (!mapView) return;
  const sel = (S.sel?.units ?? []).map((id) => S.units.get(id)).filter(Boolean);
  const wants = (!!S.sel && wantsTrade(sel, trade.isCaravan)) || trade.tradeOpen();
  const key = `${(S.sel?.units ?? []).join(",")}|${wants}`;
  if (key === tradeKey) return;
  tradeKey = key;
  const r = autoTradeLayer(mapView.layer, tradeAuto, wants);
  tradeAuto = r.auto;
  if (r.layer !== mapView.layer) setLayer(r.layer, false);
}

/** The city Home / End selected last (Civ4's city selection, without the city screen), or null;
 *  selecting units clears it, as in Civ4. */
let citySel = null;

/** C++ CONTROL_NEXTCITY / CONTROL_PREVCITY (Home / End, Num+ / Num-) outside the city screen:
 *  the next / previous of the player's cities after the one selected (`cycleCities`), else the
 *  city at the look-at plot (`selectLookAtCity(true)`); then the map looks at it. */
function stepCity(forward) {
  const near = mapView?.center?.() ?? null;
  const dist = near && S.map ? (ax, ay, bx, by) => plotDistance(S.map, ax, ay, bx, by) : null;
  const c = cycleCity(ownCities(), citySel, forward, near, dist);
  if (!c) return;
  if (S.sel) units.clearSelection();
  citySel = c.id;
  mapView.centerOn(c.x, c.y);
}

/** The keys (also under `?`). Civ4's controls (CIV4ControlInfos.xml, CvGame::doControl): Enter
 *  ends the turn when the end-turn message is up (no group waits) and otherwise cycles to the
 *  next group (CONTROL_ENDTURN, priority 1, before CONTROL_CYCLEUNIT); Shift+Enter ends it
 *  whatever waits; Space ends it like Enter when the selection's actions do not take it (no
 *  selection: CONTROL_ENDTURN_ALT); C centres on the selection; Home / End the next /
 *  previous city; F10 the capital's screen; F1-F4, F6, F7 the advisors; Ctrl+S, Ctrl+L. Then
 *  ffh-play's own: W A S D held scroll the map (`K.scrollKey`; Civ4's W cycle is Tab and Enter
 *  here), Q / E zoom out / in (`K.zoomKey`; Civ4's Q quarry and E explore are on their buttons),
 *  Tab / Shift+Tab cycle forward / back (Civ4's Tab is chat), Ctrl+1/2/3/4 the layers, `?`,
 *  the arrows and `+`/`-`. Then the selection's action hotkeys from the XML (`units.hotkeyEvent`:
 *  F fortify or sleep, Space skip, B found, G go to, R road, Del delete, Backspace cancel, L load,
 *  U unload, Shift+P pillage, ...). */
function onKey(ev) {
  const t = ev.target;
  const typing = t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement || t instanceof HTMLSelectElement;
  if (ev.key === "Escape") {
    if (title.titleShown() && !modalOpen()) {
      // Over a running game, Escape resumes it.
      if (gameRunning()) title.hideTitle();
      return;
    }
    if (document.body.classList.contains("menu-open")) setMenu(false);
    else if (tools.cancelFlagPick()) toast("No flag.");
    // A dialog over a plot pick (the city screen over Wellspring's placement) takes it first.
    else if (modalOpen()) onEscape();
    else if (units.currentMode()) units.setMode(null);
    else if (units.clearWaypoints()) return;
    else if (!onEscape() && !modalOpen()) units.clearSelection();
    return;
  }
  const k = ev.key;
  const handled = () => ev.preventDefault();
  const ctrl = ev.ctrlKey || ev.metaKey;
  const plain = !ctrl && !ev.altKey && !ev.shiftKey;
  // Home / End in the city screen: its next / previous city (cycleCities with the screen up).
  const cityStep = { Home: 1, End: -1 }[k] ?? (ev.code === "NumpadAdd" ? 1 : ev.code === "NumpadSubtract" ? -1 : 0);
  if (cityStep && plain && !typing && stepCityScreen(cityStep, openTags().at(-1))) return handled();
  if (typing || modalOpen()) return;
  // The title screen takes no game keys (its buttons take Tab and Enter as any page's do).
  if (title.titleShown()) return;
  const dir = K.scrollKey(ev);
  if (dir) {
    if (!ev.repeat) mapView.scrollHold(dir, true);
    return handled();
  }
  const zoom = K.zoomKey(ev);
  if (zoom) {
    mapView.zoom(zoom);
    return handled();
  }
  const human = S.status?.phase === "human";
  // Ctrl+Left / Ctrl+Right turn the view a quarter, as in Civ4.
  const quarter = ctrl && !ev.altKey && !ev.shiftKey ? { ArrowLeft: -1, ArrowRight: 1 }[k] : undefined;
  if (quarter) {
    if (!ev.repeat) mapView.turnBy(quarter);
    return handled();
  }
  if (ctrl && !ev.altKey) {
    const lower = k.toLowerCase();
    if (lower === "s" && !ev.shiftKey) return handled(), S.view && screens.saveDialog();
    if (lower === "l" && !ev.shiftKey) return handled(), screens.loadScreen();
    const layer = { 1: "terrain", 2: "political", 3: "yield", 4: "sea", 5: "trade" }[k];
    if (layer) return handled(), setLayer(layer);
  }
  // Shift+F5: Trade (docs/TRADE.md, section 9), beside F5's Military.
  if (k === "F5" && ev.shiftKey && !ctrl && !ev.altKey) {
    handled();
    return openScreen("trade");
  }
  if (F_KEYS[k] && !ctrl && !ev.altKey) {
    handled();
    return openScreen(F_KEYS[k]);
  }
  if (cityStep && plain) {
    stepCity(cityStep > 0);
    return handled();
  }
  // F while watching the AI: flag the plot under the mouse (else pick one).
  if ((k === "f" || k === "F") && plain && (tools.spectating() || observing())) {
    const p = units.hoveredPlot();
    if (p) tools.openFlag(p.x, p.y);
    else tools.flagPrompt();
    return handled();
  }
  switch (k) {
    case "Enter":
      if (!ctrl && !ev.altKey) {
        // Shift+Enter: CONTROL_FORCEENDTURN. Enter: CONTROL_ENDTURN while the end-turn message
        // is up, else CONTROL_CYCLEUNIT.
        if (human && ev.shiftKey) endTurn(true);
        else if (human && endTurnMessage()) endTurn(false);
        else if (human) units.selectNext();
        return handled();
      }
      break;
    case "Tab":
      if (!ctrl && !ev.altKey) {
        units.selectNext({ forward: !ev.shiftKey });
        return handled();
      }
      break;
    case "c":
    case "C":
      if (plain) {
        if (S.sel) mapView.centerOn(S.sel.x, S.sel.y);
        return handled();
      }
      break;
    case "F10":
      if (plain) {
        // CONTROL_SELECTCAPITAL: the capital's city screen.
        const cap = ownCities().find((c) => c.capital);
        if (cap) {
          mapView.centerOn(cap.x, cap.y);
          openCity(cap.id);
        }
        return handled();
      }
      break;
    case " ":
      if (plain && !S.sel) {
        // CONTROL_ENDTURN_ALT: with no selection, Space ends the turn when nothing waits.
        if (human && endTurnMessage()) endTurn(false);
        return handled();
      }
      break;
    case "?":
      screens.keysHelp();
      return handled();
    case "ArrowLeft":
      mapView.pan(-2, 0);
      return handled();
    case "ArrowRight":
      mapView.pan(2, 0);
      return handled();
    case "ArrowUp":
      mapView.pan(0, 2);
      return handled();
    case "ArrowDown":
      mapView.pan(0, -2);
      return handled();
    case "+":
    case "=":
      if (!ctrl) {
        mapView.zoom(1);
        return handled();
      }
      break;
    case "-":
      if (!ctrl) {
        mapView.zoom(-1);
        return handled();
      }
      break;
  }
  // The selection's action hotkeys (Civ4's, from the XML). With Ctrl only a key the selection's
  // actions use (the browser keeps Ctrl+C, Ctrl+R, ...). Space with no action taking it (the
  // selected group cannot skip) ends the turn when the end-turn message is up (ENDTURN_ALT).
  if (!S.sel || ["Shift", "Control", "Alt", "Meta"].includes(k)) return;
  if (ctrl ? K.boundTo(units.currentActions(), ev, S.data) : k.length === 1 || ["Delete", "Backspace"].includes(k) || /^(Numpad|Key|Digit)/.test(ev.code ?? "")) {
    handled();
    units.hotkeyEvent(ev).then((ran) => {
      if (!ran && k === " " && plain && S.status?.phase === "human" && endTurnMessage()) endTurn(false);
    });
  }
}

// ---------------------------------------------------------------------------------------------
// Small screens (dom.js `compactScreen`: a phone upright or on its side): the menu folds into one
// button, the bottom panel starts folded and the side panel can fold.

function setMenu(open) {
  document.body.classList.toggle("menu-open", open);
  $("#btn-menu")?.setAttribute("aria-expanded", String(open));
}

function setBottomOpen(open) {
  document.body.classList.toggle("bottom-closed", !open);
  if (open) for (const b of document.querySelectorAll("#bottom-tabs button.unread")) b.classList.remove("unread");
}

// ---------------------------------------------------------------------------------------------
// Boot

/** The compass by the minimap: its needle points north, its tooltip says which way the view looks. */
function showHeading(dir) {
  const b = $("#turn-north");
  if (!b) return;
  b.style.setProperty("--north", `${-90 * dir}deg`);
  b.title = `Facing ${["north", "east", "south", "west"][dir]}. Click: face north`;
}

function wire() {
  const click = (id, f) => document.getElementById(id)?.addEventListener("click", f);
  click("end-turn", (ev) => endTurn(ev.shiftKey));
  click("btn-research", () => openScreen("research"));
  click("btn-techs", () => openScreen("techs"));
  click("btn-cities", () => openScreen("cities"));
  click("btn-civics", () => openScreen("civics"));
  click("btn-religion", () => openScreen("religion"));
  click("btn-armies", () => openScreen("armies"));
  click("btn-governors", () => openScreen("governors"));
  click("btn-vassals", () => openScreen("vassals"));
  click("btn-diplo", () => openScreen("diplomacy"));
  click("btn-crusades", () => openScreen("crusades"));
  crusade.init({ centerOn: (x, y) => mapView.centerOn(x, y) });
  click("btn-seas", () => openScreen("seas"));
  click("btn-rituals", () => openRitualsPanel());
  click("btn-trade", () => openScreen("trade"));
  trade.init({
    centerOn: (x, y) => mapView.centerOn(x, y),
    select: (ids) => units.select(ids),
    request: () => mapView.request(),
    sync: () => {
      tradeKey = "";
      syncTradeLayer();
    },
  });
  seas.init({ centerOn: (x, y) => mapView.centerOn(x, y), seaLayer: () => setLayer("sea"), focus: (id) => ((mapView.seaPanel = id), mapView.request()) });
  click("btn-tools", () => tools.openOptions());
  click("btn-achievements", () => openAchievements());
  click("btn-save", () => S.view && screens.saveDialog());
  click("btn-load", () => screens.loadScreen());
  click("btn-new", () => screens.newGame());
  click("btn-keys", () => screens.keysHelp());
  click("btn-title", () => title.showTitle({ game: gameRunning() }));
  click("zoom-in", () => mapView.zoom(1));
  click("zoom-out", () => mapView.zoom(-1));
  click("turn-left", () => mapView.turnBy(-1));
  click("turn-right", () => mapView.turnBy(1));
  click("turn-north", () => mapView.turnBy([0, -1, 2, 1][mapView.heading]));
  for (const b of document.querySelectorAll("#mapwrap .layers button")) b.addEventListener("click", () => setLayer(b.dataset.layer));
  for (const b of document.querySelectorAll("#bottom-tabs button[data-tab]")) {
    b.addEventListener("click", () => {
      setTab(b.dataset.tab);
      setBottomOpen(true);
    });
  }
  click("bottom-toggle", () => setBottomOpen(document.body.classList.contains("bottom-closed")));
  click("btn-menu", () => setMenu(!document.body.classList.contains("menu-open")));
  // A pick in the folded menu closes it; so does a touch anywhere else (on the map, that touch
  // only closes it: it does not also select or move).
  $("#menu")?.addEventListener("click", (ev) => ev.target.closest?.("button") && setMenu(false));
  document.addEventListener(
    "pointerdown",
    (ev) => {
      if (!document.body.classList.contains("menu-open") || ev.target.closest?.("#menu, #btn-menu")) return;
      setMenu(false);
      if (ev.target.closest?.("#mapwrap")) ev.stopPropagation();
    },
    { capture: true },
  );
  click("side-toggle", () => {
    const folded = document.body.classList.toggle("side-folded");
    const b = $("#side-toggle");
    b.setAttribute("aria-expanded", String(!folded));
    b.setAttribute("aria-label", folded ? "Unfold the panel" : "Fold the panel");
  });
  if (compactScreen()) setBottomOpen(false);
  document.addEventListener("ffh-research", () => S.view && empire.openTechTree());
  document.addEventListener("keydown", onKey);
  // Shift-right-click waypoints are sent when Shift is released (or the page loses the keys).
  document.addEventListener("keyup", (ev) => {
    if (ev.key === "Shift") units.shiftReleased();
    const dir = K.scrollKey(ev, { anyMods: true });
    if (dir) mapView.scrollHold(dir, false);
    // macOS sends no keyup for a letter released while Cmd is held: Cmd's own lets go of them all.
    if (ev.key === "Meta") mapView.scrollRelease();
  });
  window.addEventListener("blur", () => {
    units.shiftReleased();
    mapView.scrollRelease();
  });
  on("applied", () => refreshStatus());
  on("refused", () => refreshStatus());
  on("kick", () => refreshStatus());
  on("open-screen", (name) => openScreen(name));
  on("spectate", () => renderTop());
  on("game-started", (opts) => {
    title.titleSavesChanged();
    title.hideTitle();
    // A war start opens on the plot the enemy attacks, and says who comes.
    const war = opts?.war;
    const b = war?.confirmed;
    startAt = b ? { x: b.x, y: b.y } : null;
    if (b) toast(`You are ${war.player_name}. A stack of ${b.attacker_stack} units of ${war.attacker_name} is about to attack your ${b.defender_stack} units at (${b.x}, ${b.y}).`, "info", 15000);
    showSituations(opts?.situations);
    if (opts?.spectate) tools.startSpectating({ newGame: true });
    else if (tools.spectating()) tools.dropSpectating();
    closeAll();
    units.clearWaypoints();
    S.sel = null;
    gameKey = null;
    viewKey = null;
    clearDismissed();
    refreshStatus();
  });
  on("reopen-popups", () => {
    S.dismissed = new Set();
    runPopups();
  });
  on("select-ready", () => units.selectReady());
  // The end-turn gate's "Choose production": the first city with nothing to build, its build
  // list open (the popup "Later" set aside).
  on("open-idle-city", (id) => {
    const c = S.cities.get(id);
    if (!c) return;
    mapView.reveal(c.x, c.y);
    openCity(id, { popup: true });
  });
  on("modals-closed", () => S.status?.phase === "human" && runPopups());
  // A battle closed: the next waiting battle (one held back by the plan's), then the popups.
  on("battle-closed", () => {
    pumpBattles();
    if (S.status?.phase === "human") runPopups();
  });
  on("open-city", (id) => openCity(id));
  on("city-overlay", (o) => mapView.cityOverlay(o));
  on("city-hover", (p) => mapView.cityHover(p));
  on("center", (x, y) => mapView.centerOn(x, y));
  on("selection", () => {
    if (S.sel) citySel = null;
    syncTradeLayer();
    syncSeaLayer();
    units.renderPanel();
    renderTop();
  });
  on("mode", () => units.renderPanel());
  on("flag-plot", (x, y) => tools.openFlag(x, y));
  on("flash", (x, y) => mapView.flashTile(x, y, "hit"));
  on("flags", () => {
    updateMarkers();
    renderBottom();
  });
  on("spectate", () => updateMarkers());
  on("renderer", (r) => setRenderer(r));
}

/** Whether a game exists (by the phase: the view is not read during the AI turns, so after a
 *  reload then it is still null). */
function gameRunning() {
  const p = S.status?.phase;
  return !!p && p !== "no_game" && p !== "crashed";
}

async function boot() {
  // The phone's orientation, and the lock chosen in Options (orient.js): before anything lays out.
  initOrientation();
  // The music (docs/MUSIC.md): the remembered choice, and the first key or click it waits for.
  try {
    music.init();
  } catch (e) {
    console.warn("music:", e);
  }
  wire();
  // Battles open the battle screens as they come, except while the AI plays the player's slot.
  muteBattlesWhen(() => tools.spectating() || observing());
  // The title screen first: it shows while the client connects and stays when there is no game.
  title.initTitle({
    newGame: () => screens.newGame({ noGame: !gameRunning() }),
    load: () => screens.loadScreen(),
    keys: () => screens.keysHelp(),
    options: () => tools.openOptions(),
    achievements: () => openAchievements(),
    debug: () => openDebugMenu(),
    loadSave: async (name) => {
      try {
        await api.session("load", { name });
        emit("game-started");
      } catch (e) {
        toast(errorText(e), "error");
      }
    },
  });
  mapView = new MapView($("#mapwrap"), {
    click: (x, y, ev) => tools.flagClick(x, y) || units.click(x, y, ev),
    rightClick: (x, y, ev) => units.rightClick(x, y, ev),
    // What a controller's A on the selection's own plot does next (gamepad.js's legend).
    hereStep: (x, y) => units.hereStep(x, y),
    goes: (x, y) => units.goes(x, y),
    // A battle's marker (engagement combat): its watch screen.
    battleClick: (b) => openReport(b.id, { report: !b.has_log }),
    // A sea's name or badge on the Sea layer (docs/NAVAL.md 10): its panel.
    seaClick: (id) => seas.openSeaPanel(id),
    demandClick: (city) => {
      const due = observing() || S.status?.phase !== "human" ? null : S.view?.pending?.capitulations?.find((d) => d.city === city);
      if (due) openCapitulation(due);
    },
    hover: (x, y) => units.hoverAt(x, y),
    heading: showHeading,
    dblclick: (x, y) => {
      const c = [...S.cities.values()].find((q) => q.x === x && q.y === y && q.owner === me()?.player);
      if (c) openCity(c.id);
    },
  });
  units.initUnits(mapView, $("#unit-panel"));
  // A game controller on a phone (gamepad.js; idle on a computer and without a controller).
  initGamepad(mapView);
  renderTop();
  renderBottom();
  // The isometric renderer (docs/ISO.md), the M7 "HD pixel" sprites on a 2:1 board, deprecated:
  // the HD-2D map's fallback, or asked for with `?renderer=iso` (the tests, debugging); not a
  // choice in Options any more. It owns its own projection, so the art/flat switches leave it be.
  if (rendererChoice() === "iso") mapView.useIso(true);
  // (A page whose renderer is the HD-2D map boots in that map's interface, the isometric skin, not
  // in the 2D art's, which it would drop when the HD-2D map was ready -- after building it for a
  // second or two, in the middle of the HD-2D map's start.)
  hd2dPending = rendererChoice() === "hd2d";
  // Nor the flat map: the HD-2D map is the first map the player sees, the map's backdrop until then
  // (MapView.holdBackdrop: the flat map after 10 s, so the player can act).
  if (hd2dPending) mapView.holdBackdrop(true);
  // The HD-2D map (docs/HD2D.md), the default, built on the 3D renderer (docs/R3D.md): loaded on
  // demand; where it cannot run (no WebGL2, a software one, shaders too slow) the isometric map.
  // (Its import is asked for before the interface is dressed, a few hundred ms of script.)
  if (hd2dPending) useHd2d();
  syncSkin();
  // The art loads beside the data; the page works meanwhile (and without it). Whichever comes
  // first, the art reads the type indices by the engine's names once both are in (look.js
  // setLookData); lookLoaded() then redraws the interface with it.
  const art = loadLook();
  try {
    const [data, setup] = await Promise.all([api.get("/api/data"), api.get("/api/setup")]);
    setData(data);
    setLookData(data);
    S.setup = setup;
  } catch (e) {
    toast(`Cannot load the game data: ${e.message ?? e}`, "error", 60000);
    return;
  }
  api.watch(onStatus, onDisconnect);
  if (await art) lookLoaded();
  window.ffh.ready = true;
  // The battle screens' dev entry (docs/HUMAN.md, "The battle screens"): `?battle=<fixture>` opens
  // the battle plan over a fixture of the formation-battle prototype (no rules involved).
  const battle = pageParam("battle");
  if (battle) devBattle(battle);
}

/** The battle screens over fixture `name` (battle.js, loaded only then). */
async function devBattle(name) {
  const m = await import("./battle.js");
  await m.openDevBattle(name);
}

/** A parameter of the page's URL, or null. */
function pageParam(name) {
  try {
    return new URLSearchParams(globalThis.location?.search ?? "").get(name);
  } catch {
    return null;
  }
}

/** The art has loaded: the interface (the flat map's: the others wear the isometric one) redraws
 *  with its type and icons. */
function lookLoaded() {
  syncSkin();
  title.titleArt();
  renderTop();
  renderBottom();
  units.renderPanel();
}

/** Switches the map's renderer: "hd2d" or "flat" (Options), or "iso", the HD-2D map's fallback
 *  (useHd2d, a lost context). The isometric renderer owns the map on its own; leaving it turns it
 *  off and falls back to the flat one. */
function setRenderer(r) {
  // (A 3D map still starting gives way to it, MapView.useR3d.)
  mapView.ask(r);
  if (r !== "hd2d") endHd2dPending();
  if (r === "hd2d") {
    useHd2d();
    return;
  }
  if (mapView.r3d) mapView.useR3d(false);
  if (r === "iso") {
    mapView.useIso(true);
    syncSkin();
    return;
  }
  if (mapView.iso) mapView.useIso(false);
  syncSkin();
}

/** An HD-2D map is starting (main.js boot): the interface is already its own, and the
 *  flat map is not drawn meanwhile. */
let hd2dPending = false;

/** The boot's HD-2D start is over (or given up for another renderer). */
function endHd2dPending() {
  hd2dPending = false;
  mapView.holdBackdrop(false);
}

/** The interface follows the map: the isometric map's own (isoui.js) while it or the HD-2D map
 *  (which draws the same sprites, full bleed under the floating panels, as its look target) draws,
 *  else the 2D art's (or the plain one). Redraws what the two draw differently. */
function syncSkin() {
  const on = !!mapView.iso || mapView.r3d?.mode === "hd2d" || hd2dPending;
  // The HD-2D map wears a variant of it (hd2d.css html.hd2d: wood panels in gilt frames, a serif).
  // (Also while it is being prepared: the page opens in its dress, not in the isometric one for the
  // seconds the shaders take.)
  document.documentElement.classList.toggle("hd2d", mapView.r3d?.mode === "hd2d" || hd2dPending);
  // A city screen opened in one interface is not the other's (over the map or with its grid).
  if (on !== isoSkin() && openTags().includes("city")) closeTag("city");
  if (!setIsoSkin(on, mapView)) return;
  document.documentElement.classList.toggle("art", !on && !!look.art);
  if (on) undecorate(document.body);
  else decorate(document.body);
  mapView.resize();
  renderTop();
  renderBottom();
  units.renderPanel();
  renderCityPanel();
}

/** Turns the HD-2D map on; when it cannot run, says so and draws with its fallback, the isometric
 *  map. The remembered choice stays "hd2d": the next page tries again. */
async function useHd2d() {
  // A slow start is the shaders compiling (seconds on Windows' default Direct3D backend): say so,
  // at once when the renderer says it is about to compile there (r3d/map3d.js ready: the browser
  // draws nothing while it does, so a message due later would only show after).
  let said = false;
  let note = null;
  const say = () => {
    clearTimeout(slow);
    // (The message stays until the map is ready -- on Direct3D the screen freezes through each
    // program's compile, and a 6 s message was gone after the first.)
    // The title screen says it in its own status line (style.css hides the toast there).
    if (!said) {
      title.titleNote("Preparing the map");
      note = toast("Preparing the map…", "info", 120000);
      note?.classList.add("map-note");
    }
    said = true;
  };
  const slow = setTimeout(say, 1500);
  window.addEventListener("ffh:r3d-compiling", say);
  const ok = await mapView.useR3d(true, "hd2d");
  endHd2dPending();
  note?.click();
  title.titleNote("");
  clearTimeout(slow);
  window.removeEventListener("ffh:r3d-compiling", say);
  syncSkin();
  if (ok) return;
  // The isometric map is the HD-2D map's fallback: a note, not an error.
  if (mapView.r3dError?.code === "software-webgl") {
    toast(`${mapView.r3dError.message} Enable hardware acceleration in your browser (or add ?force3d=1 to try anyway); using the isometric map.`, "info", 15000);
  } else if (mapView.r3dError?.code === "slow-shaders") {
    toast(`${mapView.r3dError.message} Your browser's graphics backend compiles them too slowly; using the isometric map.`, "info", 15000);
  } else {
    toast("The HD-2D map cannot run in this browser (it needs WebGL2); using the isometric map.", "info", 10000);
  }
  setRenderer("iso");
}

// The HD-2D map lost its WebGL context (a driver reset): the isometric map (its fallback, as in
// useHd2d) until the page is reloaded.
window.addEventListener("ffh:r3d-lost", () => {
  if (!mapView.r3d) return;
  setRenderer("iso");
  toast("The HD-2D map lost its graphics context; using the isometric map until the page is reloaded.", "error");
});

// The HD-2D map's quality ladder hit its last step (r3d/map3d.js tuneQuality): the GPU is too slow
// for the full resolution. Most often a laptop's integrated GPU, which browsers on Windows use
// unless told otherwise (WebGL's "high-performance" preference does not switch it there).
window.addEventListener("ffh:r3d-slow", (ev) => {
  // "ANGLE (Intel, Intel(R) UHD Graphics (0x0000A788) Direct3D11 vs_5_0 ps_5_0, D3D11)" -> the device.
  const name = ev.detail?.gpu ?? "";
  const device = /^ANGLE \([^,]*,\s*([^,]*?)(?:\s*\(0x[0-9A-Fa-f]+\).*)?,[^,]*\)$/.exec(name)?.[1] ?? name;
  const gpu = device ? ` (${device})` : "";
  toast(`The HD-2D map draws slowly on this GPU${gpu}, so it is drawn at half resolution. If this computer has a faster graphics card, set your browser to use it (Windows: Settings → System → Display → Graphics → your browser → High performance).`, "info", 20000);
});

window.ffh = { S, get mapView() { return mapView; }, orient: orientState, units, screens, empire, tools, api, emit, ready: false, tab: currentTab, setLayer, openScreen, look, setRenderer, battlesPending };
boot();
