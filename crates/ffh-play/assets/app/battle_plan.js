// The battle plan (the formation-battle prototype's set-up, phase 6 revision 4): before an attack,
// both lines on the battlefield as the rules' auto formation arranges them (the grid of one battle
// is never edited by hand), the ground's scenery and its rules in words, a tooltip of what each
// unit is, the pool's other units, the forecast, and Attack. Every number here is the engine's (its
// preview), none is worked out by the client.

import { h, toast } from "./dom.js";
import { uname, ROWS, actionAt, actionText, reachText, specials, oneRound, slotSum, rowsLine, placeOf, slotsUsed, stat, hpOf, tyLabel, assaultLine, sideIdentity } from "./battle_log.js";
import { loadArt, unitXY, figBox, pic, faceFlip, headChip, uiIcon, btn, add, groundLine, roleBadge, sidePanel, FRAME_W, FRAME_H } from "./battle_stage.js";
import { roman } from "./squads.js";

export const NAME = "plan";

// `fc`: the forecast of the plan (null: none); `busy`: the attack is on its way (the plan stays
// open until its battle's screens take over); `visit`: counts the plan's openings and leavings (an
// answer that comes after the plan was left is dropped).
// `squad`: the attacking squad picked (an id; null: the engine's choice, the strongest).
const P = { ctx: null, pv: null, F: null, place: null, def: null, hover: null, fc: null, errors: [], declare: null, busy: false, visit: 0, figs: [], tip: null, summons: [], clicks: 0, squad: null };

const me = 0;

/** `squad`: the attacking squad to plan with (Press on: the one that attacked; null: the engine's
 *  choice). */
export async function enter(ctx, { squad = null } = {}) {
  P.squad = squad;
  return plan(ctx);
}

/** Reads the plan (with the squad picked, `P.squad`) and draws it. */
async function plan(ctx) {
  const visit = ++P.visit;
  P.ctx = ctx;
  P.hover = null;
  P.busy = false;
  P.pv = null;
  P.clicks = 0;
  render(ctx);
  const pv = await ctx.source.preview(P.squad);
  if (visit !== P.visit) return;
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
  ctx.stage.setBoard(pv);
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

/** A squad's name in the plan: "Squad II" (and its body, when the squads are of several), or
 *  "Next battle" for a commissioned army's dealt squad. */
function squadLabel(s, several) {
  const name = s.dealt ? "Next battle" : s.number ? `Squad ${roman(s.number)}` : "Unassigned";
  return several && s.body ? `${name} (${s.body})` : name;
}

/** Picks attacking squad `s` (an entry of the preview's `squads`): the plan is read again. */
function pickSquad(ctx, s) {
  if (P.busy || s.squad === null || s.squad === undefined || s.squad === planSquad()?.squad) return;
  P.squad = s.squad;
  plan(ctx);
}

/** "Fighting: Squad I / Squad II" (the one the plan fights with lit; a click picks another). */
function squadLines(ctx) {
  const pv = P.pv;
  const list = pv.squads ?? [];
  const several = new Set(list.map((s) => s.body)).size > 1;
  const out = [];
  if (list.length === 1 && list[0].dealt) {
    out.push(
      h(
        "div.bt-row.wrap.small.bt-squads",
        { title: "Commissioned army: a fresh battle squad is dealt automatically from your freshest units at each battle." },
        h("span.dim", "Fighting: "),
        h("b", "Next battle"),
        h("span.dim", " (commissioned)"),
      ),
    );
  } else if (list.length) {
    out.push(
      h(
        "div.bt-row.wrap.small.bt-squads",
        h("span.dim", "Fighting: "),
        list.map((s, i) =>
          btn(squadLabel(s, several), {
            cls: "sm",
            on: i === pv.squad,
            key: `squad-${s.squad ?? "none"}`,
            title: i === pv.squad ? "The squad this plan attacks with" : "Attack with this squad",
            disabled: P.busy || list.length < 2,
            onclick: () => pickSquad(ctx, s),
          }),
        ),
      ),
    );
  }
  return out;
}

/** "Assault: battle 2 of 3." (on a city; the rule in its tooltip), or null. */
function assaultEl(pv) {
  const a = assaultLine(pv.assault);
  return a ? h("div.small.bt-assault", { title: a.title }, a.text) : null;
}

/** "Fighting: Squad N" (the defending squad that answers the attack, as the real fight picks it). */
function defSquadLine() {
  const d = P.pv?.def_squad;
  if (!d) return null;
  // (A squad the rules have not numbered yet: units that arrived since their owner's last turn.)
  const named = d.number ? `Squad ${roman(d.number)}` : P.def?.size ? "Unassigned" : null;
  return named ? h("div.bt-row.wrap.small.bt-def-squad", { title: "Of their squads that fought the fewest battles this turn, the one with the best result against yours." }, h("span.dim", "Fighting: "), h("b", named)) : null;
}

// ---------------------------------------------------------------------------------------------
// The board: it shows the lines; the pointer only tells what a unit is

/** Where fighter `b` stands (in its side's line), or null. */
const posOf = (b) => (P.F[b].side === me ? P.place.get(b) : P.def.get(b)) ?? null;

function scene(now) {
  const sides = P.pv.sides;
  const G = P.ctx.stage.G;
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
      pic: pic(f, sides, "idle", now + f.b * 137, true),
      flip: faceFlip(f, sides),
      sel: null,
      glow: P.hover === f.b ? "#ffffff" : null,
      bar: { hp: f.hp_start, max: f.max_hp * 100 },
      odds: per ? `${per.fall_pct}%` : null,
      oddsHot: per && per.fall_pct > 50,
      box: figBox(f, x, y),
    });
  }
  return { figs };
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

/** A click on the board moves nobody (the auto formation arranges the lines); it is counted for the smoke
 *  test, which checks that. */
function onClick() {
  P.clicks++;
}

export function key(ctx, ev) {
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
    h("div.bt-row.wrap", roleBadge(f.side, { past: true, compact: true }), id.leader ? [h(`span.small.${id.tone || "dim"}`, id.leader), h("span.dim.small", "·")] : null, h("b", uname(pv, f.b)), f.level > 1 ? h("span.dim.small", `level ${f.level}`) : null),
    f.large ? h("div.small", "Large") : null,
    h("div.small", h("span.amber", `ATK ${stat(f.a_x100)}`), " · ", h("span.frost", `DEF ${stat(f.dv_x100)}`), f.ma_x100 >= 10 ? ` · MAG ${stat(f.ma_x100)}` : "", ` · MDEF ${stat(f.md_x100)} · ${hpOf(f.hp_start)} of ${f.max_hp} HP · speed ${f.speed}`),
    (f.promotions ?? []).length ? h("div.small.dim", f.promotions.map((p) => tyLabel("PromotionType", p)).join(", ")) : null,
    h("table.bt-rows", h("thead", h("tr", h("th", "Row"), h("th", "Actions"), h("th", "Hits"))), h("tbody", rows)),
    h(
      "ul.bt-notes",
      specials(f, pv.ground, pv.params).map((n) => h("li", n)),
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
    add(ui, h("div.bt-pnl", { style: { left: "540px", top: "360px", width: "200px", textAlign: "center" } }, h("span.dim", "Planning…")));
    return;
  }
  const F = P.F;
  // the pointer's layer over the board (under the panels): tooltips only
  add(ov, h("div.bt-board", { onmousemove: onMove, onmouseleave: () => ((P.hover = null), hideTip()), onclick: onClick }));
  const att = sideIdentity(pv, me);
  const def = sideIdentity(pv, 1 - me);
  const used = slotsUsed(P.place, F);
  const mineIn = F.filter((f) => f.side === me && P.place.has(f.b));
  const mineOut = F.filter((f) => f.side === me && !P.place.has(f.b));
  const theirsIn = F.filter((f) => f.side !== me && P.def.has(f.b));
  const theirsOut = F.filter((f) => f.side !== me && !P.def.has(f.b));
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
      squadLines(ctx),
    ),
  );
  // ---- top centre: battle location and ground rules
  const city = pv.plot?.city?.name;
  add(
    ui,
    h(
      "div.bt-pnl.bt-mid.bt-plan-head",
      h("div.bt-plan-title", uiIcon("attack", 15), city ? ` Attack on ${city}` : ` Battle at (${pv.plot?.x ?? "?"}, ${pv.plot?.y ?? "?"})`),
      groundLine(pv.ground, pv.plot, pv.params),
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
      theirsOut.length
        ? h("div.bt-row.wrap.small.bt-waiting", { title: pv.plot?.city ? "In a city, defenders hold out until none are left" : "Losing the battle pushes them back with the line" }, h("span.dim", `${theirsOut.length} more waiting on the tile`), theirsOut.slice(0, 8).map((f) => tipped(f, headChip(f, pv.sides, { w: 22, h: 22, flip: true }))))
        : null,
    ),
  );
  // ---- bottom left: the pool's other units (what the auto formation left out), the rule
  const benchRows = mineOut.map((f) =>
    tipped(
      f,
      h(
        "div.bt-bench",
        { "data-b": f.b, title: "" },
        headChip(f, pv.sides, { w: 24, h: 22 }),
        h("b.bt-ell", uname(pv, f.b)),
        h("div.small.dim", `${rowsLine(f)}${f.large ? " · large" : ""} · ATK ${stat(f.a_x100)} · DEF ${stat(f.dv_x100)}`),
      ),
    ),
  );
  add(
    ui,
    pnl(
      "bl",
      h("div.bt-row", h("span.bt-h4", "Not in the line"), h("span.dim.small", `${mineIn.length} of ${mineIn.length + mineOut.length} in the line`)),
      benchRows.length ? h("div.bt-benchlist", benchRows) : h("div.dim.small", "Every unit is in the line."),
      h("div.bt-rule"),
      h(
        "div.small.dim",
        planSquad()?.dealt
          ? "One squad attacks, one squad defends. Commissioned armies deal a fresh squad automatically at each battle."
          : "One squad attacks, one squad defends. Your squad stands as its squad board sets it (Squads… in the unit panel, the Armies screen [F5]).",
      ),
    ),
  );
  // ---- bottom right: the forecast, Attack
  add(ui, forecastPanel(ctx, { mineIn, theirsIn, theirsOut }));
}

/** `el` with fighter `f`'s tooltip on hover. */
function tipped(f, el) {
  el.addEventListener("mouseenter", (ev) => showTip(f, ev.clientX, ev.clientY));
  el.addEventListener("mousemove", (ev) => showTip(f, ev.clientX, ev.clientY));
  el.addEventListener("mouseleave", hideTip);
  return el;
}

function forecastPanel(ctx, { mineIn, theirsIn, theirsOut }) {
  const pv = P.pv;
  const fc = P.fc;
  const war = P.declare !== null;
  const pct = (p) => `${Math.round(p / 10)}%`;
  const body = [];
  if (fc) {
    const lost = fc.lost_x100 ?? [0, 0];
    const winPct = Math.max(0, Math.min(100, (fc.attackers_win_permille ?? 0) / 10));
    body.push(
      h("div.bt-row", h("span.bt-h4", "Forecast"), h("span.dim.small", `${fc.runs} simulated battles`)),
      h(
        "div.bt-oddsbar",
        { title: `Win odds: ${Math.round(winPct)}% attacker · ${Math.round(100 - winPct)}% defender` },
        h("span.bt-odds-you", { style: { width: `${winPct.toFixed(1)}%` } }),
        h("span.bt-odds-mid", { "aria-hidden": "true" }),
      ),
      h("div.bt-kv", h("span.dim", "You lose"), h("span", h("b.you", (lost[me] / 100).toFixed(1)), h("span.dim", ` of ${mineIn.length} in the line`))),
      h("div.bt-kv", h("span.dim", "They lose"), h("span", h("b.them", (lost[1 - me] / 100).toFixed(1)), h("span.dim", ` of ${theirsIn.length} in the line`))),
      h("div.bt-kv", h("span.dim", "Their line wiped out"), h("b", pct(fc.line_wiped_permille ?? 0))),
      h(
        "div.bt-kv",
        { title: "A side loses when all its units in the line fall; else when more of its units fall; else when its units lose more HP." },
        h("span.dim", "You win"),
        h(`b${(fc.attackers_win_permille ?? 0) >= 500 ? ".good" : ""}`, pct(fc.attackers_win_permille ?? 0)),
      ),
      h(
        "div.bt-kv",
        {
          title: pv.plot?.city
            ? `The city falls when you win and no defender is left in it.${theirsOut.length ? ` ${theirsOut.length} more of theirs wait in it to form the next line.` : ""}`
            : "The plot falls when you win and every defender left is pushed back off it.",
        },
        h("span.dim", pv.plot?.city ? `${pv.plot.city.name} falls` : "The plot falls"),
        h(`b${(fc.plot_falls_permille ?? 0) >= 500 ? ".good" : ""}`, pct(fc.plot_falls_permille ?? 0)),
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
// Hooks for the screenshot and smoke scripts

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
  /** The clicks the board took (it moves nobody). */
  get clicks() {
    return P.clicks;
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
