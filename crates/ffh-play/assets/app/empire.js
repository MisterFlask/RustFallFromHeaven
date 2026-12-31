// The empire screens (design §5.1 "Empire", §7 P6): the tech tree, civics, religion and the
// commerce sliders. Each reads its query (`techs`, `civics`, `religions`, the view's `me`) and
// sends the Civ4 net message's command (`research`, `update_civics`, `convert`,
// `percent_change`); the server checks them as the exe's screens do.

import * as api from "./api.js";
import { S, dname, tname, info, turns, me, goldBreakdown } from "./state.js";
import { h, toast, typeIconOf, errorText } from "./dom.js";
import { openModal, ask } from "./modals.js";
import { run } from "./commands.js";
import { render as markup } from "./markup.js";
import { isoSkin, hd2dSkin, isoIcon, isoCivicIcon, techIcon, unlockIcon } from "./isoui.js";
import { infoTip } from "./infotips.js";
import { remindersNode } from "./keywords.js";
import { showTip, tipOwner, hide as hideTip } from "./tips.js";
import { withCalc } from "./calc.js";
import { loreBlock, baseResearch, researchOrder, renderTechSidebar, renderInspectorTray, techMatchesSearch } from "./tech_inspector.js";

/** A multiplier in percent (200) as the screens write it: "x2", "x2.7", "x1.35". */
export function times(pct) {
  return `x${Number((pct / 100).toFixed(2))}`;
}

/** The tech-specific research multipliers of entry `x` of the `techs` query (`research_mods`):
 *  the ones that apply, each `{ key, short, long }` (known by civilizations met, known
 *  alternative prerequisites, a held unique feature, Inspiration), in that order. */
export function researchMods(x) {
  const m = x.research_mods;
  if (!m) return [];
  return [
    m.others ? { key: "others", short: `others +${m.others}%`, long: `Known by civilizations met: +${m.others}%` } : null,
    m.prereqs ? { key: "prereqs", short: `prereqs +${m.prereqs}%`, long: `Alternative prerequisites known: +${m.prereqs}%` } : null,
    m.feature ? { key: "feature", short: `feature ${times(100 + m.feature)}`, long: `Unique feature held: ${times(100 + m.feature)}` } : null,
    m.inspired ? { key: "inspired", short: `Inspired ${times(100 + m.inspired)}`, long: `Inspired: ${times(100 + m.inspired)}` } : null,
  ].filter(Boolean);
}

/** A tech card's line of research multipliers (`researchMods`) and their total ("= x2.7"); null
 *  for a known tech or one without any. */
export function researchModsRow(x) {
  const mods = researchMods(x);
  if (x.has || !mods.length) return null;
  return h("span.mods", mods.map((md) => h(`span.mod-chip.mod-${md.key}`, md.short)), h("span.mod-total", `= ${times(x.research_mods.total)}`));
}

/** The rich tooltip of entry `x` of the `techs` query: its name, its cost while unknown (its card's
 *  buttons cover it there), what it brings the player (`help`, the server's C++ `setTechHelp`), the
 *  research multipliers on it and its strategy text. */
export function techTip(x) {
  const e = info("TechType", x.tech);
  const mods = x.has ? [] : researchMods(x);
  return () => [
    h("div.tip-title", dname("TechType", x.tech)),
    x.has ? null : h("div.dim", `${x.cost} research`),
    x.help ? h("div.tip-effects", markup(x.help)) : h("div.dim", "Nothing new by itself."),
    mods.length
      ? h(
          "div.tip-mods",
          h("div", `Research on this tech: ${times(x.research_mods.total)}`),
          mods.map((md) => h("div.dim", `• ${md.long}`)),
          h("div.dim", "Others and prerequisites add up; the feature and Inspiration each multiply."),
        )
      : null,
    e?.strategy ? h("div.tip-strategy", markup(e.strategy)) : null,
    // The reminders of the keywords its help marks (a sphere's Mana): side boxes (tips.js).
    remindersNode(x.reminders),
  ];
}

/** The `techs` query's `unlocks` kinds, in the order a tech's card shows them, with their tables. */
const UNLOCKS = [["units", "UnitType"], ["builds", "BuildType"], ["buildings", "BuildingType"], ["religions", "ReligionType"], ["civics", "CivicType"], ["mana", "BonusType"]];

/** What entry `x` of the `techs` query unlocks (its units, builds, buildings, religions, civics,
 *  the mana that counts from it),
 *  for a tech's card: in the isometric interface a row of their icons, each with its own tooltip,
 *  the first `max` and a count of the rest; else their names on a line. Null when it unlocks none of
 *  them, or is known already. */
export function unlockRow(x, max = 6) {
  if (x.has) return null;
  const items = UNLOCKS.flatMap(([kind, table]) => (x.unlocks?.[kind] ?? []).map((i) => ({ kind, table, i })));
  if (!items.length) return null;
  const names = items.map((it) => dname(it.table, it.i));
  if (!isoSkin()) return h("span.unlocks.dim", { title: names.join(", ") }, names.join(", "));
  const shown = items.length > max ? items.slice(0, max - 1) : items;
  // A build's tooltip is its improvement's (or road's): what the land gains.
  const tipOf = ({ kind, table, i }) => {
    const b = kind === "builds" ? info("BuildType", i) : null;
    if (b?.improvement !== null && b?.improvement !== undefined) return infoTip("ImprovementType", b.improvement);
    if (b?.route !== null && b?.route !== undefined) return infoTip("RouteType", b.route);
    return infoTip(table, i);
  };
  return h(
    "span.unlocks",
    shown.map((it) => h("span.unlock", { tip: tipOf(it) }, unlockIcon(it.kind, it.i))),
    shown.length < items.length ? h("span.unlock.more", { title: names.slice(shown.length).join(", ") }, `+${items.length - shown.length}`) : null,
  );
}

// ---------------------------------------------------------------------------------------------
// The Wonders the player's cities hold (docs/CARDS.md, section 1; the code's "True Wonders", a
// name the player is not shown): each a technology its team knows while it controls the city.

/** The Wonders the player's cities hold (entries of the `techs` query that are card techs, paired
 *  with the city holding each), each with its help as a tooltip; null when none. */
export function cardsLine(t) {
  const known = (t.techs ?? []).filter((x) => x.has && info("TechType", x.tech)?.card);
  const mine = me()?.player;
  const cityOf = new Map();
  for (const c of S.cities?.values?.() ?? []) {
    if (c.owner === mine && c.wonder !== null && c.wonder !== undefined) cityOf.set(c.wonder, c.name);
  }
  if (!known.length) return null;
  const wonder = (tech) => {
    const cname = cityOf.get(tech);
    return h("span.card-name", { tip: infoTip("TechType", tech, { title: `✦ Wonder: ${dname("TechType", tech)}` }) }, `${dname("TechType", tech)}${cname ? ` (${cname})` : ""}`);
  };
  const list = (items) => items.flatMap((x, i) => (i ? [", ", x] : [x]));
  return h("div.cards-known", h("div", "✦ Wonders: ", list(known.map((x) => wonder(x.tech)))));
}

// ---------------------------------------------------------------------------------------------
// The tech tree (Civ4's technology advisor, F6).

/** The lane a tech goes to for the tech lanes `data` (the `techs` query's `lanes`, in their
 *  order; layout only): a Map tech -> index into `data`, or `data.length` for "General". A tech of
 *  one lane is in it; of several, in the one it is a capstone of, else the first listed. A tech of
 *  none takes the lane held by most of its direct prerequisites and successors that have one
 *  (repeated until nothing changes; a tie goes to the prerequisites' side, then to the lower lane);
 *  the rest go to General. */
function treeLanes(techs, data, pre, succ) {
  const lane = new Map();
  const has = (t) => pre.has(t);
  data.forEach((p, i) => (p.capstones ?? []).forEach((t) => has(t) && !lane.has(t) && lane.set(t, i)));
  data.forEach((p, i) => (p.techs ?? []).forEach((t) => has(t) && !lane.has(t) && lane.set(t, i)));
  for (;;) {
    const add = [];
    for (const t of techs) {
      if (lane.has(t.tech)) continue;
      const n = new Map();
      const count = (ids, side) => ids.forEach((x) => lane.has(x) && (n.has(lane.get(x)) || n.set(lane.get(x), [0, 0]), n.get(lane.get(x))[side]++));
      count(pre.get(t.tech), 0);
      count(succ.get(t.tech), 1);
      let best = null;
      for (const [l, [a, b]] of n) {
        const k = [a + b, a, -l];
        if (!best || k[0] > best.k[0] || (k[0] === best.k[0] && (k[1] > best.k[1] || (k[1] === best.k[1] && k[2] > best.k[2])))) best = { l, k };
      }
      if (best) add.push([t.tech, best.l]);
    }
    if (!add.length) break;
    for (const [t, l] of add) lane.set(t, l);
  }
  for (const t of techs) if (!lane.has(t.tech)) lane.set(t.tech, data.length);
  return lane;
}

/** The order of the lanes `ids` (top to bottom) with `heights[id]` rows each and `w(a, b)`
 *  prerequisite lines between two lanes: General (`general`) in the middle, the others in the
 *  order that makes the sum of the cross-lane lines' vertical spans (between band centres) the
 *  smallest (every order is tried, up to 8 lanes; the first best in lexicographic order wins);
 *  more lanes keep their order. */
function treeLaneOrder(ids, heights, w, general) {
  const others = ids.filter((l) => l !== general);
  const hasGeneral = ids.includes(general);
  const mid = Math.floor(ids.length / 2);
  const build = (perm) => (hasGeneral ? [...perm.slice(0, mid), general, ...perm.slice(mid)] : perm);
  if (others.length > 8) return build(others);
  const cost = (order) => {
    const c = new Map();
    let y = 0;
    for (const l of order) (c.set(l, y + heights[l] / 2), (y += heights[l] + 0.5));
    let s = 0;
    for (let i = 0; i < order.length; i++) for (let j = i + 1; j < order.length; j++) s += w(order[i], order[j]) * Math.abs(c.get(order[i]) - c.get(order[j]));
    return s;
  };
  let best = null;
  const perm = [];
  const used = new Set();
  const walk = () => {
    if (perm.length === others.length) {
      const order = build(perm);
      const s = cost(order);
      if (!best || s < best.s - 1e-9) best = { s, order: [...order] };
      return;
    }
    for (const l of others) if (!used.has(l)) (used.add(l), perm.push(l), walk(), perm.pop(), used.delete(l));
  };
  walk();
  return best ? best.order : build(others);
}

/** Puts the techs `items` (sorted by `want`, the slot each would like) into distinct slots
 *  0..`h`-1 in their order, as close to what they want as possible (least squares); returns the
 *  slots. */
function treeSlots(want, h) {
  const k = want.length;
  // cost[i][s]: the best for items 0..i with item i in slot s.
  const cost = want.map(() => new Array(h).fill(Infinity));
  const from = want.map(() => new Array(h).fill(-1));
  for (let i = 0; i < k; i++) {
    let bestPrev = Infinity;
    let bestAt = -1;
    for (let s = i; s <= h - k + i; s++) {
      if (i > 0 && cost[i - 1][s - 1] < bestPrev) ((bestPrev = cost[i - 1][s - 1]), (bestAt = s - 1));
      const d = (s - want[i]) ** 2;
      cost[i][s] = (i ? bestPrev : 0) + d;
      from[i][s] = bestAt;
    }
  }
  const out = new Array(k);
  let s = -1;
  let best = Infinity;
  for (let t = 0; t < h; t++) if (cost[k - 1][t] < best) ((best = cost[k - 1][t]), (s = t));
  for (let i = k - 1; i >= 0; i--) ((out[i] = s), (s = from[i][s]));
  return out;
}

/** The tech tree's layout for the techs `techs` (entries of the `techs` query: `tech`, `depth`,
 *  `and`, `or`) and the tech lanes `data` (the query's `lanes`). Columns are the
 *  prerequisite depth (a prerequisite is always left of what it leads to). Rows are grouped in
 *  lanes, one per tech lane and "General" (`treeLanes`), ordered to keep the lines between
 *  lanes short (`treeLaneOrder`); a lane is a band as tall as its fullest column, and in it each
 *  column's techs sit by the mean row of their prerequisites (then of their successors, a few
 *  sweeps) so that a line of development runs straight. Returns `row` (tech -> row, counted
 *  across the lanes, which follow each other without gaps), `lane` (tech -> index into `lanes`),
 *  `lanes` (top to bottom: `{ lane, top, rows }`, `lane` null for General), `columns` and `rows`.
 *  Pure (tested). */
export function treeLayout(techs, data = []) {
  const pre = new Map();
  const succ = new Map(techs.map((t) => [t.tech, []]));
  for (const t of techs) pre.set(t.tech, [...new Set([...t.and, ...t.or])].filter((p) => succ.has(p)));
  for (const t of techs) for (const p of pre.get(t.tech)) succ.get(p).push(t.tech);
  const laneOf = treeLanes(techs, data, pre, succ);
  const general = data.length;
  // Each lane's height: its fullest column.
  const counts = new Map();
  for (const t of techs) {
    const k = `${laneOf.get(t.tech)}:${t.depth}`;
    counts.set(k, (counts.get(k) ?? 0) + 1);
  }
  const heights = {};
  for (const [k, n] of counts) {
    const l = Number(k.split(":")[0]);
    heights[l] = Math.max(heights[l] ?? 1, n);
  }
  const ids = Object.keys(heights).map(Number).sort((a, b) => a - b);
  const between = new Map();
  for (const t of techs) {
    for (const p of pre.get(t.tech)) {
      const [a, b] = [laneOf.get(t.tech), laneOf.get(p)].sort((x, y) => x - y);
      if (a !== b) between.set(`${a}:${b}`, (between.get(`${a}:${b}`) ?? 0) + 1);
    }
  }
  const w = (a, b) => between.get(a < b ? `${a}:${b}` : `${b}:${a}`) ?? 0;
  const order = treeLaneOrder(ids, heights, w, general);
  const lanes = [];
  const index = new Map();
  let top = 0;
  for (const l of order) {
    index.set(l, lanes.length);
    lanes.push({ lane: l === general ? null : data[l].lane, top, rows: heights[l] });
    top += heights[l];
  }
  // The groups to place: each lane's techs of each column.
  const depths = [...new Set(techs.map((t) => t.depth))].sort((a, b) => a - b);
  const groups = depths.map((d) =>
    lanes.map((_, i) => techs.filter((t) => t.depth === d && index.get(laneOf.get(t.tech)) === i)).filter((g) => g.length),
  );
  const row = new Map();
  const tiebreak = (a, b) => a.tech - b.tech;
  const place = (g, near) => {
    const ln = lanes[index.get(laneOf.get(g[0].tech))];
    const mean = (t) => {
      const r = near(t).map((x) => row.get(x)).filter((v) => v !== undefined);
      if (r.length) return r.reduce((a, b) => a + b, 0) / r.length - ln.top;
      return row.has(t.tech) ? row.get(t.tech) - ln.top : null;
    };
    let want = g.map((t) => ({ t, m: mean(t) }));
    // Without any guide, the group is centred in its band in index order.
    want.sort((a, b) => (a.m ?? Infinity) - (b.m ?? Infinity) || tiebreak(a.t, b.t));
    const free = (ln.rows - g.length) / 2;
    want = want.map((x, i) => ({ t: x.t, m: Math.max(0, Math.min(ln.rows - 1, x.m ?? i + free)) }));
    const slots = treeSlots(want.map((x) => x.m), ln.rows);
    want.forEach((x, i) => row.set(x.t.tech, ln.top + slots[i]));
  };
  const down = () => groups.forEach((col) => col.forEach((g) => place(g, (t) => pre.get(t.tech))));
  const up = () => [...groups].reverse().forEach((col) => col.forEach((g) => place(g, (t) => (succ.get(t.tech).length ? succ.get(t.tech) : pre.get(t.tech)))));
  // A last sweep on both sides evens out a tech between where it comes from and where it leads.
  const both = () => groups.forEach((col) => col.forEach((g) => place(g, (t) => [...pre.get(t.tech), ...succ.get(t.tech)])));
  down();
  for (let i = 0; i < 3; i++) (up(), down());
  both();
  const lane = new Map(techs.map((t) => [t.tech, index.get(laneOf.get(t.tech))]));
  return { row, lane, lanes, columns: depths.length ? depths[depths.length - 1] + 1 : 0, rows: top };
}

/** The techs related to tech `id` in the tree, from `byId` (tech -> entry with `and`/`or`): `path`,
 *  `id` and every tech it needs (its and/or prerequisites, all the way back); `next`, the techs
 *  that list `id` as a prerequisite. Pure (tested). */
export function treeRelated(byId, id) {
  const path = new Set([id]);
  const stack = [id];
  while (stack.length) {
    const x = byId.get(stack.pop());
    for (const p of [...(x?.and ?? []), ...(x?.or ?? [])]) if (byId.has(p) && !path.has(p)) (path.add(p), stack.push(p));
  }
  const next = new Set();
  for (const x of byId.values()) if (x.tech !== id && (x.and.includes(id) || x.or.includes(id))) next.add(x.tech);
  return { path, next };
}

// Inspiration (docs/PORTING.md, "Inspiration"): the `techs` query's `inspiration`.

/** The Inspired techs still to research: the entries of `insp.techs` not known, in order. Pure
 *  (tested). */
export function inspiredLeft(insp) {
  return (insp?.techs ?? []).filter((x) => !x.has);
}

/** Tech `id` and Inspiration `insp`: whether it is one of the Inspired techs still to research
 *  (`target`), and the others whose chain holds it (`toward`, tech ids). Pure (tested). */
export function inspiredFor(insp, id) {
  const left = inspiredLeft(insp);
  return {
    target: left.some((x) => x.tech === id),
    toward: left.filter((x) => x.tech !== id && (x.chain ?? []).includes(id)).map((x) => x.tech),
  };
}

/** The text of a tech's Inspired mark (`inspiredFor`), with `name` naming a tech: "★ Inspired",
 *  "Inspired: on the way to A, B", or null. Pure (tested). */
export function inspiredMarkText(mark, name) {
  if (mark.target) return "★ Inspired";
  if (mark.toward.length) return `Inspired: on the way to ${mark.toward.map(name).join(", ")}`;
  return null;
}

/** Inspiration `insp` on one line, with `name` naming a tech: "Inspired: A (3 turns), B · Next
 *  draw: turn 75", or "Next Inspired draw: turn 25" while none is left to research. Pure (tested). */
export function inspirationText(insp, name) {
  const left = inspiredLeft(insp);
  if (!left.length) return `Next Inspired draw: turn ${insp.next}`;
  const techs = left.map((x) => (x.turns === null || x.turns === undefined ? name(x.tech) : `${name(x.tech)} (${turns(x.turns)})`));
  return `Inspired: ${techs.join(", ")} · Next draw: turn ${insp.next}`;
}

/** The tech tree header's Inspiration line (`inspirationText`): each Inspired tech's name jumps to
 *  it in the tree (`onJump`); the Inspired keyword's reminder is the label's tooltip. */
function inspirationLine(insp, onJump) {
  if (!insp) return null;
  const name = (t) => dname("TechType", t);
  const left = inspiredLeft(insp);
  const label = (text) => h("span.inspired-label", { tip: () => remindersNode(insp.reminders) }, text);
  const body = left.length
    ? [
        label("Inspired:"),
        " ",
        left.flatMap((x, i) => [
          i ? ", " : null,
          h("button.link.inspired-tech", { type: "button", "data-inspired": x.tech, onclick: () => onJump(x.tech) }, name(x.tech)),
          x.turns === null || x.turns === undefined ? null : ` (${turns(x.turns)})`,
        ]),
        h("span.dim", ` · Next draw: turn ${insp.next}`),
      ]
    : [label("Next Inspired draw:"), ` turn ${insp.next}`];
  return h("div.inspiration-line", { "data-next": insp.next, "aria-label": inspirationText(insp, name) }, body);
}

/** The tech tree's zoom steps and the one in use, kept between games (localStorage). */
const TREE_ZOOMS = [0.4, 0.5, 0.65, 0.8, 1];
const TREE_ZOOM_KEY = "ffh.techtree.zoom";
function treeZoomSaved() {
  try {
    const v = Number(globalThis.localStorage?.getItem(TREE_ZOOM_KEY));
    if (TREE_ZOOMS.includes(v)) return v;
  } catch {}
  return 0.8;
}
let treeZoom = treeZoomSaved();
/** Below this zoom a card's two buttons are too small to read and are not drawn (the sidebar has
 *  the same two). */
const ACTS_ZOOM = 0.65;

/** The `data-school` of tree lane `ln` (`treeLayout`): its painting and colour in advisors.css. */
const school = (ln) => (ln?.lane == null ? "general" : tname("TechLaneType", ln.lane));

/** A tech's research cost for its box: the research icon and the number (the word in the flat look). */
function costLabel(cost) {
  const icon = isoSkin() ? isoIcon("research", { px: 16, cls: "tech-cost-icon" }) : null;
  return icon ? h("span.tech-cost", icon, String(cost)) : h("span.tech-cost", `${cost} research`);
}

/** A discovery is informational. The deferred popup loop owns the next choice, if any. */
export function openDiscovery({ tech, level }, chooseNext) {
  const name = dname("TechType", tech);
  const effects = h("div.discovery-effects", { "aria-live": "polite" }, "Loading effects…");
  const heading = h("div.discovery-title", techIcon(tech, 64), h("h3", level > 1 ? name + " " + level : name));
  const m = openModal({
    title: "Technology discovered",
    tag: "discovery",
    className: "tech-discovery",
    body: [
      heading,
      loreBlock(info("TechType", tech)),
      h("h4.discovery-label", "Effects"),
      effects,
    ],
    buttons: [{ label: chooseNext ? "Choose research" : "Continue", primary: true }],
  });
  // Open immediately, so no other popup can overtake the query. Use the same civilization-
  // specific rules as the tree, including the effects already applied to the team.
  api.query("techs").then((result) => {
    if (m.closed) return;
    // The painting of its lane in the tree.
    const { lane, lanes } = treeLayout(result.techs.filter((x) => !x.disabled), result.lanes ?? []);
    heading.dataset.school = school(lanes[lane.get(tech)]);
    const help = result.techs.find((x) => x.tech === tech)?.help;
    effects.replaceChildren(help ? markup(help) : "No direct effects.");
  }).catch((e) => {
    if (!m.closed) effects.replaceChildren(h("span.warn", errorText(e)));
  });
  return m.done;
}

/** The full-screen tech tree: every tech by prerequisite depth with its state and what it unlocks,
 *  in a band per tech lane (`treeLayout`), paired with a right-hand details sidebar for the
 *  selected tech and a recursive entity inspector tray when clicking any unit, building, civic,
 *  build, religion, resource, promotion, spell or ritual. Click selects a tech into the sidebar;
 *  double-click (or the Research button of its card or the sidebar) researches it; Shift-click (or
 *  their queue buttons) queues it. On touch, the first tap selects and lights its path, and a
 *  second tap researches it. With `popup`
 *  (research needed at a control point) it offers "Later" and closes once a tech is chosen.
 *  Resolves with "chosen", "later" or null. */
export async function openTechTree({ popup = false } = {}) {
  let inspectorStack = [];
  let renderInspectorNow = () => {};
  const m = openModal({
    title: popup ? "Choose research" : "Technology",
    body: [h("p.dim", "…")],
    tag: "techtree",
    wide: true,
    // (The popup keeps its button row: "Later" sets the question aside.)
    className: popup ? "techtree techtree-popup" : "techtree",
    buttons: popup ? [{ label: "Later", value: "later" }] : [{ label: "Close", value: null }],
    onEscape: () => {
      if (inspectorStack.length > 0) {
        inspectorStack = inspectorStack.slice(0, inspectorStack.length - 1);
        renderInspectorNow();
        return true;
      }
      return false;
    },
  });
  let result = null;
  const illustrated = hd2dSkin();
  // The icon, name, unlocks and cost fit without covering the prerequisite lines.
  const W = illustrated ? 226 : 180;
  const H = illustrated ? 90 : 68;
  let showResearchNotes = false;
  /** The gaps between columns, between rows and between bands (a band's label sits in the gap
   *  above it). */
  const GX = 56;
  const GY = 14;
  const BG = 28;
  /** The tech currently selected in the right-hand details sidebar. */
  let selectedTech = null;
  /** On touch: the tech whose path the first tap lit; a second tap on it researches it. */
  let armed = null;
  /** The tech currently pointed at (null when not hovering). */
  let hoveredTech = null;
  /** Live search query across tech names, unlocks and help text. */
  let searchQuery = "";
  /** The pointer of the press that leads to a click ("touch", "mouse", "pen"; "key" without one). */
  let pointer = "key";
  // The tech whose card a reload gave the focus back to: the player has not come to it as the
  // selected card, so the next key on it is not the press that researches it.
  let refocused = null;
  const onResize = () => {
    if (!m.closed && inspectorStack.length > 0) renderInspectorNow();
  };
  globalThis.addEventListener?.("resize", onResize);
  // Shift held: the pointed card's queue button lights (style.css), since a click then queues.
  const onShift = (ev) => m.el.classList.toggle("shift-held", ev.shiftKey === true);
  for (const k of ["keydown", "keyup", "blur"]) globalThis.addEventListener?.(k, onShift);

  const load = async () => {
    let t;
    try {
      t = await api.query("techs");
    } catch (e) {
      return m.setBody(h("p.warn", errorText(e)));
    }
    if (m.closed) return;
    // A reload (after a research or queue action) keeps the view where it was.
    const was = m.el.querySelector(".tree-scroll");
    const keep = was ? { left: was.scrollLeft, top: was.scrollTop } : null;
    const focused = document.activeElement?.closest?.(".tech-card")?.querySelector("button.tech")?.dataset.tech;
    armed = null;
    hoveredTech = null;
    const techs = t.techs.filter((x) => !x.disabled);
    const { row, lane, lanes, columns, rows } = treeLayout(techs, t.lanes ?? []);
    const insp = t.inspiration ?? null;
    // Row r of band i: the bands follow each other with a gap of BG above each.
    const rowY = (r, i) => (i + 1) * BG + r * (H + GY);
    const pos = (x) => ({ x: x.depth * (W + GX), y: rowY(row.get(x.tech), lane.get(x.tech)) });
    const width = Math.max(0, columns * (W + GX) - GX);
    const height = Math.max(0, rowY(rows, lanes.length - 1) - GY);
    const cells = new Set(techs.map((x) => `${x.depth}:${row.get(x.tech)}`));
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("width", String(width));
    svg.setAttribute("height", String(height));
    svg.setAttribute("class", "tree-lines");
    const byId = new Map(techs.map((x) => [x.tech, x]));
    const cur = t.current !== null ? byId.get(t.current) ?? t.techs[t.current] : null;
    const base = baseResearch(t.rate, cur);
    const canList = techs.filter((x) => x.can_research && !x.has).sort((a, b) => a.depth - b.depth || row.get(a.tech) - row.get(b.tech));
    if (selectedTech === null || !byId.has(selectedTech)) {
      selectedTech = (cur && byId.has(t.current) ? t.current : canList[0]?.tech ?? techs[0]?.tech) ?? null;
    }

    const doResearch = async (techId, shift = false) => {
      const target = byId.get(techId);
      if (!target || target.has) return;
      if (!(await run({ c: "research", tech: techId, shift }))) return;
      if (popup && !shift) {
        result = "chosen";
        m.close("chosen");
      } else {
        load();
      }
    };

    const lines = [];
    const treeLine = (from, x, a, to) => {
      const x1 = a.x + W;
      const y1 = a.y + H / 2;
      const x2 = to.x;
      const y2 = to.y + H / 2;
      const turn = (xa, ya, xb, yb) => `C${(xa + xb) / 2},${ya} ${(xa + xb) / 2},${yb} ${xb},${yb}`;
      if (x.depth - from.depth <= 1) return `M${x1},${y1} ${turn(x1, y1, x2, y2)}`;
      const clear = (r) => {
        for (let d = from.depth + 1; d < x.depth; d++) if (cells.has(`${d}:${r}`)) return false;
        return true;
      };
      const ra = row.get(from.tech);
      const rb = row.get(x.tech);
      const xa = x1 + GX;
      const xb = x2 - GX;
      if (clear(ra)) return `M${x1},${y1} L${xb},${y1} ${turn(xb, y1, x2, y2)}`;
      if (clear(rb)) return `M${x1},${y1} ${turn(x1, y1, xa, y2)} L${x2},${y2}`;
      const yg = y1 < y2 ? to.y - GY / 2 : y1 > y2 ? to.y + H + GY / 2 : to.y - GY / 2;
      return `M${x1},${y1} ${turn(x1, y1, xa, yg)} L${xb},${yg} ${turn(xb, yg, x2, y2)}`;
    };
    for (const x of techs) {
      const to = pos(x);
      for (const [list, dash] of [[x.and, ""], [x.or, "7 5"]]) {
        for (const p of list) {
          const from = byId.get(p);
          if (!from) continue;
          const a = pos(from);
          const path = document.createElementNS(ns, "path");
          path.setAttribute("d", treeLine(from, x, a, to));
          path.setAttribute("class", [from.has ? "have" : "", lane.get(p) !== lane.get(x.tech) ? "cross" : ""].filter(Boolean).join(" "));
          path.dataset.from = String(p);
          path.dataset.to = String(x.tech);
          if (dash) path.setAttribute("stroke-dasharray", dash);
          svg.appendChild(path);
          lines.push(path);
        }
      }
    }
    const sidebarEl = h("aside.ti-sidebar");
    const trayEl = h("section.ti-tray.hidden", { "aria-label": "Entity details" });
    const laneName = (ln) => (!ln || ln.lane === null ? "General" : dname("TechLaneType", ln.lane));
    const laneNameFor = (tid) => laneName(lanes[lane.get(tid)]);

    let scroll = null;
    let boxes = [];

    const selectTech = (tid, { pan = false, openMobile = false } = {}) => {
      if (!byId.has(tid)) return;
      if (selectedTech !== tid) inspectorStack = [];
      selectedTech = tid;
      if (openMobile && (globalThis.innerWidth ?? 1440) <= 960) sidebarEl.classList.add("open");
      updateSelectionAndFocus();
      renderDetails();
      if (pan && scroll) {
        const p = pos(byId.get(tid));
        scroll.scrollTo?.({
          left: Math.max(0, (p.x + W / 2) * treeZoom - scroll.clientWidth / 2),
          top: Math.max(0, (p.y + H / 2) * treeZoom - scroll.clientHeight / 2),
          behavior: "smooth",
        });
      }
    };

    const openRef = (ref, fromPaneIdx) => {
      const next = fromPaneIdx < 0 ? [ref] : [...inspectorStack.slice(0, fromPaneIdx + 1), ref];
      inspectorStack = next.length > 10 ? next.slice(next.length - 10) : next;
      renderDetails();
    };
    const closeInspectorAt = (paneIdx) => {
      inspectorStack = paneIdx <= 0 ? [] : inspectorStack.slice(0, paneIdx);
      renderDetails();
    };
    const trimInspectorTo = (paneIdx) => {
      inspectorStack = inspectorStack.slice(0, paneIdx + 1);
      renderDetails();
    };

    const renderDetails = () => {
      const sel = selectedTech !== null ? byId.get(selectedTech) : null;
      if (illustrated) sidebarEl.dataset.school = school(lanes[lane.get(sel?.tech)]);
      renderTechSidebar(sidebarEl, {
        tech: sel,
        byId,
        live: t.now,
        base,
        laneName: sel ? laneNameFor(sel.tech) : "",
        onInspired: sel && !sel.has ? inspiredMarkText(inspiredFor(insp, sel.tech), (k) => dname("TechType", k)) : null,
        mods: sel && !sel.has ? researchMods(sel) : [],
        activeRootRef: inspectorStack[0] ?? null,
        onResearch: (tid) => doResearch(tid, false),
        onQueue: (tid) => doResearch(tid, true),
        onJumpTech: (tid) => selectTech(tid, { pan: true }),
        onOpenRef: (ref) => openRef(ref, -1),
        onCloseMobile: () => sidebarEl.classList.remove("open"),
      });
      renderInspectorTray(trayEl, {
        stack: inspectorStack,
        rootTech: sel,
        byId,
        live: t.now,
        onOpenRef: (ref, paneIdx) => openRef(ref, paneIdx),
        onCloseAt: closeInspectorAt,
        onTrimTo: trimInspectorTo,
        onSelectTreeTech: (tid) => {
          inspectorStack = [];
          selectTech(tid, { pan: true });
        },
        onQueueTreeTech: (tid) => doResearch(tid, true),
      });
    };
    renderInspectorNow = renderDetails;

    /** The two buttons along the bottom edge of tech `x`'s card, shown while it is pointed at,
     *  focused or selected (style.css `.tech-acts`): Research, captioned with what it takes, and
     *  "+N", which queues the tech at place N. Null for a tech no order takes. */
    const techActs = (x) => {
      const o = researchOrder(byId, x.tech, { rate: base, queueLength: t.queue.length });
      if (!o) return null;
      const name = dname("TechType", x.tech);
      const time = o.turns === null ? null : turns(o.turns);
      const label = o.techs > 1 ? [`${o.techs} techs`, time].filter(Boolean).join(" · ") : time ?? "Research";
      const flask = isoSkin() ? isoIcon("research", { px: 16, cls: "tech-cost-icon" }) : null;
      let press = null;
      const order = (queue) => async (ev) => {
        const from = press;
        press = null;
        // (A key's or a controller's click has no detail, and no press.)
        if (ev.detail) {
          // A tap that began on the card, before the buttons showed under it, is the card's.
          if (!from) armed = x.tech;
          // A press that travelled was a drag.
          else if (Math.hypot(ev.clientX - from.x, ev.clientY - from.y) > 6) return;
        }
        selectTech(x.tech);
        if (ev.detail && !from) return;
        await doResearch(x.tech, queue || ev.shiftKey);
      };
      return h(
        "div.tech-acts",
        { onpointerdown: (ev) => (press = { x: ev.clientX, y: ev.clientY }) },
        h("button.tech-act.tech-now", { type: "button", "aria-label": `Research ${name}${label === "Research" ? "" : `: ${label}`}`, onclick: order(false) }, flask, h("span", label)),
        o.place === null
          ? h("span.tech-act.tech-in-queue", "Queued")
          : h("button.tech-act.tech-add", { type: "button", title: `Add to queue: position ${o.place}`, "aria-label": `Add ${name} to the queue: position ${o.place}`, onclick: order(true) }, `+${o.place}`),
      );
    };

    const cards = techs.map((x) => {
      const p = pos(x);
      const state = x.has ? "has" : x.researching ? "researching" : x.queued !== null ? "queued" : x.can_research ? "can" : "later";
      const mult = !x.has && x.research_mods && x.research_mods.total !== 100 ? times(x.research_mods.total) : null;
      const pct = !x.has && x.progress ? Math.min(100, Math.round((100 * x.progress) / Math.max(1, x.cost))) : 0;
      const bar = !x.has && (x.researching || x.progress > 0);
      const sub = x.has
        ? [h("span", "known")]
        : [
            x.can_research && x.turns !== null ? h("span", turns(x.turns)) : null,
            costLabel(x.cost),
            mult ? h("span.tech-mult", mult) : null,
          ].filter(Boolean).flatMap((e, i) => (i ? [h("span.sep", "·"), e] : [e]));
      // Inspiration: every tech it speeds is lit violet (style.css); an Inspired tech also has a
      // badge. A tech whose research takes the Inspired multiplier is one of them by its mods too.
      const inspired = x.has ? "" : x.inspired_target ? "inspired-target" : x.inspired || x.research_mods?.inspired ? "inspired" : "";
      // Its tooltip stands beside the card, off the card's two buttons, not at the pointer.
      let tipParts = null;
      const beside = (ev) => tipOwner() === ev.currentTarget && showTip(ev.currentTarget);
      const box = h(
        "button.tech",
        {
          type: "button",
          class: [state, x.can_research && !x.has ? "can-now" : "", inspired, x.tech === selectedTech ? "selected" : ""].filter(Boolean).join(" "),
          "data-tech": x.tech,
          "aria-label": `${dname("TechType", x.tech)}: ${x.has ? "known" : x.researching ? `researching, ${pct}%` : x.queued !== null ? `queued ${x.queued + 1}` : x.can_research ? "can be researched" : "prerequisites missing"}${inspired === "inspired-target" ? ", Inspired" : ""}`,
          onpointerdown: (ev) => (pointer = ev.pointerType || "key"),
          tip: () => (tipParts ??= techTip(x)()),
          onmouseenter: beside,
          onmousemove: beside,
          onclick: async (ev) => {
            const by = pointer;
            pointer = "key";
            if (ev.shiftKey) {
              selectTech(x.tech);
              await doResearch(x.tech, true);
              return;
            }
            if (by === "touch") {
              if (armed !== x.tech) {
                armed = x.tech;
                selectTech(x.tech);
                return;
              }
              await doResearch(x.tech, false);
              return;
            }
            if (by === "key" && selectedTech === x.tech && !x.has && refocused !== x.tech) {
              await doResearch(x.tech, false);
              return;
            }
            refocused = null;
            selectTech(x.tech, { openMobile: false });
          },
          onblur: () => (refocused = null),
          ondblclick: async (ev) => {
            ev.stopPropagation();
            if (x.has) return;
            selectTech(x.tech);
            await doResearch(x.tech, false);
          },
        },
        techIcon(x.tech, 54),
        h("span.tech-name", dname("TechType", x.tech)),
        x.has ? h("span.tech-check", { "aria-hidden": "true" }) : null,
        x.queued !== null && !x.has && !x.researching ? h("span.tech-queue", { title: `Queue position ${x.queued + 1}` }, String(x.queued + 1)) : null,
        inspired === "inspired-target" ? h("span.tech-inspired", { title: "Inspired" }, "★") : null,
        unlockRow(x, 5) ?? (illustrated && x.has
          ? h("span.tech-origin", `${laneNameFor(x.tech)} · Tier ${x.depth + 1}`)
          : h("span.unlocks.none")),
        h("span.tech-sub", sub),
        bar ? h("span.tech-bar", h("span", { style: { width: `${pct}%` } })) : null,
        bar ? h("span.tech-pct", `${pct}%`) : null,
      );
      // The band of light crosses the lit techs a column after the one before, left to right.
      if (inspired) box.style.setProperty("--insp-delay", `${((x.depth * 0.35) % 3.8).toFixed(2)}s`);
      return h(
        "div.tech-card",
        {
          // A key held down gives one order.
          onkeydown: (ev) => ev.repeat && ev.key === "Enter" && ev.preventDefault(),
          onmouseenter: () => {
            hoveredTech = x.tech;
            updateSelectionAndFocus();
          },
          onmouseleave: () => {
            hoveredTech = null;
            updateSelectionAndFocus();
          },
          style: { left: `${p.x}px`, top: `${p.y}px`, width: `${W}px`, height: `${H}px` },
        },
        box,
        techActs(x),
      );
    });
    boxes = cards.map((c) => c.firstElementChild);

    const bands = lanes.map((ln, i) => {
      const top = rowY(ln.top, i) - BG;
      const name = laneName(ln);
      return h(
        `div.tree-lane${i % 2 ? ".odd" : ""}`,
        { "data-lane": ln.lane ?? "", style: { top: `${top}px`, height: `${ln.rows * (H + GY) - GY + BG + GY / 2}px` } },
        h("span.tree-lane-name", { title: name }, h("span.tree-lane-text", name)),
      );
    });

    const tree = h("div.tree", { style: { width: `${width}px`, height: `${height}px`, zoom: String(treeZoom) } }, bands, svg, cards);
    const showActs = () => tree.classList.toggle("no-acts", treeZoom < ACTS_ZOOM);
    showActs();

    function updateSelectionAndFocus() {
      const isHover = hoveredTech !== null;
      const focusId = isHover ? hoveredTech : armed ?? selectedTech;
      tree.classList.toggle("focus", focusId !== null);
      tree.classList.toggle("focus-hover", isHover);
      tree.classList.toggle("focus-selected", !isHover && focusId !== null);
      const { path, next } = focusId === null ? { path: new Set(), next: new Set() } : treeRelated(byId, focusId);
      for (const b of boxes) {
        const k = Number(b.dataset.tech);
        b.classList.toggle("selected", k === selectedTech);
        b.classList.toggle("lit", path.has(k) || next.has(k));
        b.classList.toggle("next", next.has(k));
      }
      for (const l of lines) {
        const from = Number(l.dataset.from);
        const to = Number(l.dataset.to);
        const onPath = path.has(to) && path.has(from);
        const toNext = from === focusId && next.has(to);
        l.classList.toggle("lit", onPath || toNext);
        l.classList.toggle("next", toNext);
      }
    }
    scroll = h("div.tree-scroll", tree);
    const wrap = h("div.tree-wrap", scroll);
    const edges = () => {
      wrap.style.setProperty("--sb-r", `${scroll.offsetWidth - scroll.clientWidth}px`);
      wrap.style.setProperty("--sb-b", `${scroll.offsetHeight - scroll.clientHeight}px`);
      wrap.classList.toggle("more-right", scroll.scrollLeft + scroll.clientWidth < scroll.scrollWidth - 2);
      wrap.classList.toggle("more-down", scroll.scrollTop + scroll.clientHeight < scroll.scrollHeight - 2);
    };
    scroll.addEventListener("scroll", edges, { passive: true });
    new ResizeObserver(edges).observe(scroll);

    // Drag empty space on the canvas to pan smoothly.
    let drag = null;
    scroll.addEventListener("mousedown", (ev) => {
      if (ev.button !== 0 || ev.target.closest(".tech-card")) return;
      drag = { x: ev.clientX, y: ev.clientY, left: scroll.scrollLeft, top: scroll.scrollTop };
      scroll.classList.add("dragging");
    });
    scroll.addEventListener("mousemove", (ev) => {
      if (!drag) return;
      scroll.scrollLeft = drag.left - (ev.clientX - drag.x);
      scroll.scrollTop = drag.top - (ev.clientY - drag.y);
    });
    const endDrag = () => {
      if (!drag) return;
      drag = null;
      scroll.classList.remove("dragging");
    };
    scroll.addEventListener("mouseup", endDrag);
    scroll.addEventListener("mouseleave", endDrag);

    // Zoom controls (buttons, Fit, Ctrl+wheel)
    const zoomText = h("span.tree-zoom-now", `${Math.round(treeZoom * 100)}%`);
    const zoomOut = h("button", { type: "button", "data-zoom": "out", title: "Zoom out (Ctrl+wheel)", "aria-label": "Zoom out", onclick: () => zoomBy(-1) }, "−");
    const zoomIn = h("button", { type: "button", "data-zoom": "in", title: "Zoom in (Ctrl+wheel)", "aria-label": "Zoom in", onclick: () => zoomBy(1) }, "+");
    const zoomFit = h(
      "button",
      {
        type: "button",
        "data-zoom": "fit",
        title: "Fit tree width",
        onclick: () => {
          const fit = Math.max(TREE_ZOOMS[0], Math.min(1, Number(((scroll.clientWidth - 24) / Math.max(1, width)).toFixed(2))));
          setZoom(fit);
        },
      },
      "Fit",
    );
    const zoomEnds = () => {
      zoomOut.disabled = treeZoom <= TREE_ZOOMS[0];
      zoomIn.disabled = treeZoom >= TREE_ZOOMS[TREE_ZOOMS.length - 1];
    };
    function setZoom(z) {
      if (z === treeZoom) return;
      const cx = (scroll.scrollLeft + scroll.clientWidth / 2) / treeZoom;
      const cy = (scroll.scrollTop + scroll.clientHeight / 2) / treeZoom;
      treeZoom = z;
      if (TREE_ZOOMS.includes(z)) {
        try {
          globalThis.localStorage?.setItem(TREE_ZOOM_KEY, String(z));
        } catch {}
      }
      tree.style.zoom = String(z);
      showActs();
      scroll.scrollLeft = Math.max(0, cx * z - scroll.clientWidth / 2);
      scroll.scrollTop = Math.max(0, cy * z - scroll.clientHeight / 2);
      zoomText.textContent = `${Math.round(z * 100)}%`;
      zoomEnds();
      edges();
    }
    function zoomBy(step) {
      const idx = TREE_ZOOMS.reduce((best, z, i) => (Math.abs(z - treeZoom) < Math.abs(TREE_ZOOMS[best] - treeZoom) ? i : best), 0);
      setZoom(TREE_ZOOMS[Math.max(0, Math.min(TREE_ZOOMS.length - 1, idx + step))]);
    }
    zoomEnds();
    scroll.addEventListener(
      "wheel",
      (ev) => {
        if (!ev.ctrlKey) return;
        ev.preventDefault();
        zoomBy(ev.deltaY > 0 ? -1 : 1);
      },
      { passive: false },
    );
    const zoomRow = h("div.tree-zoom", zoomOut, zoomText, zoomIn, zoomFit);

    // Search input + quick jump dropdown
    const searchResults = h("div.tree-search-results.hidden");
    const searchClear = h("button.tree-search-clear.hidden", { type: "button", title: "Clear search", "aria-label": "Clear search" }, "×");
    const searchInput = h("input.tree-search-input", {
      type: "text",
      placeholder: (globalThis.innerWidth ?? 1440) <= 620 ? "Search…" : "Search techs or unlocks…",
      value: searchQuery,
      "aria-label": "Search technologies and unlocks",
    });
    const applySearch = () => {
      searchQuery = searchInput.value;
      const q = searchQuery.trim();
      searchClear.classList.toggle("hidden", !q);
      const tables = S.data?.tables;
      const civId = me()?.civ;
      const hits = [];
      for (const b of boxes) {
        const x = byId.get(Number(b.dataset.tech));
        const ok = Boolean(q && techMatchesSearch(x, q, tables, civId));
        b.classList.toggle("search-match", ok);
        if (ok) hits.push(x);
      }
      if (!q) {
        searchResults.classList.add("hidden");
        searchResults.replaceChildren();
        return;
      }
      searchResults.classList.remove("hidden");
      if (!hits.length) {
        searchResults.replaceChildren(h("div.dim.tree-search-empty", "No matching techs or unlocks"));
      } else {
        searchResults.replaceChildren(
          ...hits.slice(0, 10).map((x) =>
            h(
              "button.tree-search-hit",
              {
                type: "button",
                onclick: () => {
                  selectTech(x.tech, { pan: true, openMobile: true });
                  searchResults.classList.add("hidden");
                },
              },
              techIcon(x.tech, 24),
              h("b", dname("TechType", x.tech)),
              h("span.dim", ` · ${laneNameFor(x.tech)}`),
            ),
          ),
        );
      }
    };
    searchInput.addEventListener("input", applySearch);
    searchInput.addEventListener("keydown", (ev) => {
      if (ev.key === "Enter") {
        searchResults.querySelector("button.tree-search-hit")?.click();
      } else if (ev.key === "Escape") {
        ev.stopPropagation();
        searchInput.value = "";
        applySearch();
        searchInput.blur();
      }
    });
    searchClear.onclick = () => {
      searchInput.value = "";
      applySearch();
      searchInput.focus();
    };
    const searchBox = h("div.tree-search", searchInput, searchClear, searchResults);

    // Mobile details toggle button
    const mobileDetailsBtn = h(
      "button.ti-mobile-btn",
      { type: "button", onclick: () => sidebarEl.classList.toggle("open") },
      "Details",
    );

    // The current research already has a jump target. Show the rest in their research order.
    const waiting = illustrated && t.queue[0] === t.current ? t.queue.slice(1) : t.queue;
    const queueChips =
      waiting.length > 0
        ? h(
            "div.tree-queue-strip",
            h("span.dim", "Queue:"),
            ...waiting.slice(0, 5).flatMap((q, i) => [
              i ? h("span.dim", "→") : null,
              h(
                `button.tree-queue-chip${q === t.current ? ".active" : ""}`,
                { type: "button", onclick: () => selectTech(q, { pan: true }) },
                techIcon(q, 20),
                dname("TechType", q),
              ),
            ]),
            waiting.length > 5 ? h("span.dim", `+${waiting.length - 5}`) : null,
          )
        : null;

    // Current research pill (clickable to jump)
    const statePill = cur
      ? h(
          "button.tree-current-pill",
          { type: "button", title: "Jump to current research", onclick: () => selectTech(t.current, { pan: true }) },
          techIcon(t.current, 24),
          h("span.dim", "Researching"),
          h("b", dname("TechType", t.current)),
          h("span.tree-current-turns", turns(cur.turns)),
        )
      : h("span.warn", "Nothing is being researched.");

    // Lane quick-jump pills strip
    const laneBar = h(
      "div.tree-lanes-bar",
      h("span.dim.tree-lanes-label", "Lanes:"),
      lanes.map((ln, i) =>
        h(
          "button.tree-lane-pill",
          {
            type: "button",
            "data-lane": ln.lane ?? "",
            "data-school": school(ln),
            onclick: () => {
              const top = (rowY(ln.top, i) - BG) * treeZoom;
              // A lane can start several columns in. Keep a real card on screen on
              // narrow displays without changing which technology is selected.
              const here = (x) => lane.get(x.tech) === i;
              const target = techs.find((x) => here(x) && x.tech === selectedTech) ?? canList.find(here) ?? techs.find(here);
              if (!illustrated || !target) {
                scroll.scrollTo?.({ top: Math.max(0, top - 8), behavior: "smooth" });
                return;
              }
              const p = pos(target);
              const x = (p.x + W / 2) * treeZoom;
              const y = (p.y + H / 2) * treeZoom;
              const overflow = y + H * treeZoom / 2 + 12 > top + scroll.clientHeight;
              scroll.scrollTo?.({
                left: Math.max(0, x - scroll.clientWidth / 2),
                top: Math.max(0, overflow ? y - scroll.clientHeight / 2 : top - 8),
                behavior: "smooth",
              });
            },
          },
          laneName(ln),
        ),
      ),
    );

    // Compact bottom legend
    const legend = h(
      "div.tree-legend",
      h(
        "div.tree-legend-swatches",
        h("span.tree-swatch-item", h("span.tree-swatch.has"), "Known"),
        h("span.tree-swatch-item", h("span.tree-swatch.researching"), "Researching"),
        h("span.tree-swatch-item", h("span.tree-swatch.can"), "Available"),
        h("span.tree-swatch-item", h("span.tree-swatch.queued"), "Queued"),
        h("span.tree-swatch-item", h("span.tree-swatch.later"), "Locked"),
        inspiredLeft(insp).length ? h("span.tree-swatch-item", h("span.tree-swatch.inspired-target", "★"), "Inspired") : null,
        // Violet: every tech Inspiration speeds, the Inspired ones (★) and those on the way to one.
        inspiredLeft(insp).length ? h("span.tree-swatch-item", h("span.tree-swatch.inspired"), `Inspiration: research ${times(100 + insp.percent)}`) : null,
        h("span.tree-swatch-item.line-key", "— Required (AND)"),
        h("span.tree-swatch-item.line-key", "┄ Any one (OR)"),
      ),
    );

    const treeMain = h("div.tree-main", laneBar, wrap, legend);
    const workspace = h("div.tree-workspace", treeMain, sidebarEl, trayEl);

    // Long queues and the next Inspiration draw should not crowd out the tree on a phone.
    // The drawer control is only shown by the compact HD-2D layout.
    const inspired = inspirationLine(insp, (tid) => selectTech(tid, { pan: true }));
    const wonders = cardsLine(t);
    const notes = illustrated && (queueChips || inspired || wonders)
      ? h("button.tree-notes", {
          type: "button",
          "aria-expanded": String(showResearchNotes),
          onclick: (ev) => {
            showResearchNotes = !showResearchNotes;
            ev.currentTarget.setAttribute("aria-expanded", String(showResearchNotes));
          },
        }, [queueChips ? `Queue (${waiting.length})` : null, inspired ? `Inspired (${inspiredLeft(insp).length})` : null, wonders ? "Wonders" : null].filter(Boolean).join(" · "))
      : null;

    m.setBody(
      h(
        "div.research-head",
        h(
          "div.research-bar-left",
          h("div.research-state", statePill, h("span.dim", `${t.rate}/turn`)),
          notes,
          queueChips,
          inspired,
        ),
        h("div.tree-controls", searchBox, zoomRow, mobileDetailsBtn),
        wonders,
      ),
      workspace,
    );

    if (searchQuery) applySearch();
    updateSelectionAndFocus();
    renderDetails();
    // The focus stays on the card an order was given from (without the tooltip it would show).
    const back = focused ? boxes.find((b) => b.dataset.tech === focused) : null;
    back?.focus({ preventScroll: true });
    if (back) {
      hideTip(back);
      refocused = Number(focused);
    }

    if (keep) {
      scroll.scrollLeft = keep.left;
      scroll.scrollTop = keep.top;
    } else {
      // A civilization without its first settlement may have no researchable tech
      // yet. Bring the selected card into view even then.
      const goal = byId.get(selectedTech);
      if (goal) {
        const p = pos(goal);
        scroll.scrollLeft = Math.max(0, (p.x + W / 2) * treeZoom - scroll.clientWidth / 2);
        scroll.scrollTop = Math.max(0, (p.y + H / 2) * treeZoom - scroll.clientHeight / 2);
      }
    }
    edges();
  };
  load();
  const v = await m.done;
  globalThis.removeEventListener?.("resize", onResize);
  for (const k of ["keydown", "keyup", "blur"]) globalThis.removeEventListener?.(k, onShift);
  return result ?? v;
}

// ---------------------------------------------------------------------------------------------
// Civics (F3).

/** The civics screen: each civic option with its civics (the current one marked, those not
 *  available greyed); clicking civics picks a new set, whose anarchy and upkeep the server
 *  computes (`civics {with}`); Revolution sends `update_civics`. */
/** The civics preview's line of who will run the cities (this game's governors): adopting a civic
 *  that governs every city, or leaving one. */
export function ruleChangeLine(p) {
  if (p.rule_change === "governed" && !p.cities) return "Every city will be run by a governor.";
  if (p.rule_change === "governed") return p.cities === 1 ? "Your city will be run by a governor." : `Your ${p.cities} cities will be run by governors.`;
  return "Your cities stay governed until you take them back.";
}

/** The civics preview's line of the workers' automation (docs/WORKS.md): a governed civic
 *  automates every worker, and its owner cannot take one off; leaving one changes no worker. */
export function workersChangeLine(p) {
  return p.rule_change === "governed" ? "Your workers will be automated." : "Your workers stay automated until you give them orders.";
}

/** The two bills affected by soldier support and the cities gaining or losing each unit.
 * Civic upkeep and anarchy are quoted separately in the same panel. */
function supportPreview(s) {
  const delta = s.new_maintenance + s.new_units - s.maintenance - s.units;
  const cost = delta ? `${Math.abs(delta)} gold ${delta < 0 ? "less" : "more"} per turn` : "unchanged";
  const training = s.training.map(({ unit, cities }) => `${dname("UnitType", unit)} in ${cities} ${cities === 1 ? "city" : "cities"}`);
  return h("div.civic-rule-change",
    h("div", "Cities and units · ", h(delta < 0 ? "b.good" : delta > 0 ? "b.warn" : "b", cost), h("span.dim", " before inflation")),
    h("div", `City maintenance ${s.maintenance} → ${s.new_maintenance} · Unit upkeep ${s.units} → ${s.new_units}`),
    h("div", s.gaining ? `Soldier support · ${s.supported} of ${s.limit} slots used · ${s.saved} gold saved` : "Soldier support ends."),
    training.length ? h("div", s.gaining ? "New training options · " : "Training options lost · ", training.join(", "))
      : s.gaining ? h("div.dim", "No new training options right now.") : null,
  );
}

export async function openCivics() {
  const m = openModal({ title: "Civics", body: [h("p.dim", "…")], tag: "civics", wide: true, buttons: [{ label: "Close", value: null }] });
  let picked = [];
  const load = async () => {
    let c;
    try {
      c = await api.query("civics", picked.length ? { with: picked } : {});
    } catch (e) {
      return m.setBody(h("p.warn", errorText(e)));
    }
    if (m.closed) return;
    const p = c.proposed;
    const columns = c.options.map((o) =>
      h(
        "div.civic-option",
        h("h4", typeIconOf("civicoption", o.option), dname("CivicOptionType", o.option)),
        o.civics.map((x) => {
          const chosen = picked.includes(x.civic);
          return h(
            "button.civic",
            {
              class: [x.current ? "current" : "", chosen ? "chosen" : ""].filter(Boolean).join(" "),
              "data-civic": x.civic,
              "aria-pressed": String(chosen || (x.current && !o.civics.some((k) => picked.includes(k.civic)))),
              disabled: !x.available && !x.current,
              tip: () => civicTip(x),
              onclick: () => {
                // One civic per option: a pick replaces the option's other pick; the current civic
                // takes the pick back.
                const same = o.civics.map((k) => k.civic);
                picked = picked.filter((k) => !same.includes(k));
                if (!x.current) picked.push(x.civic);
                load();
              },
            },
            // Its own icon under the HD-2D skin, beside its name and upkeep.
            isoSkin() ? isoCivicIcon(x.civic, { px: 32, cls: "civic-icon" }) : null,
            h(
              "span.civic-text",
              h("span", dname("CivicType", x.civic)),
              h("span.dim", `${x.upkeep} gold${x.current ? " · now" : ""}`),
            ),
          );
        }),
      ),
    );
    const summary = p
      ? h(
          "div.civic-summary",
          p.valid ? h("span", `Revolution: ${p.anarchy ? `${turns(p.anarchy)} of anarchy` : "no anarchy"}, upkeep ${p.upkeep} gold per turn.`) : (p.changed ? h("span.warn", p.why ?? "") : h("span.warn", "No change.")),
          // This game's governors: a governed civic governs every city; leaving one changes none.
          p.rule_change ? h("div.civic-rule-change", ruleChangeLine(p)) : null,
          p.rule_change ? h("div.civic-rule-change.workers", workersChangeLine(p)) : null,
          // This game's military civic (docs/MUSTER.md, section 5): the armies formed or dissolved.
          p.commission_change ? h("div.civic-rule-change.commissions", p.commission_change) : null,
          p.support_change ? supportPreview(p.support_change) : null,
        )
      : h("div.civic-summary.dim", `Upkeep ${c.upkeep} gold per turn.${c.anarchy ? ` Anarchy: ${turns(c.anarchy)}.` : ""}${c.revolution_timer ? ` Next revolution in ${turns(c.revolution_timer)}.` : ""}`);
    m.setBody(h("div.civics", columns), summary);
    const revolutionIcon = isoSkin() ? isoIcon("revolution", { px: 16 }) : null;
    m.setButtons([
      {
        label: revolutionIcon ? [revolutionIcon, " Revolution!"] : "Revolution!",
        primary: true,
        disabled: !p?.valid,
        onClick: async () => {
          // Anarchy is the price: ask first (Cancel has the focus); none, no question.
          if (p?.anarchy && !(await ask("Start the revolution?", `Start the revolution? ${turns(p.anarchy)} of anarchy.`, [
            { label: "Revolution", value: true, primary: true, danger: true },
            { label: "Cancel", value: null },
          ]))) return;
          if (await run({ c: "update_civics", civics: picked })) {
            toast("Revolution.");
            picked = [];
            m.close("revolution");
          }
        },
      },
      { label: "Close", value: null },
    ]);
  };
  load();
  return m.done;
}

/** The rich tooltip of civic `x` of the `civics` query: why it cannot be adopted now, what it
 *  does, its upkeep and the anarchy of switching to it alone. */
function civicTip(x) {
  const e = info("CivicType", x.civic);
  // The row's help leaves out the requirements, which `requires` lists when one is not met.
  const does = (x.help ?? e?.effects) || e?.help;
  return [
    h("div.tip-title", dname("CivicType", x.civic), x.current ? h("span.dim", " (current)") : null),
    (x.requires ?? []).length ? h("div.tip-requires", x.requires.map((r) => h("div", r))) : null,
    does ? h("div.tip-effects", markup(does)) : null,
    x.soldier_support ? h("div.tip-hint", x.soldier_support) : null,
    e?.strategy ? h("div.tip-strategy", markup(e.strategy)) : null,
    h("div.tip-hint", `Upkeep ${x.upkeep} gold${x.anarchy ? `; ${turns(x.anarchy)} of anarchy alone` : ""}`),
    // The reminders of the keywords its text marks (Military State's Army): side boxes.
    remindersNode(e?.reminders),
  ];
}

// ---------------------------------------------------------------------------------------------
// Religion (F7).

/** The rich tooltip of row `x` of the `religions` query: what the religion does, and how it is
 *  founded. */
function religionTip(x) {
  const e = info("ReligionType", x.religion);
  const does = e?.effects || e?.help;
  return [
    h("div.tip-title", dname("ReligionType", x.religion), e?.alignment !== null && e?.alignment !== undefined ? h("span.dim", ` (${dname("AlignmentType", e.alignment)})`) : null),
    does ? h("div.tip-effects", markup(does)) : null,
    !x.founded && e?.tech !== null && e?.tech !== undefined ? h("div.tip-hint", `The first civilization to discover ${dname("TechType", e.tech)} founds it.`) : null,
  ];
}

/** The religion screen: every religion (founded, its holy city as far as revealed, your cities
 *  with it), the state religion, conversion (`convert`). */
export async function openReligion() {
  const m = openModal({ title: "Religion", body: [h("p.dim", "…")], tag: "religion", wide: true, buttons: [{ label: "Close", value: null }] });
  const load = async () => {
    let r;
    try {
      r = await api.query("religions");
    } catch (e) {
      return m.setBody(h("p.warn", errorText(e)));
    }
    if (m.closed) return;
    const convert = async (religion) => {
      if (await run({ c: "convert", religion })) load();
    };
    const rows = r.religions.map((x) =>
      h(
        "tr",
        { class: r.state_religion === x.religion ? "state" : "", "data-religion": x.religion },
        h("td", { tip: () => religionTip(x) }, typeIconOf("religion", x.religion, 16), dname("ReligionType", x.religion), r.state_religion === x.religion ? h("span.badge", "state religion") : null),
        h("td", x.founded ? "Founded" : h("span.dim", "Not founded")),
        h("td", x.holy_city !== null ? (S.cities.get(x.holy_city)?.name ?? `city ${x.holy_city}`) : x.our_holy_city ? "Yours" : h("span.dim", x.founded ? "Not revealed" : "—")),
        h("td", String(x.our_cities)),
        h("td", x.can_convert ? h("button.small", { onclick: () => convert(x.religion) }, "Convert") : null),
      ),
    );
    m.setBody(
      h("p.dim", `${r.state_religion !== null ? `State religion: ${dname("ReligionType", r.state_religion)}. ` : "No state religion. "}Converting costs ${turns(r.anarchy)} of anarchy${r.conversion_timer ? `; the next conversion is possible in ${turns(r.conversion_timer)}` : ""}.`),
      h("table.scores", h("tr", h("th", "Religion"), h("th", "Founded"), h("th", "Holy city"), h("th", "Your cities"), h("th", "")), rows),
      r.can_convert_none ? h("button", { onclick: () => convert(null) }, "No state religion") : null,
    );
  };
  load();
  return m.done;
}

// ---------------------------------------------------------------------------------------------
// The commerce sliders (F2, the financial advisor).

/** The sliders: each commerce's share with the −/+ buttons of the main interface (one step of
 *  COMMERCE_PERCENT_CHANGE_INCREMENTS, flexible commerces only: `percent_change`). */
export function openFinance() {
  const step = S.data?.defines?.commerce_percent_change_increments ?? 10;
  const m = openModal({ title: "Finances", body: [], tag: "finance", buttons: [{ label: "Close", value: null }] });
  const draw = () => {
    const my = me();
    if (!my) return m.setBody(h("p.dim", "No game."));
    // A commerce without a slider and at 0% has no row (hud.js shows the same ones).
    const rows = my.commerce_percent.map((p, i) => i > 0 && !p && !my.flexible[i] ? null :
      h(
        "tr",
        { "data-commerce": i },
        h("th", isoSkin() ? isoIcon(["gold", "research", "culture", "espionage"][i], { px: 24 }) : null, dname("CommerceType", i)),
        h("td.num", `${p}%`),
        h("td", h("span.bar.wide", h("span.fill", { style: { width: `${p}%` } }))),
        h(
          "td",
          my.flexible[i]
            ? [
                h("button.small.minus", { "aria-label": `Decrease ${dname("CommerceType", i)} by ${step}%`, disabled: p < step, title: `−${step}%`, onclick: () => change(i, -step) }, "−"),
                h("button.small.plus", { "aria-label": `Increase ${dname("CommerceType", i)} by ${step}%`, disabled: p + step > 100, title: `+${step}%`, onclick: () => change(i, step) }, "+"),
              ]
            : h("span.dim", i === 0 ? "the rest" : "fixed"),
        ),
      ),
    );
    // Where the gold rate comes from (the financial advisor).
    const b = goldBreakdown(my.gold_parts);
    const money = b
      ? h(
          "table.kv.finance",
          b.income.map(([what, n, calc]) => h("tr", h("th", `+${n}`), calc ? h("td", withCalc(h("span.finance-calc", what), calc)) : h("td", what))),
          b.costs.map(([what, n, calc]) => h("tr", h("th.warn", n ? `−${n}` : "0"), calc ? h("td", withCalc(h("span.finance-calc", what), calc)) : h("td", what))),
          h("tr.total", my.gold_parts.research_fixed ? { title: "Research cannot be adjusted: only a loss counts." } : {}, h("th", `${my.gold_rate >= 0 ? "+" : ""}${my.gold_rate}`), h("td", "per turn")),
        )
      : null;
    m.setBody(
      h("table.kv.sliders", rows),
      h("div.finance-totals",
        h("span", "Gold ", h("b", String(my.gold)), h("span", { class: my.gold_rate < 0 ? "bad" : "good" }, ` (${my.gold_rate >= 0 ? "+" : ""}${my.gold_rate} per turn)`)),
        h("span", "Research ", h("b", String(my.research_rate)), " per turn"),
        my.anarchy ? h("span.warn", `Anarchy for ${turns(my.anarchy)}`) : null,
      ),
      money ? h("h4", "Gold per turn") : null,
      money,
    );
  };
  const change = async (commerce, by) => {
    await run({ c: "percent_change", commerce, change: by });
  };
  draw();
  financeRedraw = () => (m.closed ? (financeRedraw = null) : draw());
  return m;
}

let financeRedraw = null;

/** A new view arrived: the open sliders show it. */
export function viewChanged() {
  financeRedraw?.();
}
