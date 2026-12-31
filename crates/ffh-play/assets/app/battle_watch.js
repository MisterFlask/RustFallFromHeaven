// Watching a battle (the formation-battle prototype's replay, phase 6 revision 4): the log played
// on the plan's battlefield one action at a time, staged by battle_snap.js (the owner's pick of
// the battle-feel spike: each action a snap to its contact frame, a held beat, an ease back; the
// shade on crits and kills). An action's event is folded into the state on its contact frame (the
// log gets its line then, under round and pass headers, and the HP bars drop); its deaths and
// escapes show when the pair is back on its cells (the fallen die where they stand, those who
// escape a killing blow leave the field). Play, step, skip to the report, speeds 1x to 8x.
//
// Time: the replay's clock runs at the speed (ms at 1x) and stops while the replay is paused in
// the middle of an action (the action freezes there); between actions it runs on, so a death
// started before a pause plays out. The breathing and the idle strips run on the page's clock.
//
// The frame (the reframing of 2026-12-07): the screen opens on the plan's whole field at 1x and the
// camera moves in over CAM_MS of replay time, before the first action, to WATCH_ZOOM (1.5; 4/3 at a
// city) with the field centred between the side panels and the ticker (battle_stage.js `watchCam`); the log is a
// ticker of its last lines in the bottom left, opened to the whole log by its button (the choice
// kept with the battle preferences). Each side's panel shows its flag and its leader's portrait.

import { h } from "./dom.js";
import { withCalc } from "./calc.js";
import { initialState, applyEvent, leaderReactions, verdictReactions, logLines, viewerSide, resultWords, fates, headOf, uname, ambushBy, sideIdentity, bannerTone, PRESS_ON } from "./battle_log.js";
import { loadArt, loadLeaderFaces, setLeaderFaces, unitXY, cellXY, pic, idlePic, deadPic, faceFlip, animated, keyPoses, unitCard, unitShot, figOf, pixGlyph, GLYPH, btn, add, partsEl, sidePanel, CHUNK, CAM_1X, FRAME_W, FRAME_H, WATCH_ZOOM, WATCH_BAND, watchCam, camLerp } from "./battle_stage.js";
import { Snap, breath, LEAD, zoomLimits } from "./battle_snap.js";
import { darken } from "./banner.js";
import { AMBUSH, LIT, MARKED, ambushAt, crossing, lunge, drawAmbush } from "./battle_ambush.js";

export const NAME = "watch";
/** The zoom the screen is watched at (battle.js `fit` supersamples the canvas for it). */
export const ZOOM = WATCH_ZOOM;

/** The camera's move in at the start (ms of replay time at 1x): the first action waits for it. */
const CAM_MS = 900;

export const SPEEDS = [1, 2, 4, 8];

// `manual`: the clock moves only by `dev.advance` (the clips' frames), not by the page's frames.
const W = { cam: null, camMs: 0, camT0: 0, ctx: null, log: null, faces: [], F: null, me: 0, lines: [], st: null, disp: null, vis: [], fx: [], pend: [], cur: null, i: 0, clock: 0, wall: 0, snap: null, playing: true, stepping: false, speed: 1, done: false, doneAt: 0, autoReport: false, ready: false, anim: null, logEl: null, shown: 0, manual: false };

export async function enter(ctx, log, opts = null) {
  W.ctx = ctx;
  W.ready = false;
  W.log = log;
  W.F = log.fighters;
  W.me = viewerSide(log);
  ctx.stage.me = W.me;
  const [, faces] = await Promise.all([loadArt(log), Promise.all(log.sides.map(loadLeaderFaces))]);
  if (W.log !== log) return;
  W.faces = faces;
  ctx.stage.setBoard(log);
  W.cam = watchCam(ctx.stage.G, !!log.plot?.city);
  if (ctx.stage.zoom !== W.cam.z) {
    ctx.stage.zoom = W.cam.z;
    ctx.refit?.();
  }
  W.camMs = ctx.reduced() ? 0 : CAM_MS;
  W.anim = animated(log.sides);
  W.lines = logLines(log);
  // 1x by default: every combat starts at 1x unless a replay explicitly asks for another speed.
  W.speed = SPEEDS.includes(opts?.speed) ? opts.speed : 1;
  W.snap = new Snap(snapEnv(ctx, log));
  W.clock = 0;
  W.wall = performance.now();
  reset(0);
  W.playing = true;
  renderUI(ctx);
  W.ready = true;
}

export function leave() {
  W.manual = false;
  W.ready = false;
  W.cur = null;
  W.fx = [];
  W.pend = [];
  W.snap?.reset();
}

/** The battle as the snap sees it (battle_snap.js, `Snap`). */
function snapEnv(ctx, log) {
  const sides = log.sides;
  return {
    feet,
    onField: (b) => !!W.st.pos[b],
    large: (b) => !!W.F[b].large,
    side: (b) => W.F[b].side,
    pic: (b, anim, ms, loop) => pic(W.F[b], sides, anim, ms, loop),
    animated: (b) => W.anim(W.F[b]),
    keys: (b) => keyPoses(sides)(W.F[b]),
    card: (b) => (W.F[b] ? unitCard(sides)(W.F[b]) : null),
    shot: (b) => (W.F[b] ? unitShot(sides)(W.F[b]) : null),
    flip: (b) => faceFlip(W.F[b], sides),
    leftArt: (b) => figOf(W.F[b], sides).left,
    bar: (b) => (W.disp.status[b] === "on" ? barOf(b, W.clock) : null),
    reduced: () => ctx.reduced(),
    // the close-up stays clear of the panels: the frame's, under the camera, the bottom ones' top
    // as laid out now (the ticker, or the whole log opened)
    limits: panelLimits,
  };
}

/** Layout is measured once per action, in the view at contact (also when seeking). */
function panelLimits() {
  // On a tall screen the panels sit outside the field and use their own scale.
  if (W.ctx.ui.closest(".bt-stacked")) return zoomLimits(W.cam, WATCH_BAND.bottom, WATCH_BAND.top);
  const field = W.ctx.stage.canvas.getBoundingClientRect();
  const k = field.height / FRAME_H;
  const y = (at) => (at - field.top) / k;
  const panels = (sel) => [...W.ctx.ui.querySelectorAll(sel)].map((el) => el.getBoundingClientRect());
  const low = panels(".bt-bl, .bt-br").map((r) => y(r.top)).filter((t) => t > 0);
  const high = panels(".bt-tl, .bt-tr").map((r) => y(r.bottom) + 6);
  const [bottom, top] = [low.length ? Math.min(...low) : 502, Math.max(84, ...high)];
  if (!W.ctx.ui.closest(".bt-short")) return zoomLimits(W.cam, bottom, top);
  // A phone on its side: the panels stand beside the field, and only the plaque is over its middle.
  const right = (Math.max(...panels(".bt-tl, .bt-bl").map((r) => r.right)) - field.left) / k;
  return zoomLimits(W.cam, bottom, top, { left: right, right: FRAME_W - right, mid: 84 });
}

/** The camera at replay time `now`: from the whole field at 1x to the watch's, eased, over
 *  `CAM_MS` from the start (a battle replayed from a later event is already there). */
function camAt(now) {
  if (!W.cam) return CAM_1X;
  const u = W.camMs > 0 ? Math.max(0, Math.min(1, (now - W.camT0) / W.camMs)) : 1;
  if (u >= 1) return W.cam;
  const e = u < 0.5 ? 4 * u * u * u : 1 - Math.pow(-2 * u + 2, 3) / 2;
  return camLerp(CAM_1X, W.cam, e);
}

/** Back to the state after the first `n` events, at once (no motion). */
function reset(n) {
  W.st = initialState(W.log);
  for (let k = 0; k < n; k++) applyEvent(W.st, W.log.events[k], W.F);
  W.i = n;
  W.disp = { hp: W.st.hp.slice(), status: W.st.status.slice() };
  const long = W.clock - 5000;
  W.vis = W.F.map((_, b) => (W.st.status[b] === "dead" ? { deathAt: long } : W.st.status[b] === "gone" ? { goneAt: long } : {}));
  W.fx = [];
  W.pend = [];
  W.cur = null;
  W.stepping = false;
  W.snap?.reset();
  W.done = n >= W.log.events.length;
  W.doneAt = W.done ? W.wall - 5000 : 0;
  W.autoReport = false;
  W.shown = 0;
  // replayed from a later event: the camera is already in; from the start, it moves in from now
  if (n > 0) W.camMs = 0;
  W.camT0 = W.clock;
}

/** Fighter `b`'s HP bar at replay time `now`: with the HP it showed before its last blow (`was`)
 *  and the ms since that blow landed at the display's pace (`since`), for the stage's delayed
 *  chunk. */
function barOf(b, now) {
  const bar = { hp: W.disp.hp[b], max: W.F[b].max_hp * 100, charms: W.st.charms?.[b] ?? [] };
  const c = W.vis[b].chunk;
  if (c) Object.assign(bar, { was: c.was, since: shown(now - c.at) });
  return bar;
}

/** ms of replay time `ms` as the deaths, escapes and floating words play it: at the replay's
 *  speed up to 2x, no faster (at 4x and 8x they would not read). */
const shown = (ms) => (ms * Math.min(W.speed, 2)) / W.speed;

// ---------------------------------------------------------------------------------------------
// The timeline: each action is staged (battle_snap.js), lands on its contact frame (the event is
// folded in then), shows its fates when the pair is back, and rests

/** Fighter `b`'s feet now (its cell after the knock-backs so far), or, for one not in the line
 *  (a defensive strike from the reserve), behind its side's rear row. */
function feet(b) {
  const f = W.F[b];
  const pos = W.st.pos[b];
  const G = W.ctx.stage.G;
  if (pos) return unitXY(G, f, pos);
  const lanes = G.lanes[f.side];
  return cellXY(G, f.side, (lanes - 1) / 2, 2.6);
}

/** The fall of a unit with no death strip: ms of the white flash, ms when its dissolve ends. */
const DISSOLVE = { flash: 90, end: 700 };

/** Starts the next action at replay time `now`. */
function beginEvent(now) {
  const e = W.log.events[W.i];
  if (!e) return finish(W.wall, true);
  const ambush = e.kind === "Ambush";
  const P = ambush ? { snap: false, impact: AMBUSH.swap, end: AMBUSH.end } : W.snap.begin(e, now, W.i);
  // Return to neutral as the pair breaks contact. Keep a killing blow through the fall.
  const release = now + (P.snap && !P.kill ? P.impact + P.hold : P.end);
  W.cur = { e, release, impact: now + P.impact, fates: now + (P.snap ? P.fates : P.impact), end: now + P.end, applied: false };
  // the two of an ambush, where they stood before it
  if (ambush) W.cur.ambush = { t0: now, pair: e.units.map(feet), by: ambushBy(W.log, e) };
}

/** A word floating up from fighter `b` (an action with no blow: afraid, no target). */
function float(b, text, kind, now) {
  const [x, y] = feet(b);
  W.fx.push({ type: "float", x: x + ((b * 7) % 11) - 5, y: y - 70, text, kind, at: now, dur: 1000 });
}

/** The contact frame: the event folded into the state, the HP shown, the deaths and escapes held
 *  until the pair is back (`W.cur.fates`); the snap draws the numbers. */
function applyImpact(now) {
  const e = W.cur.e;
  const knockFrom = e.knocked && W.st.pos[e.knocked.unit] ? { ...W.st.pos[e.knocked.unit] } : null;
  const swap = e.knocked?.swap;
  const swapFrom = swap != null && W.st.pos[swap] ? { ...W.st.pos[swap] } : null;
  // An ambush's two cross to each other's places.
  if (e.kind === "Ambush" && !W.ctx.reduced()) for (const [b, from] of e.units.map((b, k) => [b, W.cur.ambush.pair[k]])) W.vis[b].cross = { from, at: W.cur.impact };
  applyEvent(W.st, e, W.F);
  W.cur.applied = true;
  W.i++;
  syncFaces(leaderReactions(e, W.F));
  if (e.kind === "Afraid") {
    W.disp.status[e.target] = W.st.status[e.target];
    float(e.target, "afraid", "miss", now);
  }
  for (const x of e.hits ?? []) {
    if (x.miss) continue;
    if (x.withdrew) {
      W.pend.push({ b: x.target, status: "gone", at: W.cur.fates });
      continue;
    }
    if (W.st.hp[x.target] < W.disp.hp[x.target]) W.vis[x.target].chunk = { was: chunkTop(x.target, now), at: now };
    W.disp.hp[x.target] = W.st.hp[x.target];
    if (x.killed) W.pend.push({ b: x.target, status: "dead", at: W.cur.fates });
  }
  if (e.heal) W.disp.hp[e.heal.target] = W.st.hp[e.heal.target];
  // the snap eases a knocked unit it lifted back during the return; one it did not, eases here
  if (e.knocked && knockFrom) W.vis[e.knocked.unit].knock = { from: knockFrom, at: now };
  if (swapFrom) W.vis[swap].knock = { from: swapFrom, at: now };
  // Starvation (docs/SIEGES.md): the units starving in an invested city say so.
  if (e.kind === "Starvation") for (const b of e.units ?? []) float(b, "starving", "miss", now);
  else if (e.charm && !e.hits?.length && !e.heal) {
    // a charm that landed on no one (a warded side)
    if (!e.charmed?.length) float(e.actor, "no effect", "miss", now);
  } else if (e.kind !== "Afraid" && e.kind !== "Ambush" && e.kind !== "Cast" && e.kind !== "ShoreFire" && !e.hits?.length && !e.heal) float(e.actor, e.note === "Held" ? "held back" : e.note === "NoOneHurt" || e.kind === "Heal" ? "no one to heal" : "no target", "miss", now);
  settle(now);
  syncLog();
  syncTop();
}

/** The top of fighter `b`'s HP bar as shown at `now`: its HP, or the top of a chunk still on it
 *  (a blow on a blow: the bar does not jump up). */
function chunkTop(b, now) {
  const hp = W.disp.hp[b];
  const c = W.vis[b].chunk;
  if (!c) return hp;
  const k = Math.max(0, Math.min(1, (shown(now - c.at) - CHUNK.hold) / CHUNK.shrink));
  return Math.max(hp, c.was + (hp - c.was) * k);
}

/** Shows the deaths and escapes that are due at `now`. */
function settle(now) {
  if (!W.pend.length) return;
  const n = W.pend.length;
  W.pend = W.pend.filter((p) => {
    if (p.at > now) return true;
    W.disp.status[p.b] = p.status;
    W.vis[p.b][p.status === "dead" ? "deathAt" : "goneAt"] = p.at;
    return false;
  });
  if (W.pend.length !== n) syncTop();
}

/** The last event has settled (`wall`: the page's time); `auto`: played through (not stepped),
 *  so the report follows. */
function finish(wall, auto) {
  if (W.done) return;
  W.done = true;
  W.doneAt = wall;
  W.autoReport = auto;
  W.playing = false;
  renderControls();
  syncBanner();
}

/** The timeline at replay time `now`. */
function tick(now) {
  settle(now);
  if (!W.cur) {
    // the first action waits for the camera to move in
    if (W.playing && !W.done && (W.i > 0 || now >= W.camT0 + W.camMs)) beginEvent(now);
    return;
  }
  if (!W.cur.applied && now >= W.cur.impact) applyImpact(now);
  settle(now);
  if (W.cur?.applied && now >= W.cur.release) {
    // A neutral flash between fast cuts is distracting. A single step holds the reaction for inspection.
    if (W.speed <= 2 && !W.stepping && W.i < W.log.events.length) syncFaces(["neutral", "neutral"]);
    W.cur.release = Infinity;
  }
  if (W.cur?.applied && now >= W.cur.end) {
    W.cur = null;
    const stepped = W.stepping;
    if (W.stepping) {
      W.playing = false;
      W.stepping = false;
      renderControls();
    }
    if (W.i >= W.log.events.length) finish(W.wall, !stepped);
  }
}

export function frame(ctx, dt, now) {
  if (!W.ready || W.manual) return;
  W.wall = now;
  // paused in the middle of an action, the replay stands still there
  if (W.playing || W.done || !W.cur) W.clock += dt * W.speed;
  tick(W.clock);
  draw(ctx, W.clock, now);
  // played through to the end: the report after a moment
  if (W.done && W.autoReport && now - W.doneAt > 2200 / W.speed + 600) {
    W.autoReport = false;
    ctx.toReport(W.log);
  }
}

// ---------------------------------------------------------------------------------------------
// Drawing

/** The battlefield at replay time `now` (`wall`: the page's time, for the breathing and the idle
 *  strips): the stage's figures, those the snap lifts out drawn by it over the rest. */
function draw(ctx, now, wall) {
  const sides = W.log.sides;
  const G = ctx.stage.G;
  ctx.stage.setCam(camAt(now));
  const reduced = ctx.reduced();
  const figs = [];
  const amb = W.cur?.ambush;
  const lit = amb && ambushAt(now - amb.t0);
  for (const f of W.F) {
    const pos = W.st.pos[f.b];
    if (!pos) continue;
    const status = W.disp.status[f.b];
    const v = W.vis[f.b];
    const animd = W.anim(f);
    let [x, y] = unitXY(G, f, pos);
    if (v.knock) {
      const k = Math.min(1, (now - v.knock.at) / 300);
      if (k < 1) {
        const [x0, y0] = unitXY(G, f, v.knock.from);
        x = x0 + (x - x0) * k;
        y = y0 + (y - y0) * k;
      }
    }
    if (v.cross && now - v.cross.at < AMBUSH.cross) [x, y] = crossing(v.cross.from, [x, y], now - v.cross.at, 1);
    const fig = { b: f.b, x, y, side: f.side, large: f.large, flip: faceFlip(f, sides), alpha: 1, bar: null };
    if (status === "gone") {
      const t = Math.min(1, shown(now - (v.goneAt ?? -1e9)) / 600);
      fig.alpha = 1 - t;
      // away from the enemy, straight out to its side's edge
      fig.dx = (f.side === 0 ? -1 : 1) * 60 * t;
      fig.ring = false;
      if (fig.alpha <= 0) continue;
      fig.pic = idlePic(f, sides, wall, reduced);
      figs.push(fig);
      continue;
    }
    if (status === "dead") {
      const since = shown(now - (v.deathAt ?? -1e9));
      fig.ringAlpha = 0.25;
      if (animd) {
        fig.pic = pic(f, sides, "death", since, false) ?? deadPic(f, sides);
        fig.alpha = since > 1140 ? 0.85 : 1;
      } else {
        // a white flash, then the figure breaks up into blocks blown away from the enemy, then
        // its remains (battle_stage.js)
        fig.pic = pic(f, sides);
        if (since < DISSOLVE.flash) Object.assign(fig, { tint: "#ffffff", tintA: 1 });
        else if (since < DISSOLVE.end) fig.dissolve = (since - DISSOLVE.flash) / (DISSOLVE.end - DISSOLVE.flash);
        else fig.fallen = true;
      }
      figs.push(fig);
      continue;
    }
    if (status === "afraid") {
      fig.pic = idlePic(f, sides, wall, reduced);
      fig.alpha = 0.45;
      fig.ringAlpha = 0.3;
      figs.push(fig);
      continue;
    }
    // lifted out by the snap: the stage keeps its ring, the snap draws the rest
    if (!W.snap.lifts(f.b, now)) {
      fig.pic = idlePic(f, sides, wall, reduced);
      if (!reduced && !fig.pic?.anim) fig.sy = breath(f.b, f.side, wall);
      fig.bar = barOf(f.b, now);
    }
    if (amb) {
      const t = now - amb.t0;
      const by = f.b === W.cur.e.actor;
      if (by || W.cur.e.units.includes(f.b)) {
        const on = by || lit.marks > 0;
        if (on && lit.dim > 0.5) Object.assign(fig, { sel: by ? LIT : MARKED, glow: by ? LIT : MARKED });
        // the ambusher's blow, from its cell
        if (by && !reduced && t >= AMBUSH.strike && t < AMBUSH.swap) {
          fig.pic = pic(f, sides, "strike", t - AMBUSH.strike, false) ?? fig.pic;
          fig.dx = (f.side === 0 ? 1 : -1) * lunge(t);
        }
      } else fig.alpha = 1 - 0.6 * lit.dim;
    }
    figs.push(fig);
  }
  W.fx = W.fx.filter((e) => shown(now - e.at) < e.dur + 60);
  const fx = W.fx.map((e) => ({ ...e, t: shown(now - e.at) / e.dur }));
  ctx.stage.draw({ figs, fx, shake: W.snap.shake(now) });
  W.snap.drawOver(ctx.stage, now, wall);
  if (amb) drawAmbush(ctx.stage, lit, amb.pair, amb.by);
  syncHead();
}

// ---------------------------------------------------------------------------------------------
// The panels

/** A panel; `at`: its place (`tl`, `tr`, `bl`, `br`: the frame's corners). */
const pnl = (at, ...children) => h(`div.bt-pnl.bt-${at}`, ...children);

/** A side's strength bar: its battle colour (battle_stage.js `sideColors`), lighter at the top. */
function barFill(side) {
  const c = W.ctx.stage.cols[side][0];
  return `linear-gradient(${c}, ${darken(c, 0.6)})`;
}

function sideBox(side) {
  const L = W.log;
  const id = sideIdentity(L, side);
  return sidePanel(
    L,
    side,
    { color: W.ctx.stage.cols[side][0], size: 54 },
    h("div.bt-meta-row.small", id.force ? [h("b.bt-force", id.force), h("span.dim", "·")] : null, h(`span.dim#bt-n${side}`)),
    h("div.bt-sbar", h(`i#bt-sb${side}`, { style: { background: barFill(side) } })),
  );
}

/** The log's panel: a ticker of its last lines, or (opened) the whole log in the bottom left's
 *  column; its button switches, and the choice is kept. */
function logPanel() {
  const open = !!W.ctx.prefs.get("logOpen", false);
  const toggle = btn(open ? "Less" : "More", {
    cls: "sm",
    key: "log",
    title: open ? "Show the last lines only [L]" : "Show the whole log [L]",
    onclick: () => toggleLog(),
  });
  return pnl(
    `bl.${open ? "bt-col" : "bt-ticker"}#bt-logpnl`,
    h(
      "div.bt-row",
      h("span.bt-h4", { title: "The number before a line is its unit's speed" }, "Battle log"),
      open ? h("span.dim.small", "the number before a line is its unit's speed") : null,
      h("span", { style: { flex: "1" } }),
      toggle,
    ),
    W.logEl,
  );
}

function toggleLog() {
  W.ctx.prefs.set("logOpen", !W.ctx.prefs.get("logOpen", false));
  document.getElementById("bt-logpnl")?.replaceWith(logPanel());
  scrollLog();
}

function renderUI(ctx) {
  const ui = ctx.ui;
  ui.replaceChildren();
  ctx.ov.replaceChildren();
  // Attacker (0) always on top-left above the left line, Defender (1) always on top-right above the right line.
  add(ui, sideBox(0), sideBox(1));
  add(ui, h("div.bt-pnl.bt-mid.bt-phase#bt-head", { "aria-live": "polite" }));
  W.logEl = h("ol.bt-log#bt-log", { "aria-live": "polite" });
  add(ui, logPanel());
  add(ui, pnl("br", { style: { padding: "6px 12px" } }, h("div#bt-ctl")));
  W.shown = 0;
  syncLog();
  syncTop();
  renderControls();
  syncBanner();
}

function renderControls() {
  const el = document.getElementById("bt-ctl");
  if (!el) return;
  el.replaceChildren();
  add(
    el,
    h(
      "div.bt-row",
      W.done
        ? btn("Replay", { key: "replay", title: "Watch it again", onclick: () => control("replay") })
        : [
            btn(pixGlyph(W.playing ? GLYPH.pause : GLYPH.play, "#fff8e4", 3), { cls: "sq", key: "play", title: W.playing ? "Pause [Space]" : "Play [Space]", onclick: () => control("play") }),
            btn(["Step ", pixGlyph(GLYPH.step, "#fff8e4", 2)], { title: "The next action [→]: one unit acts at a time, the fastest first; its hits land at once", key: "step", onclick: () => control("step") }),
          ],
      // over, and the squad may attack the city again
      pressOn() ? btn(PRESS_ON.label, { key: "press-on", title: PRESS_ON.title, onclick: () => control("press") }) : null,
      btn(W.done ? "Report" : ["Skip ", pixGlyph(GLYPH.skip, "#fff8e4", 2)], { cls: W.done ? "primary" : "", key: "skip", title: "To the report [Esc]", onclick: () => control("skip") }),
    ),
    h(
      "div.bt-row",
      { style: { marginTop: "6px" } },
      h("span.dim", "Speed"),
      SPEEDS.map((s, k) => btn(`${s}×`, { cls: "sm", on: W.speed === s, key: `speed${s}`, title: `[${k + 1}]`, onclick: () => setSpeed(s) })),
    ),
    W.ctx?.queueRow?.(),
  );
}

/** Whether the controls offer Press on: the battle is over, and it was fought from the plan with
 *  a reply that said the squad may attack again. */
const pressOn = () => W.done && !!W.ctx?.pressOn?.(W.log);

function setSpeed(s) {
  W.speed = s;
  renderControls();
}

function control(c) {
  if (c === "play") {
    if (W.done) return;
    W.playing = !W.playing;
    W.stepping = false;
  } else if (c === "step") {
    if (W.done) return;
    W.playing = true;
    W.stepping = true;
  } else if (c === "replay") {
    if (!W.done) return;
    W.camMs = W.ctx.reduced() ? 0 : CAM_MS;
    reset(0);
    W.playing = true;
    renderUI(W.ctx);
    return;
  } else if (c === "skip") {
    W.ctx.toReport(W.log);
    return;
  } else if (c === "press") {
    if (pressOn()) W.ctx.pressOnward();
    return;
  }
  renderControls();
}

export function key(ctx, ev) {
  if (!W.ready) return false;
  if (ev.key === " ") control("play");
  else if (ev.key === "ArrowRight") control("step");
  else if (ev.key === "Escape" || ev.key === "Enter") control("skip");
  else if ("1234".includes(ev.key) && ev.key.length === 1) setSpeed(SPEEDS[Number(ev.key) - 1]);
  else if (ev.key.toLowerCase() === "l" && !ev.ctrlKey && !ev.metaKey && !ev.altKey) toggleLog();
  else if (ev.key.toUpperCase() === PRESS_ON.key && !ev.ctrlKey && !ev.metaKey && !ev.altKey && pressOn()) control("press");
  else return false;
  return true;
}

/** The log's lines up to the events applied so far. */
function syncLog() {
  const el = W.logEl;
  if (!el) return;
  while (W.shown < W.lines.length && W.lines[W.shown].i < W.i) {
    const l = W.lines[W.shown++];
    if (l.head) el.append(h("li.head", l.text));
    else el.append(h("li", l.speed !== null ? h("span.sp", String(l.speed)) : h("span.sp", "·"), partsEl(l.parts)));
  }
  scrollLog();
}

/** The log at its last line. The ticker holds only the entries that fit it whole, so it never
 *  begins in the middle of one. */
function scrollLog() {
  const el = W.logEl;
  const lines = [...el.children];
  for (const li of lines) li.style.display = "";
  if (el.closest(".bt-ticker")) {
    const top = el.scrollHeight - el.clientHeight;
    const cut = lines.filter((li) => li !== el.lastElementChild && li.offsetTop < top - 1);
    for (const li of cut) li.style.display = "none";
  }
  el.scrollTop = el.scrollHeight;
}

const syncFaces = (moods) => setLeaderFaces(W.ctx.ui, W.faces, moods);

/** Each side's standing units (a death or an escape counts once it shows) and their HP. */
function syncTop() {
  for (const side of [0, 1]) {
    const inLine = W.F.filter((f) => f.side === side && W.st.status[f.b] !== "out");
    const up = inLine.filter((f) => W.disp.status[f.b] === "on");
    const max = inLine.reduce((a, f) => a + f.hp_start, 0) || 1;
    const now = up.reduce((a, f) => a + Math.max(0, W.disp.hp[f.b]), 0);
    const n = document.getElementById(`bt-n${side}`);
    if (n) n.textContent = `${up.length} of ${inLine.length} standing`;
    const bar = document.getElementById(`bt-sb${side}`);
    if (bar) bar.style.width = `${Math.round((100 * now) / max)}%`;
  }
}

/** The round and pass of the action under way (a one-round battle's: its pass). */
function syncHead() {
  const el = document.getElementById("bt-head");
  if (!el) return;
  const e = W.cur?.e ?? W.log.events[Math.max(0, W.i - 1)];
  // over: the banner takes the plaque's place
  const t = W.done ? "" : e ? headOf(e, W.log.params) : "";
  if (el.textContent !== t) el.textContent = t;
}

function syncBanner() {
  const has = document.getElementById("bt-banner");
  if (!W.done) return has?.remove();
  if (has) return;
  syncFaces(verdictReactions(W.log.outcome));
  const rw = resultWords(W.log);
  const tone = bannerTone(rw);
  add(W.ctx.ui, h(`div.bt-pnl.bt-banner.bt-ribbon${tone.banner}#bt-banner`, h(`span.bt-ribbonword${tone.word}`, rw.ribbon), withCalc(h("div.small", rw.line), rw.calc)));
}

// ---------------------------------------------------------------------------------------------
// Hooks for the screenshot scripts

export const dev = {
  get manualClock() { return W.manual; },
  pause() {
    W.playing = false;
    renderControls();
  },
  play() {
    W.playing = true;
    renderControls();
  },
  step() {
    control("step");
  },
  skip() {
    control("skip");
  },
  speed(s) {
    setSpeed(s);
  },
  /** The state after the first `n` events, paused there. */
  seek(n) {
    if (!W.ready) return;
    reset(Math.max(0, Math.min(n, W.log.events.length)));
    W.playing = false;
    renderUI(W.ctx);
  },
  /** The state after the first `n` events with the next one staged and `ms` past its contact
   *  frame, paused there (the screenshots' moments); what the snap stages then (`snap()`). */
  freeze(n, ms) {
    if (!W.ready) return null;
    reset(Math.max(0, Math.min(n, W.log.events.length)));
    // the moment framed as watched: the camera already in
    W.camMs = 0;
    renderUI(W.ctx);
    W.playing = true;
    tick(W.clock);
    W.playing = false;
    if (W.cur) {
      W.clock = W.cur.impact + ms;
      tick(W.clock);
    }
    renderControls();
    return this.snap();
  },
  /** What the snap stages now: `{kind, shade, crit, kill, roles: {b: role}, t, hold}` or null. */
  snap() {
    return W.snap?.info(W.clock) ?? null;
  },
  /** The manual clock (the clips' frames): while on, the page's frames neither move the clocks,
   *  nor draw, nor open the report. */
  manual(on) {
    W.manual = !!on;
  },
  /** Moves the clocks `ms` on as a page frame of `ms` would (the replay's paused mid-action, as
   *  `frame`'s), and draws; the state then. */
  advance(ms) {
    if (!W.ready) return this.state();
    W.wall += ms;
    if (W.playing || W.done || !W.cur) W.clock += ms * W.speed;
    tick(W.clock);
    draw(W.ctx, W.clock, W.wall);
    return this.state();
  },
  /** The event index where `pred(e)` first holds, or -1. */
  find(pred) {
    return W.log ? W.log.events.findIndex(pred) : -1;
  },
  state() {
    return { ready: W.ready, i: W.i, n: W.log?.events.length ?? 0, playing: W.playing, speed: W.speed, done: W.done, acting: W.cur ? W.cur.e.actor : null, clock: W.clock };
  },
  get log() {
    return W.log;
  },
  fates: () => (W.log ? fates(W.log, W.st) : null),
  name: (b) => (W.log ? uname(W.log, b, { type: true }) : ""),
  fig: (b) => (W.log ? figOf(W.F[b], W.log.sides) : null),
  LEAD,
};
