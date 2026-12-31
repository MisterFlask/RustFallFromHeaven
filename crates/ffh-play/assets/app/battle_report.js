// The battle report (formation battles, phase 6 revision 4): the battlefield frozen where the
// battle ended (the fallen where they fell, those knocked back where they landed, those who
// escaped gone), whether the plot fell, each side's fallen, escaped and standing, and the whole log.

import { h } from "./dom.js";
import { withCalc } from "./calc.js";
import { finalState, fates, defendersOnTile, resultWords, logLines, viewerSide, uname, hpOf, xpBy, shoreShots, shoreText, oneRound, sideIdentity, bannerTone, verdictReactions, PRESS_ON } from "./battle_log.js";
import { loadArt, loadLeaderFaces, setLeaderFaces, unitXY, pic, idlePic, deadPic, faceFlip, headChip, btn, add, partsEl, hpBar, groundLine, roleBadge, sidePanel } from "./battle_stage.js";
import { SPEEDS } from "./battle_watch.js";

export const NAME = "report";

const R = { ctx: null, log: null, st: null, faces: [], speed: 1, ready: false };

export async function enter(ctx, log) {
  R.ctx = ctx;
  R.ready = false;
  R.log = log;
  R.speed = 1;
  ctx.stage.me = viewerSide(log);
  const [, faces] = await Promise.all([
    loadArt({ fighters: log.fighters, plot: log.plot, from: log.from, sides: log.sides }),
    Promise.all(log.sides.map(loadLeaderFaces)),
  ]);
  if (R.log !== log) return;
  R.faces = faces;
  ctx.stage.setBoard(log);
  ctx.refit?.();
  R.st = finalState(log);
  render(ctx);
  R.ready = true;
}

export function leave() {
  R.ready = false;
}

function setSpeed(ctx, s) {
  R.speed = s;
  render(ctx);
}

export function key(ctx, ev) {
  if (ev.key === "Escape" || ev.key === "Enter") {
    ctx.close();
    return true;
  }
  if (R.ready && "1234".includes(ev.key) && ev.key.length === 1 && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
    setSpeed(ctx, SPEEDS[Number(ev.key) - 1]);
    return true;
  }
  if (R.ready && ev.key.toUpperCase() === PRESS_ON.key && !ev.ctrlKey && !ev.metaKey && !ev.altKey && ctx.pressOn?.(R.log)) {
    ctx.pressOnward();
    return true;
  }
  return false;
}

export function frame(ctx, _dt, now) {
  if (!R.ready) return;
  const L = R.log;
  const sides = L.sides;
  const reduced = ctx.reduced();
  const figs = [];
  for (const f of L.fighters) {
    const pos = R.st.pos[f.b];
    const status = R.st.status[f.b];
    if (!pos || status === "gone") continue;
    const [x, y] = unitXY(ctx.stage.G, f, pos);
    const fig = { b: f.b, x, y, side: f.side, large: f.large, flip: faceFlip(f, sides) };
    if (status === "dead") {
      const dp = deadPic(f, sides);
      Object.assign(fig, dp ? { pic: dp, alpha: 0.85, ringAlpha: 0.25 } : { fallen: true, pic: pic(f, sides), ringAlpha: 0.25 });
    } else if (status === "afraid") Object.assign(fig, { pic: idlePic(f, sides, now, reduced), alpha: 0.45, ringAlpha: 0.3 });
    else Object.assign(fig, { pic: idlePic(f, sides, now, reduced), bar: { hp: R.st.hp[f.b], max: f.max_hp * 100 } });
    figs.push(fig);
  }
  ctx.stage.draw({ figs });
}

/** A panel; `at`: its place (`tl`, `tr`, `bl`, `br`: the frame's corners). */
const pnl = (at, ...children) => h(`div.bt-pnl.bt-${at}`, ...children);

/** Concise unit fate counts for one side ("2 fallen · 3 standing"). */
function countsOf(s) {
  return [`${s.fallen.length} fallen`, s.escaped.length ? `${s.escaped.length} escaped` : null, `${s.standing.length} standing`, s.afraid.length ? `${s.afraid.length} sat out` : null].filter(Boolean).join(" · ");
}

function render(ctx) {
  const ui = ctx.ui;
  ui.replaceChildren();
  ctx.ov.replaceChildren();
  const L = R.log;
  const fs = fates(L, R.st);
  const rw = resultWords(L);
  const tone = bannerTone(rw);
  const where = L.plot?.city?.name;
  const rounds = L.outcome?.rounds ?? Math.max(0, ...L.events.map((e) => e.round ?? 0));
  const att = sideIdentity(L, 0);
  const def = sideIdentity(L, 1);
  // ---- top left: attacker identity & summary (directly above the left line)
  add(
    ui,
    sidePanel(
      L,
      0,
      { color: ctx.stage.cols[0][0], past: true, size: 54 },
      h("div.bt-meta-row.small", att.force ? [h("b.bt-force", att.force), h("span.dim", "·")] : null, h("span.dim", countsOf(fs[0]))),
    ),
  );
  // ---- centre top: the result, place and ground
  const metaParts = [
    h("span", where ? `Battle of ${where}` : `Battle at (${L.plot?.x ?? "?"}, ${L.plot?.y ?? "?"})`),
    oneRound(L.params) ? null : h("span", `${rounds} round${rounds === 1 ? "" : "s"}`),
    groundLine(L.ground, L.plot, L.params),
  ].filter(Boolean);
  const meta = [];
  metaParts.forEach((p, i) => {
    if (i) meta.push(h("span.dim", "·"));
    meta.push(p);
  });
  add(
    ui,
    h(
      `div.bt-pnl.bt-banner.bt-ribbon${tone.banner}`,
      h(`span.bt-ribbonword${tone.word}#bt-result`, { "data-kind": rw.kind }, rw.ribbon),
      withCalc(h("div.small", rw.line), rw.calc),
      h("div.bt-banner-meta.small", meta),
    ),
  );
  // ---- top right: defender identity & summary (directly above the right line)
  add(
    ui,
    sidePanel(
      L,
      1,
      { color: ctx.stage.cols[1][0], past: true, size: 54 },
      h("div.bt-meta-row.small", def.force ? [h("b.bt-force", def.force), h("span.dim", "·")] : null, h("span.dim", countsOf(fs[1]))),
    ),
  );
  // ---- bottom left: the log
  const list = h("ol.bt-log");
  for (const l of logLines(L)) {
    if (l.head) list.append(h("li.head", l.text));
    else list.append(h("li", h("span.sp", l.speed !== null ? String(l.speed) : "·"), partsEl(l.parts)));
  }
  add(ui, pnl("bl.bt-col", h("div.bt-row", h("span.bt-h4", "Battle log"), h("span.dim.small", `${L.events.length} actions`)), list));
  // ---- bottom right: each side's fates and the way on
  add(ui, fatesPanel(ctx, L, fs));
  // the leaders keep the faces the battle ended on
  setLeaderFaces(ui, R.faces, verdictReactions(L.outcome));
}

/** Reconcile the survivors in view with the reserves who still hold the tile. */
function tileResult(L, side) {
  const o = L.outcome ?? {};
  if (o.plot_taken) return h("div.small.bt-tile-out", h("b.goldlt", L.plot?.city ? `${L.plot.city.name} captured.` : "Tile captured."));
  const left = o.defenders_left ?? side.standing.length;
  const holders = defendersOnTile(L, side);
  if (!holders) return h("div.small.bt-tile-out", h("b", `${left} defender${left === 1 ? "" : "s"}`), " remaining on the tile.");
  const group = (ids, label) => {
    const names = ids.map((b) => uname(L, b)).join(", ");
    return h(
      "span.bt-holders",
      { title: names || null },
      ids.slice(0, 2).map((b) => headChip(L.fighters[b], L.sides, { w: 24, h: 22, flip: true })),
      h("span", `${ids.length} ${label}`),
    );
  };
  return h(
    "div.small.bt-tile-out.bt-held",
    h("b.goldlt", `${left} on tile`),
    group(holders.standing, "in line"),
    group(holders.waiting, "waiting"),
  );
}

/** Each side: its role and leader (its force and its counts stand in its panel at the top), the
 *  units of its line, standing, escaped and fallen, with their heads, and the report's navigation buttons pinned below. */
function fatesPanel(ctx, L, fs) {
  const xp = xpBy(L);
  const sideBlock = (side) => {
    const s = fs[side];
    const id = sideIdentity(L, side);
    const chip = (b, kind) => {
      const f = L.fighters[b];
      const title = `${uname(L, b, { type: true })}: ${kind === "fallen" ? "fell" : kind === "escaped" ? "escaped a killing blow and left the field" : kind === "afraid" ? "sat out, afraid" : `${hpOf(R.st.hp[b])} of ${f.max_hp} HP`}${xp[b] ? `, +${xp[b]} XP` : ""}`;
      return h(
        `span.bt-fate.${kind}`,
        { title, "data-b": b },
        headChip(f, L.sides, { w: 26, h: 24, dead: kind === "fallen", flip: side !== 0 }),
        kind === "standing" ? hpBar(hpOf(R.st.hp[b]), f.max_hp, { w: 26 }) : h("span.small", kind === "fallen" ? "fell" : kind === "escaped" ? "↩" : "afraid"),
      );
    };
    // The sea (docs/NAVAL.md 4.7): the side's ships that fired from the coast, with their shots.
    const ships = shoreText(shoreShots(L)[side]);
    return h(
      "div.bt-side",
      h(
        "div.bt-row.wrap.bt-side-head",
        roleBadge(side, { past: true, compact: true }),
        h(`span.bt-h4${id.tone ? `.${id.tone}` : ""}`, id.title),
      ),
      ships ? h("div.small.bt-shore", h("span.dim", "Ships fired from the coast: "), ships) : null,
      h("div.bt-chips", s.standing.map((b) => chip(b, "standing")), s.escaped.map((b) => chip(b, "escaped")), s.afraid.map((b) => chip(b, "afraid")), s.fallen.map((b) => chip(b, "fallen"))),
    );
  };
  const queue = ctx.queueRow?.();
  return pnl(
    "br",
    h("div.bt-fcbody", sideBlock(0), sideBlock(1)),
    h(
      "div.bt-br-foot",
      tileResult(L, fs[1]),
      h(
        "div.bt-row.bt-end.bt-spd-row",
        h("span.dim.small", "Speed"),
        SPEEDS.map((s, k) => btn(`${s}×`, { cls: "sm", on: R.speed === s, key: `speed${s}`, title: `Replay at ${s}× [${k + 1}]`, onclick: () => setSpeed(ctx, s) })),
      ),
      h(
        "div.bt-row.bt-end",
        ctx.pressOn?.(L) ? btn(PRESS_ON.label, { key: "press-on", title: PRESS_ON.title, onclick: () => ctx.pressOnward() }) : null,
        btn("Replay", { key: "replay", title: `Watch it again at ${R.speed}×`, onclick: () => ctx.toWatch(L, { speed: R.speed }) }),
        btn("Continue", { cls: "primary", key: "continue", title: "Back to the map [Enter]", onclick: () => ctx.close() }),
      ),
      queue,
    ),
  );
}

/** Hooks for the screenshot scripts. */
export const dev = {
  get ready() {
    return R.ready;
  },
  get result() {
    return R.log ? resultWords(R.log).kind : null;
  },
  fates: () => (R.log ? fates(R.log, R.st) : null),
  /** Whether the report offers Press on. */
  get pressOn() {
    return !!document.querySelector('#battle .bt-btn[data-k="press-on"]');
  },
};
