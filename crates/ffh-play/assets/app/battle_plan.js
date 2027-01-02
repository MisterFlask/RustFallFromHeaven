// The battle plan (the formation-battle prototype's set-up, phase 6 revision 4): before an attack,
// both lines on the battlefield as the rules' auto formation arranges them (Edit formation opens
// the squad board: a squad keeps what is set there), the ground's scenery and its rules in words, a
// tooltip of what each unit is, the pool's other units, the forecast, and Attack. Every number here
// is the engine's (its preview), none is worked out by the client.

import { h, toast, padMode } from "./dom.js";
import { uname, ROWS, actionAt, actionText, reachText, specials, oneRound, slotSum, placeOf, slotsUsed, stat, hpOf, tyLabel, assaultLine, sideIdentity } from "./battle_log.js";
import { loadArt, unitXY, figBox, idlePic, faceFlip, headChip, uiIcon, btn, add, groundLine, roleBadge, sidePanel, FRAME_W, FRAME_H } from "./battle_stage.js";
import { roman } from "./squads.js";
import { guardPairs, guardLines } from "./bodyguard.js";
import { calcLines } from "./calc.js";
import { battleChoices } from "./engagements.js";
import { keywordChips } from "./keywords.js";

export const NAME = "plan";

// `fc`: the forecast of the plan (null: none); `busy`: the attack is on its way (the plan stays
// open until its battle's screens take over); `visit`: counts the plan's openings and leavings (an
// answer that comes after the plan was left is dropped).
// `squad`: the attacking squad picked (an id; null: the engine's choice, the strongest).
const P = { ctx: null, pv: null, F: null, place: null, def: null, hover: null, fc: null, errors: [], declare: null, busy: false, visit: 0, figs: [], tip: null, summons: [], squad: null };

const me = 0;

/** `squad`: the attacking squad to plan with (Press on: the one that attacked; null: the engine's
 *  choice). */
export async function enter(ctx, { squad = null } = {}) {
  P.squad = squad;
  return plan(ctx);
}

/** Reads the plan (with the squad picked, `P.squad`) and draws it. `edited`: the squads may have
 *  changed; when that one is gone or cannot attack, the engine's choice. */
async function plan(ctx, { edited = false } = {}) {
  const visit = ++P.visit;
  P.ctx = ctx;
  P.hover = null;
  P.busy = false;
  P.pv = null;
  render(ctx);
  let pv = await ctx.source.preview(P.squad);
  if (visit !== P.visit) return;
  if (edited && P.squad !== null && !pv?.squads?.some((s) => s.squad === P.squad)) {
    P.squad = null;
    pv = await ctx.source.preview(null);
    if (visit !== P.visit) return;
  }
  // No plan (the engine answers a plot the player does not see, or one not next to the attackers,
  // with its errors alone): say why and close.
  if (!pv?.fighters) {
    toast((pv?.errors ?? []).join("; ") || "There is no battle to plan there.", "info");
    ctx.close();
    return;
  }
  await loadArt({ fighters: pv.fighters, plot: pv.plot, from: pv.from, sides: pv.sides });
  if (visit !== P.visit) return;
  ctx.stage.me = me;
  ctx.stage.setBoard(pv, { planning: true });
  ctx.refit?.();
  P.pv = pv;
  P.F = pv.fighters;
  P.place = placeOf(P.F, me);
  P.def = placeOf(P.F, 1 - me);
  P.fc = pv.forecast ?? null;
  P.errors = pv.errors ?? [];
  P.declare = pv.declare_war ?? null;
  // Trade (docs/TRADE.md 9): the caravans there, what killing them brings.
  P.plunder = pv.plunder ?? [];
  // The units the battle calls (docs/ENGAGEMENTS.md, "Summons"): made for it, no fighter here.
  P.summons = P.fc ? (pv.summons ?? []).filter((x) => !x.on_kill) : [];
  render(ctx);
}

export function leave() {
  P.visit++;
  P.tip?.remove();
  P.tip = null;
}

/** Attacks. While the attack is on its way (the `engage` command, a declaration of war asked, the
 *  battle's log) the plan cannot be closed (Escape and Cancel wait): the battle's screens take
 *  over from it, and its message is theirs to show. */
async function attack(ctx) {
  if (P.busy || !P.pv || P.errors.length || !P.place.size) return;
  const visit = P.visit;
  P.busy = true;
  render(ctx);
  let r = null;
  const squad = planSquad()?.squad ?? null;
  try {
    r = await ctx.source.attack({ declare_war: P.declare !== null, squad });
  } catch (e) {
    console.warn("battle plan: the attack:", e);
  } finally {
    P.busy = false;
  }
  // The plan was left meanwhile (the overlay closed): nothing to show the battle in.
  if (visit !== P.visit) return;
  // Not made (refused, a war not declared): the plan stays.
  if (!r?.log) return render(ctx);
  // The battle's screens offer Press on when the reply says the squad may attack again.
  ctx.fought?.(r, squad);
  if (ctx.prefs.get("watch", "watch") === "report") ctx.toReport(r.log);
  else ctx.toWatch(r.log);
}

// ---------------------------------------------------------------------------------------------
// Squads (docs/ENGAGEMENTS.md, "Squads"): one battle is one squad against one squad

/** The attacking squad the plan fights with (the preview's `squads[squad]`), or null. */
function planSquad() {
  return P.pv?.squads?.[P.pv.squad] ?? null;
}

/** An army goes by its name (its squads are formed at each battle), any other squad by its
 *  number. */
function squadLabel(s, several) {
  if (s.hero != null) return P.F?.find((f) => f.unit === s.hero)?.name ?? "Hero squad";
  if (s.dealt) return s.body || "Army";
  const name = s.number ? `Squad ${roman(s.number)}` : "Unassigned";
  return several && s.body ? `${name} (${s.body})` : name;
}

/** Picks attacking squad `s` (an entry of the preview's `squads`): the plan is read again. */
function pickSquad(ctx, s) {
  if (P.busy || s.squad === null || s.squad === undefined || s.squad === planSquad()?.squad) return;
  P.squad = s.squad;
  plan(ctx);
}

/** Whether the player arranges the attacking squad: not a hero's or an army's, nor a dev fixture's
 *  (battle_fixture.js); nor with a controller, whose focus stays on the plan under a dialog. */
const editable = (ctx) => {
  const s = planSquad();
  return s?.squad != null && s.hero == null && !s.dealt && !ctx.source.fixture && !padMode();
};

/** The squad board over the plan (units.js `openSquads`), of the attackers' tile: the selection may
 *  have moved on to another since (after a battle, before Press on). When it closes, the plan is
 *  read again, with the same squad while it can still attack. */
async function editFormation(ctx) {
  if (P.busy || !P.pv || !editable(ctx)) return;
  const visit = P.visit;
  hideTip();
  // (Loaded here: units.js opens the plan.)
  const { openSquads } = await import("./units.js");
  if (visit !== P.visit) return;
  P.squad = planSquad().squad;
  const { x, y } = P.pv.from;
  const board = await openSquads({ units: P.F.filter((f) => f.side === me).map((f) => f.unit), x, y });
  await board?.done;
  if (visit === P.visit) await plan(ctx, { edited: true });
}

/** What may be done about the attacking squad's formation. */
function formationNote(ctx) {
  const s = planSquad();
  if (s?.hero != null) return h("div.small.dim.bt-squad-note", "Your hero squad keeps its formation.");
  if (s?.dealt) return h("div.small.dim.bt-squad-note", "The game chooses which of the army's soldiers fight.");
  if (!editable(ctx)) return null;
  return h("div.bt-row.bt-squad-note", btn("Edit formation", { cls: "sm", key: "formation", title: "Edit formation [F]", disabled: P.busy, onclick: () => editFormation(ctx) }));
}

/** With an army among the attackers (`byForce`) its choice needs a name and a face: the choices
 *  take the whole lower panel, an army one entry no matter how many soldiers it brings. */
function squadLines(ctx, byForce = false) {
  const pv = P.pv;
  const choices = battleChoices(pv);
  if (!choices.length) return null;
  const several = new Set(choices.map(({ s }) => s.body)).size > 1;
  const buttons = choices.map(({ s, i }) => {
    const label = squadLabel(s, several);
    const active = i === pv.squad;
    let content = label;
    if (byForce) {
      const lead = s.hero ?? s.formation?.[0]?.unit;
      const fighter = P.F.find((f) => f.unit === lead);
      content = [fighter ? headChip(fighter, pv.sides, { w: 40, h: 38 }) : null, h("span.bt-ell", label)];
    }
    if (choices.length === 1) {
      return byForce ? h("div.bt-force-only", content) : h("b", label);
    }
    return btn(content, {
      cls: byForce ? "sm bt-force-pick" : "sm",
      on: active,
      key: `squad-${s.squad ?? "none"}`,
      title: active ? `${label} will attack` : `Attack with ${label}`,
      disabled: P.busy || s.squad == null,
      onclick: () => pickSquad(ctx, s),
    });
  });
  return byForce
    ? h("div.bt-squads.bt-force-list", { role: "group", "aria-label": "Attacking force" }, buttons)
    : h("div.bt-row.wrap.small.bt-squads", h("span.dim", "Fighting with"), buttons);
}

/** "Assault: battle 2 of 3." (on a city; the rule in its tooltip), or null. */
function assaultEl(pv) {
  const a = assaultLine(pv.assault);
  return a ? h("div.small.bt-assault", { title: a.title }, a.text) : null;
}

/** One line: the keyword Ambush when the plan is one (the places shown for the enemy are not those
 *  it fights in), and "2 guards will desert" (the Council of Esus). Null for neither. */
function ambushEl(pv) {
  const n = pv.deserters ?? 0;
  if (!pv.ambush && !n) return null;
  return h(
    "div.bt-row.small.bt-ambush",
    n ? h("span.bt-deserters", `${n} guard${n === 1 ? "" : "s"} will desert`) : null,
    pv.ambush ? keywordChips(pv.ambush) : null,
  );
}

/** "Fighting: Squad N" (the defending squad that answers the attack, as the real fight picks it). */
function defSquadLine() {
  const d = P.pv?.def_squad;
  if (!d) return null;
  // (A squad the rules have not numbered yet: units that arrived since their owner's last turn.)
  if (d.dealt && d.hero == null) return null;
  const named = d.hero != null || d.number ? squadLabel(d, false) : P.def?.size ? "Unassigned" : null;
  return named ? h("div.bt-row.wrap.small.bt-def-squad", { title: "Of their squads that fought the fewest battles this turn, the one with the best result against yours." }, h("span.dim", "Fighting: "), h("b", named)) : null;
}

// ---------------------------------------------------------------------------------------------
// The board: it shows the lines; the pointer only tells what a unit is

/** Where fighter `b` stands (in its side's line), or null. */
const posOf = (b) => (P.F[b].side === me ? P.place.get(b) : P.def.get(b)) ?? null;

/** Side `side`'s bodyguards and whom they guard, in the lines shown (bodyguard.js). */
function pairsOf(side) {
  const at = side === me ? P.place : P.def;
  return guardPairs(P.F.filter((f) => at.has(f.b)).map((f) => ({ id: f.b, ...at.get(f.b), large: f.large, guard: !!f.bodyguard })));
}

function scene(now) {
  const sides = P.pv.sides;
  const G = P.ctx.stage.G;
  const reduced = P.ctx.reduced();
  const figs = [];
  for (const f of P.F) {
    const pos = posOf(f.b);
    if (!pos) continue;
    const [x, y] = unitXY(G, f, pos);
    const per = P.fc?.per?.find((p) => p.b === f.b);
    figs.push({
      b: f.b,
      x,
      y,
      side: f.side,
      large: f.large,
      pic: idlePic(f, sides, now, reduced),
      flip: faceFlip(f, sides),
      sel: null,
      glow: P.hover === f.b ? "#ffffff" : null,
      bar: { hp: f.hp_start, max: f.max_hp * 100 },
      odds: per ? `${per.fall_pct}%` : null,
      oddsHot: per && per.fall_pct > 50,
      box: figBox(f, x, y),
    });
  }
  // (At the figures' waists: clear of the bars and odds of the lane in front.)
  const waist = (b) => {
    const [x, y] = unitXY(G, P.F[b], posOf(b));
    return [x, y - 34];
  };
  const guards = [0, 1].flatMap((side) => pairsOf(side).map((p) => [waist(p.guard), waist(p.ally)]));
  return { figs, guards };
}

export function frame(ctx, _dt, now) {
  if (!P.pv) return;
  const sc = scene(now);
  P.figs = sc.figs;
  ctx.stage.draw(sc);
}

/** The field's (world) coordinates of a pointer event, through the stage's camera. */
function framePoint(ev) {
  const r = P.ctx.stage.canvas.getBoundingClientRect();
  return P.ctx.stage.toWorld([((ev.clientX - r.left) * FRAME_W) / r.width, ((ev.clientY - r.top) * FRAME_H) / r.height]);
}

function figUnder(x, y) {
  let best = null;
  for (const f of P.figs) if (x >= f.box.x0 && x <= f.box.x1 && y >= f.box.y0 && y <= f.box.y1 && (!best || f.y > best.y)) best = f;
  return best;
}

function onMove(ev) {
  if (!P.pv) return;
  const [x, y] = framePoint(ev);
  const f = figUnder(x, y);
  const hover = f ? f.b : null;
  ev.currentTarget.style.cursor = f ? "help" : "default";
  if (hover !== P.hover) P.hover = hover;
  if (hover !== null) showTip(P.F[hover], ev.clientX, ev.clientY);
  else hideTip();
}

export function key(ctx, ev) {
  if (ev.key.toLowerCase() === "f" && !ev.ctrlKey && !ev.metaKey && !ev.altKey && editable(ctx)) {
    editFormation(ctx);
    return true;
  }
  if (ev.key === "Enter") {
    attack(ctx);
    return true;
  }
  if (ev.key === "Escape") {
    // The attack on its way: the plan stays until the battle's screens take over.
    if (P.busy) return true;
    ctx.close();
    return true;
  }
  return false;
}

// ---------------------------------------------------------------------------------------------
// What a unit is: the tooltip

/** The tooltip's body for fighter `f`. */
export function unitInfo(pv, f, { pos, fc } = {}) {
  const rows = [0, 1, 2].map((r) => {
    const { kind, n } = actionAt(f, r);
    return h(`tr${pos && pos.row === r ? ".here" : ""}`, h("th", ROWS[r]), h("td", actionText(f, r)), h("td.dim", n ? reachText(kind, pv.ground, pv.params) : ""));
  });
  const per = fc?.per?.find((p) => p.b === f.b);
  const id = sideIdentity(pv, f.side);
  return [
    h("div.bt-row.wrap", roleBadge(f.side, { past: true, compact: true }), id.leader ? [h(`span.small.${id.tone || "dim"}`, id.leader), h("span.dim.small", "·")] : null, h("b", uname(pv, f.b, { type: true })), f.level > 1 ? h("span.dim.small", `level ${f.level}`) : null),
    f.large ? h("div.small", "Large") : null,
    h("div.small", h("span.amber", `ATK ${stat(f.a_x100)}`), " · ", h("span.frost", `DEF ${stat(f.dv_x100)}`), f.ma_x100 >= 10 ? ` · MAG ${stat(f.ma_x100)}` : "", ` · MDEF ${stat(f.md_x100)} · ${hpOf(f.hp_start)} of ${f.max_hp} HP · speed ${f.speed}`),
    (f.promotions ?? []).length ? h("div.small.dim", f.promotions.map((p) => tyLabel("PromotionType", p)).join(", ")) : null,
    h("table.bt-rows", h("thead", h("tr", h("th", "Row"), h("th", "Actions"), h("th", "Hits"))), h("tbody", rows)),
    h(
      "ul.bt-notes",
      calcLines(f.calc).map((n) => h("li", n)),
      specials(f, pv.ground, pv.params).map((n) => h("li", n)),
      pos ? guardLines(pairsOf(f.side), f.b, (b) => uname(pv, b, { type: true })).map((n) => h("li", n)) : null,
    ),
    per ? h("div.small", "In the forecast it falls in ", h("b", `${per.fall_pct}%`), " of battles", per.escape_pct ? ` and escapes a killing blow in ${per.escape_pct}%` : "", ".") : null,
    pos ? null : h("div.small.dim", f.side === me ? "Not in the line: no slot left for it." : "Not in their line: waiting on the tile."),
    (pv.starving ?? []).some((x) => x.b === f.b) ? h("div.small.warn", `Starving: ${pv.starving.find((x) => x.b === f.b).pct}% damage dealt.`) : null,
  ];
}

function showTip(f, cx, cy) {
  if (!P.tip) {
    P.tip = h("div.bt-pnl.bt-tip", { role: "tooltip" });
    P.ctx.ui.append(P.tip);
  }
  if (P.tip.dataset.b !== String(f.b) || P.tip.dataset.fc !== String(!!P.fc)) {
    P.tip.dataset.b = String(f.b);
    P.tip.dataset.fc = String(!!P.fc);
    P.tip.replaceChildren();
    add(P.tip, unitInfo(P.pv, f, { pos: posOf(f.b), fc: P.fc }));
  }
  // the pointer in frame coordinates (the frame may be scaled to fit the window)
  const fr = P.ctx.stage.canvas.getBoundingClientRect();
  const k = fr.width / FRAME_W || 1;
  const px = (cx - fr.left) / k;
  const py = (cy - fr.top) / k;
  const tw = P.tip.offsetWidth;
  const th = P.tip.offsetHeight;
  let x = px + 18;
  let y = py + 14;
  if (x + tw > FRAME_W - 6) x = px - tw - 18;
  if (x < 6) x = 6;
  if (y + th > FRAME_H - 6) y = Math.max(6, py - th - 14);
  P.tip.style.left = `${Math.round(x)}px`;
  P.tip.style.top = `${Math.round(y)}px`;
}

function hideTip() {
  P.tip?.remove();
  P.tip = null;
}

// ---------------------------------------------------------------------------------------------
// The panels

/** A panel; `at`: its place (`tl`, `tr`, `bl`, `br`: the frame's corners). */
const pnl = (at, ...children) => h(`div.bt-pnl.bt-${at}`, ...children);

function render(ctx) {
  const ui = ctx.ui;
  const ov = ctx.ov;
  hideTip();
  ui.replaceChildren();
  ov.replaceChildren();
  const pv = P.pv;
  if (!pv) {
    add(ui, h("div.bt-pnl", { style: { left: "50%", top: "360px", width: "200px", transform: "translateX(-50%)", textAlign: "center" } }, h("span.dim", "Planning…")));
    return;
  }
  const F = P.F;
  // the pointer's layer over the board (under the panels): tooltips only
  add(ov, h("div.bt-board", { onmousemove: onMove, onmouseleave: () => ((P.hover = null), hideTip()) }));
  const att = sideIdentity(pv, me);
  const def = sideIdentity(pv, 1 - me);
  const used = slotsUsed(P.place, F);
  const mineIn = F.filter((f) => f.side === me && P.place.has(f.b));
  const mineOut = F.filter((f) => f.side === me && !P.place.has(f.b));
  const theirsIn = F.filter((f) => f.side !== me && P.def.has(f.b));
  const theirsOut = F.filter((f) => f.side !== me && !P.def.has(f.b));
  const byForce = pv.squads?.some((s) => s.dealt);
  // ---- top left: the attacker (your side)
  add(
    ui,
    sidePanel(
      pv,
      me,
      { color: ctx.stage.cols[me][0] },
      h("div.bt-meta-row.small", att.force ? [h("b.bt-force", att.force), h("span.dim", "·")] : null, h("span.dim", `${used} of ${pv.slots[me].total}${pv.slots[me].river_only ? ` (+${pv.slots[me].river_only} river)` : ""} slots · ${pv.lanes[me]} lanes`)),
      // A squad's places do not change (frontage is gone); an old plan's changes still read.
      (pv.slots[me].changes ?? []).some((c) => c.delta) ? h("div.small.dim", { title: "Why this many slots" }, slotSum(pv.slots[me])) : null,
      assaultEl(pv),
      byForce ? null : squadLines(ctx),
    ),
  );
  // Put the objective and the line odds together. Winning a battle can leave a city defended.
  const city = pv.plot?.city;
  const fc = P.fc;
  add(
    ui,
    h(
      "div.bt-pnl.bt-mid.bt-plan-head",
      fc ? h(
        "div.bt-objective",
        {
          title: city
            ? `The city falls when you win and no defender is left in it.${theirsOut.length ? ` ${theirsOut.length} more of theirs wait in it to form the next line.` : ""}`
            : "The tile falls when you win and every remaining defender is pushed off it.",
        },
        h("b", pct(fc.plot_falls_permille ?? 0)), city ? " to take the city" : " to take the tile",
      ) : null,
      fc ? h("div.bt-line-odds", h("b", pct(fc.line_wiped_permille ?? 0)), " to wipe out their line") : null,
      theirsOut.length ? h(
        "div.bt-row.bt-waiting",
        { title: city ? "In a city, defenders hold out until none are left." : "Losing the battle pushes them back with the line." },
        theirsOut.slice(0, 6).map((f) => tipped(f, headChip(f, pv.sides, { w: 27, h: 26, flip: true }))),
        h("span", `${theirsOut.length} defender${theirsOut.length === 1 ? "" : "s"} waiting`),
      ) : null,
      h("div.bt-banner-meta",
        h("span.bt-ell", city ? `Attack on ${city.name}` : `Battle at (${pv.plot?.x ?? "?"}, ${pv.plot?.y ?? "?"})`),
        groundLine(pv.ground, pv.plot, pv.params),
      ),
    ),
  );
  // ---- top right: the defender
  add(
    ui,
    sidePanel(
      pv,
      1 - me,
      { color: ctx.stage.cols[1 - me][0] },
      h("div.bt-meta-row.small", def.force ? [h("b.bt-force", def.force), h("span.dim", "·")] : null, h("span.dim", `${slotsUsed(P.def, F)} of ${pv.slots[1 - me].total} slots · ${pv.lanes[1 - me]} lanes`)),
      defSquadLine(),
      ambushEl(P.pv),
    ),
  );
  if (byForce) {
    add(ui, pnl(
      "bl",
      h("div.bt-row", h("span.bt-h4", "Attack with"), h("span.dim.small", `${mineIn.length} of ${mineIn.length + mineOut.length} fighting`)),
      squadLines(ctx, true),
      formationNote(ctx),
    ));
    // The selected force can be on a later row when several armies join a siege.
    // Scroll only the list, never the battlefield or the phone's stacked panels.
    const pick = ui.querySelector(".bt-force-pick.on");
    if (pick) pick.parentElement.scrollTop = pick.offsetTop - pick.parentElement.clientHeight + pick.offsetHeight + 4;
  } else {
    // Without an army: individual unit inspection beside the squad controls.
    const sittingOut = mineOut.map((f) =>
      tipped(f, h("div.bt-bench", { "data-b": f.b, tabIndex: 0, "aria-label": uname(pv, f.b, { type: true }) },
        headChip(f, pv.sides, { w: 56, h: 54 }), h("span.bt-ell.small", uname(pv, f.b)))),
    );
    add(ui, pnl(
      "bl",
      h("div.bt-row", h("span.bt-h4", "Sitting out"), h("span.dim.small", `${mineIn.length} of ${mineIn.length + mineOut.length} fighting this battle`)),
      sittingOut.length ? h("div.bt-benchlist", sittingOut) : h("div.dim.small", "Everyone is fighting."),
      formationNote(ctx),
    ));
  }
  // ---- bottom right: the forecast, Attack
  add(ui, forecastPanel(ctx, { mineIn, theirsIn }));
}

/** `el` with fighter `f`'s tooltip on hover. */
function tipped(f, el) {
  el.addEventListener("mouseenter", (ev) => showTip(f, ev.clientX, ev.clientY));
  el.addEventListener("mousemove", (ev) => showTip(f, ev.clientX, ev.clientY));
  el.addEventListener("mouseleave", hideTip);
  el.addEventListener("focus", () => {
    const rect = el.getBoundingClientRect();
    showTip(f, rect.right, rect.top);
  });
  el.addEventListener("blur", hideTip);
  return el;
}

const pct = (p) => `${Math.round(p / 10)}%`;

function lossRow(label, side, lost, total) {
  const amount = lost / 100;
  return h(
    "div.bt-loss",
    h("span", label),
    h(`b.${side}`, amount.toFixed(1)),
    h("span.bt-loss-meter", { "aria-hidden": "true" },
      h(`span.${side}`, { style: { width: `${total ? Math.min(100, (100 * amount) / total) : 0}%` } })),
    h("span.dim.small", `of ${total}`),
  );
}

function forecastPanel(ctx, { mineIn, theirsIn }) {
  const pv = P.pv;
  const fc = P.fc;
  const war = P.declare !== null;
  const body = [];
  if (fc) {
    const lost = fc.lost_x100 ?? [0, 0];
    body.push(
      h("div.bt-row", h("span.bt-h4", "Expected losses"), h("span.dim.small", `${fc.runs} simulations`)),
      lossRow("Yours", "you", lost[me], mineIn.length),
      lossRow("Theirs", "them", lost[1 - me], theirsIn.length),
      h(
        "div.bt-kv",
        { title: "A side loses when all its units in the line fall; else when more of its units fall; else when its units lose more HP." },
        h("span.dim", "Chance to win this battle"),
        h(`b${(fc.attackers_win_permille ?? 0) >= 500 ? ".good" : ""}`, pct(fc.attackers_win_permille ?? 0)),
      ),
      fc.attackers_wiped_permille ? h("div.bt-kv", h("span.dim", "Your line wiped out"), h("b.bad", pct(fc.attackers_wiped_permille))) : null,
    );
  } else body.push(h("div.bt-row", h("span.bt-h4", "Forecast")), h("div.small.dim", "No forecast."));
  if (fc && P.summons?.length) {
    const each = P.summons.map((x) => `${tyLabel("UnitType", x.unit_type)} (${x.side === me ? "yours" : "theirs"}, falls ${x.fall_pct}%)`);
    body.push(h("div.small", { title: "Called into this battle by a caster in the line; not in the counts above." }, h("span.dim", "Summons: "), each.join(", ")));
  }
  // Starvation (docs/SIEGES.md): the units starving in an invested city, on either side.
  const starving = pv.starving ?? [];
  if (starving.length) {
    const n = [me, 1 - me].map((side) => starving.filter((x) => P.F[x.b]?.side === side).length);
    const pctText = `${starving[0].pct > 0 ? "+" : ""}${starving[0].pct}%`;
    body.push(h("div.small.warn.bt-starving", `Starving: ${n[me]} of yours, ${n[1 - me]} of theirs: ${pctText} damage dealt.`));
  }
  // The sea (docs/NAVAL.md 4.7): the warships that fire from the coast before round 1 (a
  // one-round battle's: before the battle), one shot each (the forecast counts them).
  const shore = pv.shore ?? [];
  if (shore.length || pv.shore_unseen) {
    const list = (side) => shore.filter((x) => x.side === side).map((x) => `${tyLabel("UnitType", x.unit_type)} (A ${(x.a_x100 / 100).toFixed(1)})`);
    const [mine, theirs] = [list(me), list(1 - me)];
    const unseen = pv.shore_unseen ? `, ${pv.shore_unseen} unseen` : "";
    body.push(h("div.small.bt-shore", { title: `Each fires one shot before ${oneRound(pv.params) ? "the battle" : "round 1"}; a shot never takes a unit below 1 HP.` }, h("span.dim", "Ships fire from the coast: "), `yours: ${mine.length ? mine.join(", ") : "none"}; theirs: ${theirs.length ? theirs.join(", ") : "none"}${unseen}.`));
  }
  for (const t of P.plunder ?? []) body.push(h("div.small.bt-plunder", t));
  if (war) body.push(h("div.warn.small", "Attacking declares war."));
  for (const e of P.errors) body.push(h("div.bad.small", e));
  const watch = ctx.prefs.get("watch", "watch");
  return pnl(
    "br",
    h("div.bt-fcbody", body),
    // what follows the attack
    h(
      "div.bt-row.bt-end",
      { style: { marginTop: "6px" } },
      h("span.dim", "Then"),
      btn("Watch", { cls: "sm", on: watch === "watch", title: "Attack, then watch the battle", onclick: () => (ctx.prefs.set("watch", "watch"), render(ctx)) }),
      btn("Report", { cls: "sm", on: watch === "report", title: "Attack, then straight to the report", onclick: () => (ctx.prefs.set("watch", "report"), render(ctx)) }),
    ),
    h(
      "div.bt-row.bt-end",
      { style: { marginTop: "4px" } },
      btn("Cancel", { title: "Back to the map [Esc]", disabled: P.busy, onclick: () => !P.busy && ctx.close() }),
      btn([uiIcon("attack", 16), war ? " Declare war and attack" : " Attack"], {
        cls: "primary",
        key: "attack",
        title: war ? "Declare war and attack [Enter]" : "Attack [Enter]",
        disabled: P.busy || !!P.errors.length || !P.place.size,
        onclick: () => attack(ctx),
      }),
    ),
  );
}

// ---------------------------------------------------------------------------------------------
// Hooks for the screenshot scripts

/** Client coordinates of a field (world) point, through the stage's camera. */
function clientOf(x, y) {
  const r = P.ctx.stage.canvas.getBoundingClientRect();
  const [fx, fy] = P.ctx.stage.toFrame([x, y]);
  return { x: r.left + (fx * r.width) / FRAME_W, y: r.top + (fy * r.height) / FRAME_H };
}

/** Offsets in [-1, 1], from the middle out. */
const SPREAD = [0, -0.2, 0.2, -0.4, 0.4, -0.6, 0.6, -0.8, 0.8];

export const dev = {
  attack() {
    return P.ctx && attack(P.ctx);
  },
  /** A point in client coordinates over fighter `b`'s figure (inside its hit box, the frontmost
   *  figure there, not under a panel), or null when it is not on the board. */
  point(b) {
    const pos = P.pv && posOf(b);
    if (!pos) return null;
    P.figs = scene(performance.now()).figs;
    const [fx, fy] = unitXY(P.ctx.stage.G, P.F[b], pos);
    const box = figBox(P.F[b], fx, fy);
    const cx = (box.x0 + box.x1) / 2;
    const cy = fy - 40;
    for (const v of SPREAD) {
      for (const u of SPREAD) {
        const x = cx + (u * (box.x1 - box.x0)) / 2;
        const y = cy + (v * (box.y1 - box.y0)) / 2;
        if (figUnder(x, y)?.b !== b) continue;
        const c = clientOf(x, y);
        if (document.elementFromPoint(c.x, c.y)?.closest?.(".bt-board")) return c;
      }
    }
    return null;
  },
  /** The formation shown: your side's `[{unit, lane, row}]`. */
  get formation() {
    return P.pv ? [...P.place.entries()].sort((a, b) => a[0] - b[0]).map(([b, p]) => ({ unit: P.F[b].unit, lane: p.lane, row: p.row })) : null;
  },
  /** The attacking squads as the plan lists them (`{squad, number, on}`), and the defenders'. */
  get squads() {
    return P.pv ? (P.pv.squads ?? []).map((s, i) => ({ squad: s.squad, number: s.number, on: i === P.pv.squad })) : null;
  },
  get defSquad() {
    return P.pv?.def_squad ?? null;
  },
  /** Picks the attacking squad of id `id` (the plan is read again). */
  pickSquad(id) {
    const s = (P.pv?.squads ?? []).find((x) => x.squad === id);
    if (s && P.ctx) pickSquad(P.ctx, s);
  },
  get preview() {
    return P.pv;
  },
  /** The assault line shown (`Assault: battle n of m.`), or null. */
  get assault() {
    return document.querySelector("#battle .bt-assault")?.textContent ?? null;
  },
  /** The preview's errors (the engine's reasons it refuses the attack). */
  get errors() {
    return P.errors;
  },
  /** The forecast (null: none). */
  get forecast() {
    return P.fc;
  },
  get busy() {
    return P.busy;
  },
  get ready() {
    return !!P.pv && !P.busy;
  },
};
