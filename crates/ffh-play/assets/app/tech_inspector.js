// The full-screen tech tree's right-hand details sidebar and recursive entity inspector tray.
// Clicking a tech selects it into the details sidebar; clicking any unit, building, wonder,
// worker build, civic, religion, resource, promotion, spell or ritual opens an additional
// inspector pane beside it, and clicking any cross-reference inside that pane opens the next
// pane recursively (collapsing older ancestors into clickable vertical book-spine tabs).

import { S, dname, info, turns, me } from "./state.js";
import { h, typeIconOf } from "./dom.js";
import { render as markup } from "./markup.js";
import { effectsOf } from "./infotips.js";
import { isoSkin, isoIcon, techIcon, unlockIcon, unitFigure, isoPromotionIcon, spellIconName } from "./isoui.js";
import { keywordChips } from "./keywords.js";
import { speedChips } from "./speeds.js";

const has = (v) => v !== null && v !== undefined;

/** The player's own unit for unit class `classIdx` (respecting `CivilizationType.units`). */
export function civUnitOf(tables, civId, classIdx) {
  if (!has(classIdx) || classIdx < 0) return null;
  const civ = has(civId) ? tables?.CivilizationType?.[civId] : null;
  const ovr = civ?.units?.find(([k]) => k === classIdx);
  if (ovr) return ovr[1] >= 0 ? ovr[1] : null;
  const def = tables?.UnitClassType?.[classIdx]?.default_unit;
  return has(def) && def >= 0 ? def : null;
}

/** The player's own building for building class `classIdx` (respecting `CivilizationType.buildings`). */
export function civBuildingOf(tables, civId, classIdx) {
  if (!has(classIdx) || classIdx < 0) return null;
  const civ = has(civId) ? tables?.CivilizationType?.[civId] : null;
  const ovr = civ?.buildings?.find(([k]) => k === classIdx);
  if (ovr) return ovr[1] >= 0 ? ovr[1] : null;
  const def = tables?.BuildingClassType?.[classIdx]?.default_building;
  return has(def) && def >= 0 ? def : null;
}

/** All unit indices belonging to `civId` (one per unit class the civ can field), without those
 *  nothing in the game gives (`hidden`). */
function civUnitsSet(tables, civId) {
  const classes = tables?.UnitClassType ?? [];
  const out = new Set();
  for (let i = 0; i < classes.length; i++) {
    const u = civUnitOf(tables, civId, i);
    if (u !== null && !tables.UnitType?.[u]?.hidden) out.add(u);
  }
  return out;
}

/** All building indices belonging to `civId` (one per building class the civ can construct). */
function civBuildingsSet(tables, civId) {
  const classes = tables?.BuildingClassType ?? [];
  const out = new Set();
  for (let i = 0; i < classes.length; i++) {
    const b = civBuildingOf(tables, civId, i);
    if (b !== null) out.add(b);
  }
  return out;
}

/** The improvement that improvement `impId` grows into on `civId`'s land, or null (a Town grows into
 *  the Enclave for the Kuriotates alone: the row's `civ`). Pure (tested). */
export function upgradeFor(tables, impId, civId) {
  const up = tables?.ImprovementType?.[impId]?.upgrade;
  const civ = has(up) ? tables.ImprovementType[up]?.civ : null;
  return has(up) && (!has(civ) || civ === civId) ? up : null;
}

/** The techs an order for tech `id` puts in the queue, in the order they are researched, as the
 *  rules choose them (`player_push_research`): every missing AND prerequisite, of the OR ones the
 *  cheapest path unless one is known, then `id`. By default the order replaces the queue; `queued`:
 *  it joins the queue, and what is in it is left out. An OR prerequisite no order takes (`barred`)
 *  is passed over while there is another. Empty when `id` is known or missing.
 *  Pure (tested). */
export function prereqChain(byId, id, { queued = false } = {}) {
  const chain = [];
  const done = (x) => x.has || (queued && has(x.queued)) || chain.includes(x.tech);
  // The research cost of a path, as the rules compare the OR prerequisites (`player_find_path_length`).
  const pathCost = (tid, seen = new Map()) => {
    const x = byId.get(tid);
    if (!x) return Infinity;
    if (done(x)) return 0;
    if (!seen.has(tid)) {
      const ors = (x.or ?? []).map((p) => pathCost(p, seen));
      seen.set(tid, (x.and ?? []).reduce((n, p) => n + pathCost(p, seen), x.cost ?? 0) + (ors.length ? Math.min(...ors) : 0));
    }
    return seen.get(tid);
  };
  const push = (tid) => {
    const x = byId.get(tid);
    if (!x || done(x)) return;
    for (const p of x.and ?? []) push(p);
    const ors = (x.or ?? []).filter((p) => byId.has(p));
    if (ors.length && !ors.some((p) => byId.get(p).has)) {
      const open = ors.filter((p) => !byId.get(p).barred);
      push((open.length ? open : ors).reduce((a, b) => (pathCost(b) < pathCost(a) ? b : a)));
    }
    chain.push(tid);
  };
  push(id);
  return chain;
}

/** The research a turn before any tech's own multipliers: the `techs` query's `rate` is the one on
 *  the `current` tech (its entry, or null), its multipliers in it. Pure (tested). */
export function baseResearch(rate, current) {
  return Math.max(0, Math.ceil((100 * (rate || 0)) / (current?.research_mods?.total || 100) - 1e-9));
}

/** Whether the rules bar tech `id`, itself or on the way to it: no research order takes it. */
const orderBarred = (byId, id) => prereqChain(byId, id).some((t) => byId.get(t)?.barred);

/** What ordering tech `id` does, for its card's two buttons: `techs`, how many techs Research puts
 *  in the queue (it replaces the queue); `turns`, how long they take at `rate` a turn before their
 *  multipliers (`baseResearch`; the server's own number for one tech; null where the first cannot be researched yet); `place`, the
 *  queue position adding it to a queue of `queueLength` techs gives it (null: it is in the queue).
 *  Null for a tech known or being researched, or one the rules bar, itself or on the way to it (the
 *  `techs` query's `barred`). Pure (tested). */
export function researchOrder(byId, id, { rate = 0, queueLength = 0 } = {}) {
  const x = byId.get(id);
  if (!x || x.has || x.researching) return null;
  const chain = prereqChain(byId, id);
  if (chain.some((t) => byId.get(t).barred)) return null;
  let time = null;
  if (byId.get(chain[0]).can_research) {
    if (chain.length === 1) time = x.turns ?? null;
    else if (rate > 0) {
      const each = chain.map((t) => byId.get(t)).map((t) => (100 * Math.max(0, t.cost - (t.progress ?? 0))) / (rate * (t.research_mods?.total ?? 100)));
      // The server's turns for the first count the research left over from the last tech.
      each[0] = Math.min(each[0], byId.get(chain[0]).turns ?? Infinity);
      time = Math.max(1, Math.ceil(each.reduce((a, b) => a + b, 0) - 1e-9));
    }
  }
  return { techs: chain.length, turns: time, place: has(x.queued) ? null : queueLength + prereqChain(byId, id, { queued: true }).length };
}

/** How many inspector panes stay expanded side-by-side at `viewportWidth` (`>= 1380px`: 2, else 1)
 *  and the index of the first expanded pane (earlier ones collapse into vertical book-spines). Pure (tested). */
export function inspectorLayout(stackLen, viewportWidth) {
  const maxExpanded = viewportWidth >= 1380 ? 2 : 1;
  return { maxExpanded, firstExpandedIdx: Math.max(0, stackLen - maxExpanded) };
}

/** Whether row `x` is for `civId`: anyone's, or that civilization's own (its `civ`). */
const isFor = (x, civId) => !has(x?.civ) || x.civ === civId;

/** Structured unlocks of tech `techId` for `civId`: the server's `liveUnlocks` (the `techs` query's
 *  `unlocks`, known techs too), which leave out what the player can never have and hold the units,
 *  buildings and rituals of a Tolerant leader's captured cities; from `tables` alone without them.
 *  A row of one civilization (`civ`) is listed only for it. */
export function techUnlocksFromData(techId, tables, civId, liveUnlocks = null) {
  const unitsSet = civUnitsSet(tables, civId);
  const bldgsSet = civBuildingsSet(tables, civId);
  const ours = (x) => isFor(x, civId);
  const units = liveUnlocks
    ? [...(liveUnlocks.units ?? [])]
    : (tables?.UnitType ?? [])
        .map((u, i) => (u && unitsSet.has(i) && (u.tech === techId || (u.prereq_techs ?? []).includes(techId)) ? i : -1))
        .filter((i) => i >= 0);
  const buildings = liveUnlocks
    ? [...(liveUnlocks.buildings ?? [])]
    : (tables?.BuildingType ?? [])
        .map((b, i) => (b && bldgsSet.has(i) && (b.tech === techId || (b.prereq_techs ?? []).includes(techId)) ? i : -1))
        .filter((i) => i >= 0);
  const builds = liveUnlocks
    ? [...(liveUnlocks.builds ?? [])]
    : (tables?.BuildType ?? []).map((b, i) => (b && b.tech === techId ? i : -1)).filter((i) => i >= 0);
  const civics = liveUnlocks
    ? [...(liveUnlocks.civics ?? [])]
    : (tables?.CivicType ?? []).map((c, i) => (c && c.tech === techId && ours(c) ? i : -1)).filter((i) => i >= 0);
  const religions = liveUnlocks
    ? [...(liveUnlocks.religions ?? [])]
    : (tables?.ReligionType ?? []).map((r, i) => (r && r.tech === techId ? i : -1)).filter((i) => i >= 0);
  const bonuses = (tables?.BonusType ?? []).map((b, i) => (b && b.tech_reveal === techId ? i : -1)).filter((i) => i >= 0);
  // Those it alone lets a team connect (as the help's "Can connect"): not revealed by it, nor
  // improved with it, nor a mana sphere.
  const improvedWithIt = (i) => (tables?.BuildType ?? []).some((b) => b?.tech === techId && has(b.improvement) && (tables.ImprovementType?.[b.improvement]?.bonuses ?? []).includes(i));
  const connects = (tables?.BonusType ?? [])
    .map((b, i) => (b && b.tech_trade === techId && b.tech_reveal !== techId && !has(b.tech_free) && !improvedWithIt(i) ? i : -1))
    .filter((i) => i >= 0);
  const projects = liveUnlocks
    ? [...(liveUnlocks.projects ?? [])]
    : (tables?.ProjectType ?? []).map((p, i) => (p && (p.tech === techId || (p.or_techs ?? []).includes(techId)) && ours(p) ? i : -1)).filter((i) => i >= 0);
  const promotions = (tables?.PromotionType ?? []).map((p, i) => (p && p.tech === techId ? i : -1)).filter((i) => i >= 0);
  const spells = (tables?.SpellType ?? []).map((s, i) => (s && s.tech === techId && ours(s) ? i : -1)).filter((i) => i >= 0);
  return { religions, units, buildings, builds, civics, bonuses, connects, projects, promotions, spells };
}

/** Whether tech query entry `x` matches search string `query` (by name, unlocked entities, or help text). Pure (tested). */
export function techMatchesSearch(x, query, tables, civId) {
  const q = (query ?? "").trim().toLowerCase();
  if (!q) return false;
  const nameOf = (k, i) => (tables?.[k]?.[i]?.name ?? "").toLowerCase();
  if (nameOf("TechType", x.tech).includes(q)) return true;
  const un = techUnlocksFromData(x.tech, tables, civId, x.unlocks);
  const pairs = [
    ["ReligionType", un.religions],
    ["UnitType", un.units],
    ["BuildingType", un.buildings],
    ["BuildType", un.builds],
    ["CivicType", un.civics],
    ["BonusType", un.bonuses],
    ["BonusType", un.connects],
    ["ProjectType", un.projects],
    ["PromotionType", un.promotions],
    ["SpellType", un.spells],
  ];
  for (const [k, ids] of pairs) {
    if (ids.some((i) => nameOf(k, i).includes(q))) return true;
  }
  if ((x.help ?? "").toLowerCase().includes(q)) return true;
  return false;
}

/** All clickable forward and reverse cross-references for entry `id` of table `kind`, returned
 *  as `[{ title, items: [{ kind, id }] }]`. Pure (tested). */
export function entityRefs(kind, id, tables, civId, techById = null) {
  if (!tables || !has(id)) return [];
  const groups = [];
  const push = (title, items) => {
    const seen = new Set();
    const clean = [];
    for (const it of items) {
      if (!it || !has(it.id) || it.id < 0 || !tables[it.kind]?.[it.id]) continue;
      const key = `${it.kind}:${it.id}`;
      if (seen.has(key)) continue;
      seen.add(key);
      clean.push(it);
    }
    if (clean.length) groups.push({ title, items: clean });
  };
  const e = tables[kind]?.[id];
  if (!e) return [];

  const unitsSet = civUnitsSet(tables, civId);
  const bldgsSet = civBuildingsSet(tables, civId);
  const builds = tables.BuildType ?? [];
  const buildForImp = (impId) => {
    const idx = builds.findIndex((b) => b?.improvement === impId);
    return idx >= 0 ? { kind: "BuildType", id: idx } : { kind: "ImprovementType", id: impId };
  };

  if (kind === "TechType") {
    const tx = techById?.get(id);
    const un = techUnlocksFromData(id, tables, civId, tx?.unlocks ?? null);
    push("Founds religion", un.religions.map((i) => ({ kind: "ReligionType", id: i })));
    push("Unlocks units", un.units.map((i) => ({ kind: "UnitType", id: i })));
    push("Unlocks buildings", un.buildings.map((i) => ({ kind: "BuildingType", id: i })));
    push("Worker builds", un.builds.map((i) => ({ kind: "BuildType", id: i })));
    push("Enables civics", un.civics.map((i) => ({ kind: "CivicType", id: i })));
    push("Reveals resources", un.bonuses.map((i) => ({ kind: "BonusType", id: i })));
    push("Lets you connect", un.connects.map((i) => ({ kind: "BonusType", id: i })));
    push("Rituals & projects", un.projects.map((i) => ({ kind: "ProjectType", id: i })));
    push("Enables promotions", un.promotions.map((i) => ({ kind: "PromotionType", id: i })));
    push("Enables spells", un.spells.map((i) => ({ kind: "SpellType", id: i })));
    if (has(e.prereq_religion)) push("Requires state religion", [{ kind: "ReligionType", id: e.prereq_religion }]);
    const ands = tx?.and ?? e.and ?? [];
    const ors = tx?.or ?? e.or ?? [];
    push("Requires (all of)", ands.map((i) => ({ kind: "TechType", id: i })));
    push(ors.length > 1 ? "Requires (any one of)" : "Prerequisite", ors.map((i) => ({ kind: "TechType", id: i })));
    const succs = [];
    const techList = tables.TechType ?? [];
    for (let i = 0; i < techList.length; i++) {
      if (i === id) continue;
      if (techById && !techById.has(i)) continue;
      const o = techById?.get(i) ?? techList[i];
      if ((o?.and ?? []).includes(id) || (o?.or ?? []).includes(id)) succs.push({ kind: "TechType", id: i });
    }
    push("Leads to", succs);
  } else if (kind === "UnitType") {
    const techs = [...(has(e.tech) ? [e.tech] : []), ...(e.prereq_techs ?? [])];
    push("Requires tech", techs.map((i) => ({ kind: "TechType", id: i })));
    const reqBldgs = [];
    if (has(e.prereq_building_class)) {
      const b = civBuildingOf(tables, civId, e.prereq_building_class);
      if (b !== null) reqBldgs.push({ kind: "BuildingType", id: b });
    }
    if (has(e.prereq_building)) reqBldgs.push({ kind: "BuildingType", id: e.prereq_building });
    push("Requires building", reqBldgs);
    // Any one is enough: no unit's row has a resource it always needs beside its alternatives.
    const res = e.prereq_bonuses ?? [];
    push(res.length > 1 ? "Requires resource (any one of)" : "Requires resource", res.map((i) => ({ kind: "BonusType", id: i })));
    if (has(e.religion)) push("Religion", [{ kind: "ReligionType", id: e.religion }]);
    push("Free promotions", (e.free_promotions ?? []).map((i) => ({ kind: "PromotionType", id: i })));
    push("Abilities & spells", (e.abilities ?? []).map((i) => ({ kind: "SpellType", id: i })));
    const allUnits = tables.UnitType ?? [];
    // Unit `u`'s targets as `civId`'s own units, without those nothing upgrades to (the golems).
    const upsOf = (u) => (u?.upgrades_to ?? []).map((t) => {
      const uc = allUnits[t]?.class;
      return has(uc) ? civUnitOf(tables, u.upgrade_civ ?? civId, uc) ?? t : t;
    }).filter((t) => !allUnits[t]?.disable_upgrade_to);
    push("Upgrades to", upsOf(e).map((i) => ({ kind: "UnitType", id: i })));
    const from = [];
    for (let i = 0; i < allUnits.length; i++) {
      if (!unitsSet.has(i)) continue;
      if (upsOf(allUnits[i]).includes(id)) from.push({ kind: "UnitType", id: i });
    }
    push("Upgrades from", from.slice(0, 8));
  } else if (kind === "BuildingType") {
    const techs = [...(has(e.tech) ? [e.tech] : []), ...(e.prereq_techs ?? [])];
    push("Unlocked by", techs.map((i) => ({ kind: "TechType", id: i })));
    if (has(e.obsolete_tech)) push("Obsoleted by", [{ kind: "TechType", id: e.obsolete_tech }]);
    push(
      "Requires building",
      (e.prereq_building_classes ?? []).map((bc) => ({ kind: "BuildingType", id: civBuildingOf(tables, civId, bc) })),
    );
    if (has(e.free_building_class)) {
      push("Grants free building", [{ kind: "BuildingType", id: civBuildingOf(tables, civId, e.free_building_class) }]);
    }
    if (has(e.free_promotion)) push("Grants promotion", [{ kind: "PromotionType", id: e.free_promotion }]);
    push("Provides resource", (e.free_bonuses ?? []).map((i) => ({ kind: "BonusType", id: i })));
    if (has(e.prereq_bonus)) push("Requires resource", [{ kind: "BonusType", id: e.prereq_bonus }]);
    push(`Requires resources (any ${e.prereq_bonuses_needed ?? 1} of)`, (e.prereq_bonuses ?? []).map((i) => ({ kind: "BonusType", id: i })));
    if (has(e.religion)) push("Religion", [{ kind: "ReligionType", id: e.religion }]);
    // Reverse: units and buildings that require this building/class
    const enUnits = [];
    const allUnits = tables.UnitType ?? [];
    for (let i = 0; i < allUnits.length; i++) {
      if (!unitsSet.has(i)) continue;
      const u = allUnits[i];
      if (u?.prereq_building === id || (has(e.class) && u?.prereq_building_class === e.class)) {
        enUnits.push({ kind: "UnitType", id: i });
      }
    }
    push("Enables units", enUnits.slice(0, 10));
    const reqFor = [];
    const allBldgs = tables.BuildingType ?? [];
    if (has(e.class)) {
      for (let i = 0; i < allBldgs.length; i++) {
        if (!bldgsSet.has(i)) continue;
        if ((allBldgs[i]?.prereq_building_classes ?? []).includes(e.class)) reqFor.push({ kind: "BuildingType", id: i });
      }
    }
    push("Required for building", reqFor.slice(0, 8));
  } else if (kind === "BuildType") {
    if (has(e.tech)) push("Unlocked by", [{ kind: "TechType", id: e.tech }]);
    if (has(e.improvement)) {
      const imp = tables.ImprovementType?.[e.improvement];
      if (imp) {
        const up = upgradeFor(tables, e.improvement, civId);
        if (has(up)) push("Upgrades to", [buildForImp(up)]);
        if (has(imp.bonus_convert)) push("Creates resource", [{ kind: "BonusType", id: imp.bonus_convert }]);
        push("Connects resources", (imp.bonuses ?? []).slice(0, 10).map((b) => ({ kind: "BonusType", id: b })));
        push("Boosted by tech", (imp.tech_yields ?? []).map((t) => ({ kind: "TechType", id: t })));
        const civs = (tables.CivicType ?? [])
          .map((c, i) => ((c?.improvements ?? []).includes(e.improvement) ? { kind: "CivicType", id: i } : null))
          .filter(Boolean);
        push("Modified by civic", civs);
      }
    } else if (has(e.route)) {
      push("Route", [{ kind: "RouteType", id: e.route }]);
    }
  } else if (kind === "ImprovementType") {
    const bdIdx = builds.findIndex((b) => b?.improvement === id);
    if (bdIdx >= 0) {
      push("Worker build", [{ kind: "BuildType", id: bdIdx }]);
      if (has(builds[bdIdx]?.tech)) push("Unlocked by", [{ kind: "TechType", id: builds[bdIdx].tech }]);
    }
    const up = upgradeFor(tables, id, civId);
    if (has(up)) push("Upgrades to", [buildForImp(up)]);
    if (has(e.bonus_convert)) push("Creates resource", [{ kind: "BonusType", id: e.bonus_convert }]);
    push("Connects resources", (e.bonuses ?? []).slice(0, 10).map((b) => ({ kind: "BonusType", id: b })));
    push("Boosted by tech", (e.tech_yields ?? []).map((t) => ({ kind: "TechType", id: t })));
    const civs = (tables.CivicType ?? [])
      .map((c, i) => ((c?.improvements ?? []).includes(id) ? { kind: "CivicType", id: i } : null))
      .filter(Boolean);
    push("Modified by civic", civs);
  } else if (kind === "RouteType") {
    const bdIdx = builds.findIndex((b) => b?.route === id);
    if (bdIdx >= 0) {
      push("Worker build", [{ kind: "BuildType", id: bdIdx }]);
      if (has(builds[bdIdx]?.tech)) push("Unlocked by", [{ kind: "TechType", id: builds[bdIdx].tech }]);
    }
  } else if (kind === "CivicType") {
    if (has(e.tech)) push("Unlocked by", [{ kind: "TechType", id: e.tech }]);
    push("Modifies improvements", (e.improvements ?? []).map(buildForImp));
  } else if (kind === "ReligionType") {
    if (has(e.tech)) push("Founded by tech", [{ kind: "TechType", id: e.tech }]);
    const exclTechs = (tables.TechType ?? [])
      .map((t, i) => (t?.prereq_religion === id ? { kind: "TechType", id: i } : null))
      .filter(Boolean);
    push("Exclusive techs", exclTechs);
    if (has(e.free_unit_class)) push("Free disciple", [{ kind: "UnitType", id: civUnitOf(tables, civId, e.free_unit_class) }]);
    const rUnits = (tables.UnitType ?? [])
      .map((u, i) => (unitsSet.has(i) && u?.religion === id ? { kind: "UnitType", id: i } : null))
      .filter(Boolean);
    push("Religion units", rUnits.slice(0, 10));
    const rBldgs = (tables.BuildingType ?? [])
      .map((b, i) => (bldgsSet.has(i) && b?.religion === id ? { kind: "BuildingType", id: i } : null))
      .filter(Boolean);
    push("Religion buildings", rBldgs.slice(0, 10));
  } else if (kind === "BonusType") {
    if (has(e.tech_reveal)) push("Revealed by", [{ kind: "TechType", id: e.tech_reveal }]);
    if (has(e.tech_trade)) push("Traded with", [{ kind: "TechType", id: e.tech_trade }]);
    const imps = (tables.ImprovementType ?? [])
      .map((m, i) => ((m?.bonuses ?? []).includes(id) || m?.bonus_convert === id ? buildForImp(i) : null))
      .filter(Boolean);
    // A mana sphere counts from its technology, with nothing built (its help says so).
    if (!has(e.tech_free)) push("Connected by", imps.slice(0, 6));
    const bUnits = (tables.UnitType ?? [])
      .map((u, i) => (unitsSet.has(i) && (u?.prereq_bonuses ?? []).includes(id) ? { kind: "UnitType", id: i } : null))
      .filter(Boolean);
    push("Used by units", bUnits.slice(0, 8));
    const bBldgs = (test) =>
      (tables.BuildingType ?? []).map((b, i) => (b && bldgsSet.has(i) && test(b) ? { kind: "BuildingType", id: i } : null)).filter(Boolean).slice(0, 8);
    push("Provided by", bBldgs((b) => (b.free_bonuses ?? []).includes(id)));
    push("Used by buildings", bBldgs((b) => b.prereq_bonus === id || (b.prereq_bonuses ?? []).includes(id)));
  } else if (kind === "PromotionType") {
    if (has(e.tech)) push("Unlocked by", [{ kind: "TechType", id: e.tech }]);
    push("Requires promotion", (e.prereqs ?? []).map((p) => ({ kind: "PromotionType", id: p })));
    const nexts = [];
    if (has(e.next_level)) nexts.push({ kind: "PromotionType", id: e.next_level });
    const allPromos = tables.PromotionType ?? [];
    for (let i = 0; i < allPromos.length; i++) {
      if (i !== id && (allPromos[i]?.prereqs ?? []).includes(id)) nexts.push({ kind: "PromotionType", id: i });
    }
    push("Leads to promotion", nexts.slice(0, 8));
    // An aura is never cast; a `hidden` spell is one the help leaves out too, and one of another
    // civilization the player's units never cast.
    const sp = (aura) =>
      (tables.SpellType ?? [])
        .map((s, i) => ((s?.prereq_promotions ?? []).includes(id) && !s.hidden && isFor(s, civId) && !!s.aura === aura ? { kind: "SpellType", id: i } : null))
        .filter(Boolean);
    push("Enables spells", sp(false).slice(0, 8));
    push("Auras", sp(true).slice(0, 8));
    const fUnits = (tables.UnitType ?? [])
      .map((u, i) => (unitsSet.has(i) && (u?.free_promotions ?? []).includes(id) ? { kind: "UnitType", id: i } : null))
      .filter(Boolean);
    push("Free on units", fUnits.slice(0, 8));
  } else if (kind === "SpellType") {
    if (has(e.tech)) push("Requires tech", [{ kind: "TechType", id: e.tech }]);
    push("Requires promotion", (e.prereq_promotions ?? []).map((p) => ({ kind: "PromotionType", id: p })));
    if (has(e.religion)) push("Requires religion", [{ kind: "ReligionType", id: e.religion }]);
    if (has(e.create_unit)) push("Summons / creates", [{ kind: "UnitType", id: e.create_unit }]);
    if (has(e.create_building)) push("Creates building", [{ kind: "BuildingType", id: e.create_building }]);
    if (has(e.add_promotion)) push("Grants promotion", [{ kind: "PromotionType", id: e.add_promotion }]);
  } else if (kind === "ProjectType") {
    const techs = [...(has(e.tech) ? [e.tech] : []), ...(e.or_techs ?? [])];
    push(techs.length > 1 ? "Unlocked by (any one of)" : "Unlocked by", techs.map((i) => ({ kind: "TechType", id: i })));
  }

  return groups;
}

// ---------------------------------------------------------------------------------------------
// Icons, labels and stats for the sidebar and recursive inspector panes.

/** A compact icon node for any entity `(kind, id)` at `px` CSS px, using the active skin's real sprites. */
export function entityIcon(kind, id, px = 28) {
  const e = info(kind, id);
  if (isoSkin()) {
    if (kind === "UnitType") return unitFigure(id, me()?.player, px) ?? unlockIcon("units", id);
    if (kind === "BuildingType") return unlockIcon("buildings", id);
    if (kind === "BuildType") return unlockIcon("builds", id);
    if (kind === "ImprovementType") {
      const bd = (S.data?.tables?.BuildType ?? []).findIndex((b) => b?.improvement === id);
      return bd >= 0 ? unlockIcon("builds", bd) : isoIcon("cities", { px });
    }
    if (kind === "RouteType") return isoIcon("road", { px });
    if (kind === "ReligionType") return unlockIcon("religions", id);
    if (kind === "CivicType") return unlockIcon("civics", id);
    if (kind === "PromotionType") return isoPromotionIcon(e?.type, { px }) ?? isoIcon("strength", { px });
    if (kind === "SpellType") return isoIcon(spellIconName(id), { px }) ?? isoIcon("spell", { px });
    if (kind === "BonusType") return typeIconOf("bonus", id, 16) ?? isoIcon("commerce", { px });
    if (kind === "ProjectType") return isoIcon("wonder", { px }) ?? isoIcon("research", { px });
    if (kind === "TechType") return techIcon(id, px) ?? isoIcon("research", { px });
  }
  const abbr = {
    UnitType: "U", BuildingType: "B", BuildType: "W", ImprovementType: "I", RouteType: "R",
    CivicType: "C", ReligionType: "★", BonusType: "♦", PromotionType: "P", SpellType: "✦", ProjectType: "❖", TechType: "T",
  }[kind] ?? "•";
  return h("span.ti-ico-fallback", abbr);
}

/** A short category subtitle for `(kind, id)`. Exported for its test. */
export function entitySubtitle(kind, id, techById) {
  const e = info(kind, id);
  if (kind === "UnitType") {
    const combat = has(e?.unit_combat) && e.unit_combat >= 0 ? dname("UnitCombatType", e.unit_combat) : null;
    return [has(e?.tier) ? `Tier ${e.tier}` : null, combat ?? "Unit"].filter(Boolean).join(" · ");
  }
  if (kind === "BuildingType") return e?.wonder === 1 ? "World Wonder" : e?.wonder === 2 ? "National Wonder" : "Building";
  if (kind === "BuildType") return has(e?.improvement) ? "Improvement" : has(e?.route) ? "Route" : "Worker Action";
  if (kind === "ImprovementType") return e?.unique ? "Unique Feature" : "Improvement";
  if (kind === "RouteType") return "Route";
  if (kind === "CivicType") {
    const opt = has(e?.option) ? dname("CivicOptionType", e.option) : null;
    return opt ? `${opt} Civic` : "Civic";
  }
  if (kind === "ReligionType") return "Religion";
  if (kind === "BonusType") {
    const cls = has(e?.class) ? dname("BonusClassType", e.class) : null;
    return cls ? `${cls} Resource` : "Resource";
  }
  if (kind === "PromotionType") return "Promotion";
  if (kind === "SpellType") return e?.world ? "World Spell" : e?.once ? "Card Spell" : "Spell";
  if (kind === "ProjectType") return e?.world_ritual ? "World Ritual" : e?.max_global === 1 ? "Ritual (1 per game)" : e?.max_team === 1 ? "Team Ritual" : "Ritual";
  if (kind === "TechType") {
    const tx = techById?.get(id);
    return tx ? `Tier ${tx.depth + 1} Technology` : "Technology";
  }
  return "";
}

/** Key-value stat tiles `[[label, value], ...]` for an entity pane header. `live`: the `techs`
 *  query's `now`, by kind and index the costs and turns of this game (its speed, the player's own
 *  prices), where the static rows hold those of the Normal speed. Exported for its test. */
export function entityStats(kind, id, techById, live = null) {
  const e = info(kind, id);
  if (!e) return [];
  const now = (raw) => live?.[kind]?.[id] ?? raw;
  // The defense of ground counts in ships' battles and against missiles (docs/ENGAGEMENTS.md).
  const defense = (imp) => [imp.water ? "Defense" : "Vs. missiles", `${imp.defense > 0 ? "+" : ""}${imp.defense}%`];
  const stats = [];
  if (kind === "UnitType") {
    if (e.battle?.stats) {
      const s = e.battle.stats;
      if (s.attack) stats.push(["ATK", String(s.attack)]);
      if (s.defense) stats.push(["DEF", String(s.defense)]);
      if (s.magic) stats.push(["MAG", String(s.magic)]);
      if (s.hp) stats.push(["HP", String(s.hp)]);
    } else if (e.strength || e.strength_defense) {
      stats.push(["STR", e.strength_defense && e.strength_defense !== e.strength ? `${e.strength}/${e.strength_defense}` : String(e.strength || e.strength_defense)]);
    } else if (e.attack || e.defense) {
      stats.push(["ATK", String(e.attack)], ["DEF", String(e.defense)]);
    }
    if (e.moves) stats.push(["Moves", String(e.moves)]);
    if (e.cost > 0) stats.push(["Cost", `${now(e.cost)}`]);
  } else if (kind === "BuildingType") {
    if (e.cost > 0) stats.push(["Cost", `${now(e.cost)}`]);
  } else if (kind === "CivicType") {
    if (has(e.option)) stats.push(["Category", dname("CivicOptionType", e.option)]);
    if (has(e.upkeep)) stats.push(["Upkeep", dname("UpkeepType", e.upkeep)]);
    if (has(e.anarchy)) stats.push(["Anarchy", `${now(e.anarchy)}t`]);
  } else if (kind === "ReligionType") {
    if (has(e.alignment)) stats.push(["Alignment", dname("AlignmentType", e.alignment)]);
  } else if (kind === "BuildType") {
    if (e.time > 0) stats.push(["Work", `${now(Math.max(1, Math.ceil(e.time / 100)))}t`]);
    const imp = has(e.improvement) ? info("ImprovementType", e.improvement) : null;
    if (imp?.defense) stats.push(defense(imp));
  } else if (kind === "ImprovementType") {
    if (e.defense) stats.push(defense(e));
    if (e.upgrade_time > 0 && has(upgradeFor(S.data?.tables, id, me()?.civ))) stats.push(["Grows", `${now(e.upgrade_time)}t`]);
  } else if (kind === "BonusType") {
    if (e.happiness) stats.push(["Happy", `+${e.happiness}`]);
    if (e.health) stats.push(["Health", `+${e.health}`]);
  } else if (kind === "SpellType") {
    if (e.range > 0) stats.push(["Range", String(e.range)]);
    if (e.global) stats.push(["Scope", "Global"]);
  } else if (kind === "ProjectType") {
    if (e.cost > 0) stats.push(["Cost", `${now(e.cost)}`]);
  } else if (kind === "TechType") {
    const tx = techById?.get(id);
    if (tx) {
      if (tx.cost > 0) stats.push(["Cost", String(tx.cost)]);
      if (!tx.has && tx.can_research && has(tx.turns)) stats.push(["Time", turns(tx.turns)]);
      const status = tx.has ? "Known" : tx.researching ? "Researching" : has(tx.queued) ? `Queued #${tx.queued + 1}` : tx.can_research ? "Available" : "Locked";
      stats.push(["Status", status]);
    }
  }
  return stats;
}

/** Short one-line metadata for an unlock card in the right-hand tech sidebar (`live`: as
 *  `entityStats`). */
export function unlockMeta(kind, id, live = null) {
  const e = info(kind, id);
  if (!e) return "";
  const cost = live?.[kind]?.[id] ?? e.cost;
  if (kind === "UnitType") {
    const combat = has(e.unit_combat) && e.unit_combat >= 0 ? dname("UnitCombatType", e.unit_combat) : null;
    const str = e.battle?.stats ? `ATK ${e.battle.stats.attack} · DEF ${e.battle.stats.defense}` : e.strength ? `STR ${e.strength}` : null;
    return [str, e.moves ? `${e.moves} MV` : null, e.cost > 0 ? `${cost} Prod` : null, combat].filter(Boolean).join(" · ");
  }
  if (kind === "BuildingType") {
    return [e.cost > 0 ? `${cost} Prod` : null, e.wonder === 1 ? "World Wonder" : e.wonder === 2 ? "National Wonder" : null].filter(Boolean).join(" · ");
  }
  if (kind === "CivicType") {
    return [has(e.option) ? dname("CivicOptionType", e.option) : null, has(e.upkeep) ? dname("UpkeepType", e.upkeep) : null].filter(Boolean).join(" · ");
  }
  if (kind === "ReligionType") return "First to discover founds religion";
  if (kind === "BuildType") {
    const imp = has(e.improvement) ? info("ImprovementType", e.improvement) : null;
    const names = ["Food", "Prod", "Comm"];
    const gives = (ys, when = "") => {
      const text = (ys ?? []).map((v, i) => (v ? `${v > 0 ? "+" : ""}${v} ${names[i]}` : null)).filter(Boolean).join(", ");
      return text ? text + when : null;
    };
    const yields = [gives(imp?.yields), gives(imp?.river_yields, " by a river"), gives(imp?.irrigated_yields, " if irrigated")].filter(Boolean);
    if (yields.length) return yields.join(" · ");
    if (has(e.route)) return "Connects cities & speeds travel";
  }
  return "";
}

/** Cleans placeholder Civ4 pedia text so we only render real lore quotes. Pure (tested). */
export function pediaQuote(e) {
  const p = e?.pedia;
  if (!p || /placeholder/i.test(p)) return null;
  const clean = String(p).replace(/\[NEWLINE\]/g, " ").replace(/\[[^\]]+\]/g, "").replace(/\s+/g, " ").trim();
  if (!clean || /^(needs text|no (history|(pedia )?entry) yet)\.?$/i.test(clean) || clean.startsWith("Chapter 1:")) return null;
  if (clean.length <= 240) return clean;
  const cut = clean.slice(0, 240);
  const dot = cut.lastIndexOf(".");
  return dot > 60 ? cut.slice(0, dot + 1) : `${cut.replace(/\s+\S*$/, "")}…`;
}

/** Poems are plain text with intentional line breaks and a separate attribution. Never
 *  apply the pedia preview's length limit or markup stripping to a stanza. */
export function loreBlock(e) {
  if (e?.quote) {
    const [verse, credit] = e.quote.split("\n\n");
    return h("blockquote.ti-lore.tech-verse", h("span", verse), credit ? h("cite", credit) : null);
  }
  const preview = pediaQuote(e);
  return preview ? h("blockquote.ti-lore", "“" + preview + "”") : null;
}

const sameRef = (a, b) => a && b && a.kind === b.kind && a.id === b.id;

/** Renders the right-hand Selected Tech Details sidebar into `el`. `onInspired`: the text of the
 *  tech's Inspired mark (empire.js `inspiredMarkText`), or null; `base`: `baseResearch`. */
export function renderTechSidebar(
  el,
  {
    tech: x,
    byId,
    live,
    base,
    laneName,
    onInspired,
    mods,
    activeRootRef,
    onResearch,
    onQueue,
    onJumpTech,
    onOpenRef,
    onCloseMobile,
  },
) {
  el.classList.toggle("compact", !!activeRootRef);
  if (!x) {
    el.replaceChildren(h("div.ti-empty", "No technology selected."));
    return;
  }
  const tables = S.data?.tables;
  const civId = me()?.civ;
  const e = info("TechType", x.tech);
  const pct = !x.has && x.progress ? Math.min(100, Math.round((100 * x.progress) / Math.max(1, x.cost))) : 0;
  const chain = x.has ? [] : prereqChain(byId, x.tech);
  const missingPrereqs = Math.max(0, chain.length - 1);
  const totalChainCost = chain.reduce((acc, id) => {
    const it = byId.get(id);
    return acc + Math.max(0, (it?.cost ?? 0) - (it?.progress ?? 0));
  }, 0);
  // The research a turn on this tech, its multipliers in it.
  const rate = Math.floor((base * (x.research_mods?.total || 100)) / 100);
  const displayTurns = x.can_research && has(x.turns) ? x.turns : !x.has && x.cost > 0 ? Math.max(1, Math.ceil((x.cost - (x.progress || 0)) / Math.max(1, rate))) : null;

  // Status pill
  const statusKind = x.has ? "has" : x.researching ? "researching" : has(x.queued) ? "queued" : x.can_research ? "can" : "later";
  const statusText = x.has
    ? "Known"
    : x.researching
      ? `Researching · ${pct}%`
      : has(x.queued)
        ? `Queued #${x.queued + 1}`
        : x.can_research
          ? "Available now"
          : "Locked";

  // Cost & modifiers plate
  let costPlate;
  if (x.has) {
    costPlate = h(
      "div.ti-plate.ti-known-plate",
      h("span.ti-known-ok", "✓ Discovered by your civilization"),
      x.cost > 0 ? h("span.dim", `${x.cost} research`) : h("span.dim", "Starting tech"),
    );
  } else {
    const multPct = x.research_mods?.total ?? 100;
    const modLine =
      mods?.length
        ? h(
            "div.ti-plate-row.ti-mods-row",
            h("span.dim", "Bonus:"),
            ...mods.map((md) => h(`span.mod-chip.mod-${md.key}`, md.short)),
            h("span.ti-mult-total", `= ×${Number((multPct / 100).toFixed(2))}`),
          )
        : null;
    const pathLine =
      missingPrereqs > 0
        ? h(
            "div.ti-plate-row",
            h("span.dim", `Full path (+${missingPrereqs} prereq${missingPrereqs > 1 ? "s" : ""})`),
            h("b.ti-gold", `${totalChainCost} research`),
          )
        : null;
    const progBar =
      x.researching || pct > 0
        ? h("div.ti-prog", h("span", { style: { width: `${pct}%` } }))
        : null;
    const flask = isoSkin() ? isoIcon("research", { px: 16, cls: "tech-cost-icon" }) : null;
    costPlate = h(
      "div.ti-plate",
      h(
        "div.ti-cost-top",
        h("span.ti-cost-main", flask, h("b", String(x.cost)), h("span.dim", "research")),
        displayTurns !== null ? h("span.ti-cost-turns", h("b", turns(displayTurns)), rate ? h("span.dim", ` at ${rate}/turn`) : null) : null,
      ),
      progBar,
      modLine,
      pathLine,
    );
  }

  // Primary action buttons; the current research takes no order.
  let actions = null;
  if (!x.has && !x.researching) {
    // (A tech the rules bar, itself or on the way to it, takes no order.)
    const barred = orderBarred(byId, x.tech);
    const resLabel = barred ? "Cannot be researched" : missingPrereqs > 0 ? `Research path (${chain.length})` : "Research now";
    const inQueue = has(x.queued);
    actions = h(
      "div.ti-actions",
      h(
        "button.primary",
        { type: "button", disabled: barred, "data-tech-action": "research", onclick: () => onResearch(x.tech) },
        resLabel,
      ),
      h(
        "button",
        { type: "button", disabled: barred, "data-tech-action": "queue", onclick: () => onQueue(x.tech) },
        inQueue ? "Queued" : "Add to queue",
      ),
    );
  }

  // Clickable unlock cards
  const un = techUnlocksFromData(x.tech, tables, civId, x.unlocks);
  const card = (kind, id, extraCls = "") => {
    const ref = { kind, id };
    const active = sameRef(activeRootRef, ref);
    const meta = unlockMeta(kind, id, live);
    const bInfo = kind === "BuildingType" ? info("BuildingType", id) : null;
    const badge = bInfo?.wonder === 1 ? h("span.ti-badge.wonder", "Wonder") : bInfo?.wonder === 2 ? h("span.ti-badge", "National") : null;
    return h(
      `button.ti-unlock-card${extraCls}${active ? ".active-ref" : ""}`,
      { type: "button", "data-open-kind": kind, "data-open-id": id, title: `Inspect ${dname(kind, id)}`, onclick: () => onOpenRef(ref) },
      h("span.ti-ico-box", entityIcon(kind, id, 26)),
      h(
        "span.ti-unlock-text",
        h("span.ti-unlock-name", dname(kind, id), badge),
        meta ? h("span.ti-unlock-meta", meta) : null,
        kind === "BuildingType" ? speedChips(live?.speeds?.find((s) => s.building === id)?.rows) : null,
      ),
      h("span.ti-chev", { "aria-hidden": "true" }, "›"),
    );
  };

  const sections = [];
  if (un.religions.length) sections.push(h("div.ti-card-list", un.religions.map((i) => card("ReligionType", i, ".religion"))));
  if (un.units.length) sections.push(h("h4.ti-sec-head", `Units (${un.units.length})`), h("div.ti-card-list", un.units.map((i) => card("UnitType", i))));
  if (un.buildings.length) {
    sections.push(
      h("h4.ti-sec-head", `Buildings & Wonders (${un.buildings.length})`),
      h("div.ti-card-list", un.buildings.map((i) => card("BuildingType", i, info("BuildingType", i)?.wonder === 1 ? ".wonder" : ""))),
    );
  }
  if (un.builds.length) sections.push(h("h4.ti-sec-head", `Worker Builds (${un.builds.length})`), h("div.ti-card-list", un.builds.map((i) => card("BuildType", i))));
  if (un.civics.length) sections.push(h("h4.ti-sec-head", `Civics (${un.civics.length})`), h("div.ti-card-list", un.civics.map((i) => card("CivicType", i))));

  const extraChips = [
    ...un.bonuses.map((id) => ({ kind: "BonusType", id })),
    ...un.connects.map((id) => ({ kind: "BonusType", id })),
    ...un.projects.map((id) => ({ kind: "ProjectType", id })),
    ...un.promotions.map((id) => ({ kind: "PromotionType", id })),
    ...un.spells.map((id) => ({ kind: "SpellType", id })),
  ];
  if (extraChips.length) {
    sections.push(
      h("h4.ti-sec-head", `Resources, Rituals & Abilities (${extraChips.length})`),
      h(
        "div.ti-chip-wrap",
        extraChips.map((ref) =>
          h(
            `button.ti-dep-pill.entity-chip${sameRef(activeRootRef, ref) ? ".active-ref" : ""}`,
            { type: "button", "data-open-kind": ref.kind, "data-open-id": ref.id, onclick: () => onOpenRef(ref) },
            h("span.ti-chip-ico", entityIcon(ref.kind, ref.id, 16)),
            h("span", dname(ref.kind, ref.id)),
            h("span.dim", "›"),
          ),
        ),
      ),
    );
  }

  // Full game rules help & strategy text (nothing lost from server setTechHelp)
  if (x.help) {
    sections.push(h("h4.ti-sec-head", "Effects & Rules"), h("div.ti-help-effects", markup(x.help)));
  }
  if (e?.strategy) {
    sections.push(h("div.ti-strategy", markup(e.strategy)));
  }

  // Interactive Requires / Leads To pills
  const depDot = (tid) => {
    const it = byId.get(tid);
    const cls = it?.has ? "has" : it?.researching ? "researching" : it?.can_research ? "can" : "later";
    return h(`span.ti-dot.${cls}`);
  };
  const techPill = (tid, cls = "") =>
    h(
      `button.ti-dep-pill${cls}`,
      { type: "button", "data-jump-tech": tid, onclick: () => onJumpTech(tid) },
      depDot(tid),
      h("span", dname("TechType", tid)),
    );
  const ands = (x.and ?? []).filter((p) => byId.has(p));
  const ors = (x.or ?? []).filter((p) => byId.has(p));
  const succs = [...byId.values()].filter((o) => o.tech !== x.tech && ((o.and ?? []).includes(x.tech) || (o.or ?? []).includes(x.tech))).map((o) => o.tech);
  if (ands.length) sections.push(h("h4.ti-sec-head", "Requires (All of)"), h("div.ti-chip-wrap", ands.map((p) => techPill(p))));
  if (ors.length) sections.push(h("h4.ti-sec-head", ors.length > 1 ? "Requires (Any one of)" : "Prerequisite"), h("div.ti-chip-wrap", ors.map((p) => techPill(p, ".or"))));
  if (succs.length) sections.push(h("h4.ti-sec-head", `Leads To (${succs.length})`), h("div.ti-chip-wrap", succs.map((s) => techPill(s, ".next"))));

  const lore = loreBlock(e);
  if (lore) sections.push(h("div.iso-rule"), lore);

  const head = h(
    "div.ti-head",
    h(
      "div.ti-head-row",
      techIcon(x.tech, 62),
      h(
        "div.ti-head-id",
        h(
          "div.ti-meta-row",
          h(`span.ti-status.${statusKind}`, statusText),
          h("span.dim", `${laneName} · Tier ${x.depth + 1}`),
          onInspired ? h("span.ti-inspired", onInspired) : null,
        ),
        h("h3.ti-title", dname("TechType", x.tech)),
      ),
      h("button.close.ti-mobile-close", { type: "button", title: "Close details", "aria-label": "Close details", onclick: onCloseMobile }, "×"),
    ),
    costPlate,
    actions,
  );

  el.replaceChildren(head, h("div.ti-scroll", ...sections));
}

/** Renders the recursive multi-pane entity inspector tray into `el`. */
export function renderInspectorTray(
  el,
  {
    stack,
    rootTech,
    byId,
    live,
    onOpenRef,
    onCloseAt,
    onTrimTo,
    onSelectTreeTech,
    onQueueTreeTech,
  },
) {
  if (!stack.length) {
    el.classList.add("hidden");
    el.replaceChildren();
    return;
  }
  el.classList.remove("hidden");
  const tables = S.data?.tables;
  const civId = me()?.civ;
  const vw = globalThis.innerWidth || 1440;
  const { firstExpandedIdx } = inspectorLayout(stack.length, vw);

  // Breadcrumb bar across the top of the tray
  const crumbs = [];
  if (vw <= 960) {
    crumbs.push(h("button.ti-crumb", { type: "button", onclick: () => onCloseAt(stack.length - 1) }, "← Back"));
  }
  if (rootTech) {
    crumbs.push(h("button.ti-crumb", { type: "button", title: `Return to ${dname("TechType", rootTech.tech)}`, onclick: () => onCloseAt(0) }, dname("TechType", rootTech.tech)));
  }
  stack.forEach((ref, idx) => {
    crumbs.push(h("span.ti-crumb-sep", "›"));
    crumbs.push(
      h(
        `button.ti-crumb${idx === stack.length - 1 ? ".current" : ""}`,
        { type: "button", "data-crumb-idx": idx, onclick: () => onTrimTo(idx) },
        h("span.ti-chip-ico", entityIcon(ref.kind, ref.id, 15)),
        h("span", dname(ref.kind, ref.id)),
      ),
    );
  });
  crumbs.push(h("button.ti-crumb.ti-crumb-close", { type: "button", title: "Close all inspector panes (Esc)", onclick: () => onCloseAt(0) }, "Close ×"));

  // Collapsed vertical book-spines + rightmost 1–2 expanded panes
  const paneNodes = stack.map((ref, idx) => {
    const name = dname(ref.kind, ref.id);
    const sub = entitySubtitle(ref.kind, ref.id, byId);
    if (idx < firstExpandedIdx) {
      if (vw <= 960) return null;
      return h(
        "button.ti-spine",
        { type: "button", "data-spine-idx": idx, title: `Expand ${name} (${sub})`, onclick: () => onTrimTo(idx) },
        h("span.ti-ico-sm", entityIcon(ref.kind, ref.id, 18)),
        h("span.ti-spine-title", name),
        h("span.ti-spine-depth", String(idx + 1)),
      );
    }

    const e = info(ref.kind, ref.id);
    const stats = entityStats(ref.kind, ref.id, byId, live);
    const statGrid = stats.length
      ? h("div.ti-stat-grid", stats.map(([k, v]) => h("div.ti-stat-cell", h("span.ti-stat-k", k), h("span.ti-stat-v", v))))
      : null;

    const techBar =
      ref.kind === "TechType" && byId.has(ref.id)
        ? h(
            "div.ti-actions",
            h("button.primary", { type: "button", onclick: () => onSelectTreeTech(ref.id) }, "Select in tech tree"),
            !byId.get(ref.id).has && !orderBarred(byId, ref.id)
              ? h("button", { type: "button", onclick: () => onQueueTreeTech(ref.id) }, has(byId.get(ref.id).queued) ? "Queued" : "Queue")
              : null,
          )
        : null;

    const bodyParts = [];
    // Effects & rules text (for a BuildType, include its improvement/route effects too)
    let effectsText = ref.kind === "TechType" ? byId.get(ref.id)?.help || "" : effectsOf(ref.kind, ref.id);
    if (!effectsText && ref.kind === "BuildType") {
      if (has(e?.improvement)) effectsText = effectsOf("ImprovementType", e.improvement);
      else if (has(e?.route)) effectsText = effectsOf("RouteType", e.route);
    }
    if (ref.kind === "UnitType" && e?.sections?.length) {
      for (const sec of e.sections) {
        if (!sec?.lines?.length) continue;
        bodyParts.push(h("h4.ti-sec-head", sec.title), h("div.ti-help-effects", sec.lines.map((l) => h("div", markup(l)))));
      }
    } else if (effectsText) {
      bodyParts.push(h("h4.ti-sec-head", "Details & Abilities"), h("div.ti-help-effects", markup(effectsText)));
    }
    if (e?.reminders?.length) {
      bodyParts.push(h("div.ti-reminders", keywordChips(e.reminders)));
    }
    if (e?.strategy) {
      bodyParts.push(h("div.ti-strategy", markup(e.strategy)));
    }

    // Recursive cross-reference groups
    const nextChild = idx + 1 < stack.length ? stack[idx + 1] : null;
    const refGroups = entityRefs(ref.kind, ref.id, tables, civId, byId);
    for (const grp of refGroups) {
      bodyParts.push(
        h("h4.ti-sec-head", `${grp.title} (${grp.items.length})`),
        h(
          "div.ti-card-list",
          grp.items.map((child) => {
            const isAct = sameRef(nextChild, child);
            const inTrail = stack.slice(0, idx + 1).some((prev) => sameRef(prev, child));
            const childSub = entitySubtitle(child.kind, child.id, byId);
            return h(
              `button.ti-ref-row${isAct ? ".active-ref" : ""}`,
              {
                type: "button",
                "data-pane-idx": idx,
                "data-child-kind": child.kind,
                "data-child-id": child.id,
                title: `Inspect ${dname(child.kind, child.id)}`,
                onclick: () => onOpenRef(child, idx),
              },
              h("span.ti-ico-sm", entityIcon(child.kind, child.id, 20)),
              h(
                "span.ti-unlock-text",
                h("span.ti-unlock-name", dname(child.kind, child.id)),
                h("span.ti-unlock-meta", `${childSub}${inTrail ? " · in trail" : ""}`),
              ),
              h("span.ti-chev", { "aria-hidden": "true" }, "›"),
            );
          }),
        ),
      );
    }

    const lore = loreBlock(e);
    if (lore) bodyParts.push(h("div.iso-rule"), lore);
    if (!bodyParts.length) bodyParts.push(h("div.dim.ti-empty-note", "No further details or cross-references."));

    return h(
      "div.ti-pane",
      { "data-pane": idx },
      h(
        "div.ti-head",
        h(
          "div.ti-head-row",
          h(
            "div.ti-pane-title-wrap",
            h("span.ti-ico-box", entityIcon(ref.kind, ref.id, 28)),
            h("div.ti-head-id", h("div.ti-pane-sub", sub), h("h3.ti-title", name)),
          ),
          h("button.close.ti-pane-close", { type: "button", title: "Close this pane", "aria-label": "Close pane", onclick: () => onCloseAt(idx) }, "×"),
        ),
        statGrid,
        techBar,
      ),
      h("div.ti-scroll", ...bodyParts),
    );
  });

  el.replaceChildren(h("div.ti-crumb-bar", crumbs), h("div.ti-panes", paneNodes));
}
