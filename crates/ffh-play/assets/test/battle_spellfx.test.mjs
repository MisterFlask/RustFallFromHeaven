// node --test: the battle screen's spells (app/battle_spellfx.js and their staging in
// app/battle_snap.js): a damage spell winds up before its contact frame and flies by its look; a
// charm or hex is staged on every unit it landed on (no "no target"), worded, and kept on each.
import test from "node:test";
import assert from "node:assert/strict";
import * as S from "../app/battle_snap.js";
import * as X from "../app/battle_spellfx.js";
import { applyEvent, initialState } from "../app/battle_log.js";

const QUICKEN = { round: 0, pass: 0, actor: 0, kind: "Spell", spell: 7, target: 1, hits: [], heal: null, fx: "body", charm: { enemy: false, damage: 0, taken: 0, accuracy: 0, evasion: 10, crit: 0, speed: 5, skip: 0 }, charmed: [1, 2] };
const TREMOR = { ...QUICKEN, actor: 3, fx: "earth", charm: { enemy: true, damage: 0, taken: 5, accuracy: 0, evasion: -15, crit: 0, speed: -2, skip: 0 }, charmed: [0] };
const FIREBALL = { round: 1, pass: 1, actor: 0, kind: "Spell", spell: 9, target: 4, hits: [{ target: 4, dmg: 1800 }, { target: 5, dmg: 600, splash: true }], fx: "fire" };

test("a charm is staged: the windup, then every unit it landed on at once, no hit-stop or shake", () => {
  const P = S.planOf(QUICKEN);
  assert.equal(P.snap, true);
  assert.equal(P.charm, true);
  assert.equal(P.hex, false);
  assert.deepEqual([P.pre, P.impact, P.stop, P.shake], [X.WIND, X.WIND, 0, 0]);
  const roles = S.rolesOf(QUICKEN);
  assert.deepEqual([...roles.values()].map((r) => [r.b, r.kind]), [[0, "spell"], [1, "charmed"], [2, "charmed"]]);
  assert.deepEqual([...S.rolesOf(TREMOR).values()].map((r) => r.kind), ["spell", "hexed"]);
  // one that landed on no one (a warded side) is a word over the caster, as before
  assert.equal(S.planOf({ ...QUICKEN, charmed: [] }).snap, false);
});

test("a damage spell winds up, then lands; its look sets its colours, its flight and its impact", () => {
  const P = S.planOf(FIREBALL);
  assert.equal(P.spell, true);
  assert.equal(P.fx, "fire");
  assert.deepEqual([P.pre, P.impact], [X.WIND, X.WIND]);
  // a heal and a shot do not
  assert.equal(S.planOf({ ...FIREBALL, kind: "Shoot" }).pre, 0);
  // the tone follows the look; an unknown look or the magic bolt is arcane
  assert.equal(S.toneOf(FIREBALL).rgb, X.FX.fire.rgb);
  assert.equal(S.toneOf({ ...FIREBALL, fx: "nonsense" }).rgb, X.FX.arcane.rgb);
  assert.equal(X.fxOf({}).travel, "star");
  // every damage look has a gather, a flight and an impact; every charm tone a gather
  for (const k of ["fire", "frost", "lightning", "death", "holy", "nature", "water", "arcane", "starfall"]) {
    const st = X.FX[k];
    assert.ok(st.gather && st.travel && st.impact && st.rgb && st.light && st.dark && st.motes.length, k);
  }
  for (const k of ["body", "chaos", "earth", "enchantment", "entropy", "law", "life", "metamagic", "mind", "shadow", "spirit"]) assert.ok(X.FX[k].gather && X.FX[k].rgb && X.FX[k].dark, k);
});

test("the windup: the gather, then the flight in its last part; flights by their look", () => {
  assert.deepEqual(X.windOf(0), { g: 0, f: 0 });
  assert.equal(X.windOf(1 - X.FLY).g, 1);
  assert.equal(X.windOf(1 - X.FLY).f, 0);
  assert.equal(X.windOf(1).f, 1);
  // an arc rises over the straight line, a wave keeps low, a lance flies straight
  const a = [0, 0];
  const b = [200, 0];
  assert.ok(X.pathAt("arc", a, b, 0.5)[1] < -40);
  assert.ok(X.pathAt("wave", a, b, 0.5)[1] > 40);
  assert.deepEqual(X.pathAt("lance", a, b, 0.5), [100, 0]);
  assert.deepEqual(X.pathAt("arc", a, b, 1), b);
  // a bolt forks to every target, a lance goes through to the farthest, a fireball to the first
  const pts = [[100, 0], [180, 0], [140, 30]];
  assert.equal(X.flightTargets("bolt", pts).length, 3);
  assert.deepEqual(X.flightTargets("lance", pts), [[180, 0]]);
  assert.deepEqual(X.flightTargets("arc", pts), [[100, 0]]);
  assert.deepEqual(X.flightTargets("arc", []), []);
});

test("a charm's effect in words: percent for damage, points for the rest", () => {
  assert.equal(X.charmEffect(QUICKEN.charm), "+10 evasion, +5 speed");
  assert.equal(X.charmEffect(TREMOR.charm), "+5% damage taken, -15 evasion, -2 speed");
  assert.equal(X.charmEffect({ damage: 20 }), "+20% damage dealt");
  assert.equal(X.charmEffect({ skip: 1 }), "skips 1 action");
  assert.equal(X.charmEffect({}), "no effect");
});

test("the battle's state keeps the charms on each unit they landed on", () => {
  const log = { fighters: [0, 1, 2, 3].map((b) => ({ b, side: b < 3 ? 0 : 1, lane: b, row: 0, hp_start: 1000, max_hp: 10 })), events: [] };
  const st = initialState(log);
  applyEvent(st, QUICKEN, log.fighters);
  applyEvent(st, TREMOR, log.fighters);
  assert.deepEqual(st.charms, [[{ fx: "earth", hex: true, skips: null }], [{ fx: "body", hex: false, skips: null }], [{ fx: "body", hex: false, skips: null }], []]);
});

test("a hex that only makes its units skip wears off with their last skip; the others last the battle", () => {
  const log = { fighters: [0, 1].map((b) => ({ b, side: b, lane: 0, row: 0, hp_start: 1000, max_hp: 10 })), events: [] };
  const st = initialState(log);
  const LULL = { round: 0, pass: 0, actor: 0, kind: "Spell", fx: "mind", charm: { enemy: true, skip: 2 }, charmed: [1], hits: [] };
  applyEvent(st, LULL, log.fighters);
  applyEvent(st, { ...TREMOR, charmed: [1] }, log.fighters);
  const skip = { round: 1, pass: 0, actor: 1, kind: "Strike", note: "Skipped", hits: [] };
  applyEvent(st, skip, log.fighters);
  assert.deepEqual(st.charms[1].map((c) => c.fx), ["mind", "earth"]);
  applyEvent(st, skip, log.fighters);
  assert.deepEqual(st.charms[1].map((c) => c.fx), ["earth"]);
});
