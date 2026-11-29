// node --test: the watch screen's presentation (app/battle_snap.js, the snap with the shade on
// crits and kills): each action's timing plan by kind, which actions get the shade, the roles an
// event stages and where they slide, and the pose each unit snaps to (its strip's frame, or its
// sprite leaning), over hand-made events and the dev fixture's battles; then the punch pack's
// timing, phases and shake, and the side layout's staging.
import test from "node:test";
import assert from "node:assert/strict";
import * as S from "../app/battle_snap.js";
import { STRIKE_HIT, ANIMS, figOf, faceFlip, leanTurn, geom, cellXY } from "../app/battle_stage.js";
import { FIXTURES } from "../app/battle_fixture.js";
import { LOOK } from "../app/battle_look.js";

const events = Object.values(FIXTURES).flatMap((fx) => fx.logs.flatMap((l) => l.log.events));
const hit = (o = {}) => ({ target: 1, dmg: 1500, ...o });
const ev = (kind, hits, more = {}) => ({ round: 1, pass: 1, actor: 0, kind, target: hits[0]?.target ?? null, hits, ...more });

/** The frame of strip `anim` shown `ms` into it. */
function frameOf(anim, ms) {
  let t = ms;
  for (let k = 0; k < ANIMS[anim].length; k++) {
    if (t < ANIMS[anim][k]) return k;
    t -= ANIMS[anim][k];
  }
  return ANIMS[anim].length - 1;
}

test("the timing plan by kind (ms at 1x): a snap with no wind-up, a held beat, a quarter-second return", () => {
  const plan = (e) => {
    const P = S.planOf(e);
    return [P.hold, P.ret, P.rest, P.end, P.shake];
  };
  assert.deepEqual(plan(ev("Strike", [hit()])), [680, 240, 160, 1100, 3]);
  assert.deepEqual(plan(ev("Charge", [hit()])), [680, 240, 160, 1100, 3]);
  assert.deepEqual(plan(ev("Shoot", [hit()])), [620, 240, 160, 1040, 3]);
  assert.deepEqual(plan(ev("Spell", [hit(), hit({ target: 2 })])), [620, 240, 160, 1040, 3]);
  assert.deepEqual(plan(ev("Bombard", [hit()])), [760, 240, 160, 1180, 5]);
  assert.deepEqual(plan(ev("Strike", [hit({ crit: true })])), [1050, 280, 160, 1510, 7]);
  assert.deepEqual(plan(ev("Strike", [hit({ crit: true, killed: true })])), [1150, 280, 440, 1890, 7]);
  assert.deepEqual(plan(ev("Strike", [hit({ killed: true })])), [900, 260, 440, 1620, 5]);
  assert.deepEqual(plan(ev("Strike", [hit({ dmg: 0, miss: true })])), [480, 220, 140, 860, 0]);
  assert.deepEqual(plan(ev("Strike", [hit({ withdrew: true })])), [720, 240, 160, 1140, 3]);
  assert.deepEqual(plan({ round: 1, pass: 1, actor: 0, kind: "Heal", target: 1, hits: [], heal: { target: 1, amount: 900 } }), [560, 240, 160, 980, 0]);
  // a defensive strike is staged as a shot
  assert.equal(S.planOf({ round: 0, pass: 0, kind: "DefStrike", actor: 5, target: 1, hits: [hit()] }).kind, "Shoot");
  // the contact frame comes after a still frame; the fates show when the pair is back
  const P = S.planOf(ev("Strike", [hit({ killed: true })]));
  assert.equal(P.impact, S.LEAD);
  assert.equal(P.fates, S.LEAD + P.hold + P.ret);
  assert.ok(P.fates < P.end, "a fall gets its rest before the next cut");
  // no blow, no snap: a word floats up
  assert.deepEqual(S.planOf(ev("Strike", [], { note: "NoTarget" })), { snap: false, impact: 120, end: 520 });
  assert.deepEqual(S.planOf({ round: 0, pass: 0, kind: "Afraid", actor: 3, target: 4 }), { snap: false, impact: 300, end: 800 });
});

test("every fixture action holds 0.48 to 1.15 s; a crit or a kill holds longer than the same blow plain", () => {
  for (const e of events) {
    const P = S.planOf(e);
    if (!P.snap) continue;
    assert.ok(P.hold >= 480 && P.hold <= 1150, `hold ${P.hold}`);
    assert.equal(P.end, P.impact + P.hold + P.ret + P.rest);
    assert.ok(P.ret >= 220 && P.ret <= 280, "a quarter-second ease back");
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
  assert.equal(S.shaded({ round: 1, pass: 1, actor: 0, kind: "Heal", target: 1, hits: [], heal: { target: 1, amount: 900 } }), false);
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
  assert.deepEqual(kinds({ round: 1, pass: 1, actor: 0, kind: "Heal", target: 1, hits: [], heal: { target: 1, amount: 900 } }), { 0: "healer", 1: "healed*" });
  assert.deepEqual(kinds({ round: 0, pass: 0, kind: "DefStrike", actor: 5, target: 1, hits: [hit()] }), { 5: "shoot", 1: "hit*" });
  const kn = S.rolesOf(ev("Strike", [hit({ crit: true })], { knocked: { unit: 1, from: 0, to: 1 } }));
  assert.equal(kn.get(1).knock, true);
  assert.equal(S.rolesOf(ev("Strike", [], { note: "NoTarget" })).size, 0);
});

test("where they slide: a melee pair meets, a shooter stays on its cell, a miss dodges aside", () => {
  const feet = { 0: { x: 400, y: 300 }, 1: { x: 600, y: 400 }, 2: { x: 700, y: 350 } };
  const at = (b) => feet[b] ?? null;
  const dist = (p, q) => Math.hypot(p[0] - q[0], p[1] - q[1]);
  const held = (r) => [r.home[0] + r.off[0], r.home[1] + r.off[1]];
  const m = S.stageOf(ev("Strike", [hit()]), at, 1);
  const [a, t] = [m.roles.get(0), m.roles.get(1)];
  assert.ok(dist(held(a), held(t)) < 70, "the pair meets on the cut");
  assert.ok(dist(a.off, [0, 0]) > 3 * dist(t.off, [0, 0]), "the attacker goes most of the way");
  assert.ok(m.dir[0] > 0 && m.dir[1] > 0, "the blow's line runs from the attacker to the target");
  assert.equal(m.sparks.length, 9);
  const s = S.stageOf(ev("Shoot", [hit(), hit({ target: 2 })]), at, 1);
  assert.ok(dist(s.roles.get(0).off, [0, 0]) <= 4.01, "the shooter recoils on its cell");
  for (const b of [1, 2]) assert.ok(dist(s.roles.get(b).off, [0, 0]) <= 5.01, "the struck snap together where they stand");
  const d = S.stageOf(ev("Strike", [hit({ dmg: 0, miss: true })]), at, 1);
  const r = d.roles.get(1);
  const along = r.off[0] * d.dir[0] + r.off[1] * d.dir[1];
  const across = Math.abs(-r.off[0] * d.dir[1] + r.off[1] * d.dir[0]);
  assert.ok(across > 15 && across > Math.abs(along), "the dodge goes aside");
  assert.equal(d.sparks.length, 0, "a miss throws no sparks");
  // a striker off the field (the reserve) is not staged; its shot is, from where it stands
  const reserve = (b) => (b === 9 ? { x: 200, y: 250, field: false } : at(b));
  const off = S.stageOf({ round: 0, pass: 0, kind: "DefStrike", actor: 9, target: 1, hits: [hit()] }, reserve, 1);
  assert.deepEqual([...off.roles.keys()], [1]);
  assert.deepEqual(off.A, [200, 250]);
  // the same action draws the same sparks
  assert.deepEqual(S.stageOf(ev("Strike", [hit({ crit: true })]), at, 7).sparks, S.stageOf(ev("Strike", [hit({ crit: true })]), at, 7).sparks);
});

test("the phases: still before the cut, held, eased back, then gone", () => {
  const P = S.planOf(ev("Strike", [hit()]));
  assert.equal(S.phaseOf(P, -1), null);
  assert.deepEqual(S.phaseOf(P, 0), { t: 0, k: 1, q: 0, c: 0, hold: true });
  assert.equal(S.phaseOf(P, P.hold - 1).k, 1);
  const mid = S.phaseOf(P, P.hold + P.ret / 2);
  assert.ok(!mid.hold && mid.k > 0.4 && mid.k < 0.6);
  assert.equal(S.phaseOf(P, P.hold + P.ret), null);
  // the shake lands on the contact frame and is gone within a quarter second
  assert.ok(Math.hypot(...S.shakeAt(P, 0)) > 0);
  assert.equal(S.shakeAt(P, 230), null);
  assert.equal(S.shakeAt(S.planOf(ev("Strike", [hit({ dmg: 0, miss: true })])), 0), null);
});

test("the poses each unit snaps to: its strip's contact frames, else its sprite leaning", () => {
  const ph = (P, t) => S.phaseOf(P, t);
  const P = S.planOf(ev("Strike", [hit()]));
  const melee = { kind: "melee" };
  const target = { kind: "hit", primary: true };
  // an animated striker cuts to the swing's last frame, holds the blow's, recovers on the way back
  const cut = S.poseOf(melee, ph(P, 0), true);
  assert.equal(cut.anim, "strike");
  assert.equal(frameOf("strike", cut.ms), frameOf("strike", STRIKE_HIT) - 1);
  assert.equal(frameOf("strike", S.poseOf(melee, ph(P, 300), true).ms), frameOf("strike", STRIKE_HIT));
  assert.ok(frameOf("strike", S.poseOf(melee, ph(P, P.hold + P.ret - 1), true).ms) > frameOf("strike", STRIKE_HIT));
  assert.equal(cut.clean, true, "the frozen frame drops the blade's smear");
  // one without a strip leans forward, a little larger, and settles back
  const lean = S.poseOf(melee, ph(P, 300), false);
  assert.equal(lean.anim, null);
  assert.ok(lean.lean > 0.2 && lean.scale > 1.05);
  const back = S.poseOf(melee, ph(P, P.hold + P.ret - 1), false);
  assert.ok(back.lean < 0.01 && back.scale < 1.01);
  // the struck: its flinch frame, else a lean back; a white flash on the cut either way
  const fl = S.poseOf(target, ph(P, 0), true);
  assert.equal(fl.anim, "flinch");
  assert.equal(frameOf("flinch", fl.ms), 1);
  assert.equal(fl.tint, "#ffffff");
  assert.ok(fl.tintA > 0.8);
  const lb = S.poseOf(target, ph(P, 0), false);
  assert.ok(lb.anim === null && lb.lean < -0.15 && lb.tint === "#ffffff");
  assert.equal(S.poseOf(target, ph(P, 300), false).tintA, 0, "the flash is gone in the hold");
  // the slain keep the recoil through the return, under a red pulse
  const K = S.planOf(ev("Strike", [hit({ killed: true })]));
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

test("a unit's own card: the ranger's strike is his hawk, landing from his cell, timed as a strike", () => {
  const e = ev("Strike", [hit()]);
  const P = S.planOf(e, "hawk");
  assert.deepEqual([P.melee, P.ranged, P.hold, P.card, S.impactOf(P)], [false, true, S.planOf(e).hold, "hawk", "hawk"]);
  assert.equal(S.rolesOf(e, "hawk").get(0).kind, "shoot", "he stays on his cell");
  const at = (b) => ({ x: [100, 400][b], y: [200, 300][b], large: false });
  const st = S.stageOf(e, at, 1, "hawk");
  const a = st.roles.get(0);
  const along = a.off[0] * st.dir[0] + a.off[1] * st.dir[1];
  assert.ok(along > 4 && along < 8, "he steps into the release, no lunge across the field");
  assert.equal(st.sparks.length, 0);
  assert.equal(S.poseOf({ kind: "shoot", actor: true }, S.phaseOf(P, 300), false, null, new Set(["attack"])).anim, "attack");
  // without a card a strike stays melee; a heal ignores the card
  assert.equal(S.planOf(e).melee, true);
  assert.equal(S.planOf({ round: 1, pass: 1, actor: 0, kind: "Heal", target: 1, hits: [], heal: { target: 1, amount: 900 } }, "hawk").card, null);
});

test("impact cards: a bombard lands as the rubble card, with no streak, flare or sparks; a splash's larger, over the group", () => {
  assert.equal(S.impactOf(S.planOf(ev("Bombard", [hit()]))), "rubble");
  assert.equal(S.impactOf(S.planOf(ev("Bombard", [hit({ dmg: 0, miss: true })]))), "rubble", "a miss lands beside the dodge");
  for (const k of ["Shoot", "Spell", "Strike"]) assert.equal(S.impactOf(S.planOf(ev(k, [hit()]))), null, `${k} has no card`);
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

test("the breathing: a slow squash of 2% at most, out of step between units", () => {
  for (let w = 0; w < 6000; w += 250) assert.ok(Math.abs(S.breath(3, 0, w) - 1) <= 0.02 + 1e-9);
  assert.notEqual(S.breath(1, 0, 1000), S.breath(2, 0, 1000));
});

// The punch pack and the side layout (battle_look.js): each test sets the switch and restores it.
function under(look, fn) {
  const was = { ...LOOK };
  Object.assign(LOOK, look);
  try {
    fn();
  } finally {
    Object.assign(LOOK, was);
  }
}

test("the punch pack's plan: a dash-in for melee, a hit-stop by the blow, the held beat grown by it", () => {
  const base = (e, card = null) => S.planOf(e, card);
  const heal = { round: 1, pass: 1, actor: 0, kind: "Heal", target: 1, hits: [], heal: { target: 1, amount: 900 } };
  const cases = [ev("Strike", [hit()]), ev("Shoot", [hit()]), ev("Bombard", [hit()]), ev("Strike", [hit({ crit: true })]), ev("Strike", [hit({ killed: true })]), ev("Strike", [hit({ dmg: 0, miss: true })]), heal];
  const plain = cases.map((e) => base(e));
  under({ punch: 1 }, () => {
    const P = (e, max = 12000, card = null) => S.planOf(e, card, max);
    // the stop: 60 + 50 x hurt (x0.8 at range), 130 on a crit, 110 on a kill, none for a miss or a heal
    assert.equal(P(ev("Strike", [hit({ dmg: 6000 })])).stop, 85);
    assert.equal(P(ev("Shoot", [hit({ dmg: 6000 })])).stop, 68);
    assert.equal(P(ev("Strike", [hit({ dmg: 6000, crit: true })])).stop, 130);
    assert.equal(P(ev("Strike", [hit({ dmg: 6000, killed: true })])).stop, 110);
    assert.equal(P(ev("Strike", [hit({ dmg: 0, miss: true })])).stop, 0);
    assert.equal(P(heal).stop, 0);
    // the weight: the damage over the maximum, clamped, 0.3 unknown
    assert.equal(P(ev("Strike", [hit({ dmg: 3000 })])).hurt, 0.25);
    assert.equal(P(ev("Strike", [hit({ dmg: 30000 })])).hurt, 1);
    assert.equal(P(ev("Strike", [hit()]), null).hurt, 0.3);
    cases.forEach((e, n) => {
      const Q = P(e);
      const D = plain[n];
      assert.equal(Q.hold, D.hold + Q.stop, `${e.kind}: the hold grows by the stop`);
      assert.deepEqual([Q.ret, Q.rest], [D.ret, D.rest]);
      assert.equal(Q.impact, D.melee ? S.PRE : S.LEAD, `${e.kind}: the contact frame`);
      assert.equal(Q.pre, D.melee ? S.PRE : 0);
      assert.equal(Q.fates, Q.impact + Q.hold + Q.ret);
      assert.equal(Q.end, Q.fates + Q.rest);
    });
    // a unit's own card is not a dash; a melee miss is
    assert.equal(P(ev("Strike", [hit()]), 12000, "hawk").impact, S.LEAD);
    assert.equal(P(ev("Strike", [hit({ dmg: 0, miss: true })])).impact, S.PRE);
    // no blow, no snap, as before
    assert.deepEqual(P(ev("Strike", [], { note: "NoTarget" })), { snap: false, impact: 120, end: 520 });
  });
  // off again: the plan as it was
  assert.deepEqual(base(cases[0]), plain[0]);
  assert.equal(plain[0].punch, undefined);
});

test("the punch pack's phases: the dash-in before contact, the stop frozen, the release's clock", () => {
  under({ punch: 1 }, () => {
    const P = S.planOf(ev("Strike", [hit({ dmg: 6000 })]), null, 12000);
    assert.equal(S.phaseOf(P, -P.pre - 1), null);
    const d = S.phaseOf(P, -35);
    assert.deepEqual([d.pre, d.u], [true, 0.5]);
    const s = S.phaseOf(P, 10);
    assert.deepEqual([s.stop, s.te, s.c, s.k, s.hold], [true, 0, 0, 1, true]);
    const r = S.phaseOf(P, P.stop + 40);
    assert.deepEqual([r.stop, r.te], [false, 40]);
    assert.ok(Math.abs(S.phaseOf(P, P.hold - 1).c - 1) < 0.01, "the creep runs from the release to the hold's end");
    assert.equal(S.phaseOf(P, P.hold + P.ret), null);
    // a shot has no dash-in
    const Sh = S.planOf(ev("Shoot", [hit()]), null, 12000);
    assert.equal(S.phaseOf(Sh, -5), null);
    // the struck: full white through the stop, fading over 110 ms after it
    const tgt = { kind: "hit", primary: true };
    assert.deepEqual([S.poseOf(tgt, s, true).tint, S.poseOf(tgt, s, true).tintA], ["#ffffff", 1]);
    assert.ok(S.poseOf(tgt, S.phaseOf(P, P.stop + 55), true).tintA < 0.55);
    assert.equal(S.poseOf(tgt, S.phaseOf(P, P.stop + 120), true).tintA, 0);
    // the striker dashes in on the cut's frame and holds the blow's from the contact
    assert.equal(frameOf("strike", S.poseOf({ kind: "melee" }, d, true).ms), frameOf("strike", STRIKE_HIT) - 1);
    assert.equal(frameOf("strike", S.poseOf({ kind: "melee" }, s, true).ms), frameOf("strike", STRIKE_HIT));
    // the knock along the blow from the release
    const struck = { kind: "hit", actor: false };
    assert.equal(S.recoilOf(P, struck, s), 0);
    assert.ok(S.recoilOf(P, struck, S.phaseOf(P, P.stop + 300)) > 0.99 * P.kn);
  });
});

test("the punch pack's shake: still through the stop, then along the blow", () => {
  under({ punch: 1 }, () => {
    const P = S.planOf(ev("Strike", [hit({ dmg: 6000, crit: true })]), null, 12000);
    assert.equal(P.amp, Math.min(10, 2 + 6 * 0.5 + 3));
    const dir = [0.6, 0.8];
    for (let t = 0; t < P.stop; t += 10) assert.equal(S.punchShakeAt(P, t, dir), null);
    const [x, y] = S.punchShakeAt(P, P.stop, dir);
    assert.ok(Math.abs(x - P.amp * 0.6) < 1e-9 && Math.abs(y - P.amp * 0.8) < 1e-9, "the first kick is along the blow");
    // mostly along it after: a third as much across at most
    for (let te = 5; te < 260; te += 15) {
      const v = S.punchShakeAt(P, P.stop + te, dir);
      const across = Math.abs(-v[0] * dir[1] + v[1] * dir[0]);
      assert.ok(across <= 0.3 * P.amp * Math.exp(-te / 80) + 1e-9);
    }
    assert.equal(S.punchShakeAt(P, P.stop + 260, dir), null);
    assert.equal(S.punchShakeAt(S.planOf(ev("Strike", [hit({ dmg: 0, miss: true })]), null, 12000), 100, dir), null);
  });
});

test("the punch pack's sparks grow with the blow; the impact frame's burst on crits and kills only", () => {
  const at = (b) => ({ x: [400, 600][b], y: [300, 400][b], max: 12000 });
  under({ punch: 1 }, () => {
    assert.equal(S.stageOf(ev("Strike", [hit({ dmg: 0 })]), at, 1).sparks.length, 6);
    assert.equal(S.stageOf(ev("Strike", [hit({ dmg: 12000, crit: true })]), at, 1).sparks.length, 22);
    assert.equal(S.stageOf(ev("Strike", [hit()]), at, 1).burst.length, 0);
    assert.equal(S.stageOf(ev("Strike", [hit({ killed: true })]), at, 1).burst.length, 18);
  });
  assert.equal(S.stageOf(ev("Strike", [hit({ crit: true })]), at, 1).sparks.length, 16, "the default's count");
});

test("the side layout: a melee blow runs straight across, the attacker before its target on the target's lane", () => {
  // the attacker on the left two lanes up, the target on the right
  const feet = { 0: { x: 400, y: 200 }, 1: { x: 640, y: 380 }, 2: { x: 700, y: 300, large: true } };
  const at = (b) => feet[b] ?? null;
  const held = (r) => [r.home[0] + r.off[0], r.home[1] + r.off[1]];
  for (const punch of [0, 1]) {
    under({ layout: "side", punch }, () => {
      const m = S.stageOf(ev("Strike", [hit()]), at, 1);
      assert.deepEqual(m.dir, [1, 0]);
      const [a, t] = [held(m.roles.get(0)), held(m.roles.get(1))];
      assert.deepEqual(t, [630, 380], "the target steps 10 px toward the attacker");
      assert.deepEqual(a, [630 - 62, 381], "the attacker on the target's lane, sep before it");
      assert.deepEqual(m.path, m.roles.get(0).off);
      // toward the left, and a large one further off
      const l = S.stageOf({ ...ev("Strike", [hit({ target: 0 })]), actor: 2 }, at, 1);
      assert.deepEqual(l.dir, [-1, 0]);
      assert.deepEqual(held(l.roles.get(2)), [410 + 92, 201]);
      // a dodge goes aside of the line: up or down the screen
      const d = S.stageOf(ev("Strike", [hit({ dmg: 0, miss: true })]), at, 1).roles.get(1);
      assert.ok(Math.abs(d.off[1]) > 15);
      // a shot keeps the true line, its shooter on its cell
      const s = S.stageOf(ev("Shoot", [hit()]), at, 1);
      assert.ok(s.dir[1] > 0.5);
      assert.ok(Math.hypot(...s.roles.get(0).off) <= 4.01);
    });
  }
  // the diagonal layout keeps the line between the cells
  assert.ok(S.stageOf(ev("Strike", [hit()]), at, 1).dir[1] > 0.5);
});
