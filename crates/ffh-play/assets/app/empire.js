// The empire screens (design §5.1 "Empire", §7 P6): the tech tree, civics, religion and the
// commerce sliders. Each reads its query (`techs`, `civics`, `religions`, the view's `me`) and
// sends the Civ4 net message's command (`research`, `update_civics`, `convert`,
// `percent_change`); the server checks them as the exe's screens do.

import * as api from "./api.js";
import { S, dname, info, turns, me, goldBreakdown } from "./state.js";
import { h, toast, typeIconOf, tapModes, coarse, padMode, errorText } from "./dom.js";
import { openModal, ask } from "./modals.js";
import { run } from "./commands.js";
import { render as markup } from "./markup.js";
import { isoSkin, isoIcon, unlockIcon } from "./isoui.js";
import { infoTip } from "./infotips.js";
import { remindersNode } from "./keywords.js";
import { withCalc } from "./calc.js";
import { renderTechSidebar, renderInspectorTray, techMatchesSearch } from "./tech_inspector.js";

/** A multiplier in percent (200) as the screens write it: "x2", "x2.7", "x1.35". */
export function times(pct) {
  return `x${Number((pct / 100).toFixed(2))}`;
}

/** The tech-specific research multipliers of entry `x` of the `techs` query (`research_mods`):
 *  the ones that apply, each `{ key, short, long }` (known by civilizations met, known
 *  alternative prerequisites, a held unique feature, the research path), in that order. */
export function researchMods(x) {
  const m = x.research_mods;
  if (!m) return [];
  return [
    m.others ? { key: "others", short: `others +${m.others}%`, long: `Known by civilizations met: +${m.others}%` } : null,
    m.prereqs ? { key: "prereqs", short: `prereqs +${m.prereqs}%`, long: `Alternative prerequisites known: +${m.prereqs}%` } : null,
    m.feature ? { key: "feature", short: `feature ${times(100 + m.feature)}`, long: `Unique feature held: ${times(100 + m.feature)}` } : null,
    m.path ? { key: "path", short: `doctrine ${times(100 + m.path)}`, long: `Doctrine: ${times(100 + m.path)}` } : null,
  ].filter(Boolean);
}

/** A tech card's line of research multipliers (`researchMods`) and their total ("= x2.7"); null
 *  for a known tech or one without any. */
export function researchModsRow(x) {
  const mods = researchMods(x);
  if (x.has || !mods.length) return null;
  return h("span.mods", mods.map((md) => h(`span.mod-chip.mod-${md.key}`, md.short)), h("span.mod-total", `= ${times(x.research_mods.total)}`));
}

/** The rich tooltip of entry `x` of the `techs` query: its name, what it brings the
 *  player (`help`, the server's C++ `setTechHelp`), the research multipliers on it, its strategy
 *  text, and what a click does. */
export function techTip(x, hint) {
  const e = info("TechType", x.tech);
  const mods = x.has ? [] : researchMods(x);
  return () => [
    h("div.tip-title", dname("TechType", x.tech)),
    x.help ? h("div.tip-effects", markup(x.help)) : h("div.dim", "Nothing new by itself."),
    mods.length
      ? h(
          "div.tip-mods",
          h("div", `Research on this tech: ${times(x.research_mods.total)}`),
          mods.map((md) => h("div.dim", `• ${md.long}`)),
          h("div.dim", "Others and prerequisites add up; the feature and the doctrine each multiply."),
        )
      : null,
    e?.strategy ? h("div.tip-strategy", markup(e.strategy)) : null,
    hint ? h("div.tip-hint", hint) : null,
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
 *  them. */
export function unlockRow(x, max = 6) {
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
// Great-person cards (docs/CARDS.md): techs a great person discovers, outside the tree.

/** The cards the player knows (entries of the `techs` query that are cards), and those its great
 *  people hold (the view's units' `card`), each with its help as a tooltip; null when there are
 *  none. */
export function cardsLine(t) {
  const known = (t.techs ?? []).filter((x) => x.has && info("TechType", x.tech)?.card);
  const mine = me()?.player;
  const held = [...(S.units?.values?.() ?? [])].filter((u) => u.owner === mine && u.card !== null && u.card !== undefined);
  if (!known.length && !held.length) return null;
  const card = (tech, extra = "") => h("span.card-name", { tip: infoTip("TechType", tech, { title: `Card: ${dname("TechType", tech)}` }) }, `${dname("TechType", tech)}${extra}`);
  const list = (items) => items.flatMap((x, i) => (i ? [", ", x] : [x]));
  return h(
    "div.cards-known",
    known.length ? h("div", "Cards known: ", list(known.map((x) => card(x.tech)))) : h("div.dim", "Cards known: none."),
    held.length ? h("div", "Cards held by your great people: ", list(held.map((u) => card(u.card, ` (${dname("UnitType", u.type)} at ${u.x}, ${u.y})`)))) : null,
  );
}

// ---------------------------------------------------------------------------------------------
// The tech tree (Civ4's technology advisor, F6).

/** The lane a tech goes to for the research paths `paths` (the `techs` query's `paths`, in their
 *  order): a Map tech -> index into `paths`, or `paths.length` for "General". A tech of one path is
 *  in its lane; of several, in the one it is a capstone of, else the first listed. A tech of none
 *  takes the lane held by most of its direct prerequisites and successors that have one (repeated
 *  until nothing changes; a tie goes to the prerequisites' side, then to the lower lane); the rest
 *  go to General. */
function treeLanes(techs, paths, pre, succ) {
  const lane = new Map();
  const has = (t) => pre.has(t);
  paths.forEach((p, i) => (p.capstones ?? []).forEach((t) => has(t) && !lane.has(t) && lane.set(t, i)));
  paths.forEach((p, i) => (p.techs ?? []).forEach((t) => has(t) && !lane.has(t) && lane.set(t, i)));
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
  for (const t of techs) if (!lane.has(t.tech)) lane.set(t.tech, paths.length);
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
 *  `and`, `or`) and the research paths `paths` (the query's `paths`). Columns are the
 *  prerequisite depth (a prerequisite is always left of what it leads to). Rows are grouped in
 *  lanes, one per research path and "General" (`treeLanes`), ordered to keep the lines between
 *  lanes short (`treeLaneOrder`); a lane is a band as tall as its fullest column, and in it each
 *  column's techs sit by the mean row of their prerequisites (then of their successors, a few
 *  sweeps) so that a line of development runs straight. Returns `row` (tech -> row, counted
 *  across the lanes, which follow each other without gaps), `lane` (tech -> index into `lanes`),
 *  `lanes` (top to bottom: `{ path, top, rows }`, `path` null for General), `columns` and `rows`.
 *  Pure (tested). */
export function treeLayout(techs, paths = []) {
  const pre = new Map();
  const succ = new Map(techs.map((t) => [t.tech, []]));
  for (const t of techs) pre.set(t.tech, [...new Set([...t.and, ...t.or])].filter((p) => succ.has(p)));
  for (const t of techs) for (const p of pre.get(t.tech)) succ.get(p).push(t.tech);
  const laneOf = treeLanes(techs, paths, pre, succ);
  const general = paths.length;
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
    lanes.push({ path: l === general ? null : paths[l].path, top, rows: heights[l] });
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

/** A tech's research cost for its box: the research icon and the number (the word in the flat look). */
function costLabel(cost) {
  const icon = isoSkin() ? isoIcon("research", { px: 16, cls: "tech-cost-icon" }) : null;
  return icon ? h("span.tech-cost", icon, String(cost)) : h("span.tech-cost", `${cost} research`);
}

/** The full-screen tech tree: every tech by prerequisite depth with its state and what it unlocks,
 *  in a band per research path (`treeLayout`), paired with a right-hand details sidebar for the
 *  selected tech and a recursive entity inspector tray when clicking any unit, building, civic,
 *  build, religion, resource, promotion, spell or ritual. Click selects a tech into the sidebar;
 *  double-click (or the sidebar's Research button) researches it; Shift-click queues it. On touch,
 *  the first tap selects and lights its path, and a second tap researches it. With `popup`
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
  const W = 180;
  const H = 68;
  /** The gaps between columns, between rows and between bands (a band's label sits in the gap
   *  above it). */
  const GX = 56;
  const GY = 14;
  const BG = 28;
  /** What a tap/action does (Shift-click queues in either mode): "now" or "queue". */
  let tapMode = "now";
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
  const onResize = () => {
    if (!m.closed && inspectorStack.length > 0) renderInspectorNow();
  };
  globalThis.addEventListener?.("resize", onResize);

  const load = async () => {
    let t;
    try {
      t = await api.query("techs");
    } catch (e) {
      return m.setBody(h("p.warn", errorText(e)));
    }
    if (m.closed) return;
    // A reload (after a research/queue/doctrine action) keeps the view where it was.
    const was = m.el.querySelector(".tree-scroll");
    const keep = was ? { left: was.scrollLeft, top: was.scrollTop } : null;
    armed = null;
    hoveredTech = null;
    const techs = t.techs.filter((x) => !x.disabled);
    const paths = t.paths ?? [];
    const { row, lane, lanes, columns, rows } = treeLayout(techs, paths);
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
    const laneNameFor = (tid) => {
      const ln = lanes[lane.get(tid)];
      return !ln || ln.path === null ? "General" : dname("ResearchPathType", ln.path);
    };

    const hint = padMode()
      ? "A: inspect, then press again to research (with prerequisites)."
      : coarse()
        ? "Tap: inspect & show path. Tap again: research it."
        : "Click: inspect in sidebar. Double-click: research (with prerequisites). Shift-click: queue.";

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
      renderTechSidebar(sidebarEl, {
        tech: sel,
        byId,
        rate: t.rate,
        laneName: sel ? laneNameFor(sel.tech) : "",
        onDoctrine: Boolean(sel?.research_mods?.path),
        mods: sel && !sel.has ? researchMods(sel) : [],
        activeRootRef: inspectorStack[0] ?? null,
        popup,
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

    boxes = techs.map((x) => {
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
      return h(
        "button.tech",
        {
          class: [state, x.can_research && !x.has ? "can-now" : "", x.research_mods?.path ? "on-path" : "", x.tech === selectedTech ? "selected" : ""].filter(Boolean).join(" "),
          "data-tech": x.tech,
          "aria-label": `${dname("TechType", x.tech)}: ${x.has ? "known" : x.researching ? `researching, ${pct}%` : x.queued !== null ? `queued ${x.queued + 1}` : x.can_research ? "can be researched" : "prerequisites missing"}`,
          onmouseenter: () => {
            hoveredTech = x.tech;
            updateSelectionAndFocus();
          },
          onmouseleave: () => {
            hoveredTech = null;
            updateSelectionAndFocus();
          },
          onpointerdown: (ev) => (pointer = ev.pointerType || "key"),
          style: { left: `${p.x}px`, top: `${p.y}px`, width: `${W}px`, height: `${H}px` },
          tip: techTip(x, x.has ? null : hint),
          onclick: async (ev) => {
            const by = pointer;
            pointer = "key";
            if (ev.shiftKey || tapMode === "queue") {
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
            if (by === "key" && selectedTech === x.tech && !x.has) {
              await doResearch(x.tech, false);
              return;
            }
            selectTech(x.tech, { openMobile: false });
          },
          ondblclick: async (ev) => {
            ev.stopPropagation();
            if (x.has) return;
            selectTech(x.tech);
            await doResearch(x.tech, false);
          },
        },
        h("span.tech-name", dname("TechType", x.tech)),
        x.has ? h("span.tech-check", { "aria-hidden": "true" }) : null,
        x.queued !== null && !x.has && !x.researching ? h("span.tech-queue", { title: `Queue position ${x.queued + 1}` }, String(x.queued + 1)) : null,
        unlockRow(x, 5) ?? h("span.unlocks.none"),
        h("span.tech-sub", sub),
        bar ? h("span.tech-bar", h("span", { style: { width: `${pct}%` } })) : null,
        bar ? h("span.tech-pct", `${pct}%`) : null,
      );
    });

    const bands = lanes.map((ln, i) => {
      const top = rowY(ln.top, i) - BG;
      const doctrine = ln.path !== null && ln.path === t.path;
      const name = ln.path === null ? "General" : dname("ResearchPathType", ln.path);
      return h(
        `div.tree-lane${i % 2 ? ".odd" : ""}${doctrine ? ".doctrine" : ""}`,
        { "data-path": ln.path ?? "", style: { top: `${top}px`, height: `${ln.rows * (H + GY) - GY + BG + GY / 2}px` } },
        h("span.tree-lane-name", { title: doctrine ? `${name}: your doctrine` : name }, h("span.tree-lane-text", name), doctrine ? h("span.tree-lane-doctrine", "Doctrine") : null),
      );
    });

    const tree = h("div.tree", { style: { width: `${width}px`, height: `${height}px`, zoom: String(treeZoom) } }, bands, svg, boxes);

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
      wrap.classList.toggle("more-right", scroll.scrollLeft + scroll.clientWidth < scroll.scrollWidth - 2);
      wrap.classList.toggle("more-down", scroll.scrollTop + scroll.clientHeight < scroll.scrollHeight - 2);
    };
    scroll.addEventListener("scroll", edges, { passive: true });

    // Drag empty space on the canvas to pan smoothly.
    let drag = null;
    scroll.addEventListener("mousedown", (ev) => {
      if (ev.button !== 0 || ev.target.closest("button.tech")) return;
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
      placeholder: "Search techs or unlocks…",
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

    // Tap mode toggle (kept for touch / queue mode)
    const modes = tapModes(
      tapMode,
      coarse()
        ? [["now", "Research now", "A tap researches it now"], ["queue", "Add to queue", "A tap adds it to the research queue (Shift-click)"]]
        : [["now", "Inspect / research", "Click selects; double-click researches"], ["queue", "Add to queue", "Click adds to queue (as Shift-click)"]],
      (v) => ((tapMode = v), load()),
    );
    modes.classList.add("tree-modes");
    if (!coarse()) modes.querySelector(".dim").textContent = "Mode:";

    // Mobile details toggle button
    const mobileDetailsBtn = h(
      "button.ti-mobile-btn",
      { type: "button", onclick: () => sidebarEl.classList.toggle("open") },
      "Details",
    );

    // Compact queue breadcrumb chips
    const queueChips =
      t.queue.length > 0
        ? h(
            "div.tree-queue-strip",
            h("span.dim", "Queue:"),
            ...t.queue.slice(0, 5).flatMap((q, i) => [
              i ? h("span.dim", "→") : null,
              h(
                `button.tree-queue-chip${i === 0 ? ".active" : ""}`,
                { type: "button", onclick: () => selectTech(q, { pan: true }) },
                dname("TechType", q),
              ),
            ]),
            t.queue.length > 5 ? h("span.dim", `+${t.queue.length - 5}`) : null,
          )
        : null;

    // Current research pill (clickable to jump)
    const statePill = cur
      ? h(
          "button.tree-current-pill",
          { type: "button", title: "Jump to current research", onclick: () => selectTech(t.current, { pan: true }) },
          h("span.dim", "Researching"),
          h("b", dname("TechType", t.current)),
          h("span.tree-current-turns", turns(cur.turns)),
        )
      : h("span.warn", "Nothing is being researched.");

    // Lane quick-jump pills strip
    const laneBar = h(
      "div.tree-lanes-bar",
      h("span.dim.tree-lanes-label", "Paths:"),
      lanes.map((ln, i) => {
        const name = ln.path === null ? "General" : dname("ResearchPathType", ln.path);
        const isDoc = ln.path !== null && ln.path === t.path;
        return h(
          `button.tree-lane-pill${isDoc ? ".doctrine" : ""}`,
          {
            type: "button",
            onclick: () => {
              const top = (rowY(ln.top, i) - BG) * treeZoom;
              scroll.scrollTo?.({ top: Math.max(0, top - 8), behavior: "smooth" });
            },
          },
          isDoc ? `${name} ★` : name,
        );
      }),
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
        h("span.tree-swatch-item.line-key", "— Required (AND)"),
        h("span.tree-swatch-item.line-key", "┄ Any one (OR)"),
      ),
      h("span.dim.tree-legend-hint", coarse() ? "Tap: inspect · Tap again: research" : "Click: inspect · Double-click: research · Shift-click: queue · Drag: pan"),
    );

    const treeMain = h("div.tree-main", laneBar, wrap, legend);
    const workspace = h("div.tree-workspace", treeMain, sidebarEl, trayEl);

    m.setBody(
      h(
        "div.research-head",
        h(
          "div.research-bar-left",
          h("div.research-state", statePill, h("span.dim", `${t.rate}/turn`)),
          queueChips,
          researchPathLine(t, load, [", outlined ", h("span.path-mark")]),
        ),
        h("div.tree-controls", searchBox, modes, zoomRow, mobileDetailsBtn),
        cardsLine(t),
      ),
      workspace,
    );

    if (searchQuery) applySearch();
    updateSelectionAndFocus();
    renderDetails();

    if (keep) {
      scroll.scrollLeft = keep.left;
      scroll.scrollTop = keep.top;
    } else {
      const goal = cur && byId.has(t.current) ? byId.get(t.current) : canList[0];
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
  return result ?? v;
}

// ---------------------------------------------------------------------------------------------
// Doctrines (research paths). Adopted from the tech tree's doctrine line and the top bar.

/** The tech tree's line for the research path (docs/PORTING.md, "Research paths"): the
 *  path committed to for the rest of the game with its progress, or none, and a button that
 *  opens the path chooser; `reload` refreshes the tree after a commitment; `legend` follows the adopted path's text. */
export function researchPathLine(t, reload, legend = null) {
  const p = pathOf(t, t.path);
  return h(
    "div.research-path",
    p
      ? h("span", "Doctrine: ", h("b", dname("ResearchPathType", p.path)), ` (+${t.path_percent}% research on its techs`, legend, `) · ${pathProgress(p)} `)
      : h(t.paths.some((x) => x.can_commit) ? "span.warn" : "span.dim", { title: `A doctrine makes its techs research ${t.path_percent}% faster for the rest of the game.` }, "No doctrine. "),
    h("button.link", { "data-paths": "", onclick: async () => ((await openResearchPaths()) === "chosen" ? reload() : null) }, p ? "Doctrines" : "Adopt a doctrine"),
  );
}

/** Entry `path` of the `techs` query's `paths`, or null. */
function pathOf(t, path) {
  return path === null || path === undefined ? null : t.paths.find((p) => p.path === path) ?? null;
}

/** A path's progress: "3 of 9 techs known" or "complete". */
function pathProgress(p) {
  return p.complete ? "complete" : `${p.known.length} of ${p.techs.length - p.closed.length} techs known`;
}

/** A path's techs on one line: known ones ticked, those the human can never research marked. */
function pathTechs(p) {
  return p.techs.map((x) => (p.known.includes(x) ? `${dname("TechType", x)} ✓` : p.closed.includes(x) ? `${dname("TechType", x)} (closed)` : dname("TechType", x))).join(" · ");
}

/** The research path chooser. Before the commitment: every path with its techs and the research
 *  left on them, a refused one greyed with its reason; a click asks for confirmation, then
 *  commits for the rest of the game. After: the committed path on top with its progress, the
 *  others below for reference. Resolves "chosen" or null. */
export async function openResearchPaths() {
  let result = null;
  const m = openModal({ title: "Doctrines", body: [h("p.dim", "…")], tag: "research-paths", wide: true, buttons: [{ label: "Close", value: null }] });
  let t;
  try {
    t = await api.query("techs");
  } catch (e) {
    m.setBody(h("p.warn", errorText(e)));
    return m.done;
  }
  const name = (p) => dname("ResearchPathType", p.path);
  const mine = pathOf(t, t.path);
  if (mine) {
    // Committed: no choice left; the path, then the others as reference.
    m.setBody(
      h("p.dim", `One doctrine for the rest of the game: its techs are researched ${t.path_percent}% faster.`),
      h(
        "div.path-card.current",
        { "data-path": mine.path },
        h("span", h("b", name(mine)), " (adopted)"),
        h("small", pathTechs(mine)),
        h("small", mine.complete ? "Complete: every tech known." : `${pathProgress(mine)} · Research left: ${mine.left}`),
      ),
      h("h4", "Other doctrines"),
      h(
        "div.path-list",
        t.paths
          .filter((p) => p.path !== mine.path)
          .map((p) => h("div.path-card.other", { "data-path": p.path }, h("span", h("b", name(p))), h("small", pathTechs(p)), h("small", `Research left: ${p.left}`))),
      ),
    );
    const v = await m.done;
    return result ?? v;
  }
  const commit = async (p) => {
    const answer = await ask(`Adopt the ${name(p)} doctrine?`, [`Its techs are researched ${t.path_percent}% faster for the rest of the game.`, "No other doctrine can be adopted afterwards."], [
      { label: "Adopt", value: "commit", primary: true, danger: true },
      { label: "Cancel", value: null },
    ]);
    if (answer !== "commit") return;
    const reply = await run({ c: "research_path", path: p.path });
    if (reply) {
      result = "chosen";
      m.close("chosen");
    }
  };
  const rows = t.paths.map((p) =>
    h(
      "button.option",
      { "data-path": p.path, disabled: !p.can_commit, onclick: () => commit(p) },
      h("span", h("b", name(p))),
      h("small", pathTechs(p)),
      h("small", `Research left: ${p.left}`),
      p.refusal ? h("small.dim", p.refusal) : null,
    ),
  );
  m.setBody(
    h("p.dim", `Adopt one doctrine for the rest of the game: its techs are researched ${t.path_percent}% faster. The choice cannot be changed.`),
    h("div.options", rows),
  );
  const v = await m.done;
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
            h("span", dname("CivicType", x.civic)),
            h("span.dim", `${x.upkeep} gold${x.current ? " · now" : ""}`),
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
          // This game's military civic (docs/MUSTER.md, section 5): the commissions given or ended.
          p.commission_change ? h("div.civic-rule-change.commissions", p.commission_change) : null,
        )
      : h("div.civic-summary.dim", `Upkeep ${c.upkeep} gold per turn.${c.anarchy ? ` Anarchy: ${turns(c.anarchy)}.` : ""}${c.revolution_timer ? ` Next revolution in ${turns(c.revolution_timer)}.` : ""} Pick civics to see the change.`);
    m.setBody(h("div.civics", columns), summary);
    m.setButtons([
      {
        label: "Revolution!",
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
    e?.strategy ? h("div.tip-strategy", markup(e.strategy)) : null,
    h("div.tip-hint", `Upkeep ${x.upkeep} gold${x.anarchy ? `; ${turns(x.anarchy)} of anarchy alone` : ""}`),
    // The reminders of the keywords its text marks (Military State's Commission): side boxes.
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
        h("td", x.founded ? "founded" : h("span.dim", "not founded")),
        h("td", x.holy_city !== null ? (S.cities.get(x.holy_city)?.name ?? `city ${x.holy_city}`) : x.our_holy_city ? "yours" : h("span.dim", "-")),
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
    const rows = my.commerce_percent.map((p, i) =>
      h(
        "tr",
        { "data-commerce": i },
        h("th", dname("CommerceType", i)),
        h("td.num", `${p}%`),
        h("td", h("span.bar.wide", h("span.fill", { style: { width: `${p}%` } }))),
        h(
          "td",
          my.flexible[i]
            ? [
                h("button.small.minus", { disabled: p < step, title: `−${step}%`, onclick: () => change(i, -step) }, "−"),
                h("button.small.plus", { disabled: p + step > 100, title: `+${step}%`, onclick: () => change(i, step) }, "+"),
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
          b.income.map(([what, n, calc]) => h("tr", h("th", `+${n}`), calc ? withCalc(h("td.finance-calc", what), calc) : h("td", what))),
          b.costs.map(([what, n, calc]) => h("tr", h("th.warn", `−${n}`), calc ? withCalc(h("td.finance-calc", what), calc) : h("td", what))),
          h("tr.total", my.gold_parts.research_fixed ? { title: "Research cannot be adjusted: only a loss counts." } : {}, h("th", `${my.gold_rate >= 0 ? "+" : ""}${my.gold_rate}`), h("td", "a turn")),
        )
      : null;
    m.setBody(
      h("table.kv.sliders", rows),
      h("p", `Gold ${my.gold} (${my.gold_rate >= 0 ? "+" : ""}${my.gold_rate} per turn) · research ${my.research_rate} per turn${my.anarchy ? ` · anarchy ${turns(my.anarchy)}` : ""}`),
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
