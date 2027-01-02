// The Unit Card (the owner's requests, 2026-11-21 and 2026-11-24: a unit's tooltip as a miniature
// character screen, and one standard card for every unit and unit type, easier to read than a wall
// of text). One renderer for both: a unit on the map (the dialog a portrait of the selection's
// card opens, the classic unit list and battle line, the squad boards: units.js) and a unit type (every `infoTip("UnitType", ..)`: the build list, the tech tree,
// the portraits, an upgrade order). Top to bottom: the header (portrait, name, one line; a unit's
// HP and XP bars), the nine battle numbers as tiles, the attack table (what it does from each row
// of a battle, how often, how sure, how hard), the type's sections (the server's lines, two
// columns on a wide window), its abilities and upgrades, its promotions, its state as chips, the
// caller's extra lines, the strategy text and what a click does.
//
// Mechanical text, bare (CLAUDE.md, "Rules text and tooltips"). Keywords are words in the keyword
// style; their reminders go to the tooltip's side boxes (keywords.js `remindersNode`, tips.js),
// never into the card. The numbers come from engagements.js (`engageStats`, `cardRows`,
// `rowPlan`, `battleHp`, `squadLine`, `keywordReminders`): the client does no rules arithmetic.

import { h } from "./dom.js";
import { S, info, dname, unitLabel, moves, me, ownUpgrades } from "./state.js";
import { render as markup } from "./markup.js";
import { promotionIcon } from "./look.js";
import { unitFigure } from "./isoui.js";
import { remindersNode } from "./keywords.js";
import { engageStats, battleHp, rowPlan, cardRows, squadLine, keywordReminders } from "./engagements.js";
import { guardPairs, guardLines, shieldEl } from "./bodyguard.js";
import { setUnitTypeCard, infoTip } from "./infotips.js";
import { withCalc } from "./calc.js";

/** A bar with its numbers: `label`, the fill (`num` of `den`), "num/den" after it. */
function bar(kind, label, num, den, text = `${num}/${den}`) {
  const f = den > 0 ? Math.max(0, Math.min(1, num / den)) : 0;
  return h(
    `div.uc-bar.${kind}`,
    h("span.uc-bar-k", label),
    h("span.uc-bar-track", h("span.uc-bar-fill", { style: { width: `${Math.round(100 * f)}%` } })),
    h("span.uc-bar-v", text),
  );
}

const has = (v) => v !== undefined && v !== null;

/** A ship's strength as the sub line says it: "Strength 4", "Strength 4/3". */
function strengthOf(e) {
  if (!e?.strength && !e?.strength_defense) return null;
  return e.strength_defense && e.strength_defense !== e.strength ? `Strength ${e.strength}/${e.strength_defense}` : `Strength ${e.strength}`;
}

/** The card's header: the portrait, the name and its line; a unit's HP and XP bars. `unit`: a unit
 *  on the map (else a type: `t` its `UnitType` entry); `showName` false leaves the name out (a
 *  dialog whose title has it). */
function header({ unit, type, t, name, figure, owner, showName = true }) {
  const combat = has(t?.unit_combat) && t.unit_combat >= 0 ? dname("UnitCombatType", t.unit_combat) : null;
  let sub;
  let bars = [];
  if (unit) {
    sub = [
      has(unit.level) ? `Level ${unit.level}` : null,
      has(unit.moves) ? `${moves(unit.moves)}/${moves(unit.max_moves)} moves` : null,
      combat,
      has(unit.strength) ? `strength ${unit.strength}` : null,
    ];
    const bhp = battleHp(unit);
    const pct = Math.round((100 * (unit.hp ?? 0)) / Math.max(1, unit.max_hp ?? 100));
    const low = ((unit.hp ?? 0) / Math.max(1, unit.max_hp ?? 100)) * 4 < 1 ? ".low" : "";
    bars = [
      bhp ? bar(`hp${low}`, "HP", bhp.hp, bhp.max) : bar(`hp${low}`, "HP", pct, 100, `${pct}%`),
      has(unit.xp) && unit.xp_needed ? bar("xp", "XP", unit.xp, unit.xp_needed) : null,
    ];
  } else {
    const m = t?.moves;
    // A type without a battle sheet (a ship, an air unit): its old numbers.
    const atk = !t?.battle && !strengthOf(t) && (t?.attack || t?.defense) ? `ATK ${t.attack} · DEF ${t.defense}` : null;
    sub = [has(t?.tier) ? `Tier ${t.tier}` : null, combat, has(m) ? `${m} move${m === 1 ? "" : "s"}` : null, strengthOf(t), atk];
  }
  sub = sub.filter(Boolean);
  return h(
    "div.uc-head",
    h("div.uc-portrait", figure ?? unitFigure(type, owner, 56, 56, unit?.look) ?? h("span.uc-abbr", name.slice(0, 2))),
    h("div.uc-id", showName ? h("div.uc-name", name) : null, sub.length ? h("div.uc-sub", sub.join(" · ")) : null, bars),
  );
}

/** The nine battle numbers, one row on a wide card; a number the unit does not use greyed "—". */
function statTiles(u) {
  const stats = engageStats(u);
  if (!stats) return null;
  return h(
    "div.uc-stats",
    stats.map((s) => h(`div.uc-stat${s.off ? ".off" : ""}`, { "data-stat": s.key }, h("span.uc-stat-k", s.label), h("span.uc-stat-v", s.value))),
  );
}

/** The attack table (engagements.js `cardRows`): a line a row, the best row gilt, the row a squad
 *  places it in outlined; the warning and the notes under it. A column is as wide as its widest
 *  cell and the attack's name has what is left, so the heads stay narrow: the actions' head is on
 *  the two header lines ("Per" over "battle": the column holds "×3"), and the damage's head takes
 *  two lines when it names both defenses (the columns hold two digits). On a narrow window a row
 *  is two lines, its attack over its numbers (style.css: there is no room for the attack's
 *  column). */
function attackTable(m) {
  const head = (text, cls = "") => h(`div.uc-th${cls}`, text);
  const refs = m.refs.length ? m.refs : ["", "", ""];
  const per = String(m.perHead ?? "Per round");
  const cut = per.indexOf(" ");
  const dmg = `Damage ${m.dmgHead}`;
  const vs = m.magic ? dmg.indexOf(" vs ") : -1;
  const cells = [
    // Two header lines: what the damage is against, then the column names and the references.
    h("div.uc-th.uc-th-lead"),
    head(cut < 0 ? "" : per.slice(0, cut), ".uc-n"),
    h("div.uc-th.uc-th-gap"),
    h("div.uc-th.uc-th-dmg", vs < 0 ? dmg : [dmg.slice(0, vs + 3), h("br"), dmg.slice(vs + 4)]),
    head("Row"),
    head("Attack", ".uc-th-atk"),
    head(per.slice(cut + 1), ".uc-n"),
    head("Hit", ".uc-n"),
    head("Crit", ".uc-n"),
    refs.map((r) => head(r, ".uc-n.uc-ref")),
  ];
  for (const r of m.rows) {
    const cls = `${r.none ? ".none" : ""}${r.best ? ".best" : ""}${r.here ? ".here" : ""}`;
    const td = (content, extra = "") => h(`div.uc-td${extra}${cls}`, content);
    cells.push(
      td([r.name, r.best ? h("span.uc-mark.uc-best", "best") : null, r.here ? h("span.uc-mark.uc-row-here", "stands here") : null], ".uc-rn"),
      td([r.attack, ...r.tags.flatMap((t) => [h("span.uc-sep", " · "), h("span.kw", { "data-keyword": t.key }, t.word)])], ".uc-atk"),
      td(r.per, ".uc-n"),
      td(r.hit, ".uc-n"),
      td(r.crit, ".uc-n"),
      r.dmg ? r.dmg.map((v) => td(v, ".uc-n.uc-dmg")) : h(`div.uc-td.uc-dmg.uc-say${cls}`, r.damage),
    );
  }
  const table = h("div.uc-table", cells);
  // the damage's columns: as many as the references (the grid's columns are style.css's)
  table.style.setProperty("--uc-refs", String(refs.length));
  const c = m.command;
  const orders = c
    ? h(
        "div.uc-sec",
        h("div.uc-label", "Bound summon"),
        h("strong", c.name, c.count > 1 ? ` ×${c.count}` : ""),
        c.lost ? " · Fallen. Returns next turn." : c.count > 1 ? " · Each attack commands every surviving summon." : " · Each attack commands this summon.",
      )
    : null;
  return [orders, h("div.uc-label", m.label), table, m.warn ? h("div.uc-warn", m.warn) : null, m.notes.length ? h("div.uc-notes", m.notes.join(" ")) : null, innateLine(m.innate, m.refs)];
}

/** The innate spell's line under the attack table (engagements.js `cardRows`' `innate`): the
 *  keyword, the spell, for a damage spell its magic (its calculation as the tooltip) and its hit
 *  against the reference defenses `refs`. Null without one. */
function innateLine(x, refs) {
  if (!x) return null;
  const parts = [h("span.kw", { "data-keyword": "KEYWORD_INNATE" }, "Innate"), `${x.unbound ? " when not a bound summon" : ""}: ${x.spell}`];
  if (x.magic !== null) parts.push(" · ", withCalc(h("span.uc-innate-magic", `magic ${x.magic}`), x.calc));
  if (x.dmg) parts.push(` · ${x.dmg.join(" · ")}${refs.length ? ` vs MDEF ${refs.join(" · ")}` : ""}`);
  return h("div.uc-notes.uc-innate", parts);
}

/** Front, Middle, Rear as three boxes from the view's `engage_actions` (an older server, without
 *  `engage_rows`): the best row gilt, the row it stands in outlined, a line when it does less. */
function rowBoxes(u) {
  const plan = rowPlan(u);
  if (!plan) return null;
  const boxes = plan.rows.map((r, i) =>
    h(
      `div.uc-row${i === plan.best ? ".best" : ""}${i === plan.here ? ".here" : ""}`,
      h("div.uc-row-k", r.name, i === plan.best ? h("span.uc-best", " · best") : null),
      h(`div.uc-row-v${r.n ? "" : ".none"}`, r.actions),
      i === plan.here ? h("div.uc-row-here", "stands here") : null,
    ),
  );
  return [h("div.uc-label", "Attacks by row"), h("div.uc-rows", boxes), plan.warn ? h("div.uc-warn", plan.warn) : null];
}

/** The battle part: the attack table, else (no `engage_rows`) the three row boxes. */
function battlePart(u) {
  const m = cardRows(u, S.data?.defines ?? {});
  return m ? attackTable(m) : rowBoxes(u);
}

/** The type's sections (`[{key, title, lines}]`), each its label and its lines (markup), then
 *  the blocks `more` (abilities, upgrades, promotions). Two columns on a wide window, a block never
 *  split (the browser balances them: the lists fill the shorter column). */
function sectionsPart(sections, more = []) {
  const list = (sections ?? []).filter((s) => s?.lines?.length);
  const blocks = [...list.map((s) => h("div.uc-sec", { "data-section": s.key }, h("div.uc-label", s.title), s.lines.map((l) => h("div.uc-line", markup(l))))), ...more.filter(Boolean)];
  if (!blocks.length) return null;
  return h(`div.uc-sections${blocks.length > 1 ? ".multi" : ""}`, blocks);
}

/** A labelled block of names as chips (`key` its data-section). */
function namedChips(key, label, names) {
  if (!names.length) return null;
  return h("div.uc-sec.uc-list", { "data-section": key }, h("div.uc-label", label), h("div.uc-chips-line", names.map((n) => h("span.uc-chip", n))));
}

/** The promotions `list` as chips: each its seal and its name; with `tips`, each its help as a
 *  tooltip (the card in a dialog: a tooltip cannot hold tooltips). */
function promotionChips(list, tips = false) {
  const tag = (p) =>
    tips
      ? h("span.uc-chip.uc-promo-tag", { "data-promotion": p, tip: infoTip("PromotionType", p) }, promotionIcon(p, { u: 1 }), dname("PromotionType", p))
      : h("span.uc-chip.uc-promo-tag", promotionIcon(p, { u: 1, title: dname("PromotionType", p) }), dname("PromotionType", p));
  return h("div.uc-chips-line", list.map(tag));
}

/** What is in effect on a unit, under one label wherever it comes from (the owner's rule,
 *  2027-01-01: a card says what a unit does and what is in effect on it, not why): the battle lines
 *  of its type's `sections`, then its promotions. */
function effectsPart(sections, promotions, tips) {
  const lines = (sections ?? []).find((s) => s?.key === "battle")?.lines ?? [];
  if (!lines.length && !promotions?.length) return null;
  return h(
    "div.uc-sec.uc-list",
    { "data-section": "effects" },
    h("div.uc-label", "Effects"),
    lines.map((l) => h("div.uc-line", markup(l))),
    promotions?.length ? promotionChips(promotions, tips) : null,
  );
}

/** Whom unit `u` guards in its squad and who guards it (bodyguard.js): what the squad grid that
 *  shows it says (`squad.guard`), else from the view's units of its squad. */
function guardNote(u) {
  let lines = u.squad?.guard;
  if (!lines && Number.isInteger(u.squad?.cell) && !u.squad.dealt) {
    const units = [...S.units.values()].filter((x) => x.squad?.id === u.squad.id && Number.isInteger(x.squad.cell));
    const at = units.map((x) => ({ id: x.id, lane: x.squad.cell % 3, row: Math.floor(x.squad.cell / 3), large: !!x.engage_large, guard: !!x.engage_bodyguard }));
    // Their bound summons stand between units too.
    const calls = units.flatMap((x) => (x.summon_figures ?? []).map((m) => ({ id: `summon:${m.stand.cell}`, type: m.type, lane: m.stand.cell % 3, row: Math.floor(m.stand.cell / 3), large: !!m.stand.large, guard: false })));
    const nameOf = (id) => (S.units.has(id) ? unitLabel(S.units.get(id)) : dname("UnitType", calls.find((m) => m.id === id)?.type));
    lines = guardLines(guardPairs([...at, ...calls]), u.id, nameOf);
  }
  return lines?.length ? h("div.uc-sec.uc-guard", shieldEl("uc-shield"), h("div", lines.map((x) => h("div", x)))) : null;
}

/** The card of unit `u` (a unit of the view, with the `group` query's details when it has them):
 *  `chips` its state (army, status, ... as badges from units.js), `hint` what a click does,
 *  `figure` its portrait (else its map figure); `inDialog` the card in a dialog (units.js
 *  `openUnitCard`): no name line (the dialog's title has it), and each promotion's help as its
 *  tooltip. Returns `[card, reminder boxes]` (tips.js moves the boxes beside a tooltip; the dialog
 *  sets them in a column of their own): its battle keywords (`engage_keywords`) and its own
 *  `reminders`. */
export function unitCard(u, { chips = [], hint = null, figure = null, inDialog = false } = {}) {
  const t = info("UnitType", u.type);
  const keys = u.summon ? ["KEYWORD_BOUND_SUMMON", ...(u.engage_keywords ?? [])] : u.engage_keywords;
  const reminders = Array.isArray(keys) ? keywordReminders(keys, u.reminders) : (u.reminders ?? []);
  const kwLarge = reminders.some((r) => /LARGE$/.test(r.key ?? ""));
  const squad = squadLine(u);
  const allChips = [squad ? h("span.badge.squad", squad) : null, ...chips, u.engage_large && !kwLarge ? h("span.badge", "Large") : null].filter(Boolean);
  return [
    h(
      "div.unit-card",
      header({ unit: u, type: u.type, t, name: unitLabel(u), figure, owner: u.owner, showName: !inDialog }),
      statTiles(u),
      u.career?.primary != null || u.career?.secondary != null
        ? h(
            "div.uc-sec",
            h("div.uc-label", u.career.caster ? "Spheres" : u.career.role ? "Role" : "Training"),
            h("strong", u.career.primary == null ? "Choose an archetype" : dname("PromotionType", u.career.primary)),
            u.career.secondary != null ? ` · ${dname("PromotionType", u.career.secondary)}` : null,
            u.career.growth && u.level > 1 ? h("div.uc-hint", `From levels · ${u.career.growth}`) : null,
          )
        : null,
      battlePart(u),
      guardNote(u),
      effectsPart(t?.sections, u.promotions, inDialog),
      allChips.length ? h("div.uc-chips", allChips) : null,
      hint ? h("div.uc-hint", hint) : null,
    ),
    remindersNode(reminders),
  ];
}

/** The card of unit type `i` (every unit type's tooltip: infotips.js `infoTip`): `title` in place
 *  of its name, `extra` nodes after its chips (a city's numbers), `hint` what a click
 *  does, `effects` the markup shown when the data has no `sections` (an older server). Returns
 *  `[card, reminder boxes]`; null for an unknown type. */
export function unitTypeCard(i, { hint = null, extra = null, title = null, effects = "" } = {}) {
  const t = info("UnitType", i);
  if (!t) return null;
  // The viewer's civilization's own sheet, with the promotion its fighters start with (the Doviello).
  const civ = info("CivilizationType", me()?.civ);
  const own = civ?.fighters?.find(([u]) => u === i)?.[1];
  const battle = own ?? t.battle;
  const sheet = battle ? { type: i, ...battle } : null;
  const starts = own ? [...(t.free_promotions ?? []), civ.fighter_promotion] : t.free_promotions;
  const name = title ?? dname("UnitType", i);
  const more = [
    namedChips("abilities", "Abilities", (t.abilities ?? []).map((s) => dname("SpellType", s))),
    namedChips("upgrades_to", "Upgrades to", ownUpgrades(t).map((u) => dname("UnitType", u))),
    starts?.length ? h("div.uc-sec.uc-list", { "data-section": "starts_with" }, h("div.uc-label", "Starts with"), promotionChips(starts)) : null,
  ];
  // An older server: its `effects` as one block.
  const old = !t.sections && effects ? h("div.uc-sec", h("div.uc-line", markup(effects))) : null;
  const sections = sectionsPart(t.sections, [old, ...more]);
  return [
    h(
      "div.unit-card.type",
      header({ unit: null, type: i, t, name, figure: null, owner: me()?.player ?? null }),
      sheet ? statTiles(sheet) : null,
      sheet ? battlePart(sheet) : null,
      sections,
      [extra].flat(Infinity).some(Boolean) ? h("div.uc-extra", extra) : null,
      t.strategy ? h("div.uc-strategy", markup(t.strategy)) : null,
      hint ? h("div.uc-hint", hint) : null,
    ),
    remindersNode(t.reminders),
  ];
}

// Every unit type's tooltip (infotips.js `infoTip`) is this card.
setUnitTypeCard(unitTypeCard);
