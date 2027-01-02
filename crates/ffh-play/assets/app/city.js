// The city screen (design §5.1 "Cities", §7 P6): the plots the city works (click to work a plot
// or stop working it), the specialists with their +/- buttons, food, production, commerce,
// happiness and health with their parts, culture, great people, buildings, religions, the
// garrison; hurry, draft, emphasis, automated citizens and production; the production queue
// and the chooser (units, buildings, projects (FfH rituals) and processes with cost and turns): a
// build's body builds it now, its + (or a Shift-click) appends it, a Ctrl-click puts it first (C++
// `CvNetPushOrder`'s flags), and the queue shows where it would go while one is pointed at
// (`queueGhost`); ↑ puts a queued order first, ✕ removes one while the queue holds several.
//
// Every button sends what the Civ4 city screen sends (`do_task`, `push_order`, `pop_order`; the ↑
// `order_first`), and the server says which are possible (the `city` query: `plus`/`minus` per specialist,
// `can_work` per plot, `enabled` per hurry and buildable item).

import * as api from "./api.js";
import { S, dname, playerName, unitLabel, tname, orderName, info, turns, me, emit, tidx, ORDER_KINDS } from "./state.js";
import { h, signed, setText, coarse, compactScreen, padMode, errorText, toast } from "./dom.js";
import { openModal, ask } from "./modals.js";
import { run } from "./commands.js";
import { YIELD_COLORS } from "./tiles.js";
import { look, uiIcon, typeIcon, barEl, pix } from "./look.js";
import { focusOn, isoSkin, hd2dSkin, isoIcon, queueIcon, refreshCityPanel } from "./isoui.js";
import { canPutFirst, orderPlace, plotState, raiseOutpostLine, removeWords, specialistOutput, withArticle } from "./citywork.js";
import { infoTip, moodTip, roomText } from "./infotips.js";
import { waypointView } from "./armies.js";
import { governanceView } from "./governors.js";
import { addHelp } from "./help.js";
import { keywordChips, remindersNode } from "./keywords.js";
import { speedChips } from "./speeds.js";
import { perkView } from "./perks.js";
import { render as markup } from "./markup.js";
import { withCalc, calcTip } from "./calc.js";
import { guardChipText, guardTipLines, besiegedLines, guardsEntry } from "./guard_view.js";
import { raidTone } from "./raids.js";
import { cityRouteLines } from "./trade_view.js";
import { cityDefenseLines } from "./plot_tip.js";

// ---- Outposts in the help display (docs/NAVAL.md, section 9) -----------------------------------

addHelp({
  id: "outposts",
  group: "Playing",
  order: 6,
  title: "Outposts and lanes",
  body: () => {
    // The numbers are the served defines (`S.data.defines`); one not served leaves its sentence
    // without the number.
    const d = S.data?.defines ?? {};
    const q = (k, text, without) => (typeof d[k] === "number" ? text(d[k]) : without);
    return [
      h(
        "ul",
        h("li", "A Settler founds a city or, by its second action (Found outpost), an outpost. The site: where a city can be founded, next to the ocean, on another landmass than your capital's."),
        h("li", `An outpost: ${q("outpost_max_pop", (v) => `population ${v} at most`, "a capped population")}; works and owns the 8 tiles around it; can't build anything; no governor; no maintenance; not counted as a city for maintenance, civics or the city limit; never a capital. Its land is improved by workers from other cities. A player with outposts only is eliminated. Taken, it stays an outpost.`),
        h("li", raiseOutpostLine(d.outpost_raise_cost)),
        h("li", "Its lane: over water in your range to the nearest of your cities that is not an outpost. While the lane is open the outpost's resources reach you and it trades; the Sea layer draws it."),
        h("li", `Cut (it crosses a sea an enemy holds) or no lane: the outpost is off your trade network, and the players holding that sea with ships on Patrol there share ${q("lane_raid_gold", (v) => `${v} gold`, "gold")} per turn. After ${q("lane_starve_turns", (v) => `${v} turns`, "some turns")} it starves: -1 population per turn (to 1), and it is no port.`),
        h("li", `A sea on an open lane where an enemy patrols without holding it: that enemy gains ${q("lane_raid_gold_contested", (v) => `${v} gold`, "gold")} per turn; the lane stays open.`),
        h("li", "A Privateer or a Pirate on Patrol doubles its side's gold from the lanes of that sea."),
        h("li", "Far shores: on a map with landmasses no civilization starts on, Gems, Silk and Incense are moved there, with extra mana deposits. A resource none of your landmasses holds says so in its tooltip."),
      ),
    ];
  },
});

const GROUPS = [
  [0, "Units"],
  [1, "Buildings"],
  [2, "Rituals"],
  [3, "Processes"],
];

/** The human's cities in the game's order (C++ city loop: creation order, here by id). */
export function ownCities() {
  return [...S.cities.values()].filter((c) => c.owner === me()?.player).sort((a, b) => a.id - b.id);
}

/** Whether the human owns city `id`. */
export function ownCity(id) {
  return S.cities.get(id)?.owner === me()?.player;
}

/** The open city screen's previous / next (`go`), for Home / End (C++ CONTROL_NEXTCITY /
 *  PREVCITY with the city screen up: `cycleCities`, the screen moves to that city); null while
 *  no city screen is open, or the screen is a production popup (it has no previous / next). */
let screenGo = null;

/** Home / End in the city screen: moves it to the next (`step` 1) or previous (-1) city. Whether
 *  a city screen took the key (it is the top dialog). */
export function stepCityScreen(step, topTag) {
  if (!screenGo || topTag !== "city") return false;
  screenGo(step);
  return true;
}

/** Opens city `id`'s screen. With `popup` (an idle city's chooser at a control point, design
 *  §2.3) it is the build prompt instead: a compact dialog with the city's numbers, its queue and
 *  what it can build (`promptView`), "Open city" (the full screen; the prompt is set aside) and
 *  "Later"; it closes once production is chosen. Resolves with "chosen", "later" or null (closed). */
export async function openCity(id, { popup = false } = {}) {
  focusOn(id);
  let cityId = id;
  let result = null;
  const title = () => {
    const city = S.cities.get(cityId);
    return popup ? `What should ${city?.name ?? "the city"} build?` : (city?.name ?? `City ${cityId}`);
  };
  // With the isometric map's interface the screen is Civ4's: the map frames the city and its plots
  // are worked by clicking them there (MapView.cityOverlay), the screen's parts in panels at the
  // sides. The build prompt is a dialog of its own (`promptView`).
  // A phone has no room for the screen's panels around the city: it gets the whole-screen dialog.
  // At tablet widths two sidebars would cover the outer rings of workable tiles.
  const compact = hd2dSkin() && !popup ? window.matchMedia("(max-width: 1000px), (max-height: 600px)") : null;
  let overlay = isoSkin() && !popup && !compactScreen() && !compact?.matches;
  const m = openModal({ title: title(), body: [h("p.dim", "…")], tag: "city", wide: true, className: overlay ? "city-screen city-overlay" : popup ? "city-screen build-prompt" : "city-screen", buttons: [] });
  // The prompt sits at the right of the isometric map (iso.css): the city, centred, stays in view.
  if (popup && isoSkin() && !compactScreen()) {
    const at = S.cities.get(id);
    if (at) emit("center", at.x, at.y);
  }
  // A refused task changes nothing: the screen is read again either way (a toggle shows the
  // city's state, not the click).
  const task = async (t, data1 = -1, data2 = -1, option = false) => {
    await run({ c: "do_task", city: cityId, task: tidx("TaskType", t), data1, data2, option, alt: false, shift: false, ctrl: false });
    load();
  };
  /** The city as last read (its `ritual_head`: a world ritual in progress at the head). */
  let current = null;
  /** The number of the last read begun, and of the one on screen (`load`). Between the two the
   *  queue's rows may show another order at an index than the city has: ↑ and ✕ wait. */
  let loading = 0;
  let shown = 0;
  /** A ritual in progress at the head of the queue (docs/CARDS.md) loses its
   *  production when an action takes it off the head: asked first, Cancel focused. */
  const abandonOk = async () => {
    const head = current?.id === cityId ? current.ritual_head : null;
    if (!head) return true;
    return !!(await ask("Ritual", head.confirm, [
      { label: "Abandon", value: true, danger: true },
      { label: "Cancel", value: null },
    ], { tag: "abandon-ritual" }));
  };
  /** Orders a build: `how` as `orderPlace` has it ("now", "queue" or "first"). */
  const choose = async (order, type, how) => {
    const shift = how === "queue";
    const ctrl = how === "first";
    const head = current?.ritual_head;
    const same = head && order === tidx("OrderType", "ORDER_CREATE") && type === head.project;
    if (!shift && !same && !(await abandonOk())) return;
    const reply = await run({ c: "push_order", city: cityId, order, data: type, alt: false, shift, ctrl });
    if (!reply) return;
    if (popup && !shift) {
      result = "chosen";
      m.close("chosen");
    } else load();
  };
  const remove = async (index) => {
    if (shown !== loading) return;
    if (index === 0 && !(await abandonOk())) return;
    if (await run({ c: "pop_order", city: cityId, index })) load();
  };
  /** Puts the queue's order `index` first, whether or not the city could order it now. The
   *  production in it is the city's, not the order's, so none is lost; a ritual at the head loses
   *  its own. The server refuses if another order is at `index`; the queue is read again then too. */
  const putFirst = async (index) => {
    if (shown !== loading) return;
    const { order, type } = current.queue[index];
    if (!(await abandonOk())) return;
    await run({ c: "order_first", city: cityId, index, order, data: type });
    load();
  };
  const go = (step) => {
    const list = ownCities();
    const i = list.findIndex((c) => c.id === cityId);
    if (list.length < 2 || i < 0) return;
    cityId = list[(i + step + list.length) % list.length].id;
    setText(m.el.querySelector(".modal-head h2"), title());
    m.el.setAttribute("aria-label", title());
    emit("center", S.cities.get(cityId).x, S.cities.get(cityId).y);
    load();
  };
  /** The queue's head stays over the builds where the screen has room (advisors.css `.queue-head`):
   *  its height, which scrolling a build into view leaves free. */
  const headRoom = new ResizeObserver(([e]) => m.el.style.setProperty("--queue-head", `${Math.ceil(e.borderBoxSize[0].blockSize)}px`));
  const load = async () => {
    const n = ++loading;
    let c;
    try {
      c = await api.query("city", { city: cityId });
    } catch (e) {
      m.setBody(h("p.warn", errorText(e)));
      return;
    }
    if (m.closed || n !== loading) return;
    // The same city again: its panels stay scrolled where they were, and a key's focus on the build
    // it was on (its + pressed again adds another).
    const again = current?.id === c.id;
    const scrolled = again ? [...m.el.querySelectorAll(".city-col")].map((e) => e.scrollTop) : [];
    const focus = again && m.el.contains(document.activeElement) && document.activeElement.matches(".build-item > :focus-visible") ? document.activeElement : null;
    current = c;
    shown = n;
    m.el.dataset.city = String(cityId);
    m.el.dataset.realm = tname("CivilizationType", c.owner === me()?.player ? me()?.civ : S.players.get(c.owner)?.civ) ?? "";
    m.setBody(popup ? promptView(c, { choose, remove, putFirst, reload: load }) : screen(c, { task, choose, remove, putFirst, overlay, reload: load, close: () => m.close(null) }));
    if (hd2dSkin()) {
      filterBuilds(m.el);
      if (!overlay && !popup) cityJumps(m.el);
    }
    headRoom.disconnect();
    const head = m.el.querySelector(".queue-head");
    if (head) headRoom.observe(head);
    m.el.querySelectorAll(".city-col").forEach((e, i) => (e.scrollTop = scrolled[i] ?? 0));
    if (focus) m.el.querySelector(`.build-item > .${focus.classList[0]}[data-order="${focus.dataset.order}"][data-type="${focus.dataset.type}"]`)?.focus({ preventScroll: true });
    if (overlay) {
      const mine = me()?.player;
      // A click works the plot of the city these plots are of (Previous / Next may have moved on).
      emit("city-overlay", {
        id: c.id, x: c.x, y: c.y, owner: c.owner, plots: c.plots,
        frame: compact ? () => cityFrame(m.el) : null,
        onPlot: (p) => cityId === c.id && workable(p) && task("TASK_CHANGE_WORKING_PLOT", p.i),
        tipOf: (p) => plotTipNodes(p, mine, c),
      });
    }
  };
  const layout = () => {
    m.el.classList.toggle("city-overlay", overlay);
    for (const e of m.el.querySelectorAll(".city-nav,.city-jumps")) e.remove();
    if (hd2dSkin() && !overlay) m.el.dataset.scene = "town";
    else delete m.el.dataset.scene;
    if (overlay && hd2dSkin()) {
      const head = m.el.querySelector(".modal-head");
      const h2 = head?.querySelector("h2");
      if (head && h2) {
        const prev = h("button.city-nav.prev", { title: "The previous city [End]", "aria-label": "Previous city", onclick: () => go(-1) }, "‹ Prev");
        const next = h("button.city-nav.next", { title: "The next city [Home]", "aria-label": "Next city", onclick: () => go(1) }, "Next ›");
        head.insertBefore(prev, h2);
        h2.after(next);
      }
      m.setButtons([]);
    } else {
      m.setButtons(
        popup
          ? [
              {
                label: "Open city",
                title: "Open the city screen. The prompt is set aside for this turn.",
                onClick: () => {
                  // Closed first: the city screen's dialog shares the tag and would close it as null.
                  result = "later";
                  m.close("later");
                  openCity(cityId);
                },
              },
              { label: "Later", value: "later", title: "Leave the city idle for now. End turn lists idle cities." },
            ]
          : [
              { label: "Previous city", onClick: () => go(-1), title: "The previous city [End]" },
              { label: "Next city", onClick: () => go(1), title: "The next city [Home]" },
              { label: "Close", value: null },
            ],
      );
    }
  };
  const reflow = () => {
    if (m.closed) return;
    if (overlay) emit("city-overlay", null);
    overlay = !compact.matches;
    layout();
    load();
  };
  compact?.addEventListener("change", reflow);
  layout();
  load();
  if (!popup) screenGo = go;
  const v = await m.done;
  headRoom.disconnect();
  compact?.removeEventListener("change", reflow);
  if (overlay) emit("city-overlay", null);
  refreshCityPanel();
  if (screenGo === go) screenGo = null;
  return result ?? v;
}

// ---------------------------------------------------------------------------------------------

function yieldNumbers(y) {
  if (!y) return h("span.dim", "?");
  // With the art: each yield's 8 px icon and its number (docs/ART.md 11.5).
  if (look.art || isoSkin()) return h("span.yields", y.map((v, j) => (v > 0 ? h("span.yield-n", { title: dname("YieldType", j) }, uiIcon("yield", j, 8), pix(String(v))) : null)));
  return h("span.yields", y.map((v, j) => (v > 0 ? h("span", { style: { color: YIELD_COLORS[j] } }, String(v)) : null)));
}

/** The isometric interface's icon of something to build (a unit's figure, a building's ...). */
function buildIcon(order, type) {
  const el = queueIcon({ order, type });
  el.classList.add("build-icon");
  return el;
}

/** Whether a click on city plot `p` does something (the view's `can_alter`: the centre automates
 *  the citizens). */
function workable(p) {
  return !!p.can_alter;
}

/** What a click on city plot `p` does (the grid's tooltip; the map's in the overlay). */
function plotTip(p, mine) {
  const ours = p.owner === mine;
  if (p.i === 0) return "The city's own tile. Let the governor pick the citizens";
  if (!p.revealed) return "Unexplored";
  if (p.worked) return "Worked. Take the citizen off it (they become a specialist)";
  if (p.worked_by !== null && p.worked_by !== undefined) return `Worked by ${S.cities.get(p.worked_by)?.name ?? "another city"}${ours ? ". Take it for this city" : ""}`;
  if (!ours) return "Not your tile";
  return p.can_work ? "Work this tile" : "Not workable now";
}

/** The city's plots as a grid north up, centred on the city. */
function plotGrid(c, task) {
  const w = S.map?.w ?? 0;
  const wrap = !!S.map?.wrap_x;
  const rel = (p) => {
    let dx = p.x - c.x;
    if (wrap && w) {
      if (dx > w / 2) dx -= w;
      if (dx < -w / 2) dx += w;
    }
    return { dx, dy: p.y - c.y };
  };
  let r = 1;
  for (const p of c.plots) {
    const { dx, dy } = rel(p);
    r = Math.max(r, Math.abs(dx), Math.abs(dy));
  }
  const cells = new Map(c.plots.map((p) => [`${rel(p).dx},${rel(p).dy}`, p]));
  const mine = me()?.player;
  const rows = [];
  for (let dy = r; dy >= -r; dy--) {
    for (let dx = -r; dx <= r; dx++) {
      const p = cells.get(`${dx},${dy}`);
      if (!p) {
        rows.push(h("div.cplot.none"));
        continue;
      }
      const centre = p.i === 0;
      const ours = p.owner === mine;
      const cls = [centre ? "centre" : "", p.worked ? "worked" : "", p.worked_by !== null && p.worked_by !== undefined ? "other" : "", !p.revealed ? "hidden" : "", ours ? "" : "foreign"].filter(Boolean).join(" ");
      rows.push(
        h(
          "button.cplot",
          {
            class: cls,
            title: plotTip(p, mine),
            "data-i": p.i,
            disabled: !workable(p),
            onclick: () => task("TASK_CHANGE_WORKING_PLOT", p.i),
          },
          centre ? h("span.ccity", "★") : null,
          p.revealed ? yieldNumbers(p.yields) : null,
        ),
      );
    }
  }
  return h("div.cgrid", { style: { gridTemplateColumns: `repeat(${2 * r + 1}, 1fr)` } }, rows);
}

// --- the screen's icons ----------------------------------------------------------------------

/** The art's yield and commerce icons outside the isometric interface (`uiIcon`). */
const ART_ICON = { food: ["yield", 0], production: ["yield", 1], commerce: ["yield", 2], gold: ["commerce", 0], research: ["commerce", 1], culture: ["commerce", 2], espionage: ["commerce", 3] };
const COMMERCE_NAMES = ["gold", "research", "culture", "espionage"];

/** Short stand-ins for the icons the art's interface lacks (the flat debug renderer's). */
const ICON_WORDS = { population: "●", happy: "☺", unhappy: "☹", health: "♥", unhealthy: "☠", greatpeople: "GP", defense: "⛨", cities: "bld", religion: "rel", civics: "emp", mana: "✦" };

/** Interface icon `name` (the isometric interface's `ui_<name>_s`, else the art's), 16 CSS px or
 *  32 when `big`; a short stand-in when there is no icon. */
function ic(name, big = false, title = null) {
  const art = ART_ICON[name];
  const el = isoSkin() ? isoIcon(name, { px: big ? 32 : 16, title }) : art ? uiIcon(art[0], art[1], big ? 16 : 8, { title }) : null;
  return el ?? h("span.ic-word", { title }, ICON_WORDS[name] ?? name);
}

/** A citizen token (citywork.js draws the same on the map): the person, or `inner` (a
 *  specialist's icon), in a ring; `kind` "" (works a plot), "spec", "free", "idle" or "angry". */
function token(kind, inner = null) {
  return h(`span.ctoken${kind ? `.${kind}` : ""}`, inner ?? ic("population"));
}

/** A plot's yields as icons, one per point (citywork.js `drawPips`), `max` icons a yield at most. */
function pips(yields, max = 5) {
  const out = [];
  (yields ?? []).forEach((v, j) => {
    if (v <= 0) return;
    const name = ["food", "production", "commerce"][j];
    for (let k = 0; k < Math.min(v, max); k++) out.push(ic(name));
    if (v > max) out.push(h("span.pip-n", String(v)));
  });
  return h("span.pips", out);
}

/** The specialist a citizen taken off a plot becomes (DEFAULT_SPECIALIST), or null. */
function defaultSpecialist() {
  const s = S.data?.defines?.default_specialist ?? -1;
  return s >= 0 ? s : null;
}

const capital = (s) => s.charAt(0).toUpperCase() + s.slice(1);

/** What a click on a filled slot of city `c`'s specialist row `s` does (citywork.js). */
function removeHint(c, s) {
  const dflt = defaultSpecialist();
  return removeWords(s, c.citizens_automated, dflt, dflt === null ? "" : dname("SpecialistType", dflt));
}

// --- citizens ----------------------------------------------------------------------------------

/** The city's people, one token each, where they are: on the plots they work (the map shows the
 *  same tokens), in specialist slots, without work, or angry. A click on a plot's citizen takes
 *  them off it (they become the default specialist); on a specialist, makes them the default
 *  specialist, sends a default specialist to a plot, or takes back the player's choice while the
 *  governor picks (`removeWords`). Then the specialists by type: their slots, filled and open. */
function citizensView(c, task) {
  const worked = c.plots.filter((p) => p.i !== 0 && p.worked);
  const people = [];
  const dflt = defaultSpecialist();
  for (const p of worked) {
    people.push(
      h(
        "button.cperson",
        {
          tip: `Works a tile: ${yieldWords(p.yields)}. Take them off it${dflt !== null ? ` (they become ${withArticle(dname("SpecialistType", dflt))})` : ""}.`,
          onmouseenter: () => emit("city-hover", { x: p.x, y: p.y }),
          onmouseleave: () => emit("city-hover", null),
          onclick: () => task("TASK_CHANGE_WORKING_PLOT", p.i),
        },
        token(""),
        pips(p.yields, hd2dSkin() ? 1 : 3),
      ),
    );
  }
  let specialists = 0;
  for (const s of c.specialists) {
    for (let k = 0; k < s.count; k++) {
      specialists++;
      people.push(
        h(
          "button.cperson",
          { disabled: !s.minus, tip: infoTip("SpecialistType", s.specialist, { hint: s.minus ? `${capital(removeHint(c, s))}.` : null }), onclick: () => task("TASK_CHANGE_SPECIALIST", s.specialist, -1) },
          token("spec", typeIcon("specialist", s.specialist, 16)),
          specialistGives(c, s.specialist),
        ),
      );
    }
  }
  const idle = Math.max(0, c.extra_population);
  for (let k = 0; k < idle; k++) people.push(h("span.cperson", { tip: "Without work: needs a tile or an open slot." }, token("idle"), h("span.pips.dim", "idle")));
  const angry = Math.max(0, c.happiness.angry);
  for (let k = 0; k < angry; k++) people.push(h("span.cperson", { tip: "Angry: refuses to work. More happiness brings them back." }, token("angry"), h("span.pips.bad", "angry")));
  const counts = [
    `${worked.length} ${worked.length === 1 ? "tile" : "tiles"} worked`,
    specialists ? `${specialists} specialist${specialists > 1 ? "s" : ""}` : null,
    idle ? `${idle} idle` : null,
    angry ? h("span.bad", `${angry} angry`) : null,
  ].filter(Boolean);
  return h(
    "div.section.citizens",
    h(
      "div.sec-head",
      h("h4", "Citizens"),
      h(
        "label.toggle",
        { tip: "The governor picks the tiles and specialists. You can still choose one yourself." },
        h("input", { type: "checkbox", checked: c.citizens_automated, id: "city-auto-citizens", onchange: (ev) => task("TASK_SET_AUTOMATED_CITIZENS", -1, -1, ev.target.checked) }),
        " Governor picks",
      ),
    ),
    h("div.cpeople", people),
    h("div.dim.ccounts", counts.flatMap((x, i) => (i ? [" · ", x] : [x]))),
    specialistSlots(c, task),
  );
}

/** "+3 food, +1 commerce". */
function yieldWords(y) {
  return (y ?? []).map((v, j) => (v ? `${signed(v)} ${dname("YieldType", j).toLowerCase()}` : null)).filter(Boolean).join(", ") || "nothing";
}

/** What one specialist of type `s` gives city `c`, as icons and numbers (`sign` -1: what leaving
 *  costs). */
function specialistGives(c, s, sign = 1) {
  const e = specialistOutput(c, s, info("SpecialistType", s));
  if (!e) return null;
  const bits = [];
  (e.yields ?? []).forEach((n, j) => n && bits.push(h("span.give", ic(["food", "production", "commerce"][j]), signed(sign * n))));
  (e.commerces ?? []).forEach((n, j) => n && bits.push(h("span.give", ic(COMMERCE_NAMES[j]), signed(sign * n))));
  if (e.great_people) bits.push(h("span.give", ic("greatpeople"), signed(sign * e.great_people)));
  return bits.length ? h("span.gives", bits) : null;
}

/** The specialists by type: a filled slot per specialist (click: `removeWords`), an open slot per
 *  free place (click: a citizen takes it), the free specialists (from buildings, settled Great
 *  People, events, and spells) in their own colour; the types the city cannot employ yet in one line. */
function specialistSlots(c, task) {
  const rows = [];
  const locked = [];
  for (const s of c.specialists) {
    const unlimited = s.can_add && s.count >= s.max;
    if (!s.count && !s.free && !s.max && !s.can_add) {
      // (The great people who settle in a city are specialists too, but never a slot to open.)
      if (!/^SPECIALIST_GREAT_/.test(info("SpecialistType", s.specialist)?.type ?? "")) locked.push(h("span.locked", { tip: infoTip("SpecialistType", s.specialist, { hint: "No slot here yet: buildings open them." }) }, typeIcon("specialist", s.specialist, 16) ?? dname("SpecialistType", s.specialist)));
      continue;
    }
    const name = dname("SpecialistType", s.specialist);
    const slots = [];
    for (let k = 0; k < s.free; k++) slots.push(h("span.slot.free", { tip: `A free ${name}: doesn't use a citizen.` }, typeIcon("specialist", s.specialist, 16)));
    for (let k = 0; k < s.count; k++) slots.push(h("button.slot.full", { disabled: !s.minus, "aria-label": s.minus ? `${name}: ${removeHint(c, s)}` : name, title: s.minus ? `${name}: ${removeHint(c, s)}` : name, onclick: () => task("TASK_CHANGE_SPECIALIST", s.specialist, -1) }, typeIcon("specialist", s.specialist, 16)));
    const open = unlimited ? 1 : Math.max(0, s.max - s.count);
    for (let k = 0; k < open; k++) slots.push(h("button.slot.open", { disabled: !s.plus, "aria-label": `Make a citizen ${withArticle(name)}`, title: s.plus ? `A citizen becomes ${withArticle(name)}` : "No citizen to spare", onclick: () => task("TASK_CHANGE_SPECIALIST", s.specialist, 1) }, "+"));
    rows.push(
      h(
        "div.spec",
        { "data-specialist": s.specialist },
        typeIcon("specialist", s.specialist, 16),
        h("span.spec-name", { tip: infoTip("SpecialistType", s.specialist) }, name, specialistGives(c, s.specialist)),
        h("span.slots", slots),
      ),
    );
  }
  return [
    h("h4.sub", "Specialists"),
    rows.length ? h("div.specs", rows) : h("p.dim", "No specialist slots."),
    locked.length ? h("div.locked-line.dim", locked) : null,
  ];
}

// --- mood, health and the rest -----------------------------------------------------------------

/** How many more citizens the city takes before trouble (`room`), as a badge: green with room,
 *  amber at the limit, red past it. */
function roomBadge(room, tip) {
  const cls = room > 0 ? "good" : room === 0 ? "zero" : "bad";
  return h(`span.room.${cls}`, { tip }, ic(room < 0 ? "unhappy" : "population"), room > 0 ? `+${room}` : String(room));
}

function moodView(c) {
  const hp = c.happiness;
  const he = c.health;
  const happyNotes = [hp.hurry_anger_timer ? `Hurry anger for ${turns(hp.hurry_anger_timer)}` : null, hp.conscript_anger_timer ? `Draft anger for ${turns(hp.conscript_anger_timer)}` : null];
  return h(
    "div.section.mood",
    h("h4", "Mood and health"),
    h(
      "div.mood-row",
      { tip: () => moodTip(c, true, ic, happyNotes) },
      h("span.count", ic("happy"), String(hp.happy)),
      h("span.vs", "vs"),
      h("span.count", ic("unhappy"), String(hp.unhappy)),
      roomBadge(hp.happy - hp.unhappy, roomText(c, true)),
    ),
    h(
      "div.mood-row",
      { tip: () => moodTip(c, false, ic) },
      h("span.count", ic("health"), String(he.good)),
      h("span.vs", "vs"),
      h("span.count", ic("unhealthy"), String(he.bad)),
      roomBadge(he.good - he.bad, roomText(c, false)),
    ),
  );
}

/** The Wonder city `c` holds (docs/CARDS.md, section 1): its name and help. */
function wonderView(c) {
  if (c.wonder === null || c.wonder === undefined) return null;
  const name = dname("TechType", c.wonder);
  const e = info("TechType", c.wonder);
  return h(
    "section.section.city-wonder",
    { "aria-label": "Wonder", tip: infoTip("TechType", c.wonder, { title: `✦ Wonder: ${name}` }) },
    h("h4", "✦ Wonder"),
    h("div.wonder-title", name),
    e?.help ? h("div.small", markup(e.help)) : null,
  );
}

function specialtyView(c, reload) {
  if (c.outpost) return null;
  const pending = c.specialty_pending && c.owner === me()?.player;
  const choose = pending ? h("button.choose-specialty", {
    "data-choose-specialty": c.id,
    onclick: async (ev) => {
      const button = ev.currentTarget;
      button.disabled = true;
      try {
        const p = await api.query("pending");
        const offer = p.specialties?.find(o => o.city === c.id);
        if (offer) {
          const { openSpecialty } = await import("./screens.js");
          await openSpecialty(offer);
        }
        await reload?.();
      } catch (e) { toast(errorText(e), "error"); }
      finally { button.disabled = false; }
    },
  }, "Choose perk") : null;
  return h("section.section.specialty", { "aria-label": "City perk" },
    h("h4", "City perk"),
    c.perk ? perkView(c.perk) : h("p", c.specialty ?? (pending ? "Choose 1 of 3 permanent city perks before ending this turn." : `Unlocks at Culture level ${c.perk_level} (${c.perk_level_name}): choose 1 of 3 permanent city perks.`)),
    choose,
  );
}

function siegeView(c) {
  const s = c.siege;
  if (!s) return null;
  const color = s.state === "starvation" ? ".bad" : s.state === "hunger" ? ".warn" : "";
  return h("section.section.siege-status", { "aria-label": "Siege" },
    h("h4", "Siege"),
    h(`p${color}`, `Siege turn ${s.turn}`),
    h("p", s.text),
    s.required !== null ? h("p.small.dim", `${s.besiegers} besieging soldiers; ${s.required} required against ${s.garrison} defenders. Requires at least 3 and half the land combat units in the city, rounded up. Animals do not count. An open harbor prevents siege turns.`) : null,
  );
}

/** Raids (docs/RAIDS.md, section 8; the city query's `raid`): its state, the rule, the raiders and
 *  what is taken a turn, with its calculation as the tooltip. */
function raidView(c) {
  const r = c.raid;
  if (!r) return null;
  const by = (r.raiders ?? []).map((x) => `the ${x.owner_name} ${x.name}`);
  const tone = raidTone(r);
  return h(
    "section.section.raid-status",
    { "aria-label": "Raid" },
    h("h4", "Raid"),
    h(`p${tone ? `.${tone}` : ""}`, r.label),
    h("p", r.text),
    by.length ? h("p.raid-raiders", `Raiders: ${by.join(", ")}.`) : null,
    r.state === "stripped" ? null : withCalc(h("p.raid-take", `Lost: ${r.lost} production and commerce per turn. Raiders' gold: ${r.gold} per turn.${r.research ? ` Raiders' research: ${r.research} per turn.` : ""}`), r.calc),
  );
}

/** Trade (docs/TRADE.md, section 9; the city query's `routes`): the routes from the city and into
 *  it, each with its pay to this city, and how many routes it may be the origin of. */
function routesView(c) {
  const lines = cityRouteLines(c.routes);
  if (!c.routes) return null;
  return h(
    "section.section.city-routes",
    { "aria-label": "Routes" },
    h("h4", "Routes"),
    lines.length ? lines.map((l) => h(`p.city-route.${l.kind}${/Closed:/.test(l.text) ? ".warn" : ""}`, l.text)) : h("p.dim", "None."),
    h("p.small.dim", c.routes.limit),
  );
}

/** The sally posture (docs/RAIDS.md, section 4; the city query's `sally`, its owner's): a select
 *  of the three postures sending `city_sally`, the chosen one's rule under it and the shared
 *  rule of a sally. */
function sallyView(c, reload) {
  const s = c.sally;
  if (!s) return null;
  const cur = s.options.find((o) => o.name === s.posture) ?? s.options[0];
  const set = async (posture) => {
    if (await run({ c: "city_sally", city: c.id, posture })) reload();
  };
  return h(
    "section.section.sally",
    { "aria-label": "Sally" },
    h("h4", "Sally"),
    h(
      "label.sally-row",
      h("span", "Posture "),
      h(
        "select.sally-posture",
        { "aria-label": "Sally posture", onchange: (ev) => set(ev.target.value) },
        s.options.map((o) => h("option", { value: o.name, selected: o.name === s.posture }, o.label)),
      ),
    ),
    h("p.sally-text", cur?.text ?? ""),
    h("p.small.dim.sally-rule", s.rule),
  );
}

/** The Planar Gate (the city query's `planar_gate`, its owner's): what it calls and when, its
 *  charge, the owner's gate creatures, and a button for each creature it can be set to. */
function planarGateView(c, reload) {
  const k = c.planar_gate;
  if (!k) return null;
  const name = dname("UnitType", k.creature);
  const mine = c.owner === me()?.player;
  const set = async (unit) => {
    if (await run({ c: "gate_creature", city: c.id, unit })) reload();
  };
  const option = (o) => {
    const on = o.unit === k.creature;
    return h(
      `button.gate-option${on ? ".on" : ""}`,
      { "data-unit": o.unit, "aria-pressed": String(on), disabled: !mine || !!o.why, onclick: () => on || set(o.unit) },
      buildIcon(0, o.unit),
      h("span.gate-name", dname("UnitType", o.unit)),
      h("span.gate-when", o.why ?? `${o.cost} charge · ${turns(o.turns)}`),
    );
  };
  return h(
    "section.section.planar-gate",
    { "aria-label": "Planar Gate" },
    h("h4", "Planar Gate"),
    h("p.gate-next", k.turns ? `${name} in ${turns(k.turns)}` : `${name} ready: arrives when you have fewer than ${k.limit} gate creatures`),
    h("div.gate-bar", { role: "progressbar", "aria-valuenow": k.charge, "aria-valuemax": k.cost }, h("div", { style: `width:${Math.round((100 * k.charge) / k.cost)}%` })),
    withCalc(h("p.small.gate-calc", `Charge ${k.charge}/${k.cost}, +${k.rate} per turn · Gate creatures ${k.creatures}/${k.limit}`), k.calc),
    h("div.gate-options", k.options.map(option)),
  );
}

/** The city's part of the Armageddon ending (docs/ARMAGEDDON_ENDING.md; the city query's
 *  `ending`): its lifeboat line, the Endless Winter's and, for a civilization that razes its own cities, Raze city
 *  (asked first; `raze_city`), disabled with its reason. Null when the city has neither. */
function endingView(c, close) {
  const e = c.ending;
  if (!e) return null;
  const raze = e.raze;
  const onRaze = async () => {
    const ok = await ask("Raze city", `Raze ${c.name}? The city is destroyed.${e.lifeboat ? " It is a lifeboat." : ""}`, [
      { label: "Raze", value: true, danger: true },
      { label: "Cancel", value: null },
    ], { tag: "raze-city" });
    if (ok && (await run({ c: "raze_city", city: c.id }))) close();
  };
  return h(
    "section.section.ending",
    { "aria-label": "Armageddon" },
    h("h4", "Armageddon"),
    e.lifeboat ? h("p.ending-lifeboat", e.lifeboat) : null,
    e.winter ? h("p.ending-lifeboat", h("b", "❄ Endless Winter"), `: ${e.winter}`) : null,
    raze ? h("button.raze-city.danger", { disabled: !raze.enabled, title: raze.why ?? "Destroy this city.", onclick: onRaze }, "Raze city") : null,
    raze && !raze.enabled && raze.why ? h("p.small.dim", raze.why) : null,
  );
}

/** The city screen's Guards chip (`Guards 4/5 · Wall Guard`), or null without guards: its tooltip
 *  the count, the growth's calculation (calc.js), the muster's line, and the Guard reminder. */
function guardsChip(g) {
  if (!g) return null;
  const { head, muster } = guardTipLines(g);
  const tip = () => h("div.guards-tip", h("div", head), calcTip(g.calc), muster ? h("div.guards-muster", muster) : null, remindersNode(g.reminders));
  return h(`span.chip.guards${g.alive < g.of ? ".warn" : ""}`, { tip, tabIndex: 0 }, guardChipText(g));
}

function growthView(c) {
  const ct = c.culture_threshold;
  return h(
    "div.section.city-growth",
    h(
      "div.meter",
      { tip: `Culture ${c.culture}/${ct}${c.culture_level !== null ? ` (${dname("CultureLevelType", c.culture_level)})` : ""}, ${signed(c.culture_rate ?? 0)} per turn: it grows the city's borders.` },
      ic("culture"),
      ct > 0 ? barEl(c.culture / ct, "culture", { w: 60 }) : null,
      h("span", `${c.culture}/${ct}`),
      // The culture level and the culture per turn, on a line of their own under the bar.
      h("span.dim.culture-level", `${c.culture_level !== null && c.culture_level !== undefined ? `${dname("CultureLevelType", c.culture_level)} · ` : ""}${signed(c.culture_rate ?? 0)} per turn`),
    ),
    h(
      "div.meter",
      { tip: "A Great Person is born when the points reach the empire's threshold." },
      ic("greatpeople"),
      h("span", `${c.great_people.progress} Great Person points`, h("span.dim", ` · ${signed(c.great_people.rate)} per turn`)),
    ),
    h(
      "div.chips.stats",
      h("span.chip", { tip: () => cityDefenseLines(c.defense_damage).map((l) => h("div", l)) }, ic("defense"), `${c.defense}%`),
      // Raids (docs/RAIDS.md, section 8): contested, overrun or stripped.
      c.raid ? h(`span.chip.raid.${raidTone(c.raid)}`, { tip: c.raid.text }, c.raid.state === "stripped" ? "Stripped" : c.raid.label) : null,
      // City guards (docs/SIEGES.md; guard_view.js): the squad's count and type, its tooltip the
      // count, the growth's calculation, the muster and the Guard keyword's reminder.
      guardsChip(c.guards),
      c.besieged ? h("span.chip.bad.besieged", { tip: () => h("div", besiegedLines(c).map((l) => h("div", l))) }, "Besieged") : null,
      // Named seas (docs/NAVAL.md 10): the harbour, open or blockaded.
      c.harbour ? h(`span.chip${c.harbour.state === "blockaded" ? ".bad" : ""}.harbour`, { tip: c.harbour.text }, c.harbour.text) : null,
      h("span.chip", { tip: "Upkeep: gold per turn" }, ic("gold"), c.maintenance ? `−${c.maintenance}` : "0"),
      h("span.chip.dim", `Founded turn ${c.founded}`),
    ),
  );
}

// --- the yields at the top ---------------------------------------------------------------------

/** The city's yields at a glance: size, food (grown less eaten, the growth bar, when it grows),
 *  production (the current build's bar and turns), then where the commerce goes. */
function summaryView(c, reload, overlay = false) {
  return h("div.city-summary", summaryRow(c), overlay ? null : wonderView(c), overlay ? null : specialtyView(c, reload), commerceView(c));
}

/** The summary's first row: the size, food (surplus, growth) and production. With `prompt` (the
 *  build prompt, which lists the queue under it) an idle city's production reads "per turn". */
function summaryRow(c, { prompt = false } = {}) {
  const f = c.food;
  const y = (i) => c.yields.find((v) => v.yield === i) ?? { rate: 0 };
  const prod = c.production;
  const foodCls = f.difference > 0 ? "good" : f.difference < 0 ? "bad" : "";
  const grows = f.difference > 0 ? h("span.when", { tip: `Grows to size ${c.size + 1} in ${turns(f.turns)}` }, "→ ", ic("population"), String(c.size + 1), ` in ${turns(f.turns)}`) : f.difference < 0 ? h("span.when.bad", "starving") : h("span.when.dim", "not growing");
  return h(
    "div.cs-row",
    h(
      "span.cs-size",
      { tip: `Size ${c.size}${c.capital ? ", the capital" : ""}` },
      ic("population", true),
      h("b", String(c.size)),
      c.capital ? h("span.capital", { title: "Capital" }, "★") : null,
      c.outpost ? h("span.dim", " outpost") : null,
      c.disorder ? h("span.bad", " in disorder") : null,
      c.occupation ? h("span.bad", ` occupied ${c.occupation}`) : null,
    ),
    h(
      "div.cs-gauge.food-gauge",
      { tip: `Food: ${y(0).rate} grown, ${f.consumption} eaten by the citizens; ${f.stored}/${f.threshold} stored` },
      h("div.cs-top", ic("food", true), h(`b.cs-big.${foodCls || "even"}`, signed(f.difference)), h("span.cs-sub", String(y(0).rate), ic("food"), " − ", String(f.consumption), ic("population"))),
      h("div.cs-top", f.threshold > 0 ? barEl(f.stored / f.threshold, "food", { w: 60, next: (f.stored + f.difference) / f.threshold }) : null, grows),
    ),
    h(
      "div.cs-gauge.production-gauge",
      { tip: prod.current ? `Production: ${prod.rate} per turn; ${prod.stored}/${prod.needed ?? "-"}` : "Nothing is being built" },
      h("div.cs-top", ic("production", true), h("b.cs-big.prod", String(prod.rate)), h("span.cs-sub", prod.current ? productionName(c) : c.outpost ? "outposts can't build" : prompt ? "per turn" : h("span.bad", "nothing in production"))),
      prod.current && prod.needed ? h("div.cs-top", barEl(prod.stored / prod.needed, "production", { w: 60, next: (prod.stored + prod.rate) / prod.needed }), h("span.when", c.queue[0]?.turns !== null && c.queue[0]?.turns !== undefined ? `in ${turns(c.queue[0].turns)}` : "")) : null,
    ),
  );
}

function productionName(c) {
  const o = c.queue[0];
  return o ? orderName(o.order, o.type) : "";
}

/** Where the commerce goes: the city's commerce, split by the empire's rates into a bar, then each
 *  commerce's total with its parts (the split's share, specialists, buildings, religions, the
 *  empire's own, processes, casters, mana tiles, the modifier, the city perk's multiplier). */
function commerceView(c) {
  const raw = (c.yields.find((v) => v.yield === 2) ?? { rate: 0 }).rate;
  // (Espionage only when it counts: with espionage off its parts are culture's, server side.)
  const ks = c.commerces.filter((k) => (k.commerce === 3 ? k.rate !== 0 : k.rate || k.rates || k.specialists || k.buildings || k.religions || k.empire || k.process || k.casters || k.mana || k.percent > 0));
  const split = ks.filter((k) => k.rates > 0);
  const total = split.reduce((a, k) => a + k.rates, 0);
  const bar = h(
    "div.cs-split",
    h("div.cs-split-pct", split.map((k) => h("span", { style: { flex: `${k.rates} 1 0` } }, `${k.percent}%`))),
    h(
      "div.cs-split-bar",
      split.length
        ? split.map((k) => h(`span.seg.${COMMERCE_NAMES[k.commerce]}`, { style: { flex: `${k.rates} 1 0` }, title: `${dname("CommerceType", k.commerce)}: ${k.rates} (${k.percent}%)` }, ic(COMMERCE_NAMES[k.commerce]), String(k.rates)))
        : h("span.seg.none", "—"),
    ),
  );
  const outs = ks.map((k) => {
    const name = COMMERCE_NAMES[k.commerce];
    const parts = [];
    const add = (n, icon, tip) => n && parts.push(h("span.part", { title: tip }, parts.length ? ` ${n < 0 ? "−" : "+"} ` : n < 0 ? "−" : "", String(Math.abs(n)), icon));
    add(k.rates, null, `From the city's commerce at ${k.percent}%`);
    add(k.specialists, ic("population"), "From specialists");
    add(k.buildings, ic("cities"), "From buildings");
    add(k.religions, ic("religion"), "From religions");
    add(k.empire, ic("civics"), "From the empire (its traits and civics)");
    add(k.process, ic("production"), "Production turned to it");
    add(k.casters, ic("mana"), "From casters in the city");
    add(k.mana, ic("mana"), "From worked mana tiles (Magocracy)");
    add(k.luxuries, ic("happy"), "From luxuries (Consumption)");
    if (k.modifier) parts.push(h("span.part", { title: "Buildings, wonders and the empire's bonuses" }, ` ${k.modifier > 0 ? "+" : "−"}${Math.abs(k.modifier)}%`));
    if (k.perk_percent && k.perk_percent !== 100) parts.push(h("span.part", { title: "The city perk multiplies the result" }, ` ×${k.perk_percent / 100}`));
    return h(
      `div.cs-out.${name}`,
      { tip: `${dname("CommerceType", k.commerce)}: ${k.rate} per turn` },
      h("span.cs-out-top", ic(name, true), h("b", String(k.rate))),
      h("span.cs-out-parts", parts.length ? parts : "0"),
    );
  });
  return h(
    "div.cs-row.cs-commerce",
    h("span.cs-raw", { tip: `Commerce: ${raw} from worked tiles and trade routes, split by the empire's rates` }, ic("commerce", true), h("b.cs-big.com", String(raw))),
    h("span.cs-arrow", "→"),
    total || raw ? bar : h("span.dim", "no commerce"),
    h("span.cs-arrow", "→"),
    h("div.cs-outs", outs.length ? outs : h("span.dim", "nothing")),
  );
}

/** The map's tooltip over city plot `p` (the overlay's `tipOf`): what a click does, what the
 *  plot gives and, for a plot to work, who leaves their place for it (`next_worker`). */
function plotTipNodes(p, mine, c) {
  const line = (...xs) => h("div.ptip-line", xs);
  const gives = (y, sign = 1, research = 0) =>
    h("span.gives", (y ?? []).map((v, j) => (v ? h("span.give", ic(["food", "production", "commerce"][j]), signed(sign * v)) : null)), research ? h("span.give", ic("research"), signed(sign * research)) : null);
  const state = plotState(p, mine);
  const dflt = defaultSpecialist();
  switch (state) {
    case "home":
      return [h("b", "The city's own tile"), line("Always worked, by nobody: it is free."), p.yields ? line(gives(p.yields, 1, p.research)) : null, line(h("span.dim", "Let the governor pick the citizens"))];
    case "hidden":
      return [h("b", "Unexplored")];
    case "worked":
      return [
        h("b", "Worked"),
        line(gives(p.yields, 1, p.research)),
        line(h("span.dim", "Take the citizen off it")),
        dflt !== null ? line(token("spec", typeIcon("specialist", dflt, 16)), ` ${withArticle(dname("SpecialistType", dflt))}`, specialistGives(c, dflt)) : null,
      ];
    case "other":
      return [h("b", `Worked by ${S.cities.get(p.worked_by)?.name ?? "another city"}`), line(gives(p.yields, 1, p.research)), p.owner === mine ? line(h("span.dim", "Take it for this city")) : null];
    case "free": {
      const w = c.next_worker;
      let from = null;
      if (w?.idle) from = line(token("idle"), " a citizen without work takes it");
      else if (w?.specialist !== undefined) from = line(token("spec", typeIcon("specialist", w.specialist, 16)), ` the ${dname("SpecialistType", w.specialist)} leaves`, specialistGives(c, w.specialist, -1));
      else if (w?.plot !== undefined) {
        const q = c.plots.find((x) => x.i === w.plot);
        from = line(token(""), " moves off a tile:", gives(q?.yields, -1, q?.research));
      } else from = line(h("span.bad", "No citizen to spare"));
      return [h("b", "Work this tile"), line(token("ghost"), gives(p.yields, 1, p.research)), from];
    }
    default:
      return [h("b", p.owner === mine ? "Cannot be worked now" : "Not your tile"), p.yields ? line(gives(p.yields, 1, p.research)) : null];
  }
}

/** The hint line of a national unit whose limit is a price: how many the player has, how many
 *  at the normal cost, and the cost past them. */
function nationalHint(b) {
  if (b.national_normal === undefined) return "";
  return `National: you have ${b.national_have}; ${b.national_normal} at the normal cost, then ${b.national_over_percent}%.`;
}

function buildingsView(c, reload) {
  const b = c.buildings.map((x) => h("span.chip", { tip: infoTip("BuildingType", x.building) }, typeIcon("building", x.building, 8), dname("BuildingType", x.building), x.free && !x.real ? h("span.dim", " (free)") : null));
  const r = c.religions.map((x) => h("span.chip", typeIcon("religion", x.religion, 8), dname("ReligionType", x.religion), x.holy ? h("span.good", " ★ holy city") : null));
  // The city's garrison, its guards as one entry (`Guards: 5 Wall Guard`), then who else stands in
  // the city, another player's with their leader. Another's city says nothing of its garrison: all.
  const chip = (u) => h("span.chip", h("span", unitLabel(u), u.owner !== me()?.player ? h("span.dim", ` (${playerName(u.owner)})`) : null));
  const soldiers = c.garrison.filter((u) => !u.guard);
  const own = c.army_garrison ? new Set(c.army_garrison) : null;
  const units = soldiers.filter((u) => !own || own.has(u.id)).map(chip);
  const others = own ? soldiers.filter((u) => !own.has(u.id)).map(chip) : [];
  const guards = guardsEntry(c.garrison.filter((u) => u.guard).map((u) => u.type), (t) => dname("UnitType", t));
  if (guards) units.push(h("span.chip.guards-entry", guards));
  return [
    h("div.section", h("h4", `Buildings (${b.length})`), b.length ? h("div.chips", b) : h("p.dim", "None.")),
    r.length ? h("div.section", h("h4", "Religions"), h("div.chips", r)) : null,
    h("div.section", h("h4", `Garrison (${units.length - (guards ? 1 : 0)})`), units.length ? h("div.chips", units) : h("p.dim", "Nobody.")),
    others.length ? h("div.section", h("h4", `Also in the city (${others.length})`), h("div.chips", others)) : null,
  ];
}

// The server prices and checks each unit. Send its id even for a single offer so
// an old city screen never drafts a different unit at a different price.
function draftView(c, task) {
  const d = c.draft;
  if (!d) return null;
  if (!d.choices.length) return h("div.dim.small", `Draft unavailable · ${d.why}`);
  const quota = d.specialty ? "Citizen Militia · extra draft" : `${Math.max(0, d.limit - d.used)} of ${d.limit} drafts left this turn`;
  const anger = d.anger ? `+${d.anger} unhappiness for ${turns(d.turns)}` : "No added unhappiness";
  return h(
    "div",
    h("div.small", quota, " · ", anger),
    h("div.row", d.choices.map((x) => {
      const cost = x.enabled ? `${x.population} pop. (${c.size} → ${c.size - x.population})` : `needs size ${x.minimum}`;
      return h("button.small", {
        disabled: !x.enabled, "data-draft": x.unit, tip: infoTip("UnitType", x.unit),
        onclick: () => task("TASK_CONSCRIPT", x.unit),
      }, `Draft ${dname("UnitType", x.unit)} · ${cost}`);
    })),
  );
}

function manageView(c, task, waypoint) {
  // A ritual at the head of the queue (docs/CARDS.md): its gold hurry stays, disabled, with the
  // server's reason (`Cannot be hurried with gold (Ritual).`).
  const hurries = c.hurries.map((x) => {
    const label = `${dname("HurryType", x.hurry)}${x.gold ? ` (${x.gold} gold)` : ""}${x.population ? ` (${x.population} pop.)` : ""}`;
    // Why it is disabled: the ritual's reason, else the gate's failing check (`why`).
    const why = x.enabled ? null : (x.reason ?? x.why ?? null);
    const button = h(
      `button.small${x.reason ? ".hurry-ritual" : ""}`,
      { disabled: !x.enabled, "data-hurry": x.hurry, title: why ?? dname("HurryType", x.hurry), "aria-label": why ? `${label}: ${why}` : null, onclick: () => task("TASK_HURRY", x.hurry) },
      label,
    );
    const note = why ?? (x.population ? `+${x.production} production${x.anger_turns ? `. 1 unhappiness for ${turns(x.anger_turns)} (does not stack)` : ""}.` : null);
    return note ? [button, h("span.dim.small.hurry-note", note)] : button;
  });
  // A governed city's emphasis is its role's (shown, not chosen).
  const governed = !!c.governance?.governed;
  const emphasize = c.emphasize.map((on, e) =>
    h(
      "label.toggle",
      { title: governed ? "Set by the city's role" : `${on ? "Turn off" : "Turn on"} ${dname("EmphasizeType", e)}` },
      h("input", { type: "checkbox", checked: on, disabled: governed, "data-emphasize": e, onchange: (ev) => task("TASK_SET_EMPHASIZE", e, -1, ev.target.checked) }),
      ` ${dname("EmphasizeType", e)}`,
    ),
  );
  return h(
    "div.section",
    h("h4", "Orders"),
    hurries.length ? h("div.row", hurries) : null,
    draftView(c, task),
    // A governed city's production is always its governor's (this game's governors).
    c.governance?.governed
      ? null
      : h("label.toggle", h("input", { type: "checkbox", checked: c.production.automated, id: "city-auto-production", onchange: (ev) => task("TASK_SET_AUTOMATED_PRODUCTION", -1, -1, ev.target.checked) }), " Automate production (the governor chooses)"),
    emphasize.length ? h("details", h("summary", governed ? "Emphasis (the governor's)" : "Emphasis"), h("div.checks", emphasize)) : null,
    waypoint,
  );
}

/** The production queue (`ol.queue`), with a row kept for the ghost (`queueGhost`); an empty
 *  queue is one open slot. */
function queueView(c, { remove, putFirst }) {
  // This game's governors: a governed city's production is its governor's; the player places
  // empire orders there (units, wonders, palaces, rituals), which can be taken off.
  const locked = !!c.governance?.governed;
  return h(
    `ol.queue${c.queue.length ? "" : ".empty"}`,
    c.queue.length
      ? c.queue.map((o, i) =>
          h(
            "li",
            orderCells(o),
            // A muster pick (docs/MUSTER.md): a lead order, labelled with its army.
            o.muster ? h("span.muster-tag", { title: "Joins the group when trained. A lead order: it stays ahead of the city's own orders." }, `${hd2dSkin() ? "" : " · "}Muster: ${o.muster}`) : o.empire ? empireTag() : null,
            canPutFirst(c, i) ? h("button.small.put-first", { title: "Put first", "aria-label": `Put ${orderName(o.order, o.type)} first`, onclick: () => putFirst(i) }, "↑") : null,
            // The exe pops an order only while the queue holds more than one (CvGameInterface
            // `getOrderQueueLength() > 1`); the only order is replaced by choosing another.
            // In a governed city only an empire order comes off (the governor resumes after it).
            // A muster pick always comes off (the last one ends the muster).
            o.muster || (locked ? o.empire : c.queue.length > 1)
              ? h("button.small.remove", { title: o.muster ? "Take the muster order off" : locked ? "Take the empire order off" : "Remove from the queue", "aria-label": `Remove ${orderName(o.order, o.type)}`, "data-index": i, onclick: () => remove(i) }, "✕")
              : null,
          ),
        )
      : h("li.dim", locked ? "The governor chooses when your turn ends" : "Nothing is being built"),
    h("li.queue-ghost", { "aria-hidden": "true" }),
  );
}

/** An order's icon, name and turns in the queue (`o`: { order, type, turns }). */
function orderCells(o) {
  return [hd2dSkin() ? queueIcon(o) : null, h("span.order-name", orderName(o.order, o.type)), h("span.dim.order-turns", o.turns !== null ? ` ${turns(o.turns)}` : "")];
}

function empireTag() {
  return h("span.dim.empire-tag", hd2dSkin() ? "Empire order" : " · empire order");
}

/** How a click or a key with these modifiers orders a build (`orderPlace`). */
function howOf(ev) {
  return ev.shiftKey ? "queue" : ev.ctrlKey || ev.metaKey ? "first" : "now";
}

/** The queue's preview: while the pointer or the focus is on a build's body or on its +, a ghost
 *  row stands in queue `list` where the order would go (`orderPlace`), the order it would replace
 *  struck through; Shift and Ctrl held move it. Returns `watch(el, item, b, how)`: `el` (in the
 *  list entry `item`) orders buildable `b`, always as `how` when given. A finger points at nothing
 *  before it taps, so a touch screen has no ghost (style.css drops its row). */
function queueGhost(c, list) {
  const rows = [...list.children];
  const ghost = rows.pop();
  let aim = null;
  let held = "now";
  const draw = () => {
    const how = aim && (aim.how ?? held);
    const place = aim && orderPlace(c, aim.b.order, aim.b.type, how);
    ghost.classList.toggle("on", !!aim);
    rows.forEach((row, i) => row.classList.toggle("replaced", !!place && i === place.replaces));
    list.insertBefore(ghost, (place && c.queue.length ? rows[place.at] : null) ?? null);
    if (!aim) return ghost.replaceChildren();
    ghost.replaceChildren(...[...orderCells(aim.b), c.governance?.governed ? empireTag() : null].filter(Boolean));
    aim.item.classList.toggle("adding", how === "queue" && !c.governance?.governed);
    // A queue longer than its box scrolls to the ghost.
    if (list.scrollHeight > list.clientHeight) list.scrollTop = ghost.offsetTop - list.offsetTop - (list.clientHeight - ghost.offsetHeight) / 2;
  };
  const set = (next) => {
    aim?.item.classList.remove("adding");
    aim = next;
    for (const type of ["keydown", "keyup"]) window[aim ? "addEventListener" : "removeEventListener"](type, onKey, true);
    draw();
  };
  const onKey = (ev) => {
    if (!list.isConnected) return set(null);
    held = howOf(ev);
    draw();
  };
  return (el, item, b, how = null) => {
    const on = (ev) => {
      if (coarse() && !padMode()) return;
      if (ev.type === "pointerenter") held = howOf(ev);
      set({ el, item, b, how });
    };
    const off = () => aim?.el === el && set(null);
    el.addEventListener("pointerenter", on);
    el.addEventListener("focus", on);
    el.addEventListener("pointerleave", off);
    el.addEventListener("blur", off);
  };
}

/** What the city can build, by group (units, buildings, projects and rituals, processes): a
 *  button each with its tooltip, turns and cost, and a + that adds it to the end of the queue;
 *  `choose(order, type, how)` on a click, previewed in queue `list`. */
function buildLists(c, choose, list) {
  const watch = queueGhost(c, list);
  // A governed city lists what may be an empire order (the server's list); a click places one,
  // always ahead of the governor's choice, so there is no +.
  const locked = !!c.governance?.governed;
  const lists = GROUPS.map(([order, label]) => {
    const items = c.buildable.filter((b) => b.order === order);
    if (!items.length) return null;
    return h(
      "div.section.builds",
      { "data-category": order, "data-tip-clear": "" },
      h("h4", label),
      h(
        "div.build-grid",
        items.map((b) => {
          const kind = ORDER_KINDS[order];
          // A ritual (every project, docs/CARDS.md): its keywords as chips (their rules on a
          // chip's hover or tap); a world ritual's rules line (its own facts: what it leaves, the
          // next cost), its own state (The Tithe's named rival), and why it cannot be chosen now.
          const ritual = b.ritual ?? null;
          // Why a disabled entry cannot be started: the rules' own refusal (the server's `why`).
          const why = !b.enabled ? (ritual?.why ?? b.why ?? null) : null;
          const name = dname(kind, b.type);
          let onAdd = false;
          const body = h(
            `button.build${ritual ? ".ritual-build" : ""}${b.speeds ? ".sped" : ""}`,
            {
              disabled: !b.enabled,
              "data-order": order,
              "data-type": b.type,
              tip: infoTip(kind, b.type, { hint: [nationalHint(b), b.training_source ? `Training from ${b.training_source}.` : null, why].filter(Boolean).join(" ") }),
              onclick: (ev) => choose(order, b.type, howOf(ev)),
            },
            isoSkin() ? buildIcon(order, b.type) : null,
            h("span", name),
            h("span.dim", b.turns !== null ? [`${turns(b.turns)} · `, h("span.cost", { tip: "Production cost" }, ic("production"), String(b.cost))] : ""),
            speedChips(b.speeds),
            ritual?.rules ? h("span.ritual-rules", markup(ritual.rules)) : null,
            ritual ? keywordChips(ritual.reminders) : null,
            ritual?.note ? h("span.ritual-note", ritual.note) : null,
            ritual && why ? h("span.ritual-why.warn", why) : null,
          );
          const add = b.enabled && !locked ? h("button.build-add", { "aria-label": `Add ${name} to the queue`, "data-order": order, "data-type": b.type, onclick: (ev) => choose(order, b.type, ev.detail && !onAdd ? howOf(ev) : "queue") }, "+") : null;
          // A tap that began on the build, before the + showed under the finger, is the build's.
          const item = h(`div.build-item${ritual ? ".ritual-item" : ""}`, { onpointerdown: (ev) => (onAdd = !!add?.contains(ev.target)) }, body, add);
          if (b.enabled) watch(body, item, b);
          if (add) watch(add, item, b, "queue");
          return item;
        }),
      ),
    );
  });
  return lists;
}

/** Room occupied by the city's panels in CSS pixels. Offset dimensions ignore the
 *  entrance animation. Measure again on resize, not on each frame or tooltip hover. */
function cityFrame(dialog) {
  const left = dialog.querySelector(".city-col");
  const summary = dialog.querySelector(".city-summary");
  if (!left || !summary) return null;
  return { side: left.offsetLeft + left.offsetWidth + 10, top: summary.offsetTop + summary.offsetHeight + 18, bottom: 24 };
}

/** Keep the current filter on refresh. A city without that category defaults to All. */
function filterBuilds(dialog) {
  const sections = [...dialog.querySelectorAll(".builds[data-category]")];
  const groups = GROUPS.filter(([id]) => sections.some((s) => s.dataset.category === String(id)));
  if (groups.length < 2) {
    delete dialog.dataset.category;
    return;
  }
  const nav = h("div.build-kinds", { role: "group", "aria-label": "Show production choices" });
  const show = (key) => {
    dialog.dataset.category = key;
    for (const button of nav.children) button.setAttribute("aria-pressed", String(button.dataset.category === key));
    for (const section of sections) section.hidden = key !== "all" && section.dataset.category !== key;
  };
  for (const [id, name] of [["all", "All"], ...groups]) {
    nav.append(h("button.small", { type: "button", "data-category": id, onclick: () => show(String(id)) }, name));
  }
  // Over the builds, with the queue where that stays in view (advisors.css `.queue-head`).
  const head = dialog.matches(".city-overlay, .build-prompt") && !compactScreen() ? dialog.querySelector(".queue-head") : null;
  if (head) head.append(nav);
  else sections[0].before(nav);
  show(groups.some(([id]) => String(id) === dialog.dataset.category) ? dialog.dataset.category : "all");
}

/** Shortcuts for the full-height city dialog. The map layout already has both panels in view. */
function cityJumps(dialog) {
  dialog.querySelector(".city-jumps")?.remove();
  const jumps = h("div.city-jumps", { role: "group", "aria-label": "City sections" });
  for (const [selector, label] of [[".city-summary", "Overview"], [".citizens", "Citizens"], [".production-queue", "Production"]]) {
    const section = dialog.querySelector(selector);
    if (section) jumps.append(h("button.small", { type: "button", onclick: () => section.scrollIntoView({ block: "start" }) }, label));
  }
  if (jumps.childElementCount > 1) dialog.querySelector(".modal-head").after(jumps);
}

/** The full screen's production: the current build's progress, the queue, then the build lists (in
 *  a governed city, what may be an empire order). */
function productionView(c, { choose, remove, putFirst }) {
  const prod = c.production;
  // This game's governors: a governed city's production is its governor's; the player places
  // empire orders there.
  const locked = !!c.governance?.governed;
  const queue = queueView(c, { remove, putFirst });
  return [
    h(
      "div.section.production-queue.queue-head",
      h("h4", "Production"),
      h(
        "div.prod-line",
        look.art || isoSkin() ? uiIcon("yield", 1, 16) : null,
        prod.current ? `${prod.stored}/${prod.needed ?? "-"} (+${prod.rate} per turn)` : `+${prod.rate} per turn`,
        prod.current && prod.needed ? barEl(prod.stored / prod.needed, "production", { w: 50, next: (prod.stored + prod.rate) / prod.needed }) : null,
      ),
      // The muster pool (docs/MUSTER.md, section 6): what the city gives it now.
      prod.muster_pool > 0 ? h("div.dim.muster-pool-line", `Muster pool: -${prod.muster_pool} per turn.`) : null,
      queue,
      locked ? h("p.dim.governed-note", "Empire orders: units, wonders, palaces and rituals. The governor builds the rest: see Governance below.") : null,
    ),
    ...buildLists(c, choose, queue),
  ];
}

/** The build prompt (`openCity` with `popup`): the city's size, food and production in one row,
 *  the queue and the build lists. */
function promptView(c, { choose, remove, putFirst, reload }) {
  const locked = !!c.governance?.governed;
  const queue = queueView(c, { remove, putFirst });
  return [
    h("div.city-summary.prompt-summary", summaryRow(c, { prompt: true }), wonderView(c), specialtyView(c, reload)),
    h("div.queue-head", queue, locked ? h("p.dim.governed-note", "Empire orders: units, wonders, palaces and rituals. The governor builds the rest.") : null),
    h("div.prompt-builds", buildLists(c, choose, queue)),
  ];
}

function screen(c, { task, choose, remove, putFirst, overlay, reload, close }) {
  // On the map (the isometric interface) the plots are worked there: citywork.js draws the
  // citizens on them; the dialog shows them as a grid.
  const plots = overlay ? null : plotGrid(c, task);
  const left = h("div.city-col", siegeView(c), raidView(c), overlay ? wonderView(c) : null, overlay ? specialtyView(c, reload) : null, plots, citizensView(c, task), moodView(c), growthView(c), routesView(c), buildingsView(c, reload));
  // What to build first; then the orders with the waypoint (armies.js), the sally posture and the
  // governance.
  // An outpost builds nothing and has no governor: its lane and Raise to city instead.
  if (c.outpost) return [summaryView(c, reload, overlay), h("div.city-cols", left, h("div.city-col", outpostView(c, reload)))];
  const right = h("div.city-col", productionView(c, { choose, remove, putFirst }), manageView(c, task, waypointView(c, reload, close)), planarGateView(c, reload), sallyView(c, reload), endingView(c, close), governanceView(c, reload));
  return [summaryView(c, reload, overlay), h("div.city-cols", left, right)];
}

/** An outpost's part of the city screen (docs/NAVAL.md, 9 and 10; the city query's `outpost`): what
 *  it is, its lane (open, cut, none; starved) and Raise to city with its cost. */
function outpostView(c, reload) {
  const o = c.outpost;
  const raise = o.raise;
  return h(
    "div.section.outpost",
    h("h4", "Outpost"),
    h("p.dim", `Population ${o.max_pop} at most. Can't build anything, no governor, no maintenance. Its resources reach you while its lane is open.`),
    o.lines.map((line) => h("p.outpost-lane", line)),
    h(
      "button.raise-outpost",
      {
        disabled: !raise.enabled,
        title: raise.reason ?? "From then on it is a city under every rule of cities.",
        onclick: async () => {
          if (await run({ c: "raise_outpost", city: c.id })) reload();
        },
      },
      raise.label,
    ),
  );
}
