// node --test: the watch screen's presentation (app/battle_snap.js, the snap with the shade on
// crits and kills): each action's timing plan by kind (the dash-in, the hit-stop, the held beat),
// its phases and its shake, which actions get the shade, the roles an event stages and where they
// stand (a melee blow across the screen on its target's lane), the pose each unit snaps to (its
// strip's frame, or its sprite leaning), and the close-up of melee crits and kills (which actions,
// about where, moved how far to fit), over hand-made events and the dev fixture's battles.
import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import * as S from "../app/battle_snap.js";
import { KEY_POSES } from "../app/key_poses.js";
import { STRIKE_HIT, ANIMS, figOf, faceFlip, animated, loadArt, idlePic, pic, deadPic, leanTurn, geom, cellXY, fieldArt, gateArt, MISSILES, PORTRAIT_FRAMES, battleLayout, superOf } from "../app/battle_stage.js";
import { FIXTURES } from "../app/battle_fixture.js";
import { WIND, handOf } from "../app/battle_spellfx.js";

const events = Object.values(FIXTURES).flatMap((fx) => fx.logs.flatMap((l) => l.log.events));
const hit = (o = {}) => ({ target: 1, dmg: 1500, ...o });
const ev = (kind, hits, more = {}) => ({ round: 1, pass: 1, actor: 0, kind, target: hits[0]?.target ?? null, hits, ...more });
const HEAL = { round: 1, pass: 1, actor: 0, kind: "Heal", target: 1, hits: [], heal: { target: 1, amount: 900 } };

test("idle-only fighters loop independently of strike and death sets, including tall and variant art", async (t) => {
  const requested = new Set();
  const original = globalThis.Image;
  t.after(() => { globalThis.Image = original; });
  globalThis.Image = class {
    set src(url) {
      requested.add(url.split("/").pop());
      if (url.includes("/anim/")) {
        const png = fs.readFileSync(new URL(url));
        this.width = png.readUInt32BE(16);
        this.height = png.readUInt32BE(20);
      }
      queueMicrotask(() => this.onload());
    }
  };
  const fighters = ["MILITIA", "ACHERON", "OGRE", "OGRE_EMBERS", "WARRIOR"].map((name, b) => ({ unit_type: `UNIT_${name}`, b, side: 0 }));
  await loadArt({ fighters, sides: [] });
  for (const f of fighters) {
    const full = f.unit_type === "UNIT_WARRIOR";
    assert.equal(animated([])(f), full);
    assert.equal(!!deadPic(f, []), full);
    assert.ok(requested.has(`${figOf(f, []).short}_idle.png`));
    assert.equal(requested.has(`${figOf(f, []).short}_strike.png`), full);
    const p = idlePic(f, [], 500, true);
    assert.deepEqual([p.anim, p.sx, p.ax, p.ay], ["idle", 0, 80, f.b === 1 ? 142 : 126]);
    for (const ms of [0, 250, 500, 750, 1000]) {
      assert.equal(idlePic(f, [], ms, false).sx, Math.floor((ms + f.b * 137) / 250) % 4 * 160);
    }
  }
  assert.equal(pic(fighters[4], [], "strike", STRIKE_HIT).sx, 4 * 160);
  assert.ok(!requested.has("warrior_cast.png"), "a formation needs no contact frames");
  await loadArt({ fighters, sides: [], events: [ev("Shoot", [hit()], { note: "Mutation" })] });
  assert.ok(requested.has("warrior_cast.png"));
  assert.ok(requested.has("spines_front.png"));
});

/** The frame of strip `anim` shown `ms` into it. */
function frameOf(anim, ms) {
  let t = ms;
  for (let k = 0; k < ANIMS[anim].length; k++) {
    if (t < ANIMS[anim][k]) return k;
    t -= ANIMS[anim][k];
  }
  return ANIMS[anim].length - 1;
}

test("the timing plan by kind (ms at 1x): a dash-in for melee, a hit-stop by the blow, a held beat, a quarter-second return", () => {
  // a 1500 hit on a 12000 unit: a blow of 0.125
  const plan = (e) => {
    const P = S.planOf(e, null, 12000);
    return [P.impact, P.stop, P.hold, P.ret, P.rest, P.end];
  };
  assert.deepEqual(plan(ev("Strike", [hit()])), [70, 66, 746, 240, 160, 1216]);
  assert.deepEqual(plan(ev("Charge", [hit()])), [70, 66, 746, 240, 160, 1216]);
  assert.deepEqual(plan(ev("Shoot", [hit()])), [20, 53, 673, 240, 160, 1093]);
  // a damage spell winds up first (battle_spellfx.js)
  assert.deepEqual(plan(ev("Spell", [hit(), hit({ target: 2 })])), [460, 53, 673, 240, 160, 1533]);
  assert.deepEqual(plan(ev("Bombard", [hit()])), [20, 53, 813, 240, 160, 1233]);
  assert.deepEqual(plan(ev("Strike", [hit({ crit: true })])), [70, 130, 1180, 280, 160, 1690]);
  assert.deepEqual(plan(ev("Strike", [hit({ crit: true, killed: true })])), [70, 130, 1280, 280, 440, 2070]);
  assert.deepEqual(plan(ev("Strike", [hit({ killed: true })])), [70, 110, 1010, 260, 440, 1780]);
  assert.deepEqual(plan(ev("Strike", [hit({ dmg: 0, miss: true })])), [70, 0, 480, 220, 140, 910]);
  assert.deepEqual(plan(ev("Strike", [hit({ withdrew: true })])), [70, 66, 786, 240, 160, 1256]);
  assert.deepEqual(plan(HEAL), [20, 0, 560, 240, 160, 980]);
  // the stop: 60 + 50 x the blow (x0.8 at range), 130 on a crit, 110 on a kill, none for a miss or a heal
  const P = (e, max = 12000, card = null) => S.planOf(e, card, max);
  assert.equal(P(ev("Strike", [hit({ dmg: 6000 })])).stop, 85);
  assert.equal(P(ev("Shoot", [hit({ dmg: 6000 })])).stop, 68);
  assert.equal(P(ev("Strike", [hit({ dmg: 6000, crit: true })])).stop, 130);
  assert.equal(P(ev("Strike", [hit({ dmg: 6000, killed: true })])).stop, 110);
  // the blow: the damage over the maximum, clamped, 0.3 unknown; none for a miss or a heal
  assert.equal(P(ev("Strike", [hit({ dmg: 3000 })])).hurt, 0.25);
  assert.equal(P(ev("Strike", [hit({ dmg: 30000 })])).hurt, 1);
  assert.equal(P(ev("Strike", [hit()]), null).hurt, 0.3);
  assert.equal(P(ev("Strike", [hit({ dmg: 0, miss: true })])).hurt, 0);
  assert.equal(P(HEAL).hurt, 0);
  // the knock: 5 + 14 x the blow, 5 more on a crit, 4 on a kill
  assert.equal(P(ev("Strike", [hit({ dmg: 6000 })])).kn, 12);
  assert.equal(P(ev("Strike", [hit({ dmg: 6000, crit: true, killed: true })])).kn, 21);
  // a defensive strike is staged as a shot
  assert.equal(S.planOf({ round: 0, pass: 0, kind: "DefStrike", actor: 5, target: 1, hits: [hit()] }).kind, "Shoot");
  // the contact frame comes after the dash-in for melee (a melee miss dashes too), after a still
  // frame for the rest; a unit's own card strikes from its cell, without one
  const K = P(ev("Strike", [hit({ killed: true })]));
  assert.deepEqual([K.impact, K.pre], [S.PRE, S.PRE]);
  assert.deepEqual([P(ev("Shoot", [hit()])).impact, P(ev("Shoot", [hit()])).pre], [S.LEAD, 0]);
  assert.equal(P(ev("Strike", [hit({ dmg: 0, miss: true })])).impact, S.PRE);
  assert.deepEqual([P(ev("Strike", [hit()]), 12000, "hawk").impact, P(ev("Strike", [hit()]), 12000, "hawk").pre], [S.LEAD, 0]);
  // the fates show when the pair is back
  assert.equal(K.fates, K.impact + K.hold + K.ret);
  assert.ok(K.fates < K.end, "a fall gets its rest before the next cut");
  // no blow, no snap: a word floats up
  assert.deepEqual(S.planOf(ev("Strike", [], { note: "NoTarget" })), { snap: false, impact: 120, end: 520 });
  assert.deepEqual(S.planOf({ round: 0, pass: 0, kind: "Afraid", actor: 3, target: 4 }), { snap: false, impact: 300, end: 800 });
});

test("every fixture action holds 0.48 to 1.28 s; a crit or a kill holds longer than the same blow plain", () => {
  for (const e of events) {
    const P = S.planOf(e);
    if (!P.snap) continue;
    assert.ok(P.hold >= 480 && P.hold <= 1280, `hold ${P.hold}`);
    assert.ok(P.stop >= 0 && P.stop <= 130 && P.stop < P.hold, `stop ${P.stop}`);
    assert.equal(P.impact, P.melee ? S.PRE : P.spell ? WIND : S.LEAD);
    assert.equal(P.end, P.impact + P.hold + P.ret + P.rest);
    assert.ok(P.ret >= 220 && P.ret <= 280, "a quarter-second ease back");
    assert.ok(P.shake >= 0 && P.shake <= 10, `shake ${P.shake}`);
    const plain = S.planOf({ ...e, hits: (e.hits ?? []).map((h) => ({ target: h.target, dmg: h.dmg, miss: h.miss })) });
    if (P.crit || P.kill) assert.ok(P.hold > plain.hold, `${e.kind}: ${P.hold} > ${plain.hold}`);
  }
});

test("the shade falls on crits and kills only", () => {
  assert.equal(S.shaded(ev("Strike", [hit()])), false);
  assert.equal(S.shaded(ev("Strike", [hit({ crit: true })])), true);
  assert.equal(S.shaded(ev("Shoot", [hit({ killed: true })])), true);
  // a splash target slain is a kill
  assert.equal(S.shaded(ev("Spell", [hit(), hit({ target: 2, killed: true })])), true);
  assert.equal(S.shaded(ev("Strike", [hit({ dmg: 0, miss: true })])), false);
  assert.equal(S.shaded(ev("Strike", [hit({ withdrew: true })])), false);
  assert.equal(S.shaded(HEAL), false);
  let n = 0;
  for (const e of events) {
    const big = !!e.hits?.some((h) => h.crit || h.killed);
    assert.equal(S.shaded(e), big);
    n += big;
  }
  assert.ok(n > 10 && n < events.length / 2, `the fixtures shade ${n} of ${events.length} actions`);
});

test("the roles an event stages: the actor, the target, the splash", () => {
  const kinds = (e) => Object.fromEntries([...S.rolesOf(e)].map(([b, r]) => [b, `${r.kind}${r.primary ? "*" : ""}`]));
  assert.deepEqual(kinds(ev("Strike", [hit()])), { 0: "melee", 1: "hit*" });
  assert.deepEqual(kinds(ev("Stab", [hit({ killed: true })])), { 0: "melee", 1: "kill*" });
  assert.deepEqual(kinds(ev("Shoot", [hit({ dmg: 0, miss: true })])), { 0: "shoot", 1: "miss*" });
  assert.deepEqual(kinds(ev("Bombard", [hit({ withdrew: true })])), { 0: "bombard", 1: "escape*" });
  assert.deepEqual(kinds(ev("Spell", [hit(), hit({ target: 2 }), hit({ target: 3, killed: true })])), { 0: "spell", 1: "hit*", 2: "hit", 3: "kill" });
  assert.deepEqual(kinds(HEAL), { 0: "healer", 1: "healed*" });
  assert.deepEqual(kinds({ round: 0, pass: 0, kind: "DefStrike", actor: 5, target: 1, hits: [hit()] }), { 5: "shoot", 1: "hit*" });
  const kn = S.rolesOf(ev("Strike", [hit({ crit: true })], { knocked: { unit: 1, from: 0, to: 1 } }));
  assert.equal(kn.get(1).knock, true);
  assert.equal(S.rolesOf(ev("Strike", [], { note: "NoTarget" })).size, 0);
});

test("where they stand: a melee attacker before its target on the target's lane, a shooter on its cell, a miss dodging aside", () => {
  // the attacker on the left two lanes up, the target on the right
  const feet = { 0: { x: 400, y: 200 }, 1: { x: 640, y: 380 }, 2: { x: 700, y: 300, large: true }, 3: { x: 720, y: 330 } };
  const at = (b) => feet[b] ?? null;
  const dist = (p, q) => Math.hypot(p[0] - q[0], p[1] - q[1]);
  const held = (r) => [r.home[0] + r.off[0], r.home[1] + r.off[1]];
  const m = S.stageOf(ev("Strike", [hit()]), at, 1);
  assert.deepEqual(m.dir, [1, 0], "the blow runs straight across");
  const [a, t] = [held(m.roles.get(0)), held(m.roles.get(1))];
  assert.deepEqual(t, [630, 380], "the target steps 10 px toward the attacker");
  assert.deepEqual(a, [630 - 62, 381], "the attacker on the target's lane, sep before it");
  assert.ok(dist(m.roles.get(0).off, [0, 0]) > 10 * dist(m.roles.get(1).off, [0, 0]), "the attacker goes all the way");
  assert.deepEqual(m.path, m.roles.get(0).off, "the dash-in's way is the attacker's slide");
  // toward the left, and a large one further off
  const l = S.stageOf({ ...ev("Strike", [hit({ target: 0 })]), actor: 2 }, at, 1);
  assert.deepEqual(l.dir, [-1, 0]);
  assert.deepEqual(held(l.roles.get(2)), [410 + 92, 201]);
  // a dodge goes aside of the line: up or down the screen
  const d = S.stageOf(ev("Strike", [hit({ dmg: 0, miss: true })]), at, 1);
  const r = d.roles.get(1);
  const along = r.off[0] * d.dir[0] + r.off[1] * d.dir[1];
  const across = Math.abs(-r.off[0] * d.dir[1] + r.off[1] * d.dir[0]);
  assert.ok(across > 15 && across > Math.abs(along), "the dodge goes aside");
  assert.equal(d.sparks.length, 0, "a miss throws no sparks");
  // a shot keeps the true line, its shooter recoiling on its cell, the struck snapping together where they stand
  const s = S.stageOf(ev("Shoot", [hit(), hit({ target: 3 })]), at, 1);
  assert.ok(s.dir[0] > 0 && s.dir[1] > 0.5, "the shot's line runs from the shooter to the target");
  assert.ok(dist(s.roles.get(0).off, [0, 0]) <= 4.01, "the shooter recoils on its cell");
  for (const b of [1, 3]) assert.ok(dist(s.roles.get(b).off, [0, 0]) <= 5.01, "the struck snap together where they stand");
  // a striker off the field (the reserve) is not staged; its shot is, from where it stands
  const reserve = (b) => (b === 9 ? { x: 200, y: 250, field: false } : at(b));
  const off = S.stageOf({ round: 0, pass: 0, kind: "DefStrike", actor: 9, target: 1, hits: [hit()] }, reserve, 1);
  assert.deepEqual([...off.roles.keys()], [1]);
  assert.deepEqual(off.A, [200, 250]);
  // the same action draws the same sparks
  assert.deepEqual(S.stageOf(ev("Strike", [hit({ crit: true })]), at, 7).sparks, S.stageOf(ev("Strike", [hit({ crit: true })]), at, 7).sparks);
});

test("the sparks grow with the blow; the impact frame's burst on crits and kills only", () => {
  const at = (b) => ({ x: [400, 600][b], y: [300, 400][b], max: 12000 });
  assert.equal(S.stageOf(ev("Strike", [hit({ dmg: 0 })]), at, 1).sparks.length, 6);
  assert.equal(S.stageOf(ev("Strike", [hit({ dmg: 6000 })]), at, 1).sparks.length, 11);
  assert.equal(S.stageOf(ev("Strike", [hit({ dmg: 12000, crit: true })]), at, 1).sparks.length, 22);
  // the weight unknown: 0.3
  assert.equal(S.stageOf(ev("Strike", [hit()]), (b) => ({ x: [400, 600][b], y: [300, 400][b] }), 1).sparks.length, 9);
  assert.equal(S.stageOf(ev("Strike", [hit()]), at, 1).burst.length, 0);
  assert.equal(S.stageOf(ev("Strike", [hit({ killed: true })]), at, 1).burst.length, 18);
  assert.equal(S.stageOf(ev("Shoot", [hit({ crit: true })]), at, 1).burst.length, 18);
});

test("the phases: the dash-in before contact, the stop frozen, held on the release's clock, eased back, then gone", () => {
  const P = S.planOf(ev("Strike", [hit({ dmg: 6000 })]), null, 12000);
  assert.equal(S.phaseOf(P, -P.pre - 1), null);
  const d = S.phaseOf(P, -35);
  assert.deepEqual([d.pre, d.u, d.hold], [true, 0.5, false]);
  const s = S.phaseOf(P, 0);
  assert.deepEqual(s, { t: 0, k: 1, q: 0, c: 0, hold: true, te: 0, stop: true });
  assert.deepEqual([S.phaseOf(P, P.stop - 1).stop, S.phaseOf(P, P.stop - 1).te], [true, 0]);
  const r = S.phaseOf(P, P.stop + 40);
  assert.deepEqual([r.stop, r.te, r.k], [false, 40, 1]);
  assert.ok(Math.abs(S.phaseOf(P, P.hold - 1).c - 1) < 0.01, "the creep runs from the release to the hold's end");
  const mid = S.phaseOf(P, P.hold + P.ret / 2);
  assert.ok(!mid.hold && mid.k > 0.4 && mid.k < 0.6);
  assert.equal(S.phaseOf(P, P.hold + P.ret), null);
  // a shot has no dash-in: nothing before its contact frame
  const Sh = S.planOf(ev("Shoot", [hit()]), null, 12000);
  assert.equal(S.phaseOf(Sh, -5), null);
  assert.equal(S.phaseOf(Sh, 0).stop, true);
  // the knock along the blow from the release; a melee attacker follows through
  const struck = { kind: "hit", actor: false };
  assert.equal(S.recoilOf(P, struck, s), 0);
  assert.equal(S.recoilOf(P, struck, d), 0);
  assert.ok(S.recoilOf(P, struck, S.phaseOf(P, P.stop + 300)) > 0.99 * P.kn);
  assert.ok(Math.abs(S.recoilOf(P, { kind: "melee", actor: true }, S.phaseOf(P, P.stop + 300)) - 3) < 0.03);
  assert.equal(S.recoilOf(Sh, { kind: "shoot", actor: true }, S.phaseOf(Sh, Sh.stop + 300)), 0);
  assert.equal(S.recoilOf(P, { kind: "miss", actor: false }, S.phaseOf(P, P.stop + 300)), 0);
});

test("the shake: still through the stop, then along the blow, by the blow, gone within 260 ms", () => {
  const P = S.planOf(ev("Strike", [hit({ dmg: 6000, crit: true })]), null, 12000);
  assert.equal(P.shake, Math.min(10, 2 + 6 * 0.5 + 3));
  assert.equal(S.planOf(ev("Strike", [hit({ dmg: 12000, crit: true, killed: true })]), null, 12000).shake, 10, "at most 10 px");
  assert.equal(S.planOf(ev("Strike", [hit({ dmg: 0 })]), null, 12000).shake, 2);
  const dir = [0.6, 0.8];
  for (let t = 0; t < P.stop; t += 10) assert.equal(S.shakeAt(P, t, dir), null);
  const [x, y] = S.shakeAt(P, P.stop, dir);
  assert.ok(Math.abs(x - P.shake * 0.6) < 1e-9 && Math.abs(y - P.shake * 0.8) < 1e-9, "the first kick is along the blow");
  // mostly along it after: a third as much across at most, dying away
  for (let te = 5; te < 260; te += 15) {
    const v = S.shakeAt(P, P.stop + te, dir);
    const across = Math.abs(-v[0] * dir[1] + v[1] * dir[0]);
    assert.ok(across <= 0.3 * P.shake * Math.exp(-te / 80) + 1e-9);
    assert.ok(Math.hypot(...v) <= 1.05 * P.shake * Math.exp(-te / 80) + 1e-9);
  }
  assert.equal(S.shakeAt(P, P.stop + 260, dir), null);
  // none for a miss or a heal
  assert.equal(S.shakeAt(S.planOf(ev("Strike", [hit({ dmg: 0, miss: true })]), null, 12000), 100, dir), null);
  assert.equal(S.shakeAt(S.planOf(HEAL), 100, dir), null);
});

test("the poses each unit snaps to: its strip's contact frames, else its sprite leaning", () => {
  const ph = (P, t) => S.phaseOf(P, t);
  const P = S.planOf(ev("Strike", [hit()]), null, 12000);
  const melee = { kind: "melee" };
  const target = { kind: "hit", primary: true };
  // an animated striker dashes in on the swing's last frame, holds the blow's from the contact, recovers on the way back
  const dash = S.poseOf(melee, ph(P, -35), true);
  assert.equal(dash.anim, "strike");
  assert.equal(frameOf("strike", dash.ms), frameOf("strike", STRIKE_HIT) - 1);
  assert.equal(dash.clean, true, "the frozen frame drops the blade's smear");
  assert.equal(frameOf("strike", S.poseOf(melee, ph(P, 0), true).ms), frameOf("strike", STRIKE_HIT));
  assert.equal(frameOf("strike", S.poseOf(melee, ph(P, 300), true).ms), frameOf("strike", STRIKE_HIT));
  assert.ok(frameOf("strike", S.poseOf(melee, ph(P, P.hold + P.ret - 1), true).ms) > frameOf("strike", STRIKE_HIT));
  // one without a strip leans forward, a little larger, through the dash-in and the hold, and settles back
  for (const t of [-35, 300]) {
    const lean = S.poseOf(melee, ph(P, t), false);
    assert.equal(lean.anim, null);
    assert.ok(lean.lean > 0.2 && lean.scale > 1.05, `the lean at ${t} ms`);
  }
  const back = S.poseOf(melee, ph(P, P.hold + P.ret - 1), false);
  assert.ok(back.lean < 0.01 && back.scale < 1.01);
  // the struck: its flinch frame, else a lean back; full white through the stop, fading over 110 ms after it
  const fl = S.poseOf(target, ph(P, 0), true);
  assert.equal(fl.anim, "flinch");
  assert.equal(frameOf("flinch", fl.ms), 1);
  assert.deepEqual([fl.tint, fl.tintA], ["#ffffff", 1]);
  const lb = S.poseOf(target, ph(P, 0), false);
  assert.ok(lb.anim === null && lb.lean < -0.15 && lb.tint === "#ffffff");
  assert.ok(S.poseOf(target, ph(P, P.stop + 55), true).tintA < 0.55);
  assert.equal(S.poseOf(target, ph(P, P.stop + 120), true).tintA, 0, "the flash is gone in the hold");
  // the slain keep the recoil through the return, under a red pulse
  const K = S.planOf(ev("Strike", [hit({ killed: true })]), null, 12000);
  const slain = S.poseOf({ kind: "kill", primary: true }, ph(K, K.hold + 100), true);
  assert.equal(frameOf("flinch", slain.ms), 1);
  assert.equal(slain.tint, "#ff3a2a");
  // shooters lean back on their cells; casters and healers glow; a miss leans away
  assert.ok(S.poseOf({ kind: "shoot" }, ph(P, 300), true).lean < 0);
  assert.equal(S.poseOf({ kind: "shoot" }, ph(P, 300), true).anim, null);
  assert.ok(S.poseOf({ kind: "spell" }, ph(P, 300), false, { light: "#9feeff" }).glow === "#9feeff");
  assert.ok(S.poseOf({ kind: "healed", primary: true }, ph(P, 300), false).glow);
  assert.ok(S.poseOf({ kind: "miss", primary: true }, ph(P, 300), true).lean < 0);
  assert.equal(S.poseOf({ kind: "escape", primary: true }, ph(P, 300), true).tint, "#bfe3ff");
});

test("key poses: a unit without strips holds its one attack or hit frame for the whole snap", () => {
  const ph = (P, t) => S.phaseOf(P, t);
  const P = S.planOf(ev("Bombard", [hit()]));
  const keys = new Set(["attack", "hit"]);
  for (const t of [0, 300, P.hold + P.ret - 1]) {
    const a = S.poseOf({ kind: "bombard", actor: true }, ph(P, t), false, null, keys);
    assert.deepEqual([a.anim, a.lean, a.scale], ["attack", 0, 1], `the attack frame at ${t} ms`);
    const h = S.poseOf({ kind: "hit", primary: true }, ph(P, t), false, null, keys);
    assert.deepEqual([h.anim, h.lean], ["hit", 0], `the hit frame at ${t} ms`);
  }
  // the hit frame keeps the white flash on the cut
  assert.equal(S.poseOf({ kind: "hit", primary: true }, ph(P, 0), false, null, keys).tint, "#ffffff");
  // a dodge still leans away; a unit with strips keeps its strips; one with only a hit pose still leans in to shoot
  assert.equal(S.poseOf({ kind: "miss", primary: true }, ph(P, 300), false, null, keys).anim, null);
  assert.equal(S.poseOf({ kind: "hit", primary: true }, ph(P, 300), true, null, keys).anim, "flinch");
  assert.equal(S.poseOf({ kind: "bombard", actor: true }, ph(P, 300), false, null, new Set(["hit"])).anim, null);
});

test("a unit's own card: the battering ram strikes from its cell and keeps melee timing", () => {
  const e = ev("Strike", [hit()]);
  const P = S.planOf(e, "ram");
  // its beat is a strike's, its hit-stop a shot's, from its cell with no dash-in
  const M = S.planOf(e);
  assert.deepEqual([P.melee, P.ranged, P.hold - P.stop, P.card, S.impactOf(P)], [false, true, M.hold - M.stop, "ram", "ram"]);
  assert.deepEqual([P.stop, P.pre, P.impact], [Math.round(M.stop * 0.8), 0, S.LEAD]);
  assert.equal(S.rolesOf(e, "ram").get(0).kind, "shoot", "it stays on its cell");
  const at = (b) => ({ x: [100, 400][b], y: [200, 300][b], large: false });
  const st = S.stageOf(e, at, 1, "ram");
  const a = st.roles.get(0);
  const along = a.off[0] * st.dir[0] + a.off[1] * st.dir[1];
  assert.ok(along > 4 && along < 8, "it drives forward, no lunge across the field");
  assert.equal(st.sparks.length, 0);
  assert.equal(S.poseOf({ kind: "shoot", actor: true }, S.phaseOf(P, 300), false, null, new Set(["attack"])).anim, "attack");
  // without a card a strike stays melee; a heal ignores the card
  assert.equal(S.planOf(e).melee, true);
  assert.equal(S.planOf(HEAL, "ram").card, null);
});

test("a horse archer holds the resolved attack through the approach, impact and return", () => {
  const snap = new S.Snap({
    feet: (b) => [100 + 300 * b, 200], onField: () => true, large: () => false,
    side: (b) => b, bar: () => null, reduced: () => false, shot: () => "arrows",
  });
  const keys = new Set(KEY_POSES.role_human_mounted_untrained);
  // Same horse and rider. A charge grounded by terrain or a city comes through as Strike.
  for (const [kind, pose, card] of [
    ["Charge", "charge", null], ["Strike", "melee", null], ["Stab", "melee", null],
    ["Shoot", "attack", "arrows"], ["DefStrike", "attack", "arrows"],
    ["Spell", "cast", "spell_fire"], ["Cast", "cast", "spell_fire"],
  ]) {
    const P = snap.begin(ev(kind, [hit({ miss: true })], { fx: "fire" }), 0, 1);
    assert.equal(S.impactOf(P), card, kind);
    const actor = snap.cur.roles.get(0);
    for (const t of [P.pre ? -1 : 0, 0, P.hold - 1, P.hold + P.ret - 1]) {
      const phase = snap.phase(t + P.impact);
      const held = S.poseOf(actor, phase, false, null, keys);
      assert.deepEqual([held.anim, held.lean, held.scale], [pose, 0, 1], kind);
      assert.equal(S.poseOf(actor, phase, false, null, new Set(["attack"])).anim, "attack");
    }
    const target = snap.cur.roles.get(1);
    assert.equal(S.poseOf(target, snap.phase(P.impact), false, null, keys).anim, "dodge");
  }
});

test("self-targeting magic keeps the caster's gesture as well as the target's glow", () => {
  const heal = { ...HEAL, target: 0, heal: { target: 0, amount: 800 } };
  const ward = ev("Spell", [], { charm: { enemy: false }, charmed: [0, 1] });
  const keys = new Set(KEY_POSES.role_human_healer_physician);
  for (const [e, kind, anim] of [[heal, "healed", "attack"], [ward, "charmed", "cast"], [{ ...heal, note: "Recovery" }, "healed", null]]) {
    const r = S.rolesOf(e).get(0);
    const p = S.poseOf(r, S.phaseOf(S.planOf(e), 50), false, null, keys);
    assert.deepEqual([r.kind, r.actor, p.anim], [kind, false, anim]);
    assert.ok(p.glow);
  }
  assert.equal(S.rolesOf(ward).get(1).action, undefined);
  // The caster faces the enemy even if the first friendly target stands behind it.
  assert.deepEqual(handOf([100, 100], 0), [143, 40]);
  assert.deepEqual(handOf([100, 100], 1), [57, 40]);
});

test("a spell, a mutation and a melee strike each supersede the shooter's usual projectile", () => {
  const ranger = figOf({ side: 0, unit_type: "UNIT_RANGER" }, null);
  assert.deepEqual([ranger.card, ranger.shot], [null, "hawk"]);
  assert.equal(S.planOf(ev("Strike", [hit()]), ranger.card).melee, true);
  const spell = S.planOf(ev("Spell", [hit()], { fx: "frost" }), "ram");
  assert.deepEqual([spell.pre, spell.card, S.impactOf(spell)], [WIND, null, "spell_frost"]);
  const e = ev("Shoot", [hit()], { note: "Mutation" });
  const P = S.planOf(e, "arrows");
  assert.equal(S.impactOf(P), "spines");
  const actor = S.rolesOf(e, "arrows").get(0);
  const keys = new Set(KEY_POSES.role_human_adept_untrained);
  assert.equal(S.poseOf(actor, S.phaseOf(P, 0), false, null, keys).anim, "shoot");
});

test("captions: the attack's name over the field for all but a plain strike or shot", () => {
  assert.equal(S.captionOf(ev("Spell", [hit()])), "Magic bolt");
  assert.equal(S.captionOf(ev("Charge", [hit()])), "Charge");
  assert.equal(S.captionOf(ev("Bombard", [hit()])), "Bombard");
  assert.equal(S.captionOf(ev("Stab", [hit()])), "Stab");
  for (const k of ["Strike", "Shoot", "DefStrike"]) assert.equal(S.captionOf(ev(k, [hit()])), null, k);
  // a charm's name is over the units it lands on instead
  assert.equal(S.captionOf(ev("Spell", [], { charm: { enemy: false }, charmed: [1] })), null);
});

test("ranged cards: a unit's shots and bombards land as its card, its other blows as usual; a spell lands as its look's", () => {
  assert.equal(figOf({ side: 0, unit_type: "UNIT_LONGBOWMAN" }, null).shot, "arrows");
  assert.equal(figOf({ side: 0, unit_type: "UNIT_JAVELIN_THROWER" }, null).shot, "javelin");
  assert.equal(figOf({ side: 0, unit_type: "UNIT_CANNON" }, null).shot, "cannonshot");
  assert.equal(figOf({ side: 0, unit_type: "UNIT_SLINGER" }, null).shot, "sling");
  assert.equal(figOf({ side: 0, unit_type: "UNIT_ARQUEBUS" }, null).shot, "musket");
  // the battering ram strikes as a melee unit: its every blow is its card, even on a miss
  assert.deepEqual([figOf({ side: 0, unit_type: "UNIT_BATTERING_RAM" }, null).card, figOf({ side: 0, unit_type: "UNIT_BATTERING_RAM" }, null).shot], ["ram", null]);
  assert.equal(figOf({ side: 0, unit_type: "UNIT_CATAPULT" }, null).shot, null, "the catapult keeps the rubble");
  const env = { feet: (b) => [100 + 300 * b, 200], onField: () => true, large: () => false, side: (b) => b, bar: () => null, reduced: () => false, card: () => null, shot: () => "arrows" };
  const snap = new S.Snap(env);
  assert.equal(S.impactOf(snap.begin(ev("Shoot", [hit()]), 0, 0)), "arrows");
  assert.equal(snap.cur.caption, null);
  // a horse archer's charge is still a charge
  const P = snap.begin(ev("Charge", [hit()]), 0, 1);
  assert.deepEqual([P.melee, S.impactOf(P), snap.cur.caption], [true, null, "Charge"]);
  // a spell's card is its look's (battle_stage.js SPELL_CARDS), drawn in place; the magic bolt looks arcane; a look without one has none
  assert.equal(S.impactOf(S.planOf(ev("Spell", [hit()], { fx: "fire" }))), "spell_fire");
  assert.equal(S.impactOf(S.planOf(ev("Spell", [hit()]))), "spell_arcane");
  assert.equal(S.impactOf(S.planOf(ev("Spell", [hit()], { fx: "chaos" }))), null);
});

test("impact cards: a bombard lands as the rubble card, with no streak, flare or sparks; a splash's larger, over the group", () => {
  assert.equal(S.impactOf(S.planOf(ev("Bombard", [hit()]))), "rubble");
  assert.equal(S.impactOf(S.planOf(ev("Bombard", [hit({ dmg: 0, miss: true })]))), "rubble", "a miss lands beside the dodge");
  for (const k of ["Shoot", "Strike"]) assert.equal(S.impactOf(S.planOf(ev(k, [hit()]))), null, `${k} has no card`);
  const at = (b) => ({ x: [100, 400, 460][b], y: [200, 300, 340][b], large: false });
  const st = S.stageOf(ev("Bombard", [hit(), hit({ target: 2 })]), at, 1);
  // the siege engine lunges toward its target (a shooter recoils)
  const a = st.roles.get(0);
  assert.ok(a.off[0] * st.dir[0] + a.off[1] * st.dir[1] > 9, "the bombard lunges");
  // the card is the blow: no sparks
  assert.equal(st.sparks.length, 0);
  assert.deepEqual([S.cardScale([[0, 0]]), S.cardScale([[0, 0], [100, 30]]), S.cardScale([[0, 0], [90, 30], [190, 0]])], [1, 2, 3]);
});

test("a lean follows the way the figure faces as drawn: a dodge and a shooter's recoil tip away from the enemy, the Champion's too", () => {
  // the Champion's art faces left, the others' right: it is mirrored on the other side, and so
  // must its lean's rotation be
  const G = geom([3, 3]);
  const ph = S.phaseOf(S.planOf(ev("Strike", [hit({ dmg: 0, miss: true })])), 300);
  for (const unit_type of ["UNIT_CHAMPION", "UNIT_SWORDSMAN"]) {
    for (const side of [0, 1]) {
      const f = { side, unit_type };
      // the figure on its side's front row, the enemy's front row across from it
      const [x] = cellXY(G, side, 1, 0);
      const [ex] = cellXY(G, 1 - side, 1, 0);
      const away = Math.sign(x - ex);
      // the way the head tips on screen (a + rotation is clockwise: the head goes right)
      const tip = (lean) => Math.sign(Math.sin(leanTurn(lean, faceFlip(f, null), figOf(f, null).left)));
      const who = `${unit_type} on side ${side}`;
      assert.equal(tip(S.poseOf({ kind: "miss", primary: true }, ph, true).lean), away, `${who} dodges away`);
      assert.equal(tip(S.poseOf({ kind: "escape", primary: true }, ph, true).lean), away, `${who} escapes away`);
      assert.equal(tip(S.poseOf({ kind: "shoot" }, ph, true).lean), away, `${who} recoils away`);
      assert.equal(tip(S.poseOf({ kind: "melee" }, ph, false).lean), -away, `${who} leans into its blow`);
      assert.equal(tip(S.poseOf({ kind: "hit", primary: true }, ph, false).lean), away, `${who} reels back`);
    }
  }
  assert.equal(figOf({ side: 0, unit_type: "UNIT_CHAMPION" }, null).left, true, "the Champion's art faces left");
});

test("the close-up: melee crits and kills only, never under reduced motion", () => {
  const up = (e, card = null, reduced = false) => S.closeUp(S.planOf(e, card), reduced);
  assert.equal(up(ev("Strike", [hit({ crit: true })])), true);
  assert.equal(up(ev("Charge", [hit({ killed: true })])), true);
  assert.equal(up(ev("Stab", [hit({ crit: true, killed: true })])), true);
  assert.equal(up(ev("Strike", [hit()])), false, "a plain strike");
  assert.equal(up(ev("Strike", [hit({ dmg: 0, miss: true })])), false, "a miss");
  assert.equal(up(ev("Shoot", [hit({ crit: true, killed: true })])), false, "a shot");
  assert.equal(up(ev("Spell", [hit(), hit({ target: 2, killed: true })])), false, "a spell");
  assert.equal(up(ev("Bombard", [hit({ killed: true })])), false, "an impact card");
  assert.equal(up(ev("Strike", [hit({ crit: true })]), "hawk"), false, "a unit's own card");
  assert.equal(up(HEAL), false);
  assert.equal(up(ev("Strike", [hit({ crit: true })]), null, true), false, "reduced motion");
  // over the fixtures: exactly the melee actions with the shade
  let n = 0;
  for (const e of events) {
    const P = S.planOf(e);
    assert.equal(S.closeUp(P), !!(P.snap && P.melee && P.shade));
    n += S.closeUp(P);
  }
  assert.ok(n > 5, `the fixtures have ${n} close-ups`);
});

test("the close-up's fit: about the midpoint of the pair's feet, moved only to keep it clear of the panels and the sides", () => {
  const stage = (feet, e = ev("Strike", [hit({ crit: true })])) => S.stageOf(e, (b) => feet[b] ?? null, 1);
  const held = (r) => [r.home[0] + r.off[0], r.home[1] + r.off[1]];
  // where the hold leaves a figure: its creep and its knock
  const last = (st, r) => {
    const kn = S.recoilOf(st.P, r, S.phaseOf(st.P, st.P.hold - 1));
    return [held(r)[0] + r.creep[0] + st.dir[0] * kn, held(r)[1] + r.creep[1] + st.dir[1] * kn];
  };
  // the pair's feet under Z, held and at the hold's end (the actor `a`, the struck `t`)
  const figs = (st, Z, a = 0, t = 1) => [a, t].flatMap((b) => {
    const r = st.roles.get(b);
    return [held(r), last(st, r)].map((p) => ({ r, p: S.zmap(Z, p) }));
  });
  const top = (st, Z, a, t) => Math.min(...figs(st, Z, a, t).map(({ r, p }) => p[1] - 2 * (r.large ? S.ZOOM.HL : S.ZOOM.H)));
  // in the middle of the field: in place, about the midpoint of the held feet
  const mid = stage({ 0: { x: 400, y: 380 }, 1: { x: 640, y: 380 } });
  const Z = S.zoomOf(mid);
  assert.deepEqual(Z, { ax: 599, ay: 381, ox: 0, oy: 0 });
  assert.deepEqual(S.zmap(Z, [599, 381]), [599, 381], "the anchor stays put");
  assert.deepEqual(S.zmap(Z, [630, 380]), [661, 379], "the rest doubles its distance from it");
  assert.equal(S.zoomOf(mid, true), null, "none under reduced motion");
  assert.equal(S.zoomOf(stage({ 0: { x: 400, y: 380 }, 1: { x: 640, y: 380 } }, ev("Strike", [hit()]))), null, "none on a plain blow");
  // the top lane: down until the taller head is at TOP
  const hi = stage({ 0: { x: 400, y: 220 }, 1: { x: 640, y: 220 } });
  const Zh = S.zoomOf(hi);
  assert.ok(Zh.oy > 0 && Zh.ox === 0);
  assert.ok(top(hi, Zh) >= S.ZOOM.TOP && top(hi, Zh) < S.ZOOM.TOP + 1);
  // a large attacker reaches higher: further down
  const big = stage({ 0: { x: 400, y: 220, large: true }, 1: { x: 640, y: 220 } });
  const Zb = S.zoomOf(big);
  assert.ok(top(big, Zb) >= S.ZOOM.TOP && top(big, Zb) < S.ZOOM.TOP + 1);
  assert.ok(Zb.oy > Zh.oy);
  // a target by the right edge: in from the side, the knock included
  const edge = stage({ 0: { x: 900, y: 380 }, 1: { x: 1180, y: 380 } });
  const Ze = S.zoomOf(edge);
  const right = Math.max(...figs(edge, Ze).map(({ p }) => p[0] + 2 * S.ZOOM.HW));
  assert.ok(Ze.ox < 0 && right <= S.ZOOM.X1 && right > S.ZOOM.X1 - 1, `right edge ${right}`);
  const ledge = stage({ 0: { x: 380, y: 380 }, 1: { x: 90, y: 380 } });
  const Zl = S.zoomOf(ledge);
  const left = Math.min(...figs(ledge, Zl).map(({ p }) => p[0] - 2 * S.ZOOM.HW));
  assert.ok(Zl.ox > 0 && left >= S.ZOOM.X0 && left < S.ZOOM.X0 + 1, `left edge ${left}`);
  // the bottom lane over a bottom panel: up until the bars clear it; between the panels, in place
  const low = stage({ 0: { x: 140, y: 482 }, 1: { x: 300, y: 482 } });
  const Zd = S.zoomOf(low);
  const bottom = Math.max(...figs(low, Zd).map(({ p }) => p[1] + S.ZOOM.BAR));
  assert.ok(Zd.oy < 0 && bottom <= S.ZOOM.LOW - 4, `bars down to ${bottom}`);
  assert.equal(S.zoomOf(stage({ 0: { x: 520, y: 482 }, 1: { x: 700, y: 482 } })).oy, 0);
  // the fixtures' close-ups, their units set about the field: inside the sides, the heads at TOP or lower
  const hw = (r) => 2 * (r.large ? S.ZOOM.HWL : S.ZOOM.HW);
  for (const e of events) {
    const P = S.planOf(e);
    if (!S.closeUp(P)) continue;
    const feet = {};
    for (const b of [e.actor, ...e.hits.map((h) => h.target)]) feet[b] = { x: 300 + ((b * 97) % 700), y: 220 + ((b * 53) % 260) };
    const st = S.stageOf(e, (b) => feet[b], 1);
    const Zf = S.zoomOf(st);
    const [a, t] = [e.actor, e.hits[0].target];
    assert.ok(figs(st, Zf, a, t).every(({ r, p }) => p[0] - hw(r) >= S.ZOOM.X0 && p[0] + hw(r) <= S.ZOOM.X1));
    assert.ok(top(st, Zf, a, t) >= S.ZOOM.TOP);
  }
});

test("a dodge cuts to a separate held drawing, while an actual hit keeps the flinch", () => {
  const keys = new Set(["attack", "hit", "dodge"]);
  const at = (b) => ({ x: b ? 790 : 400, y: b ? 300 : 480 });
  for (const [kind, card] of [["Strike", null], ["Shoot", "arrows"]]) {
    const st = S.stageOf(ev(kind, [hit({ miss: true, dmg: 0 })]), at, 7, card);
    const r = st.roles.get(1);
    const snap = new S.Snap({});
    snap.cur = st;
    assert.equal(r.kind, "miss");
    assert.ok(Math.hypot(...r.off) >= (card ? 46 : 32));
    assert.equal(st.sparks.length, 0);
    for (const t of [0, 150, st.P.hold - 1]) {
      const ph = S.phaseOf(st.P, t);
      for (const strips of [false, true]) {
        const p = S.poseOf(r, ph, strips, null, keys);
        assert.deepEqual([p.anim, p.lean, p.tint, p.ms], ["dodge", 0, null, 0]);
      }
      assert.deepEqual(snap.heldAt(r, ph, true), r.home.map((x, i) => x + r.off[i]));
      if (card) assert.deepEqual(snap.impactsAt(ph)[0].feet, r.home, "the shot misses the sidestep");
    }
    const real = S.stageOf(ev(kind, [hit()]), at, 7, card);
    snap.cur = real;
    for (const t of [0, real.P.stop + 75, real.P.hold - 1]) {
      const ph = S.phaseOf(real.P, t);
      const victim = real.roles.get(1);
      assert.equal(S.poseOf(victim, ph, false, null, keys).anim, "hit");
      assert.equal(S.poseOf(victim, ph, true, null, keys).anim, "flinch");
      assert.equal(S.poseOf(real.roles.get(0), ph, false, null, keys).anim, "attack");
      if (card) assert.deepEqual(snap.impactsAt(ph), [{ feet: snap.heldAt(victim, ph, true), scale: 1 }]);
    }
  }
});

test("a dodge at the top or bottom steps away from the panel on either side", () => {
  const L = S.zoomLimits(null, 570, 110);
  for (const right of [true, false]) {
    for (const y of [245, 550]) {
      const at = (b) => ({ x: right === !!b ? 1000 : 280, y });
      for (let seed = 0; seed < 10; seed++) {
        const st = S.stageOf(ev("Shoot", [hit({ miss: true, dmg: 0 })]), at, seed, "arrows", L);
        assert.equal(st.roles.get(1).off[1], y === 245 ? 37 : -37);
      }
    }
  }
});

test("a volley or a piercing bolt marks every target, a blast covers the group", () => {
  const snap = new S.Snap({});
  const at = (b) => ({ x: b ? 690 + b * 90 : 300, y: 400 });
  for (const [kind, card] of [["Shoot", "arrows"], ["Bombard", "bolt"], ["Bombard", "rubble"]]) {
    const st = S.stageOf(ev(kind, [hit(), hit({ target: 2, miss: true, dmg: 0 }), hit({ target: 3 })]), at, 30, card);
    snap.cur = st;
    const ph = S.phaseOf(st.P, st.P.stop + 80);
    const marks = snap.impactsAt(ph);
    if (card === "rubble") {
      assert.deepEqual(marks.map((m) => m.scale), [3]);
    } else {
      const pos = (b) => snap.heldAt(st.roles.get(b), ph, true);
      assert.deepEqual(marks.map((m) => m.feet), [pos(1), st.roles.get(2).home, pos(3)]);
      assert.ok(marks.every((m) => m.scale === 1));
    }
  }
});

// The Clan's goblins without a drawing of their own fight in another's.
const BORROWED = {
  goblin_slinger: "goblin_scorpion_clan", goblin_brawler: "goblin", goblin_archer: "archer_scorpion_clan",
  goblin_chariot: "chariot_scorpion_clan",
};

test("the base and card rosters have a complete set of formation frames and projectiles", () => {
  const data = new URL("../../../../data/json/", import.meta.url);
  const read = (file) => JSON.parse(fs.readFileSync(new URL(file, data), "utf8").replace(/^\s*\/\/.*$/gm, ""));
  const cards = fs.readdirSync(new URL("cards/", data)).filter((f) => f.endsWith(".jsonc"));
  const roster = [...read("units.jsonc"), ...cards.flatMap((f) => read("cards/" + f).units ?? [])];
  const art = (file) => assert.ok(fs.existsSync(new URL("../app/" + file + ".png", import.meta.url)), file);
  for (const { type, engage_rows, engage_first_pass } of roster) {
    if (!engage_rows || !type.startsWith("UNIT_")) continue; // equipment, ships and non-fighters
    const f = figOf({ side: 0, unit_type: type }, null);
    const name = type.slice(5).toLowerCase();
    assert.equal(f.short, BORROWED[name] ?? name, type);
    art("iso/" + f.key);
    for (const pose of ["attack", "hit", "dodge"]) {
      if (f.anim && pose !== "dodge") {
        art("anim/" + f.anim + (pose === "attack" ? "_strike" : "_flinch"));
      } else {
        assert.ok(f.poses.has(pose), type + " " + pose);
        art("pose/" + f.short + "_" + pose);
      }
    }
    for (const row of [...engage_rows, engage_first_pass]) {
      if (row?.action !== "SHOOT" && row?.action !== "BOMBARD") continue;
      const kind = row.action === "SHOOT" ? "Shoot" : "Bombard";
      const effect = S.impactOf(S.planOf(ev(kind, [hit()]), f.card ?? f.shot));
      assert.ok(effect, type + " " + kind);
      art("fx/" + effect + "_front");
    }
  }
});

test("portrait centres and spans belong to their standing art", () => {
  for (const [unit, [x, y, span]] of Object.entries(PORTRAIT_FRAMES)) {
    const png = fs.readFileSync(new URL(`../app/iso/unit_${unit}.png`, import.meta.url));
    const w = png.readUInt32BE(16);
    const h = png.readUInt32BE(20);
    assert.ok(x >= 0 && x < w && y >= 0 && y < h && span > 0 && span <= Math.min(w, h), unit);
  }
});

test("directional missiles face the victim from either side, including the left-facing javelin", () => {
  const snap = new S.Snap({ reduced: () => true });
  const im = { width: 80, height: 92 };
  for (const dx of [-1, 1]) {
    snap.cur = { dir: [dx, 0] };
    for (const card of ["arrows", "javelin", ...MISSILES]) {
      let flip = false;
      const g = { save() {}, restore() {}, translate() {}, scale(x) { flip = x < 0; }, drawImage() {} };
      snap.drawProjectile(g, { t: 0, hold: true }, "front", card, im, { feet: [500, 400], scale: 1 });
      assert.equal(flip, card === "javelin" ? dx > 0 : dx < 0);
    }
  }
});

test("each declared pose has a packed frame and each single-layer missile has a foreground", () => {
  for (const [unit, poses] of Object.entries(KEY_POSES)) {
    for (const pose of poses) {
      const file = `../app/pose/${unit}_${pose}.png`;
      const pic = fs.readFileSync(new URL(file, import.meta.url));
      const width = pic.readUInt32BE(16), height = pic.readUInt32BE(20);
      assert.deepEqual([pic[24], pic[25]], [8, 6], file); // RGBA
      // The feet stay at the bottom centre, including on larger action frames.
      assert.ok(width >= 160 && width % 2 === 0 && height >= 128, file);
      // Basium spreads his wings in the dodge.
      if (pose === "dodge") assert.deepEqual([width, height], [unit === "basium" ? 192 : 160, 128], file);
    }
  }
  for (const key of MISSILES) assert.ok(fs.existsSync(new URL(`../app/fx/${key}_front.png`, import.meta.url)), key);
  for (const f of Object.values(FIXTURES).flatMap((fx) => fx.logs.flatMap(({ log }) => log.fighters))) {
    assert.ok(figOf(f, null).poses.has("dodge"), String(f.unit_type));
  }
  for (const [unit, key] of [["SCOUT", "knives"], ["MYCONID", "spores"], ["BEASTMASTER", "hawk"], ["FROSTLING", "icespear"]]) {
    assert.equal(figOf({ side: 1, unit_type: `UNIT_${unit}` }, null).shot, key);
  }
});

test("the two halves of the field choose their art independently, missing and naval terrain keep their tiles", () => {
  for (const [terrain, key] of [["GRASS", "meadow"], ["PLAINS", "straw"], ["TUNDRA", "frost"], ["BROKEN_LANDS", "ash"]]) {
    assert.equal(fieldArt(`TERRAIN_${terrain}`), `field_${key}`);
    assert.ok(fs.existsSync(new URL(`../app/fx/field_${key}.webp`, import.meta.url)));
  }
  assert.equal(fieldArt("TERRAIN_GRASS", { name: "Strages" }), "field_ruins");
  for (const terrain of ["TERRAIN_COAST", "TERRAIN_OCEAN", -1, null]) assert.equal(fieldArt(terrain), null);
});

test("a siege shows the city owner's public gate, including civilizations founded by cards", () => {
  const data = new URL("../../../../data/json/", import.meta.url);
  const read = (file) => JSON.parse(fs.readFileSync(new URL(file, data), "utf8").replace(/^\s*\/\/.*$/gm, ""));
  const cards = fs.readdirSync(new URL("cards/", data)).filter((f) => f.endsWith(".jsonc"));
  const civs = [...read("civilizations.jsonc"), ...cards.flatMap((f) => read("cards/" + f).civilizations ?? [])];
  const plot = { city: { owner: 7 } };
  for (const { type } of civs) {
    if (type === "CIVILIZATION_RANDOM") continue;
    const key = gateArt(plot, [{ player: 7, shown_civ: type }, { player: 8, civ: "CIVILIZATION_BANNOR" }]);
    assert.equal(key, "gate_" + type.slice("CIVILIZATION_".length).toLowerCase());
    assert.ok(fs.existsSync(new URL(`../app/fx/${key}.webp`, import.meta.url)));
  }
  assert.equal(gateArt({}, []), null);
  assert.equal(gateArt(plot, [{ player: 7, civ: "CIVILIZATION_MISSING" }]), null);
});

test("portrait battles fit both stacks of controls and leave the entire replay in view", () => {
  const formats = [[320, 568], [390, 844], [414, 915], [768, 1024], [960, 960], [1440, 2560]];
  for (const [w, h] of formats) {
    const plan = battleLayout(w, h);
    const siege = battleLayout(w, h, { city: true });
    const replay = battleLayout(w, h, { watch: true });
    for (const view of [plan, siege, replay]) {
      assert.equal(view.stacked, true);
      assert.ok(view.width * view.scale <= w + 0.01 && view.height * view.scale <= h + 0.01);
      assert.ok(view.width >= 471.99 && view.height >= 995.99);
      assert.equal(view.scale, plan.scale);
    }
    assert.ok(1280 * replay.field * replay.scale <= w + 0.01, "do not crop a lunge or dodge");
    assert.ok(1176 * siege.field * siege.scale <= w + 0.01, "gate beyond the rear rank");
    assert.ok(plan.field >= siege.field && siege.field >= replay.field);
  }
});

test("a tall forecast separates the badges from the next fighter without shifting the replay", () => {
  for (let n = 1; n <= 5; n++) {
    const lanes = [n, n];
    const tall = geom(lanes, true, true);
    assert.ok(tall.pitch > geom(lanes, true).pitch);
    if (n <= 3) assert.ok(tall.pitch > 108 + 28, "head bar and the badge above it");
    assert.ok(tall.y0 >= 246 && tall.y0 + (n - 0.5) * tall.pitch < 670);
    assert.deepEqual(geom(lanes, false, true), geom(lanes));
  }
});

test("landscape controls fit the viewport even below the old 512 by 320 minimum", () => {
  for (const [w, h] of [[480, 288], [667, 375], [1280, 800], [1920, 1080], [3440, 1440]]) {
    const view = battleLayout(w, h);
    assert.deepEqual(view, { stacked: false, short: false, width: 1280, height: 800, scale: Math.min(w / 1280, h / 800), field: 1, panel: 1 });
  }
});

test("a phone on its side fills its screen, with larger panels beside the field", () => {
  for (const [w, h] of [[740, 360], [844, 390], [844, 340], [932, 430]]) {
    const view = battleLayout(w, h);
    assert.equal(view.short, true);
    assert.ok(Math.abs(view.width * view.scale - w) < 0.01 && Math.abs(view.height * view.scale - h) < 0.01);
    assert.ok(view.panel > 1.3, "the panels' text grows");
    assert.ok(8 * view.panel + 283 * view.panel <= (view.width - 826) / 2, "no corner panel covers the plan's field");
  }
});

test("a slow replay can drop excess samples at either zoom without changing the view", () => {
  for (const [z, normal] of [[1.5, 2], [4 / 3, 3]]) {
    assert.equal(superOf(z, 1), normal);
    assert.equal(superOf(z, 1, true), 1);
    assert.equal(superOf(z, 2, true), 2);
    assert.ok(superOf(z, 3, true) <= superOf(z, 3));
    assert.equal(superOf(z, 0.5, true), 1);
  }
});

test("plan ranks stay inside the board, clear of the controls at each lane count", () => {
  for (let n = 1; n <= 5; n++) {
    const G = geom([n, n], true);
    for (const side of [0, 1]) {
      for (let lane = 0; lane < n; lane++) {
        const [x, y] = cellXY(G, side, lane, 2);
        assert.ok(x > 96 && x < 1184);
        assert.ok(y - 122 >= 136 && y + 48 <= 570, `${n} lanes, lane ${lane}: ${y}`);
      }
    }
    assert.ok(G.colW > geom([n, n]).colW);
  }
});

test("the breathing: a slow squash of 2% at most, out of step between units", () => {
  for (let w = 0; w < 6000; w += 250) assert.ok(Math.abs(S.breath(3, 0, w) - 1) <= 0.02 + 1e-9);
  assert.notEqual(S.breath(1, 0, 1000), S.breath(2, 0, 1000));
});

test("a bodyguard struck twice by one action has one role, with both hits' damage", () => {
  const roles = S.rolesOf({ round: 1, pass: 1, actor: 0, kind: "Strike", target: 1, hits: [{ target: 2, dmg: 2000, guarded: 1 }, { target: 2, dmg: 1200, splash: true }] });
  assert.deepEqual([...roles.keys()], [0, 2]);
  assert.deepEqual([roles.get(2).primary, roles.get(2).kind, roles.get(2).h.dmg], [true, "hit", 3200]);
});
