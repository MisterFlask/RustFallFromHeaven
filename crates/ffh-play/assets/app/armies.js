// Groups and armies (this game's own rules, docs/ARMIES.md): the Military screen (F5) and the city screen's
// garrison line.
//
// Land combat units serve in groups (named, moving as one) or in a city's garrison. A unit a city
// trains appears in its city, in its garrison, as any unit. The `armies` query lists the armies
// and the garrisons; the buttons send `army_rename`, `army_upgrade` and `army_disband`, which the
// server checks.
//
// Fleets (docs/NAVAL.md, section 7): warships and ships with cargo room serve in fleets, the
// armies' container at sea (the query's `fleets`). A fleet has a standing order (`station`: none,
// Patrol of a sea of `seas`, Escort of one of `escort_targets`), sent by `army_station`, and its
// ships' wear.
//
// Raids (docs/RAIDS.md, section 8): a land army holding the Raid order says so (`station`:
// `kind: "raid"`, `text`), with Stop raiding (`army_station` with no station).
//
// Waypoints (docs/ARMIES.md): a city's waypoint (the city query's `waypoint`), an army, a fleet or
// a plot its new units walk to under an ordinary go-to; set with `city_waypoint` from the city
// screen (`waypointView`) or from an army's card (`Waypoint of: …`, its Cities… checklist), which
// also lists the units on their way to it (`waypoint_units`).
//
// Muster (docs/MUSTER.md, sections 3 and 10): a land army standing in one of your cities trains
// units into it (its `muster`: `can`, `refusal`, `paid_by`, `picks`). Its card has Muster (the
// dialog, `openMuster`, read from the `muster` query) and, while it musters, its line (`station`
// `kind: "muster"`) with End muster (`army_station` with no station). The dialog sends
// `army_muster` (the pending picks) and `army_muster_remove` (an order taken off).
//
// Military State (docs/MUSTER.md, sections 4 to 8): the screen's head shows the armies in use
// (`commissions`, under the civic) and the soldiers' upkeep curve (`soldiers`), each with its
// calculation (calc.js). A land group's card has Form army / Dissolve army (`commission`:
// `army_commission`, `army_decommission`). An army's card lists its soldiers and which of
// them serve with a hero; a group's has its squad board. The Muster dialog covers the pool and places.

import * as api from "./api.js";
import { S, dname, unitLabel, cityAt, me, emit } from "./state.js";
import { h, errorText, toast } from "./dom.js";
import { openModal, ask } from "./modals.js";
import { run } from "./commands.js";
import { addHelp } from "./help.js";
import { hd2dSkin, unitFigure } from "./isoui.js";
import { infoTip } from "./infotips.js";
import { putDown, squadBoard } from "./squads.js";
import { promotionBadge } from "./promotions.js";
import { caravanStationValue, caravanStation } from "./trade_view.js";
import { guardsEntry } from "./guard_view.js";
import { withCalc } from "./calc.js";

// ---- the rules, in the help display (help.js; the Military screen's (i) opens it) ---------------

addHelp({
  id: "armies",
  group: "Game options",
  title: "Groups, armies and garrisons",
  body: () => [
    h("p", "Land combat units serve in groups, which move as one, or in a city's garrison. Heroes, summons and animals move on their own."),
    h("h4", "Groups"),
    h(
      "ul",
      h("li", "Units outside your cities form groups: select some and order them together, or choose Form a new group. Its squads (1 to 5 soldiers who battle together) are yours to arrange."),
      h("li", "In a city, a group's units can join its garrison; a garrison unit that leaves the city forms a group again. A disbanded group marches to the nearest of your cities it can reach and joins its garrison there."),
    ),
    h("h4", "Armies"),
    h(
      "ul",
      h("li", "Under Military State, Form army turns a group into an army. The game forms an army's squads at each battle and promotes its soldiers."),
      h("li", "Dissolve army turns it back into a group."),
    ),
    h("h4", "Besieged cities"),
    h("ul", h("li", "A group in a besieged city can only leave to attack until the siege is lifted.")),
    h("h4", "Fleets"),
    h(
      "ul",
      h("li", "Warships and transport ships serve in fleets that move together. A ship at sea forms its own fleet; a ship in port outside a fleet acts alone. Fleets use naval range and wear."),
      h("li", "Standing orders (Military screen): Patrol a sea within range sends the fleet to the nearest tile of that sea to begin patrolling. Escort a group or fleet follows it onto water tiles whenever within reach that turn. Any manual move cancels the standing order."),
      h("li", "Disbanding a fleet sends its ships to the nearest of your ports they can reach as individual vessels."),
    ),
    h("h4", "Muster"),
    h(
      "ul",
      ...MUSTER_RULES.map((t) => h("li", t)),
    ),
    h("h4", "Waypoints"),
    h(
      "ul",
      h("li", "A city's waypoint can target one of your groups, a fleet (for coastal cities), or a tile. Set it on the city screen or via Cities… on a group card [F5]."),
      ...WAYPOINT_RULES.map((t) => h("li", t)),
    ),
  ],
});

/** The Muster order's rules, bare, for the help and the dialog's tooltip (docs/MUSTER.md, 3). */
export const MUSTER_RULES = [
  "A group in one of your cities can muster: pick units the city can train, and each one joins the group when trained.",
  "Each pick is an order at the head of the city's queue, ahead of its own production, and paid by that city.",
  "Moving the group ends the muster. Unfinished orders are withdrawn; their production stays in the city.",
];

/** The tooltip of End muster. */
const END_MUSTER = "End the muster. A move order also ends it. Unfinished orders are withdrawn.";

/** "1 turn", "4 turns"; "—" for none; for a muster from the pool (`pool`) -1 is "no production"
 *  (the cities give the pool nothing). */
function turnsText(n, pool = false) {
  if (pool && n !== null && n !== undefined && n < 0) return "no production";
  if (n === null || n === undefined || n < 0) return "—";
  return n === 1 ? "1 turn" : `${n} turns`;
}

/** The tooltip of End muster for a muster from the pool. */
const END_POOL_MUSTER = "End the muster. A move order also ends it. Unfinished orders and invested pool production are dropped.";

/** Prompts before an action that drops invested pool production (`progress > 0`). Returns true if
 *  the action should proceed. */
export async function confirmDropPoolMuster(name, progress, title = "End muster?", confirmLabel = "End muster") {
  if (!progress || progress <= 0) return true;
  const ok = await ask(
    title,
    `${name} has ${progress} production invested from the muster pool. Ending this muster permanently discards that progress and drops its remaining orders.`,
    [
      { label: confirmLabel, value: true, primary: true, danger: true },
      { label: "Cancel", value: null },
    ],
  );
  return !!ok;
}

/** Pure state of `pending` unit-type picks against a `muster` query response `r`: computes
 *  places used, remaining unit-class room, estimated total pool turns, and whether adding option
 *  `opt` would violate commission places or unit-class limits (for live client validation). */
export function musterPendingState(r, pending) {
  const byType = new Map((r.options ?? []).map((o) => [o.type, o]));
  let pendingPlaces = 0;
  let pendingCost = 0;
  const pendingByClass = new Map();
  for (const t of pending) {
    const o = byType.get(t);
    pendingPlaces += o?.places ?? 1;
    pendingCost += o?.cost ?? 0;
    if (o && o.class !== null && o.class !== undefined) {
      pendingByClass.set(o.class, (pendingByClass.get(o.class) ?? 0) + 1);
    }
  }
  const basePlaces = r.places_used ?? 0;
  const totalPlaces = basePlaces + pendingPlaces;
  const placesCap = r.pool && r.places_cap !== null && r.places_cap !== undefined ? r.places_cap : null;
  const fullCap = placesCap !== null && totalPlaces >= placesCap;
  const overCap = placesCap !== null && totalPlaces > placesCap;
  const poolTurns = r.pool
    ? (r.pool_rate ?? 0) > 0
      ? Math.max(1, Math.ceil(((r.ahead_cost ?? 0) + (r.need ?? 0) + pendingCost) / r.pool_rate))
      : -1
    : null;
  const optionRefusal = (o) => {
    if (o.refusal) return o.refusal;
    if (placesCap !== null && totalPlaces + (o.places ?? 1) > placesCap) {
      return `An army covers ${placesCap} places. Selected units would fill ${totalPlaces + (o.places ?? 1)}.`;
    }
    if (o.class !== null && o.class !== undefined && o.class_room !== null && o.class_room !== undefined) {
      const picked = pendingByClass.get(o.class) ?? 0;
      if (picked >= o.class_room) {
        return o.class_room === 0 ? "The unit limit is full." : `The unit limit allows ${o.class_room} more.`;
      }
    }
    return null;
  };
  return { basePlaces, pendingPlaces, totalPlaces, placesCap, fullCap, overCap, pendingCost, poolTurns, optionRefusal };
}

/** The Muster dialog of land army `armyId` (docs/MUSTER.md, section 10): where it stands, its
 *  units by type, who pays, its orders (each with ✕), what the city can train (each with +), the
 *  pending picks, and Muster / End muster / Close. It re-reads the `muster` query after every
 *  command; `changed` runs after each (the Military screen re-reads itself). */
export async function openMuster(armyId, changed = () => {}) {
  const m = openModal({ title: "Muster", body: [h("p.dim", "…")], tag: "muster", className: "muster-dialog", help: "armies", buttons: [{ label: "Close", value: null }] });
  /** The pending picks: unit types in the order they were added. */
  let pending = [];
  const load = async () => {
    let r;
    try {
      r = await api.query("muster", { army: armyId });
    } catch (e) {
      m.setBody(h("p.warn", errorText(e)));
      m.setButtons([{ label: "Close", value: null }]);
      return;
    }
    if (m.closed) return;
    setTitle(m, `Muster: ${r.name}`);
    const act = async (cmd) => {
      const ok = await run(cmd);
      changed();
      if (!m.closed) await load();
      return ok;
    };
    const units = h("div.muster-units", kinds((r.by_type ?? []).map((t) => [t.type, t.count])));
    const orders = (r.picks ?? []).length
      ? h(
          "ol.muster-orders",
          r.picks.map((p) => {
            const eta = p.queue_turns !== undefined && p.queue_turns !== null ? p.queue_turns : p.turns;
            const note = p.queue_turns !== undefined && p.queue_turns !== null && p.queue_turns !== p.turns ? `Includes older pool musters ahead of ${r.name}` : null;
            return h(
              "li",
              h("span", dname("UnitType", p.type)),
              h("span.dim", { title: note }, ` · ${turnsText(eta, r.pool)}`),
              " ",
              h("button.small.muster-remove", { title: "Take this order off", "aria-label": "Remove", "data-index": p.index, onclick: () => act({ c: "army_muster_remove", army: armyId, index: p.index }) }, "✕"),
            );
          }),
        )
      : h("p.dim", "None.");
    const render = () => {
      const st = musterPendingState(r, pending);
      const placesText = r.pool && st.placesCap !== null
        ? st.pendingPlaces > 0
          ? `Places: ${st.basePlaces} + ${st.pendingPlaces} of ${st.placesCap}.`
          : `Places: ${st.basePlaces} of ${st.placesCap}.`
        : r.places;
      const train = (r.options ?? []).length
        ? h(
            "div.muster-options",
            r.options.map((o) => {
              const why = st.optionRefusal(o);
              const perTurns = o.unit_turns !== undefined && o.unit_turns !== null ? o.unit_turns : o.turns;
              return h(
                `div.muster-option${why ? ".refused" : ""}`,
                { title: why ?? null, "data-type": o.type },
                h(
                  "span.muster-name",
                  hd2dSkin() ? h("span.muster-figure", unitFigure(o.type, me()?.player, 28)) : null,
                  dname("UnitType", o.type),
                  (o.places ?? 1) > 1 ? h("span.dim.muster-large", " (2 places)") : null,
                  o.training_source ? h("span.dim", ` · Training from ${o.training_source}`) : null,
                ),
                h("span.dim", { title: r.pool ? "Turns for one unit at full pool rate" : "Turns for this city to train one unit" }, turnsText(perTurns, r.pool)),
                h(
                  "button.small.muster-add",
                  {
                    disabled: !!why,
                    title: why ?? `Add one ${dname("UnitType", o.type)}`,
                    "aria-label": `Add one ${dname("UnitType", o.type)}`,
                    onclick: () => {
                      pending.push(o.type);
                      render();
                    },
                  },
                  "+",
                ),
              );
            }),
          )
        : h("p.dim", r.refusal ?? "None.");
      const counts = new Map();
      for (const t of pending) counts.set(t, (counts.get(t) ?? 0) + 1);
      const pendingList = pending.length
        ? h(
            "ul.muster-pending",
            [...counts].map(([t, n]) =>
              h(
                "li",
                h("b", String(n)),
                ` ${dname("UnitType", t)} `,
                h(
                  "button.small",
                  {
                    title: "Take one off the list",
                    "aria-label": "Take one off",
                    onclick: () => {
                      pending.splice(pending.lastIndexOf(t), 1);
                      render();
                    },
                  },
                  "−",
                ),
              ),
            ),
          )
        : h("p.dim", "None.");
      const pendingMeta = [];
      if (pending.length && r.pool && st.pendingPlaces > 0) pendingMeta.push(`+${st.pendingPlaces} ${st.pendingPlaces === 1 ? "place" : "places"}`);
      if (pending.length && r.pool && st.poolTurns !== null) pendingMeta.push(`all done in ${turnsText(st.poolTurns, true)}`);
      const pendingTitle = `To order (${pending.length}${pendingMeta.length ? ` · ${pendingMeta.join(" · ")}` : ""})`;
      m.setBody(
        h("p.muster-where", r.city_name ? `In ${r.city_name}.` : (r.refusal ?? "")),
        r.station?.text ? h(`p.muster-line${r.paused ? ".warn" : ""}`, r.station.text) : null,
        r.paused ? h("p.warn.muster-paused", `Paused: ${r.city_name ?? "the city"} is ${r.paused}. No pool production is spent here until it clears.`) : null,
        (r.queue_len ?? 0) > 1
          ? h("p.dim.muster-queue", `Pool queue: #${r.queue_pos} of ${r.queue_len}${r.queue_pos > 1 ? " (waits for older musters first)" : " (first in line)"}.`)
          : null,
        h("h4", "Units"),
        units,
        r.paid_by ? withCalc(h("p.muster-paid", r.paid_by), r.pool ? r.pool_calc : null) : null,
        placesText ? h(`p.muster-places${st.fullCap ? ".warn" : ""}`, placesText) : null,
        r.pool && (r.progress ?? 0) > 0 && (r.first_cost ?? 0) > 0 ? h("p.dim.muster-progress", `Progress toward next unit: ${r.progress} / ${r.first_cost} production.`) : null,
        h("h4", "Orders"),
        orders,
        h("h4", "Train"),
        train,
        h("h4", pendingTitle),
        pendingList,
      );
      const send = async () => {
        if (!pending.length || st.overCap) return;
        const picks = pending.slice();
        if (await act({ c: "army_muster", army: armyId, units: picks })) {
          pending = [];
          if (!m.closed) render();
        }
      };
      const endMuster = async () => {
        if (r.pool && !(await confirmDropPoolMuster(r.name, r.progress ?? 0))) return;
        await act({ c: "army_station", army: armyId, station: null });
      };
      m.setButtons([
        { label: "Muster", primary: true, disabled: !pending.length || !r.can || st.overCap, title: r.can ? (st.overCap ? `Exceeds ${st.placesCap} army places` : pending.length ? "Order the picked units" : "Pick units with +") : r.refusal, onClick: send },
        r.active ? { label: "End muster", title: r.pool ? END_POOL_MUSTER : END_MUSTER, onClick: endMuster } : null,
        { label: "Close", value: null },
      ].filter(Boolean));
    };
    render();
  };
  await load();
  return m.done;
}

/** Sets a dialog's title. */
function setTitle(m, text) {
  const t = m.el.querySelector(".modal-head h2");
  if (t) t.textContent = text;
}

/** An army's card shows its roster, not squads (they are formed at each battle). Companions still
 *  count towards their parent army's places, even while serving with a hero. */
const rosterOpen = new Set();

function rosterView(a, reload) {
  const units = a.units.map((id) => S.units.get(id)).filter(Boolean);
  const roster = h(
    "details.army-roster",
    { "data-army": a.id, ontoggle: (ev) => (ev.target.open ? rosterOpen.add(a.id) : rosterOpen.delete(a.id)) },
    h("summary", `Roster (${units.length})`),
    h(
      "ul.army-units",
      units.map((u) => {
        const hurt = u.max_hp && u.hp < u.max_hp ? ` · ${Math.round((100 * u.hp) / u.max_hp)}% HP` : "";
        const hero = u.squad?.hero != null ? S.units.get(u.squad.hero) : null;
        return h("li", { "data-unit": u.id }, unitLabel(u),
          u.level !== undefined ? h("span.dim", ` · L${u.level}${hurt}`) : null,
          hero ? h("span.with-hero", ` · With ${unitLabel(hero)}`) : null,
          promotionBadge(u, reload));
      }),
    ),
  );
  if (rosterOpen.has(a.id)) roster.open = true;
  return roster;
}

/** The armies whose squad board is open on the Military screen (kept when the screen is re-read). */
const squadsOpen = new Set();

/** Squads (docs/ENGAGEMENTS.md, "Squads"): army `a`'s squads as a board under a fold, or null;
 *  `reload` re-reads the screen after a change. */
function squadsView(a, reload) {
  const list = a.squads ?? [];
  if (!list.length) return null;
  const d = h(
    "details.army-squads",
    { "data-army": a.id, ontoggle: (ev) => (ev.target.open ? squadsOpen.add(a.id) : squadsOpen.delete(a.id)) },
    h("summary", `Squads: ${list.length}`),
    squadBoard(list, { unitOf: (id) => S.units.get(id) ?? null, changed: reload }),
  );
  if (squadsOpen.has(a.id)) d.open = true;
  return d;
}

// ---- waypoints --------------------------------------------------------------------------------

/** The waypoint rules, bare, for the help and the city screen's tooltip. */
export const WAYPOINT_RULES = [
  "Units trained in the city automatically move toward the waypoint. Group and fleet waypoints send eligible units; tile waypoints send combat units (land units to land, ships to water).",
  "While en route, a unit does not belong to a group or garrison. Giving it any manual order cancels its waypoint.",
  "On arrival, it joins the target group (or, on a tile, your oldest group or city garrison there); otherwise it stands alone. If no path exists, it waits for orders.",
  "In a governed city, only units from your empire orders follow the waypoint.",
];

/** The city screen's line for waypoint `wp` (the city query's `waypoint`): "Waypoint: none",
 *  "Waypoint: the 2nd Army", "Waypoint: plot 14, 9". */
export function waypointText(wp) {
  return `Waypoint: ${wp?.name ?? "none"}`;
}

/** The value of waypoint `wp` in the city screen's selector: "none", "army:3", "plot:14,9". */
export function waypointValue(wp) {
  if (!wp || wp.kind === "none") return "none";
  return wp.kind === "army" ? `army:${wp.army}` : `plot:${wp.x},${wp.y}`;
}

/** `city_waypoint`'s `to` for a selector value (`waypointValue`'s form). */
export function waypointTo(value) {
  if (!value || value === "none") return null;
  const [k, rest] = value.split(":");
  if (k === "army") return { army: Number(rest) };
  const [x, y] = rest.split(",").map(Number);
  return { plot: [x, y] };
}

/** The cities whose waypoint army `a` is ("Vallus, Torrolerial"), or "no city". */
export function waypointOfText(a) {
  const names = (a.waypoint_cities ?? []).map((c) => c.name);
  return names.length ? names.join(", ") : "no city";
}

/** The city screen's waypoint line (`c.waypoint`; null for another's city): the waypoint, a
 *  selector (None, each army, each fleet for a coastal city, the tile if it is one) and Tile…,
 *  which closes the screen (`close`) into a pick of a tile on the map (Esc cancels). `reload`
 *  re-reads the screen. */
export function waypointView(c, reload, close) {
  const wp = c.waypoint;
  if (!wp) return null;
  const set = async (to) => {
    if (await run({ c: "city_waypoint", city: c.id, to })) reload();
  };
  const cur = waypointValue(wp);
  const opts = [h("option", { value: "none", selected: cur === "none" }, "None")];
  for (const a of wp.choices ?? []) {
    const v = `army:${a.army}`;
    opts.push(h("option", { value: v, selected: cur === v }, a.fleet ? `${a.name} (fleet)` : a.name));
  }
  if (!opts.some((o) => o.value === cur)) opts.push(h("option", { value: cur, selected: true }, wp.name ?? cur));
  const pickPlot = () => {
    close?.();
    emit("center", c.x, c.y);
    emit("map-pick", {
      label: `the waypoint for ${c.name}`,
      plots: [],
      pick: async (x, y) => {
        if (await run({ c: "city_waypoint", city: c.id, to: { plot: [x, y] } })) toast(`${c.name}: waypoint set to (${x}, ${y}).`);
      },
    });
    toast(`Waypoint for ${c.name}: click a tile (Esc cancels).`, "info", 6000);
  };
  return h(
    "div.city-waypoint",
    { tip: WAYPOINT_RULES.join(" ") },
    h("span.waypoint-line", waypointText(wp)),
    " ",
    h("select.city-waypoint-pick", { "aria-label": "Waypoint", onchange: (ev) => set(waypointTo(ev.target.value)) }, opts),
    " ",
    h("button.small.waypoint-plot", { onclick: pickPlot, title: "Pick a tile on the map" }, "Tile…"),
    wp.governed ? h("div.dim.waypoint-governed", "Governed city: only units from your empire orders follow the waypoint.") : null,
  );
}

/** The armies whose Cities… checklist is open on the Military screen (kept when it is re-read). */
const waypointsOpen = new Set();

/** Army or fleet `a`'s waypoint lines on the Military screen: `Waypoint of` its cities with Cities… (a
 *  checklist of `garrisons`, the screen's cities: a tick makes this army the city's waypoint, an
 *  untick clears it; a fleet only for a coastal city) and `On the way: n` with the units (a click
 *  selects one: `goUnit`). `act` sends a command and re-reads the screen. */
function waypointCard(a, garrisons, act, goUnit) {
  const fleet = a.domain === "sea";
  const rows = garrisons.map((gr) => {
    const wp = gr.waypoint ?? { kind: "none" };
    const mine = wp.kind === "army" && wp.army === a.id;
    const off = fleet && !gr.port;
    return h(
      "label.waypoint-city",
      { "data-city": gr.city, title: off ? "Not a coastal city" : null },
      h("input", { type: "checkbox", checked: mine, disabled: off || !!a.disband_to, onchange: (ev) => act({ c: "city_waypoint", city: gr.city, to: ev.target.checked ? { army: a.id } : null }) }),
      h("span", ` ${gr.name}`),
      !mine && wp.kind !== "none" ? h("span.dim", ` (now: ${wp.name})`) : null,
    );
  });
  const pick = h(
    "details.waypoint-pick",
    { "data-army": a.id, ontoggle: (ev) => (ev.target.open ? waypointsOpen.add(a.id) : waypointsOpen.delete(a.id)) },
    h("summary", { title: "Tick a city: its new units walk to it" }, "Cities…"),
    h("div.waypoint-cities", rows),
  );
  if (waypointsOpen.has(a.id)) pick.open = true;
  const units = (a.waypoint_units ?? []).map((id) => S.units.get(id)).filter(Boolean);
  return [
    h("div.card-row.waypoint-of", h("span.card-label", { tip: WAYPOINT_RULES.join(" ") }, "Waypoint of"), h(`span${a.waypoint_cities?.length ? "" : ".dim"}`, waypointOfText(a)), pick),
    units.length
      ? h(
          "div.card-row.waypoint-units",
          h("span.card-label", `On the way (${units.length})`),
          h(
            "ul.waypoint-unit-list",
            units.map((u) => {
              const place = (a.waypoint_places ?? [])[(a.waypoint_units ?? []).indexOf(u.id)];
              return h("li", h("button.link.small", { onclick: () => goUnit(u), title: "Select it on the map" }, place ? `${unitLabel(u)}, ${place}` : unitLabel(u)));
            }),
          ),
        )
      : null,
  ];
}

/** The parent roll pays for companions. Show the difference from the number
 *  under the army's direct command without making the player expand its roster. */
export function heroService(ids, compact = false) {
  const attached = new Map();
  for (const id of ids) {
    const hero = S.units.get(id)?.squad?.hero;
    if (hero != null) attached.set(hero, (attached.get(hero) ?? 0) + 1);
  }
  if (!attached.size) return null;
  const lines = [...attached].map(([id, n]) => {
    const u = S.units.get(id);
    return `${n} with ${u ? unitLabel(u) : "a hero"}`;
  });
  const here = ids.length - [...attached.values()].reduce((a, b) => a + b, 0);
  const who = lines.join(" · ");
  return compact ? h("span.with-hero", who) : h("div.with-hero", `${here} under direct command · ${who}`);
}

/** Counts of each unit type in the view, largest contingent first. */
function unitCounts(ids) {
  const n = new Map();
  for (const id of ids) {
    const u = S.units.get(id);
    if (!u) continue;
    n.set(u.type, (n.get(u.type) ?? 0) + 1);
  }
  return [...n].sort((a, b) => b[1] - a[1]);
}

/** "2 Axeman, 1 Warrior" for a list of unit ids (the view's units). */
function composition(ids) {
  return unitCounts(ids).map(([t, k]) => `${k} ${dname("UnitType", t)}`).join(", ");
}

/** The units `ids` by type, as `kinds` draws them. */
function formation(ids) {
  return kinds(unitCounts(ids));
}

/** `[[type, count]]` as a row of map figures with their counts and names (names alone without the
 *  HD-2D skin). */
function kinds(groups) {
  if (!hd2dSkin()) return h("div.dim", groups.map(([t, k]) => `${k} ${dname("UnitType", t)}`).join(", ") || "—");
  return h(
    "div.army-figures",
    groups.length ? groups.map(([type, count]) => h(
      "span.army-kind",
      { tip: infoTip("UnitType", type) },
      unitFigure(type, me()?.player, 34),
      h("b", String(count)),
      h("span", dname("UnitType", type)),
    )) : "—",
  );
}

/** A fleet's standing order selector (docs/NAVAL.md, 7.2): none, Patrol with each sea of `seas`,
 *  Escort with each army or other fleet of `targets`; `set` sends the chosen order (null, `{patrol}`
 *  or `{escort}`). */
export function stationControl(f, seas, targets, set) {
  const st = f.station ?? { kind: "none" };
  const cur = caravanStationValue(st) ?? (st.kind === "patrol" ? `patrol:${st.sea}` : st.kind === "escort" ? (st.army !== null && st.army !== undefined ? `escort:${st.army}` : `group:${st.group}`) : "none");
  const opts = [h("option", { value: "none", selected: cur === "none" }, "No standing order")];
  for (const s of seas) opts.push(h("option", { value: `patrol:${s.id}`, selected: cur === `patrol:${s.id}` }, `Patrol: ${s.name}`));
  for (const t of targets) {
    if (t.army === f.id) continue;
    opts.push(h("option", { value: `escort:${t.army}`, selected: cur === `escort:${t.army}` }, `Escort: ${t.name}`));
  }
  // Trade (docs/TRADE.md 4.4): the caravans it could escort.
  for (const c of f.escort_caravans ?? []) {
    const v = `caravan:${c.route}:${c.slot}`;
    opts.push(h("option", { value: v, selected: cur === v }, `Escort: ${c.name}`));
  }
  // An order the lists do not hold (a sea now out of range, a ship group): kept as it is.
  if (!opts.some((o) => o.value === cur)) opts.push(h("option", { value: cur, selected: true }, st.text ?? cur));
  const pick = (v) => {
    if (v === "none") return set(null);
    const caravan = caravanStation(v);
    if (caravan) return set(caravan);
    const [k, id] = v.split(":");
    if (k === "patrol") return set({ patrol: Number(id) });
    if (k === "escort") return set({ escort: Number(id) });
    return set({ escort_group: Number(id) });
  };
  return h(
    "div.card-row.station",
    { title: (f.escort_caravans ?? []).length ? ESCORT_LINE : null },
    h("span.card-label", "Standing order"),
    h("select.fleet-station", { "aria-label": "Standing order", title: "Patrol: the fleet sails to the sea and patrols it. Escort: it follows the group or fleet when that ends a move on water and it can reach it this turn. A move order ends it.", onchange: (ev) => pick(ev.target.value) }, opts),
  );
}

/** The pace rule of an Escort of a caravan (docs/TRADE.md 4.4), said while a caravan is escorted. */
const ESCORT_LINE = "A caravan standing with its escort moves only as far as the escort can.";

/** A land army's Escort of a caravan (docs/TRADE.md 4.4): a selector of the caravans it could
 *  escort (`a.escort_caravans`), its order's line and why it waits; null when it has none to
 *  escort and escorts none. */
export function escortControl(a, set) {
  const list = a.escort_caravans ?? [];
  const cur = caravanStationValue(a.station);
  if (!list.length && !cur) return null;
  const opts = [h("option", { value: "none", selected: !cur }, "No escort")];
  for (const c of list) {
    const v = `caravan:${c.route}:${c.slot}`;
    opts.push(h("option", { value: v, selected: cur === v }, c.name.replace(/^Caravan: /, "")));
  }
  if (cur && !opts.some((o) => o.value === cur)) opts.push(h("option", { value: cur, selected: true }, a.station.text));
  return h(
    "div.escort-station",
    h(
      "label.card-row",
      { title: ESCORT_LINE },
      h("span.card-label", "Escort"),
      h("select.army-escort", { "aria-label": "Escort a caravan", onchange: (ev) => set(ev.target.value === "none" ? null : caravanStation(ev.target.value)) }, opts),
    ),
    cur ? h("div.card-note.dim", a.station.wait ? h("span.warn", `${a.station.wait} `) : null, ESCORT_LINE) : null,
  );
}

/** The Military screen (F5): every group and army (name, units, place), every fleet (its standing order and
 *  wear) and every garrison. */
export async function openArmies({ select, centerOn } = {}) {
  const m = openModal({ title: "Military", body: [h("p.dim", "…")], tag: "armies", wide: true, buttons: [{ label: "Close", value: null }], help: "armies", onEscape: () => putDown(m.el) });
  const load = async () => {
    let r;
    try {
      r = await api.query("armies");
    } catch (e) {
      m.setBody(h("p.warn", errorText(e)));
      return;
    }
    if (m.closed) return;
    const act = async (cmd) => {
      await run(cmd);
      // Re-read either way: a refused command leaves the controls showing the army's state.
      load();
    };
    // Disbanding is not undone: ask first (Cancel has the focus). Its units join the garrison of
    // the city they stand in, else march to the nearest of your cities they can reach
    // (army_disband; `disband_city` names it).
    const inOwnCity = (a) => {
      const city = a.x !== null ? cityAt(a.x, a.y) : null;
      return !!city && city.owner === me()?.player;
    };
    const disband = async (a) => {
      const n = a.units.length;
      const home = inOwnCity(a);
      const one = n === 1;
      const where = home ? `${one ? "joins" : "join"} the garrison of ${a.disband_city}` : `${one ? "marches" : "march"} to ${a.disband_city} and ${one ? "joins" : "join"} its garrison`;
      const fleet = a.domain === "sea";
      const kind = fleet ? "fleet" : a.commissioned ? "army" : "group";
      const v = await ask(`Disband the ${kind}?`, fleet ? `Disband the ${a.name}? Its ${one ? "ship" : `${n} ships`} ${home ? (one ? "stays in port" : "stay in port") : `${one ? "sails" : "sail"} to ${a.disband_city}`}, in no fleet.` : `Disband the ${a.name}? Its ${one ? "unit" : `${n} units`} ${where}.`, [
        { label: "Disband", value: true, primary: true, danger: true },
        { label: "Cancel", value: null },
      ]);
      if (v) act({ c: "army_disband", army: a.id });
    };
    // The Disband button: disabled with the reason when its units have no way to a city.
    const disbandButton = (a) => {
      if (a.disband_to) return null;
      const home = inOwnCity(a);
      const does = a.domain === "sea" ? `Its ships ${home ? "stay in port" : `sail to ${a.disband_city}`}, in no fleet` : home ? `Its units join the garrison of ${a.disband_city}` : `Its units march to ${a.disband_city} and join its garrison there`;
      return h("button.small.danger", { disabled: !!a.disband_refusal, onclick: () => disband(a), title: a.disband_refusal ?? does }, "Disband");
    };
    // A unit on its way: selected on the map.
    const goUnit = (u) => {
      m.close(null);
      centerOn?.(u.x, u.y);
      select?.([u.id]);
    };
    const landCard = (a) => {
      const n = a.units.length;
      const places = a.places ?? n;
      const cap = a.commission_places ?? null;
      const overCap = a.commissioned && cap !== null && places > cap;
      const kind = a.commissioned ? "army" : "group";
      const go = () => {
        if (a.x === null) return;
        m.close(null);
        centerOn?.(a.x, a.y);
        const direct = a.units.filter((id) => S.units.get(id)?.squad?.hero == null);
        if (direct.length) select?.(direct);
      };
      const endMuster = async () => {
        if (a.commissioned && !(await confirmDropPoolMuster(a.name, a.muster?.progress ?? 0))) return;
        act({ c: "army_station", army: a.id, station: null });
      };
      const dissolve = async () => {
        if (a.station?.kind === "muster" && !(await confirmDropPoolMuster(a.name, a.muster?.progress ?? 0, "Dissolve army?", "Dissolve & drop muster"))) return;
        act({ c: "army_decommission", army: a.id });
      };
      return h(
        "div.army-card",
        { "data-army": a.id },
        h(
          "div.army-title",
          h("input.army-name", {
            value: a.name,
            maxlength: 40,
            "aria-label": "Name",
            title: `Rename the ${kind} (Enter)`,
            onchange: (ev) => {
              const name = ev.target.value.trim();
              if (name && name !== a.name) act({ c: "army_rename", army: a.id, name });
            },
          }),
          h("span", ` ${n} unit${n === 1 ? "" : "s"}`),
          a.commissioned && cap !== null
            ? h(
                `span.army-places${overCap ? ".warn" : ".dim"}`,
                { title: overCap ? `Over the ${cap}-place army cap: extra soldiers count toward the upkeep curve.` : `Army covers up to ${cap} places (a large unit counts 2).` },
                `${places}/${cap} places`,
              )
            : null,
          a.commissioned ? h("span.badge.commissioned", { title: "The game forms this army’s squads at each battle." }, "Army") : null,
          a.x !== null ? h("button.link.small.army-place", { onclick: go, title: `Select the ${kind} on the map` }, a.place ?? "on the map") : null,
          a.disband_to ? h("span.dim", ` · disbanded: marching to ${a.disband_to}`) : null,
        ),
        heroService(a.units),
        formation(a.units),
        // Raids (docs/RAIDS.md, section 8): its Raid order, and Stop raiding.
        a.station?.kind === "raid"
          ? h("div.row.raid-station", h("span.warn", a.station.text), " ", h("button.small.stop-raid", { onclick: () => act({ c: "army_station", army: a.id, station: null }), title: "End the Raid order. A move order also ends it." }, "Stop raiding"))
          : null,
        // Muster (docs/MUSTER.md): its line, and End muster.
        a.station?.kind === "muster"
          ? h("div.row.muster-station", h(`span.muster-line${a.station.paused ? ".warn" : ""}`, a.station.text), " ", h("button.small.end-muster", { onclick: endMuster, title: a.commissioned ? END_POOL_MUSTER : END_MUSTER }, "End muster"))
          : null,
        // Trade (docs/TRADE.md 4.4): Escort of a caravan, where the Raid order's line is.
        a.station?.kind === "raid" || a.station?.kind === "muster" ? null : escortControl(a, (station) => act({ c: "army_station", army: a.id, station })),
        ...waypointCard(a, r.garrisons, act, goUnit),
        a.commissioned ? rosterView(a, load) : squadsView(a, load),
        h(
          "div.card-actions",
          a.muster
            ? h(
                "button.small.muster-open",
                { disabled: !a.muster.can, title: a.muster.can ? (a.muster.paid_by ?? `Train units into the ${kind}`) : a.muster.refusal, onclick: () => openMuster(a.id, load) },
                "Muster",
              )
            : null,
          h(
            "button.small",
            { disabled: !a.upgrades, onclick: () => act({ c: "army_upgrade", army: a.id }), title: a.upgrades ? "Upgrade every unit that can, the most experienced first, while the gold lasts" : `No unit of the ${kind} has an upgrade` },
            a.upgrades ? `Upgrade all: ${a.upgrades} (${a.upgrade_price} gold)` : "Upgrade all",
          ),
          // Military State (docs/MUSTER.md, section 5): Form army / Dissolve army.
          a.commission
            ? a.commission.commissioned
              ? h("button.small.decommission", { onclick: dissolve, title: a.station?.kind === "muster" ? "The army becomes a group again. Its muster from the pool is dropped" : "The army becomes a group again" }, "Dissolve army")
              : h("button.small.commission", { disabled: !!a.commission.refusal, title: a.commission.refusal ?? "Turn this group into an army", onclick: () => act({ c: "army_commission", army: a.id }) }, "Form army")
            : null,
          disbandButton(a),
        ),
      );
    };
    const formalArmies = r.armies.filter((a) => a.commissioned).map(landCard);
    const groups = r.armies.filter((a) => !a.commissioned).map(landCard);
    // Fleets (docs/NAVAL.md, section 7).
    const fleets = (r.fleets ?? []).map((f) => {
      const n = f.units.length;
      const go = () => {
        if (f.x === null) return;
        m.close(null);
        centerOn?.(f.x, f.y);
        select?.(f.units);
      };
      return h(
        "div.army-card.fleet-card",
        { "data-army": f.id },
        h(
          "div.army-title",
          h("input.army-name", {
            value: f.name,
            maxlength: 40,
            "aria-label": "Name",
            title: "Rename the fleet (Enter)",
            onchange: (ev) => {
              const name = ev.target.value.trim();
              if (name && name !== f.name) act({ c: "army_rename", army: f.id, name });
            },
          }),
          h("span", ` ${n} ship${n === 1 ? "" : "s"}`),
          f.x !== null ? h("button.link.small.army-place", { onclick: go, title: "Select the fleet on the map" }, f.place ?? "on the map") : null,
          f.sea ? h("span.dim", ` · ${f.sea}`) : null,
          f.disband_to ? h("span.dim", ` · disbanded: sailing to ${f.disband_to}`) : null,
        ),
        formation(f.units),
        h(`div.fleet-wear${f.wear ? ".warn" : ".dim"}`, f.wear_text ?? ""),
        f.disband_to ? h("div.dim", f.station?.text ?? "") : stationControl(f, r.seas ?? [], r.escort_targets ?? [], (station) => act({ c: "army_station", army: f.id, station })),
        // Trade (docs/TRADE.md 4.4): an Escort of a caravan says why it waits, and its pace.
        f.station?.kind === "escort" && f.station.route !== undefined && f.station.route !== null ? h("div.card-note.dim", f.station.wait ? h("span.warn", `${f.station.wait} `) : null, ESCORT_LINE) : null,
        ...waypointCard(f, r.garrisons, act, goUnit),
        h(
          "div.card-actions",
          h(
            "button.small",
            { disabled: !f.upgrades, onclick: () => act({ c: "army_upgrade", army: f.id }), title: f.upgrades ? "Upgrade every ship that can, the most experienced first, while the gold lasts" : "No ship of the fleet has an upgrade" },
            f.upgrades ? `Upgrade all: ${f.upgrades} (${f.upgrade_price} gold)` : "Upgrade all",
          ),
          disbandButton(f),
        ),
      );
    });
    const garrisons = r.garrisons.map((gr) =>
      h(
        "li",
        { "data-city": gr.city },
        h("b", gr.name),
        h("span.dim", ` · ${gr.units.length ? composition(gr.units) : "no garrison"}`),
        guardsLine(gr.guards),
        heroService(gr.units),
      ),
    );
    // Military State (docs/MUSTER.md, section 10): armies in use, soldiers' curve, and active
    // muster pool summary.
    const head = h(
      "div.army-head",
      r.commissions ? withCalc(h("div.commission-line", r.commissions.text), r.commissions.calc) : null,
      r.soldiers ? withCalc(h("div.soldier-line", r.soldiers.text), r.soldiers.calc) : null,
      r.pool ? withCalc(h(`div.pool-line${r.pool.levy_percent > 0 ? "" : ".warn"}`, r.pool.text), r.pool.calc) : null,
    );
    const showArmiesSection = !!r.commissions || formalArmies.length > 0;
    m.setBody(
      head,
      showArmiesSection ? h("h4", `Armies (${formalArmies.length})`) : null,
      showArmiesSection ? (formalArmies.length ? h("div.army-list", formalArmies) : h("p.dim", "None.")) : null,
      h("h4", `Groups (${groups.length})`),
      groups.length ? h("div.army-list.group-list", groups) : h("p.dim", "None."),
      h("h4", `Fleets (${fleets.length})`),
      fleets.length ? h("div.army-list.fleet-list", fleets) : h("p.dim", "None."),
      h("h4", "Garrisons"),
      garrisons.length ? h("ul.garrisons", garrisons) : h("p.dim", "No cities."),
      ...fallenSections(r),
    );
  };
  await load();
  return m.done;
}

/** The dead the rules remember: heroes on their way back to the capital (ffh-core's
 *  unit/fallen.rs), then the other dead within Resurrection's reach. Shown only when there are some. */
function fallenSections(r) {
  const out = [];
  const back = r.recovering ?? [];
  if (back.length) {
    out.push(
      h("h4", `Heroes recovering (${back.length})`),
      h(
        "ul.fallen-list.recovering",
        back.map((x) =>
          h(
            "li",
            h("b", x.name),
            h("span.dim", ` · level ${x.level}`),
            ` · ${x.city ? `returns to ${x.city} in ${x.turns === 1 ? "1 turn" : `${x.turns} turns`}` : `returns when you have a ${x.ship ? "coastal " : ""}city`}`,
            h("span.warn", ` · Wounds after: ${x.wounds}`),
          ),
        ),
      ),
    );
  }
  const dead = r.fallen ?? [];
  if (dead.length) {
    out.push(
      h("h4", { title: "A Life III caster's Resurrection brings one back, with its promotions and experience." }, `Fallen, within Resurrection's reach (${dead.length})`),
      h(
        "ul.fallen-list",
        dead.map((x) => {
          const type = dname("UnitType", x.type);
          const label = x.name && x.name !== type ? `${x.name} · ${type}` : type;
          return h("li", h("b", label), h("span.dim", ` · level ${x.level} · died turn ${x.died} · ${x.turns === 1 ? "1 turn" : `${x.turns} turns`} left`));
        }),
      ),
    );
  }
  return out;
}

/** The city screen's garrison line: the land combat units in the city's garrison
 *  (`c.army_garrison`), or null without the field. */
export function garrisonView(c) {
  const ids = c.army_garrison;
  if (!ids) return null;
  const guards = guardsEntry((c.garrison ?? []).filter((u) => u.guard && u.owner === c.owner).map((u) => u.type), (t) => dname("UnitType", t));
  return h("div.army-garrison.dim", `Garrison: ${ids.length ? composition(ids) : "none"}`, guards ? ` · ${guards}` : null);
}

/** The Military screen's guards entry of a city (` · Guards: 5 Wall Guard`), from their unit ids;
 *  null for none. */
function guardsLine(ids) {
  const types = (ids ?? []).map((id) => S.units.get(id)?.type).filter((t) => t !== undefined && t !== null);
  const text = guardsEntry(types, (t) => dname("UnitType", t));
  return text ? h("span.dim.guards-entry", ` · ${text}`) : null;
}
