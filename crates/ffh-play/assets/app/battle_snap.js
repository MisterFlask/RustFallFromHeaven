// The watch screen's presentation of a battle (docs/HUMAN.md, "The battle screens"): the owner's
// pick from the battle-feel spike (2026-10-31), "Snap, shade on crits and kills (no zoom)".
//
// Every standing unit breathes (a slow vertical squash). An action is a snap, every beat of it
// scaled by how hard the blow is ("hurt": the primary hit's damage over the target's maximum HP).
// A melee attacker dashes in over PRE ms (an ease-out with afterimages behind it; only it is
// lifted, nothing else is drawn yet) to its place in front of its target on the target's own lane,
// so every blow reads across the screen, whichever lane it came from; a shot, a spell or a heal
// waits LEAD ms, still, on its own cell. On the contact frame both fighters cut to their impact
// poses (the strike strip's blow for a unit with an anim-sprint set, else its sprite leaning
// forward and a little larger; the target's flinch frame, else a lean back) and everything stops
// for a hit-stop (60 to 130 ms by the blow): the struck under a full white flash, a four-point star
// on the contact, the slash a thin line before its crescent. On a crit or a kill the stop opens on
// an impact frame: the field under a flat dark, a burst of wedges from the contact, the attacker a
// solid ink cut-out and the struck solid white ones. The release knocks the struck along the line
// of the blow and lets the sparks fly; the shake runs along that line, scaled by the blow; the
// slash is gone within a sixth of a second and a flare within a third; the damage number pops in,
// sized by the blow. A held beat follows (0.5 to 1.3 s by kind, the stop included) with embers or
// dust drifting and the breathing going on, then a quarter second's ease back to the cells (the
// return). A crit holds longer; a kill holds on the contact frame and its death plays after the return; a miss cuts to a
// dodge, leaving the blow at the vacated spot; a heal glows with motes; a shot or a spell snaps the shooter on its own cell with the shot
// arriving as a streak, or, for a kind with an impact card (a bombard: the rubble), with one still
// image of the blow on the target from the cut, held and fading on the return (a
// unit with a card of its own, the battering ram, strikes that way from its cell); splash targets
// snap together; a knock-back eases its target back a row during the return; one that escapes a
// killing blow leaves the field after it. On crits and kills only, the rest of the field drops
// into a shade round a pool of light on the pair. The blow's hard-edged marks are drawn at 1x and
// scaled up unsmoothed, on the sprites' pixel grid.
//
// A melee crit or kill is also a close-up (the owner's pick of 2026-11-29: crits and kills only;
// a close-up on every strike was tried and read as busy in a 9 v 9): on the contact frame the
// attacker and the struck cut to twice their size, the only clean enlargement of art drawn one art
// pixel a frame pixel, with their shadows, afterimages and marks (the impact frame's cut-outs and
// wedges too), about the midpoint of their feet, moved only as far as keeps them, their HP bars
// (under their feet through it) and the number clear of the panels; the return cuts them back to
// 1x. Splash targets stay at 1x on their cells. The close-up never moves the camera: the field stays,
// only the pair is drawn larger. Under reduced motion nothing shakes, no impact frame flashes and
// nothing is drawn larger. No narrator's line (the owner's call; the spike had one on crits and
// kills).
//
// Key frames, not motion (the owner's call, 2026-11-05, on the catapult's rubble): each fighter of a
// snap holds one frame for the whole beat (the strike strip's blow and the flinch's recoil, or a
// unit's held action, hit and dodge poses in app/pose), and the blow itself is one held image (the impact
// card, app/fx). anim-sprint/ANIMATING_UNITS.md, "Impact cards and key poses", says how to add them.
// The blow staged across the screen on its target's lane, and the dash-in, the hit-stop, the
// recoil and the scaled shake with it, are the owner's pick of 2026-11-29 from the battle screens'
// aesthetic spike (the side-by-side layout and the punch pack).
//
// While it acts, the pair is lifted out of the board: the stage draws its rings but not its
// figures (`lifts`), and `drawOver` draws them above everything, the shade included, with an ink
// outline and their HP bars riding with them. The watch screen drives it with its replay clock (ms
// at 1x; it stops while the replay is paused): `begin` as an action starts, its event folded in at
// the plan's `impact` (the contact frame), its fates (the deaths, the escapes) shown at `fates`.
//
// The pure parts (an action's timing plan, its phases, which actions get the shade and the
// close-up, the roles, their places and their poses, the shake, the close-up's fit) are tested in
// node (assets/test/battle_snap.test.mjs); the drawing needs a canvas.

import { kindOf, kindKey, dmgText, spellName } from "./battle_log.js";
import { drawPicX, leanTurn, silhouette, impactPic, spellPic, camToWorld, STRIKE_HIT, FRAME_W, FRAME_H, SPELL_CARDS, MISSILES, MUTATION_SHOT } from "./battle_stage.js";
import { drawShield } from "./bodyguard.js";
import { WIND, fxOf, isCharm, charmEffect, windOf, handOf, ring, orb, gather, flight, impact, charmMark } from "./battle_spellfx.js";

/** ms of stillness before a ranged action's or a heal's contact frame (the snap needs a still
 *  frame to contrast with). */
export const LEAD = 20;
/** ms of a melee action's dash-in, from its start to its contact frame. */
export const PRE = 70;
/** The shake (ms): how long it lasts after the release, its decay, its periods along the blow and
 *  across it. */
const SHAKE = { MS: 260, TAU: 80, ALONG: 90, ACROSS: 70 };
const BREATH_MS = 3000;
const BREATH_AMP = 0.02;
/** The strike strip's frames the snap holds (ms into the strip, ANIMS.strike): the dash-in's
 *  (frame 3, the swing's last smear), the hold (frame 4, the blow, STRIKE_HIT) and the way back
 *  (frame 6). */
const STRIKE_MS = { cut: STRIKE_HIT - 30, hold: STRIKE_HIT + 10, back: 700 };
/** The flinch strip's (ANIMS.flinch): the hold and a slain unit's whole stay (frame 1, the
 *  recoil), then the recovery on the way back (frames 2 and 3). */
const FLINCH_MS = { hold: 140, back1: 260, back2: 380 };

/** The impact card each staged kind lands with (app/fx; anim-sprint/lib/impact_cards.py); a kind
 *  without one arrives as a streak. */
export const IMPACT_CARDS = { Bombard: "rubble" };
/** The impact card plan `P` lands with (the actor's own, else its kind's), or null. */
export const impactOf = (P) => (P?.snap && P.ranged ? P.card ?? (P.spell && SPELL_CARDS.includes(P.fx) ? `spell_${P.fx}` : null) ?? IMPACT_CARDS[P.kind] ?? null : null);
/** Whether card `card` appears in place on its target (a spell's: it does not fly in). */
const stillCard = (card) => typeof card === "string" && card.startsWith("spell_");
/** Cards drawn facing right, mirrored for a blow toward the left. */
const DIRECTED_CARDS = new Set(["hawk", "arrows", "javelin", "sling", "musket", "ram", ...MISSILES]);

/** The caption over the field while event `e` acts: the attack's name, or null for a plain strike or
 *  shot (a defensive strike is a shot) and for a charm (its name is over the units it lands on). */
export function captionOf(e) {
  if (!e || e.kind === "DefStrike" || isCharm(e)) return null;
  const k = stagedKind(e);
  if (k === "Spell") return spellName(e.spell);
  return k === "Strike" || k === "Shoot" || k === "None" ? null : k;
}
// The projectile is on the victim from the contact frame. Only its trailing impressions move.
const TRAIL_MS = 95;
/** The card's size for a blow that strikes the units at `pts` (their feet): one unit's at 1x, a
 *  splash's over the group, 2x or 3x by how wide it spreads (whole-pixel steps keep the pixel art
 *  even). */
export function cardScale(pts) {
  if (pts.length < 2) return 1;
  const xs = pts.map((p) => p[0]);
  return Math.max(...xs) - Math.min(...xs) > 150 ? 3 : 2;
}

const lerp = (a, b, k) => a + (b - a) * k;
const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
export const ease = {
  out: (t) => 1 - (1 - t) * (1 - t),
  inOut: (t) => (t < 0.5 ? 2 * t * t : 1 - 2 * (1 - t) * (1 - t)),
  outBack: (t) => 1 + 2.7 * Math.pow(t - 1, 3) + 1.7 * Math.pow(t - 1, 2),
};

/** A small seeded generator (mulberry32): the same action draws the same sparks every time. */
export function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The breathing of fighter `b` of side `side` at wall time `wall`: its vertical scale. */
export function breath(b, side, wall) {
  return 1 + BREATH_AMP * Math.sin((wall / BREATH_MS) * Math.PI * 2 + b * 0.83 + (side === 1 ? 1.7 : 0));
}

// ---------------------------------------------------------------------------------------------
// The plan of an action

/** A defensive strike is a shot, even when its striker stands in reserve. */
export const stagedKind = (e) => (e.kind === "DefStrike" ? "Shoot" : e.kind === "Cast" ? "Spell" : kindKey(e.kind));

/** How event `e` plays at 1x (ms); `card`: the actor's own impact card (its blows land as it,
 *  from its cell: staged as ranged, timed as its kind); `max`: the primary target's maximum HP
 *  (centi-HP), which weighs the blow. `snap: false` for an event with no blow (a unit afraid, an
 *  action with no one in reach): `impact` when it is folded in, `end` when the next may start.
 *  Else the snap's: `pre` (a melee dash-in's ms, else 0), `impact` (the contact frame: PRE for
 *  melee, else LEAD), `stop` (the hit-stop's ms), `hold` (the held beat, the stop included), `ret`
 *  (the ease back), `rest` (stillness before the next cut), `fates` (when its deaths and escapes
 *  show: the return's end), `end`, `hurt` (the blow's weight, 0..1), `shake` (the shake's px),
 *  `kn` (the knock's px), `shade` (a crit or a kill), and what it is (`kind`, `melee`, `ranged`,
 *  `heal`, `crit`, `kill`, `miss`, `escape`). */
export function planOf(e, card = null, max = null) {
  if (e.kind === "Afraid" || e.kind === "Building" || e.kind === "ShoreFire" || e.kind === "Starvation") return { snap: false, impact: 300, end: 800 };
  const hits = e.hits ?? [];
  // a charm or hex: the windup, then it lands on every unit it charmed at once (battle_spellfx.js)
  if (isCharm(e) && e.charmed?.length) {
    const [hold, ret, rest] = [1000, 240, 200];
    return { snap: true, kind: "Spell", charm: true, hex: !!e.charm.enemy, fx: e.fx ?? "arcane", spell: true, card: null, melee: false, ranged: false, heal: false, crit: false, kill: false, miss: false, escape: false, shade: false, hurt: 0, pre: WIND, stop: 0, hold, ret, rest, shake: 0, kn: 0, impact: WIND, fates: WIND + hold + ret, end: WIND + hold + ret + rest };
  }
  if (!hits.length && !e.heal) return { snap: false, impact: 120, end: 520 };
  const kind = stagedKind(e);
  const K = kindOf(kind);
  // Opening spells and mutations can belong to fighters with their own physical impact card.
  if (kind === "Spell") card = null;
  if (kind === "Shoot" && e.note === "Mutation") card = MUTATION_SHOT;
  const heal = !!e.heal && !hits.length;
  const meleeKind = !heal && !!K.melee;
  const melee = meleeKind && !card;
  const ranged = !melee && !heal;
  // a damage spell winds up, then flies (battle_spellfx.js)
  const spell = kind === "Spell" && ranged;
  const crit = hits.some((h) => h.crit && !h.miss);
  const kill = hits.some((h) => h.killed);
  const miss = hits.length > 0 && hits.every((h) => h.miss);
  const escape = !kill && hits.length > 0 && !!hits[0].withdrew;
  let hold;
  let ret = 240;
  let rest = 160;
  if (heal) hold = 560;
  else if (miss) [hold, ret, rest] = [480, 220, 140];
  else if (crit) [hold, ret] = [kill ? 1150 : 1050, 280];
  else if (kill) [hold, ret] = [900, 260];
  else if (escape) hold = 720;
  else if (meleeKind) hold = 680;
  // a bombard's card needs a beat longer to read
  else hold = kind === "Bombard" ? 760 : 620;
  // a kill leaves room for the fall to read before the next cut
  if (kill) rest = 440;
  // the blow's weight sets the stop, the shake and the knock
  const hurt = hurtOf(hits[0], max);
  const blow = !miss && !heal;
  const stop = !blow ? 0 : crit ? 130 : kill ? 110 : Math.round((60 + 50 * hurt) * (ranged ? 0.8 : 1));
  hold += stop;
  const shake = !blow ? 0 : Math.min(10, 2 + 6 * hurt + (crit ? 3 : 0) + (kill ? 2 : 0));
  const kn = 5 + 14 * hurt + (crit ? 5 : 0) + (kill ? 4 : 0);
  const pre = melee ? PRE : spell ? WIND : 0;
  const impact = melee ? PRE : spell ? WIND : LEAD;
  return { snap: true, kind, card: heal ? null : card, spell, fx: spell ? e.fx ?? "arcane" : null, melee, ranged, heal, crit, kill, miss, escape, shade: crit || kill, hurt, pre, stop, hold, ret, rest, shake, kn, impact, fates: impact + hold + ret, end: impact + hold + ret + rest };
}

/** How hard hit `h` is, 0..1: its damage over the target's maximum HP `max` (0.3 when that is
 *  unknown; 0 for a miss or no hit, a heal). */
export function hurtOf(h, max) {
  if (!h || h.miss) return 0;
  return max > 0 && Number.isFinite(h.dmg) ? clamp(h.dmg / max, 0, 1) : 0.3;
}

/** The target whose hit sets an event's weight: the first struck, or the one healed. */
export const primaryOf = (e) => (e.hits?.length ? e.hits[0].target : e.heal?.target ?? null);

/** Whether event `e` drops the rest of the field into the shade: a crit or a kill. */
export const shaded = (e) => !!planOf(e).shade;

/** The snap's phase `t` ms after the contact frame of plan `P`: `{t, k, q, c, hold, te, stop}`
 *  (`k` 1 through the hold, easing to 0 over the return; `q` = 1 - k; `te` ms since the hit-stop's
 *  release, 0 inside it; `c` the hold's progress from the release; `stop` inside the hit-stop),
 *  through a melee dash-in (`P.pre` ms before the contact frame) `{..., pre: true, u}` with `u`
 *  0..1 along it, or null before that and after the return. */
export function phaseOf(P, t) {
  if (!P?.snap || t < -P.pre || t >= P.hold + P.ret || (t < 0 && !P.pre)) return null;
  if (t < 0) return { t, k: 0, q: 0, c: 0, hold: false, pre: true, u: (t + P.pre) / P.pre, te: 0, stop: false };
  const te = Math.max(0, t - P.stop);
  if (t < P.hold) return { t, k: 1, q: 0, c: te / (P.hold - P.stop), hold: true, te, stop: t < P.stop };
  const q = ease.inOut((t - P.hold) / P.ret);
  return { t, k: 1 - q, q, c: 1, hold: false, te, stop: false };
}

/** The camera's shake `t` ms after the contact frame of plan `P`, for a blow along `dir`:
 *  `[dx, dy]` px, or null (none in the hit-stop; from the release it kicks along the blow by
 *  `P.shake` px and dies away, a third as much across). */
export function shakeAt(P, t, dir) {
  if (!P?.snap || !P.shake || t < P.stop) return null;
  const te = t - P.stop;
  if (te >= SHAKE.MS) return null;
  const d = P.shake * Math.exp(-te / SHAKE.TAU);
  const along = d * Math.cos((2 * Math.PI * te) / SHAKE.ALONG);
  const across = 0.3 * d * Math.sin((2 * Math.PI * te) / SHAKE.ACROSS);
  return [dir[0] * along - dir[1] * across, dir[1] * along + dir[0] * across];
}

/** How far the hit-stop's release has carried fighter `r` along the blow at phase `ph` (px):
 *  the struck knocked by `P.kn`, a melee attacker following through 3 px. */
export function recoilOf(P, r, ph) {
  if (ph.pre) return 0;
  const k = 1 - Math.exp(-ph.te / 60);
  if (r.actor) return P.melee ? 3 * k : 0;
  return r.kind === "hit" || r.kind === "kill" ? P.kn * k : 0;
}

/** The units event `e` stages and their roles: a Map fighter -> `{b, kind, action, primary, knock, h}`.
 *  The actor's kind: "melee", "shoot", "bombard", "spell" or "healer"; a target's: "hit", "kill",
 *  "miss", "escape" or "healed" (`primary`: the first target; the rest are its splash). */
export function rolesOf(e, card = null) {
  const P = planOf(e, card);
  const roles = new Map();
  if (!P.snap) return roles;
  const acting = P.heal ? "healer" : P.melee ? "melee" : P.spell ? "spell" : P.kind === "Bombard" ? "bombard" : "shoot";
  if (e.actor !== null && e.actor !== undefined) {
    roles.set(e.actor, { b: e.actor, kind: acting, actor: true, primary: false, knock: false, h: null });
  }
  if (P.charm) {
    e.charmed.forEach((b, n) => roles.set(b, { b, kind: P.hex ? "hexed" : "charmed", actor: false, primary: n === 0, knock: false, h: null }));
  } else {
    const list = P.heal ? [{ target: e.heal.target, heal: e.heal.amount }] : e.hits;
    list.forEach((h, n) => {
      const kind = h.heal !== undefined ? "healed" : h.miss ? "miss" : h.withdrew ? "escape" : h.killed ? "kill" : "hit";
      const was = roles.get(h.target);
      if (was && !was.actor) {
        // a bodyguard struck twice by one action (for an ally and for itself): one role, the sum of both
        if (kind === "kill" || was.kind === "miss") was.kind = kind;
        was.h = { ...was.h, dmg: (was.h.dmg ?? 0) + (h.dmg ?? 0), guarded: was.h.guarded ?? h.guarded, crit: was.h.crit || h.crit, killed: was.h.killed || h.killed };
        return;
      }
      roles.set(h.target, { b: h.target, kind, actor: false, primary: n === 0, knock: e.knocked?.unit === h.target, h });
    });
  }
  // Use the resolved blow. A grounded charge is a Strike, even if the row still says Charge.
  // A caster caught in its own charm or heal keeps the gesture alongside the target effects.
  const actor = roles.get(e.actor);
  if (actor && e.note !== "Recovery") {
    actor.action = P.kind === "Charge" ? "charge" : ACTION_POSE[acting];
    if (acting === "shoot") actor.shot = P.card;
  }
  return roles;
}

/** The staging of event `e`: its roles with their places (`home`: the feet at the start; `off`:
 *  the slide on the cut; `creep`: the drift through the hold; `ease`: ms to reach the slide, for a
 *  withdrawing unit), the line of the blow `dir`, the `contact` point, and the sparks and motes; null when
 *  it has no blow or nobody to stage. `at(b)`: fighter b's feet `{x, y, large, field}` (`field`
 *  false: off the field, a striker in the reserve: its shot starts there, but it is not staged;
 *  `max`: its maximum HP, for the blow's weight); `seed`: the action's. A melee attacker is set in
 *  front of its target on the target's lane and its blow runs straight across (`dir` horizontal);
 *  a shot keeps the true line between the cells. `path` is the attacker's way from its cell to its
 *  place (its `off`), `burst` the impact frame's wedges (crits and kills). */
export function stageOf(e, at, seed, card = null, limits = null) {
  const pt = primaryOf(e);
  const P = planOf(e, card, pt !== null && pt !== undefined ? at(pt)?.max ?? null : null);
  if (!P.snap) return null;
  const R = rng(seed);
  const all = rolesOf(e, card);
  const roles = new Map();
  for (const [b, r] of all) {
    const p = at(b);
    if (p && p.field !== false) roles.set(b, { ...r, home: [p.x, p.y], large: !!p.large, off: [0, 0], creep: [0, 0], ease: 0 });
  }
  const aAt = e.actor !== null && e.actor !== undefined ? at(e.actor) : null;
  const first = [...all.values()].find((r) => !r.actor);
  const tAt = at(first.b) ?? aAt;
  if (!tAt) return null;
  const A = aAt ?? tAt;
  // the line of the blow, from the attacker's feet to the target's
  let dx = tAt.x - A.x;
  let dy = tAt.y - A.y;
  const L = Math.hypot(dx, dy) || 1;
  dx /= L;
  dy /= L;
  const sep = 62 + (A.large ? 30 : 0) + (tAt.large ? 30 : 0);
  const dodgeSign = R() < 0.5 ? 1 : -1;
  const ar = e.actor !== null && e.actor !== undefined ? roles.get(e.actor) : null;
  // a melee blow straight across, the attacker before the target on its lane
  const across = P.melee && !!ar?.actor;
  if (across) [dx, dy] = [tAt.x > A.x ? 1 : -1, 0];
  if (ar && ar.actor) {
    if (across) [ar.off, ar.creep] = [[tAt.x - dx * 10 - dx * sep - A.x, tAt.y + 1 - A.y], [dx * 6, 0]];
    else if (P.heal || P.charm) [ar.off, ar.creep] = [[0, -4], [0, -2]];
    else if (P.kind === "Bombard") [ar.off, ar.creep] = [[dx * 10, dy * 10], [dx * 5, dy * 5]];
    // a shooter steps into the release
    else if (P.card) [ar.off, ar.creep] = [[dx * 6, dy * 6], [dx * 3, dy * 3]];
    else [ar.off, ar.creep] = [[-dx * 4, -dy * 4], [-dx * 2, -dy * 2]];
  }
  for (const r of roles.values()) {
    if (r.actor) continue;
    if (r.kind === "healed" || r.kind === "charmed") [r.off, r.creep] = [[0, -3], [0, -3]];
    else if (r.kind === "hexed") [r.off, r.creep] = [[0, 2], [0, 1]];
    else if (r.kind === "miss") {
      // Cut sideways on contact. No recoil, creep or slide into a dodge. A projectile
      // stays in the vacated lane, further from the silhouette than a melee swing.
      let side = dodgeSign * (P.ranged ? 37 : 27);
      const back = P.ranged ? 29 : 18;
      // Near a leader or a bottom panel, prefer the other sidestep if it
      // gives the pose and its label more room. Keep the same distance.
      if (limits) {
        const overflow = (d) => {
          const x = r.home[0] + dx * back - dy * d;
          const y = r.home[1] + dy * back + dx * d;
          const low = x < limits.LX0 || x > limits.LX1 ? Math.max(0, y + 12 - limits.LOW) : 0;
          return low + Math.max(0, limits.NUM + (r.large ? 172 : 156) - y);
        };
        if (overflow(-side) < overflow(side)) side = -side;
      }
      r.off = [dx * back - dy * side, dy * back + dx * side];
    } else if (r.kind === "escape") {
      r.off = [dx * 22 - dy * dodgeSign * 6, dy * 22 + dx * dodgeSign * 6];
      r.creep = [dx * 3, dy * 3];
      r.ease = 70;
    } else if (across && r.primary) [r.off, r.creep] = [[-dx * 10, 0], [dx * 7, 0]];
    else [r.off, r.creep] = [[dx * 5, dy * 5], [dx * 4, dy * 4]];
  }
  const held = (r) => [r.home[0] + r.off[0], r.home[1] + r.off[1]];
  const tr = roles.get(first.b);
  const [tx, ty] = tr && tr.kind !== "miss" ? held(tr) : [tAt.x, tAt.y];
  const [ax, ay] = ar ? held(ar) : [A.x, A.y];
  // where the blow lands: on the primary's torso, a little toward the attacker for melee
  const contact = P.melee ? [lerp(tx, ax, 0.22), lerp(ty, ay, 0.22) - 50] : [tx, ty - 46];
  // sparks off the contact; embers, dust or motes drifting through the hold
  const sparks = [];
  const nS = P.miss || P.heal || P.charm ? 0 : Math.round(6 + 10 * P.hurt) + (P.crit ? 6 : 0);
  for (const r of roles.values()) {
    if (r.actor || r.kind === "miss" || r.kind === "healed" || r.kind === "escape" || r.kind === "charmed" || r.kind === "hexed") continue;
    const c = r.primary ? contact : [held(r)[0], held(r)[1] - 46];
    // the impact card is the blow: no sparks over it
    const k = impactOf(P) || P.spell ? 0 : r.primary ? nS : Math.ceil(nS / 2);
    for (let s = 0; s < k; s++) {
      const a = Math.atan2(dy, dx) + (R() - 0.5) * 2.4;
      const v = 260 + R() * 320;
      sparks.push({ x: c[0], y: c[1], vx: Math.cos(a) * v, vy: Math.sin(a) * v * 0.8 - 60, gold: R() < 0.5, blood: P.kill && r.kind === "kill" && R() < 0.35, primary: r.primary });
    }
  }
  const tone = toneOf(e, P);
  const motes = [];
  const mc = P.heal ? [tAt.x, tAt.y - 40] : contact;
  for (let s = 0, nM = P.crit ? 22 : 14; s < nM; s++) {
    motes.push({ x: mc[0] + (R() - 0.5) * 200, y: mc[1] + (R() - 0.5) * 110, vy: -(10 + R() * 22), vx: (R() - 0.5) * 10, sw: 3 + R() * 6, ph: R() * 6.28, sz: R() < 0.3 ? 3 : 2, col: tone.motes[Math.floor(R() * tone.motes.length)], fade: 0.5 + R() * 0.5 });
  }
  const tilt = (R() - 0.5) * 1.2;
  // the impact frame's wedges, from a generator of their own
  const burst = [];
  if (P.shade) {
    const B = rng(seed ^ 0x5bd1e995);
    for (let s = 0; s < 18; s++) burst.push({ a: ((s + 0.2 + 0.6 * B()) / 18) * Math.PI * 2, w: 0.012 + 0.04 * B(), r0: 14 + 30 * B() });
  }
  return { P, roles, dir: [dx, dy], A: [A.x, A.y], T: [tAt.x, tAt.y], contact, sparks, motes, tone, tilt, path: ar ? ar.off : [0, 0], burst, seed };
}

/** The close-up's fit (frame px, at 1x): a figure taken as H px tall (HL a large one) and HW px
 *  either side of its feet (HWL); the highest a scaled head may reach (TOP: the damage number goes
 *  above it, under the top panels), the sides the pair stays within (X0..X1), how far below its
 *  feet a scaled figure's HP bar reaches (BAR), the bottom panels (from LOW down, left of LX0 and
 *  right of LX1), and the top panels' lower edge, which the damage number stays under (NUM). */
export const ZOOM = { H: 100, HL: 135, HW: 22, HWL: 35, TOP: 135, X0: 40, X1: 1240, BAR: 22, LOW: 502, LX0: 428, LX1: 852, NUM: 84 };

/** The close-up's limits (`ZOOM`'s X0, X1, TOP, LOW, LX0, LX1, NUM: frame px) as field (world)
 *  coordinates under camera `cam` (battle_stage.js), with the bottom panels' top at frame px `low`
 *  (the watch screen's ticker is lower than the plan's panels); the figures' sizes stay `ZOOM`'s
 *  (art px). `left`, `right`: the side panels' inner edges; `mid`: how high a number may stand
 *  between them, when that is not `high`. Without a camera, `ZOOM` itself. */
export function zoomLimits(cam = null, low = ZOOM.LOW, high = ZOOM.NUM, { left = ZOOM.LX0, right = ZOOM.LX1, mid = high } = {}) {
  if (!cam) return { ...ZOOM, LOW: low, NUM: high };
  const X = (x) => camToWorld(cam, [x, 0])[0];
  const Y = (y) => camToWorld(cam, [0, y])[1];
  return { ...ZOOM, X0: X(ZOOM.X0), X1: X(ZOOM.X1), LX0: X(left), LX1: X(right), TOP: Y(ZOOM.TOP), NUM: Y(high), MID: Y(mid), LOW: Y(low) };
}

/** Whether plan `P` is a close-up: a melee crit or kill, never under reduced motion (`reduced`). */
export const closeUp = (P, reduced = false) => !reduced && !!(P?.snap && P.melee && P.shade);

/** Point `p` (frame px) drawn under close-up `Z`. */
export const zmap = (Z, p) => [Z.ax + Z.ox + 2 * (p[0] - Z.ax), Z.ay + Z.oy + 2 * (p[1] - Z.ay)];

/** The close-up of staging `S` (stageOf), or null when its plan has none: the attacker and the
 *  primary target drawn 2x about `[ax, ay]` (the midpoint of their feet at their held places),
 *  shifted by `[ox, oy]` (whole frame px) only as far as keeps them, at their held places and where
 *  the hold leaves them (the creep, the knock), inside x X0..X1, their heads no higher than TOP,
 *  and their bars, under their feet, off the bottom panels (which win over TOP). */
export function zoomOf(S, reduced = false, L = ZOOM) {
  if (!S || !closeUp(S.P, reduced)) return null;
  const rs = [...S.roles.values()];
  const a = rs.find((r) => r.actor);
  const t = rs.find((r) => !r.actor && r.primary);
  if (!a || !t) return null;
  const held = (r) => [r.home[0] + r.off[0], r.home[1] + r.off[1]];
  const Z = { ax: Math.round((held(a)[0] + held(t)[0]) / 2), ay: Math.round((held(a)[1] + held(t)[1]) / 2), ox: 0, oy: 0 };
  const last = phaseOf(S.P, S.P.hold - 1);
  const [dx, dy] = S.dir;
  const box = [];
  for (const r of [a, t]) {
    const p = held(r);
    const kn = recoilOf(S.P, r, last);
    const hw = 2 * (r.large ? ZOOM.HWL : ZOOM.HW);
    const hh = 2 * (r.large ? ZOOM.HL : ZOOM.H);
    for (const f of [p, [p[0] + r.creep[0] + dx * kn, p[1] + r.creep[1] + dy * kn]]) {
      const [x, y] = zmap(Z, f);
      box.push({ x0: x - hw, x1: x + hw, top: y - hh, bot: y + ZOOM.BAR });
    }
  }
  const x0 = Math.min(...box.map((b) => b.x0));
  const x1 = Math.max(...box.map((b) => b.x1));
  // whole frame px, rounded inward
  const ox = x0 < L.X0 ? Math.ceil(L.X0 - x0) : x1 > L.X1 ? Math.floor(L.X1 - x1) : 0;
  let oy = Math.max(0, Math.ceil(L.TOP - Math.min(...box.map((b) => b.top))));
  const low = box.filter((b) => b.x0 + ox < L.LX0 || b.x1 + ox > L.LX1);
  if (low.length) oy = Math.min(oy, Math.floor(L.LOW - 4 - Math.max(...low.map((b) => b.bot))));
  return { ...Z, ox, oy };
}

/** The colours of an action: a heal's green, a damage spell's cyan and the magic bolt's lilac,
 *  the dust of a miss, else embers. `rgb` the flare's, `light` a glow's, `motes` the drift's. */
export function toneOf(e, P = planOf(e)) {
  if (P.heal) return { rgb: "125, 255, 176", light: "#a8ffcc", motes: ["#a8ffcc", "#e6fff0", "#7dffb0"] };
  // a spell's, by its look (battle_spellfx.js: fire's orange, frost's pale blue, ...)
  if (P.kind === "Spell") {
    const st = fxOf(e);
    return { rgb: st.rgb, light: st.light, dark: st.dark, motes: st.motes };
  }
  if (P.miss) return { rgb: "217, 205, 176", light: "#efe6d0", motes: ["#d9cdb0", "#bfb299", "#efe6d0"] };
  if (P.kind === "Bombard") return { rgb: "200, 180, 150", light: "#efe6d0", motes: ["#d9cdb0", "#c9a46a", "#a3804d", "#efe6d0"] };
  return { rgb: "255, 240, 200", light: "#ffd890", motes: ["#ffb347", "#ffd890", "#ff7b3a", "#fff2c0"] };
}

/** The pose of a unit in role `r` (`{kind, primary}`, and `tone` for a caster) at phase `ph`:
 *  `anim`/`ms` a frame of its strip (when `animated`: `clean` drops the strike frames' smear), or
 *  one of its key poses (`keys`, a Set), else its
 *  sprite under `lean` (radians, + forward) and `scale`; and `tint`/`tintA`, `glow`. */
export function poseOf(r, ph, animated, tone = null, keys = null) {
  const p = { anim: null, ms: 0, clean: false, lean: 0, scale: 1, tint: null, tintA: 0, glow: null };
  // the dash-in shows the swing's last smear (the contact frame then cuts to the blow)
  const { t, k, q, c } = ph.pre ? { t: 0, k: 1, q: 0, c: 0 } : ph;
  switch (r.kind) {
    case "melee":
      if (animated) Object.assign(p, { anim: "strike", clean: true, ms: ph.pre ? STRIKE_MS.cut : q > 0.5 ? STRIKE_MS.back : STRIKE_MS.hold });
      else Object.assign(p, { lean: 0.24 * k, scale: 1 + 0.08 * k });
      break;
    case "shoot":
      Object.assign(p, { lean: -0.07 * k, scale: 1 + 0.04 * k });
      break;
    case "bombard":
      Object.assign(p, { lean: -0.05 * k, scale: 1 + 0.04 * k });
      break;
    case "spell":
    case "healer": {
      const col = tone?.light ?? (r.kind === "healer" ? "#a8ffcc" : "#d8b8ff");
      // through a windup the glow builds
      const kk = ph.pre ? ph.u : k;
      Object.assign(p, { scale: 1 + 0.05 * kk, glow: kk > 0.4 ? col : null, tint: col, tintA: (0.35 - 0.2 * c) * kk });
      break;
    }
    case "hit":
    case "kill": {
      // a hit recovers through the flinch's last frames on the way back; the slain keep the
      // recoil and fall after the return
      if (animated) Object.assign(p, { anim: "flinch", ms: ph.hold || r.kind === "kill" ? FLINCH_MS.hold : q < 0.5 ? FLINCH_MS.back1 : FLINCH_MS.back2 });
      else p.lean = -(r.kind === "kill" ? 0.26 : 0.2) * k;
      // full white through the hit-stop, gone 110 ms after the release
      if (ph.stop || ph.te < 110) Object.assign(p, { tint: "#ffffff", tintA: ph.stop ? 1 : 1 - ph.te / 110 });
      else if (r.kind === "kill") Object.assign(p, { tint: "#ff3a2a", tintA: (0.28 + 0.1 * Math.sin(t / 90)) * k });
      break;
    }
    case "miss":
      if (keys?.has("dodge")) p.anim = "dodge";
      else p.lean = -0.31 * k;
      break;
    case "escape":
      Object.assign(p, { lean: -0.18 * k, tint: "#bfe3ff", tintA: 0.3 * k });
      break;
    case "healed":
      Object.assign(p, { glow: k > 0.4 ? "#7dffb0" : null, tint: "#7dffb0", tintA: (0.3 - 0.15 * c) * k });
      break;
    case "charmed":
      Object.assign(p, { glow: k > 0.4 ? tone?.light ?? "#ffffff" : null, tint: tone?.light ?? "#ffffff", tintA: (0.32 - 0.16 * c) * k });
      break;
    case "hexed":
      Object.assign(p, { tint: tone?.dark ?? "#2a1238", tintA: (0.45 - 0.2 * c) * k, lean: -0.05 * k });
      break;
  }
  // Hold the same weapon through the approach, impact and return. Each drawing supplies its
  // usual action as "attack", with other actions in their own slots. Strips still supply the
  // default strike and flinch. Recruits sharing a figure can shoot with different equipment.
  const action = r.shot && keys?.has(r.shot) ? r.shot : r.action ?? ACTION_POSE[r.kind];
  const key = action ? "attack" : r.kind === "hit" || r.kind === "kill" ? "hit" : null;
  if (action && keys?.has(action)) Object.assign(p, { anim: action, clean: false, ms: 0, lean: 0, scale: 1 });
  else if (key && !p.anim && keys?.has(key)) Object.assign(p, { anim: key, ms: 0, lean: 0, scale: 1 });
  return p;
}

const ACTION_POSE = { melee: "melee", shoot: "shoot", bombard: "bombard", spell: "cast", healer: "heal" };

// ---------------------------------------------------------------------------------------------
// The snap on the stage

/** The strike frames carry a translucent smear behind the blade; frozen on the field it reads as
 *  a grey slab, and the slash replaces it. `destination-in` with the frame itself raises alpha to
 *  the 4th power: the smear (alpha about 0.5) all but vanishes, the solid pixels stay. */
const CLEAN = new Map();
function clean(p) {
  if (!p?.anim) return p;
  const key = `${p.im.src}|${p.sx}`;
  let c = CLEAN.get(key);
  if (!c) {
    c = document.createElement("canvas");
    c.width = p.w;
    c.height = p.h;
    // the silhouettes' cache keys on `src`
    c.src = `clean:${key}`;
    const g = c.getContext("2d");
    g.drawImage(p.im, p.sx, 0, p.w, p.h, 0, 0, p.w, p.h);
    g.globalCompositeOperation = "destination-in";
    for (let k = 0; k < 3; k++) g.drawImage(p.im, p.sx, 0, p.w, p.h, 0, 0, p.w, p.h);
    CLEAN.set(key, c);
  }
  return { im: c, sx: 0, w: p.w, h: p.h, ax: p.ax, ay: p.ay };
}

const FONT = "Vollkorn, Georgia, serif";
/** Where the caption's plaque stands (frame px: its centre), under the top panels. */
const CAPTION = { x: FRAME_W / 2, y: 112 };

/** The shade round the pair on a crit or a kill: [how far out of its pool of light, how dark]. */
const SHADE = [[0, 0.3], [0.45, 0.52], [1, 0.8]];

/** How dark the shade is `u` (0..1) of the way out. */
function shadeAt(u) {
  const i = u < SHADE[1][0] ? 0 : 1;
  const [[u0, a0], [u1, a1]] = [SHADE[i], SHADE[i + 1]];
  return lerp(a0, a1, (u - u0) / (u1 - u0));
}

/** How role `r` is drawn on the impact frame (`flat`): the attacker an ink cut-out, the struck
 *  white ones edged in `col`, the rest as they are (null). */
function solidOf(r, flat, col) {
  if (!flat) return null;
  return r.actor ? { fill: "#0b0816", line: "#ffffff" } : r.kind === "hit" || r.kind === "kill" ? { fill: "#ffffff", line: col } : null;
}

export class Snap {
  /** `env`, the watch screen's battle: `feet(b)` -> [x, y] (its cell now, the knock-backs so far
   *  included), `onField(b)`, `large(b)`, `side(b)`, `pic(b, anim, ms, loop)` -> a picture (its
   *  sprite when it has no such strip) or null, `animated(b)`, `card(b)` (the impact card every blow
   *  of its lands as) and `shot(b)` (the one its shots and bombards land as), `flip(b)` (drawn mirrored),
   *  `leftArt(b)` (its art faces left: a lean follows the way it faces as drawn, `leanTurn`),
   *  `bar(b)` -> `{hp, max}` (null: no bar), `reduced()` (reduced motion). */
  constructor(env) {
    this.env = env;
    this.cur = null;
    /** The dark laid over the field by the last `drawOver`, where the ground goes on
     *  beyond the frame: over and under it on a `tall` screen, else beside it. */
    this.dim = 0;
    this.tall = false;
  }

  /** Nothing staged (a seek, a replay from the start). */
  reset() {
    this.cur = null;
  }

  /** Stages event `e`, the log's `seq`th, starting at replay time `now`; returns its plan
   *  (`planOf`: times after `now`). */
  begin(e, now, seq) {
    const env = this.env;
    const actor = e.actor !== null && e.actor !== undefined ? e.actor : null;
    const kind = stagedKind(e);
    const ranged = kind === "Shoot" || kind === "Bombard";
    const card = actor === null ? null : env.card?.(actor) ?? (ranged ? env.shot?.(actor) : null) ?? null;
    const maxOf = (b) => (b !== null && b !== undefined ? env.bar(b)?.max ?? null : null);
    const P = planOf(e, card, maxOf(primaryOf(e)));
    this.cur = null;
    if (!P.snap) return P;
    const at = (b) => {
      const [x, y] = env.feet(b);
      return { x, y, large: env.large(b), field: env.onField(b), max: maxOf(b) };
    };
    const L = env.limits?.() ?? ZOOM;
    const S = stageOf(e, at, (seq + 1) * 7919 + (e.actor ?? 0) * 131 + 17, card, L);
    if (S) this.cur = { e, t0: now + P.impact, ...S, L, Z: zoomOf(S, env.reduced(), L), caption: captionOf(e) };
    return P;
  }

  /** The close-up the staged action is drawn under at phase `ph` (through the held beat), or null. */
  zoom(ph) {
    return ph?.hold ? this.cur?.Z ?? null : null;
  }

  /** The phase of the staged action at replay time `now` (`phaseOf`), or null. */
  phase(now) {
    return this.cur ? phaseOf(this.cur.P, now - this.cur.t0) : null;
  }

  /** Whether fighter `b` is lifted out of the board at `now` (drawn by `drawOver`, not the stage):
   *  the staged units, only the actor through a dash-in. */
  lifts(b, now) {
    const ph = this.phase(now);
    if (!ph) return false;
    return ph.pre ? b === this.cur.e.actor && this.cur.roles.has(b) : this.cur.roles.has(b);
  }

  /** The stage's shake at `now`, or null. */
  shake(now) {
    if (!this.cur || this.env.reduced()) return null;
    return shakeAt(this.cur.P, now - this.cur.t0, this.cur.dir);
  }

  /** What is staged at `now`, for the dev hooks: `{kind, shade, crit, kill, roles: {b: role's
   *  kind}, t (ms after the contact frame), hold, zoom (the close-up on)}`, or null. */
  info(now) {
    const ph = this.phase(now);
    if (!ph) return null;
    const C = this.cur;
    return { kind: C.P.kind, shade: C.P.shade, crit: C.P.crit, kill: C.P.kill, roles: Object.fromEntries([...C.roles].map(([b, r]) => [b, r.kind])), t: ph.t, hold: ph.hold, zoom: !!this.zoom(ph) };
  }

  /** Draws the staged action over the stage `stage` (after its `draw`): the shade, the lifted pair,
   *  the blow's marks, the numbers. `now` replay time, `wall` the page's (the breathing). */
  drawOver(stage, now, wall) {
    this.dim = 0;
    this.tall = stage.stacked;
    this.drawStaged(stage, now, wall);
    stage.setDim(this.dim);
  }

  drawStaged(stage, now, wall) {
    const ph = this.phase(now);
    if (!ph) return;
    if (ph.pre) {
      if (this.cur.P.melee) this.drawDash(stage, ph, wall);
      else this.drawWindup(stage, ph, wall);
      return this.drawCaption(stage, ph);
    }
    const C = this.cur;
    const g = stage.g;
    const [sx, sy] = (this.shake(now) ?? [0, 0]).map(Math.round);
    // the impact frame: the opening of a crit's or a kill's hit-stop
    const flat = C.P.shade && ph.t < Math.min(C.P.stop, 80) && !this.env.reduced();
    const Z = this.zoom(ph);
    if (Z) return this.drawClose(stage, ph, wall, sx, sy, flat, Z), this.drawCaption(stage, ph);
    g.save();
    stage.base();
    if (flat) this.drawBurst(stage, g, sx, sy);
    else if (C.P.shade) this.drawShade(g, ph, sx, sy);
    stage.base(sx, sy);
    this.drawTrail(g, ph, wall);
    const order = [...C.roles.values()].sort((a, b) => a.home[1] + a.off[1] - (b.home[1] + b.off[1]));
    if (ph.t < 270 && !this.env.reduced()) {
      for (const r of order) if (r.kind === "miss") this.drawEcho(g, r, ph);
    }
    this.drawImpact(g, ph, "back");
    const col = C.P.crit ? "#ffd36a" : "#ff5a48";
    for (const r of order) if (r.kind !== "miss") this.drawRole(stage, g, r, ph, wall, solidOf(r, flat, col));
    this.drawImpact(g, ph, "front");
    // A dodging figure passes in front of the projectile. It never gets the struck overlay.
    for (const r of order) if (r.kind === "miss") this.drawRole(stage, g, r, ph, wall);
    // the hard-edged marks on the pixel grid, the soft light on the stage
    this.drawMarks(pixLayer(sx, sy), ph, g);
    blit(stage);
    this.drawTexts(g, ph, null, stage.textScale);
    g.restore();
    this.drawCaption(stage, ph);
  }

  /** The attack's name (`captionOf`) on a plaque at the top of the field, from the action's start
   *  through its hold: it pops in, holds and fades over the return. In frame coordinates. */
  drawCaption(stage, ph) {
    const text = this.cur.caption;
    if (!text) return;
    const g = stage.g;
    const n = stage.n || 1;
    // ms since the action began: into its windup or dash-in, else from its lead
    const since = ph.pre ? ph.u * this.cur.P.pre : this.cur.P.pre + ph.t;
    const pop = since < 110 ? 1.25 - 0.25 * ease.outBack(since / 110) : 1;
    g.save();
    g.setTransform(n, 0, 0, n, 0, 0);
    g.globalAlpha = ph.pre || ph.hold ? Math.min(1, since / 60) : ph.k;
    g.font = `700 26px ${FONT}`;
    const w = Math.ceil(g.measureText(text).width) + 56;
    const hh = 22;
    const size = pop * Math.min(stage.textScale, (FRAME_W - 100) / w);
    g.translate(CAPTION.x, CAPTION.y);
    g.scale(size, size);
    // a plaque like the panels': navy, a gold edge, pointed ends, a fine inner line
    g.beginPath();
    g.moveTo(-w / 2 - 14, 0);
    g.lineTo(-w / 2, -hh);
    g.lineTo(w / 2, -hh);
    g.lineTo(w / 2 + 14, 0);
    g.lineTo(w / 2, hh);
    g.lineTo(-w / 2, hh);
    g.closePath();
    g.fillStyle = "rgba(12, 18, 52, 0.94)";
    g.fill();
    g.lineWidth = 3;
    g.strokeStyle = "#d9ae4f";
    g.stroke();
    g.lineWidth = 1;
    g.strokeStyle = "rgba(255, 230, 160, 0.45)";
    g.strokeRect(-w / 2 + 6, -hh + 5, w - 12, 2 * hh - 10);
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.lineJoin = "round";
    g.lineWidth = 5;
    g.strokeStyle = "rgba(8, 6, 18, 0.95)";
    g.strokeText(text, 0, 1);
    g.fillStyle = "#ffe7a6";
    g.fillText(text, 0, 1);
    g.restore();
  }

  /** The held beat of a close-up (`Z`, zoomOf): the shade (or the impact frame's ground), the
   *  splash at 1x on its cells with its marks, then the pair, its afterimages and its marks under
   *  the 2x transform (the hard marks' 1x layer blitted through it unsmoothed, as coarse as the
   *  sprites), its bars under its feet; the numbers at their usual size over the scaled heads. */
  drawClose(stage, ph, wall, sx, sy, flat, Z) {
    const C = this.cur;
    const g = stage.g;
    const pair = (r) => r.actor || r.primary;
    const col = C.P.crit ? "#ffd36a" : "#ff5a48";
    const order = [...C.roles.values()].sort((a, b) => a.home[1] + a.off[1] - (b.home[1] + b.off[1]));
    g.save();
    stage.base();
    if (flat) this.drawBurst(stage, g, sx, sy, Z);
    else this.drawShade(g, ph, sx, sy, Z);
    stage.base(sx, sy);
    for (const r of order) if (!pair(r)) this.drawRole(stage, g, r, ph, wall, solidOf(r, flat, col));
    this.drawMarks(pixLayer(sx, sy), ph, g, "rest");
    blit(stage);
    stage.base(sx, sy);
    zoomT(g, Z);
    g.imageSmoothingEnabled = false;
    this.drawTrail(g, ph, wall);
    for (const r of order) if (pair(r)) this.drawRole(stage, g, r, ph, wall, solidOf(r, flat, col), true);
    this.drawMarks(pixLayer(0, 0), ph, g, "pair");
    blit(stage, Z, sx, sy);
    stage.base(sx, sy);
    this.drawTexts(g, ph, Z, stage.textScale);
    g.restore();
  }

  /** A spell's windup (battle_spellfx.js; the owner's pick of 2026-12-09, "rune ring + charge orb"):
   *  the field dims; a rune ring draws itself round the caster's feet; the caster lifts and raises its
   *  hands, its element gathering to them as an orb swells there, crackling; at the flight's start the
   *  orb collapses into a flare and the spell flies to its targets (a charm, which does not fly, lands
   *  on the flare). */
  drawWindup(stage, ph, wall) {
    const C = this.cur;
    const ar = C.roles.get(C.e.actor);
    if (!ar) return;
    const g = stage.g;
    const st = fxOf(C.e);
    const { g: w, f } = windOf(ph.u);
    const tw = ph.u * C.P.pre;
    const [fx, fy] = ar.home;
    const lift = Math.round(6 * ease.out(Math.min(1, w / 0.9)));
    const A = [fx, fy - lift];
    g.save();
    // the field drops a little into the dark (none under reduced motion: no flashes)
    if (!this.env.reduced()) {
      g.setTransform(1, 0, 0, 1, 0, 0);
      this.dim = 0.26 * ease.out(Math.min(1, ph.u / 0.3));
      g.fillStyle = `rgba(6, 4, 18, ${this.dim})`;
      g.fillRect(0, 0, g.canvas.width, g.canvas.height);
    }
    stage.base();
    ring(pixLayer(0, 0), g, fx, fy, w, tw, st);
    blit(stage);
    stage.base();
    // idle, then its attack pose (its hands raised) under a growing glow
    const raised = w >= 0.35 ? (w - 0.35) / 0.65 : -1;
    let pic = null;
    let po = { anim: null, ms: 0, lean: 0, scale: 1, tint: null, tintA: 0, glow: null };
    if (raised >= 0) ({ pic, po } = this.dashPic(ar, ph, wall));
    if (raised >= 0 && (po.anim === "attack" || po.anim === "cast")) Object.assign(po, { tint: st.light, tintA: 0.35 * raised, glow: raised > 0.3 ? st.light : null });
    if (!pic) pic = this.env.pic(ar.b, this.env.animated(ar.b) ? "idle" : null, wall + ar.b * 137, true);
    if (pic) this.drawFig(stage, g, ar, pic, A, po, breath(ar.b, this.env.side(ar.b), wall), 1, null);
    const h = pixLayer(0, 0);
    // A charm can target its caster or allies behind them. Their hands still face the foe.
    const hand = handOf(A, this.env.side(ar.b));
    gather(h, g, st, A, hand, w, tw, C.seed);
    orb(h, g, st, hand, w, f, tw, C.seed);
    if (f > 0 && !C.P.charm) flight(h, g, st, hand, this.torsos(), C.dir, f, tw, { proj: spellPic(C.P.fx, "proj") }, C.seed, this.sky());
    blit(stage);
    g.restore();
  }

  /** The torsos of the units the staged action strikes, the first's first, as they stand. */
  torsos() {
    return [...this.cur.roles.values()].filter((r) => !r.actor && r.kind !== "miss" && r.kind !== "escape").sort((a, b) => b.primary - a.primary).map((r) => [r.home[0], r.home[1] - 46]);
  }

  /** Where light and stars come down from: well over the highest staged head. */
  sky() {
    return Math.min(...[...this.cur.roles.values()].map((r) => r.home[1])) - 300;
  }

  /** The dash-in: the actor alone, in its cut pose, from its cell to its place along
   *  an ease-out, three afterimages behind it. */
  drawDash(stage, ph, wall) {
    const C = this.cur;
    const ar = C.roles.get(C.e.actor);
    if (!ar) return;
    const g = stage.g;
    const { pic, po } = this.dashPic(ar, ph, wall);
    if (!pic) return;
    const along = (u) => {
      const k = 1 - Math.pow(1 - u, 3);
      return [ar.home[0] + ar.off[0] * k, ar.home[1] + ar.off[1] * k];
    };
    const o = { flip: this.env.flip(ar.b), left: this.env.leftArt(ar.b), scale: po.scale, lean: po.lean };
    g.save();
    stage.base();
    for (const [d, a] of [[0.54, 0.09], [0.36, 0.18], [0.18, 0.3]]) {
      if (ph.u - d < 0) continue;
      const [x, y] = along(ph.u - d);
      drawPicX(g, pic, x, y, { ...o, alpha: a });
    }
    this.drawFig(stage, g, ar, pic, along(ph.u), po, breath(ar.b, this.env.side(ar.b), wall), 1, null);
    g.restore();
  }

  /** The actor's dash-in picture and pose. */
  dashPic(ar, ph, wall) {
    const env = this.env;
    const animd = env.animated(ar.b);
    const po = poseOf(ar, { ...ph, pre: true }, animd, this.cur.tone, env.keys?.(ar.b) ?? null);
    let pic = po.anim ? env.pic(ar.b, po.anim, po.ms, false) : null;
    if (pic && po.clean) pic = clean(pic);
    return { pic: pic ?? env.pic(ar.b, animd ? "idle" : null, wall + ar.b * 137, true), po };
  }

  /** After a long dash-in, its afterimages left on the way, fading over 140 ms behind the pair. */
  drawTrail(g, ph, wall) {
    const C = this.cur;
    const ar = C.P.pre ? C.roles.get(C.e.actor) : null;
    if (!ar || ph.t >= 140 || Math.hypot(...C.path) <= 40) return;
    const { pic, po } = this.dashPic(ar, ph, wall);
    if (!pic) return;
    const o = { flip: this.env.flip(ar.b), left: this.env.leftArt(ar.b), scale: po.scale, lean: po.lean };
    for (const [f, a] of [[0.25, 0.09], [0.5, 0.18], [0.75, 0.3]]) drawPicX(g, pic, ar.home[0] + C.path[0] * f, ar.home[1] + C.path[1] * f, { ...o, alpha: a * (1 - ph.t / 140) });
  }

  /** The impact frame's ground: the field under a flat dark, wedges of light bursting from the
   *  contact out past the frame (gold on a crit, red on a kill); under close-up `Z`, 2x from the
   *  scaled contact. */
  drawBurst(stage, g, sx, sy, Z = null) {
    const C = this.cur;
    this.dim = 0.86;
    g.fillStyle = `rgba(5, 4, 14, ${this.dim})`;
    g.fillRect(0, 0, FRAME_W, FRAME_H);
    const h = Z ? pixLayer(0, 0) : pixLayer(sx, sy);
    const [cx, cy] = C.contact;
    const far = Math.hypot(FRAME_W, FRAME_H);
    h.fillStyle = C.P.crit ? "#ffd36a" : "#ff5a48";
    h.globalAlpha = 0.85;
    for (const w of C.burst) {
      h.beginPath();
      h.moveTo(cx + Math.cos(w.a) * w.r0, cy + Math.sin(w.a) * w.r0);
      h.lineTo(cx + Math.cos(w.a - w.w) * far, cy + Math.sin(w.a - w.w) * far);
      h.lineTo(cx + Math.cos(w.a + w.w) * far, cy + Math.sin(w.a + w.w) * far);
      h.closePath();
      h.fill();
    }
    if (Z) blit(stage, Z, sx, sy);
    else blit(stage);
  }

  /** Two translucent impressions mark the space just vacated, behind the projectile. */
  drawEcho(g, r, ph) {
    const pic = this.env.pic(r.b, null, 0, false);
    if (!pic) return;
    const sil = silhouette(pic, this.env.flip(r.b), "#99e6ff");
    g.save();
    for (const d of [0, 0.44]) {
      g.globalAlpha = (0.38 - d * 0.32) * (1 - ph.t / 270);
      g.drawImage(sil, Math.round(r.home[0] + r.off[0] * d - pic.ax), Math.round(r.home[1] + r.off[1] * d - pic.ay));
    }
    g.restore();
  }

  /** Volleys and piercing bolts put one missile over each victim, following the
   *  recoil. On a miss it stays at the vacated cell. Rubble and explosions span
   *  the group instead. Spell cards have their own per-target scale below. */
  impactsAt(ph) {
    const C = this.cur;
    const separate = C.P.kind === "Shoot" || C.P.card === "bolt";
    const marks = [];
    for (const r of C.roles.values()) {
      if (r.actor) continue;
      const evaded = r.kind === "miss" || r.kind === "escape";
      if (evaded && !separate) continue;
      marks.push({ feet: evaded ? r.home : this.heldAt(r, ph, true), scale: 1 });
    }
    if (!marks.length) return [{ feet: C.T, scale: 1 }];
    if (separate || marks.length === 1) return marks;
    const pts = marks.map((m) => m.feet);
    const x = pts.reduce((a, p) => a + p[0], 0) / pts.length;
    const y = pts.reduce((a, p) => a + p[1], 0) / pts.length + 24;
    return [{ feet: [x, y], scale: cardScale(pts) }];
  }

  /** Draw either side of the impact, fading over the return. */
  drawImpact(g, ph, layer) {
    const C = this.cur;
    const card = impactOf(C.P);
    const im = card ? impactPic(card, layer) : null;
    if (!im) return;
    // a spell's card is simply there on each unit it strikes, grown in over a few frames
    if (stillCard(card)) {
      g.save();
      g.imageSmoothingEnabled = false;
      g.globalAlpha = ph.hold ? 1 : ph.k;
      const grow = layer === "back" ? 1 : ph.t < 60 ? 0.7 + (0.3 * ph.t) / 60 : 1;
      for (const r of C.roles.values()) {
        if (r.actor || r.kind === "miss" || r.kind === "escape") continue;
        const [fx, fy] = this.heldAt(r, ph);
        const w = Math.round(im.width * grow * (r.primary ? 1 : 0.75));
        const h = Math.round(im.height * grow * (r.primary ? 1 : 0.75));
        g.drawImage(im, Math.round(fx - w / 2), Math.round(fy + 2 - h), w, h);
      }
      g.restore();
      return;
    }
    for (const mark of this.impactsAt(ph)) this.drawProjectile(g, ph, layer, card, im, mark);
  }

  drawProjectile(g, ph, layer, card, im, { feet: [fx, fy], scale: big }) {
    const [dx, dy] = this.cur.dir;
    const w = im.width * big, h = im.height * big;
    // The old javelin pair is drawn down-left. The single shots are drawn right,
    // with the damaging end near the leading edge. Put that end over the body.
    const mirror = card === "javelin" ? dx > 0 : DIRECTED_CARDS.has(card) && dx < 0;
    const offset = MISSILES.includes(card) && card !== "web" ? -Math.sign(dx) * w * 0.22 : 0;
    g.save();
    g.imageSmoothingEnabled = false;
    g.translate(Math.round(fx + offset + w * (mirror ? 0.5 : -0.5)), Math.round(fy + 2 - h));
    if (mirror) g.scale(-1, 1);
    const fade = ph.hold ? 1 : ph.k;
    if (layer === "front" && ph.t < TRAIL_MS && !this.env.reduced()) {
      const tail = 1 - ph.t / TRAIL_MS;
      for (const n of [3, 2, 1]) {
        g.globalAlpha = fade * tail * (0.28 - n * 0.065);
        const step = n * 26 * tail;
        g.drawImage(im, Math.round((mirror ? dx : -dx) * step), Math.round((-dy - 0.34) * step), w, h);
      }
    }
    g.globalAlpha = fade;
    g.drawImage(im, 0, 0, w, h);
    g.restore();
  }

  /** A soft pool of light (`SHADE`) on the pair, the rest of the field dropped into the dark; under close-up
   *  `Z`, on the scaled pair and sized to it. */
  drawShade(g, ph, sx, sy, Z = null) {
    const roles = [...this.cur.roles.values()].filter((r) => !Z || r.actor || r.primary);
    const pts = roles.map((r) => {
      const [x, y] = Z ? zmap(Z, [r.home[0] + r.off[0], r.home[1] + r.off[1]]) : [r.home[0] + r.off[0], r.home[1] + r.off[1]];
      return [x, y - (Z ? 100 : 50)];
    });
    if (!pts.length) return;
    const cx = pts.reduce((a, p) => a + p[0], 0) / pts.length;
    const cy = pts.reduce((a, p) => a + p[1], 0) / pts.length;
    const spread = Math.max(...pts.map((p) => Math.hypot(p[0] - cx, (p[1] - cy) * 1.6)));
    const r0 = spread + (Z ? 100 : 50);
    const [from, to] = [r0 * 0.5, r0 + 260];
    const gr = g.createRadialGradient(cx + sx, cy + sy, from, cx + sx, cy + sy, to);
    for (const [u, a] of SHADE) gr.addColorStop(u, `rgba(5, 4, 14, ${a * ph.k})`);
    // the ground beyond the canvas takes the shade its edges have
    const over = Math.hypot(FRAME_W / 2 - cx, FRAME_H / 2);
    const edge = (d) => shadeAt(clamp((d - from) / (to - from), 0, 1));
    this.dim = ph.k * (this.tall ? edge(over) : (edge(cx) + edge(FRAME_W - cx)) / 2);
    g.fillStyle = gr;
    g.fillRect(0, 0, FRAME_W, FRAME_H);
  }

  /** Role `r`'s figure at phase `ph`; `solid`: `{fill, line}`, drawn as a flat cut-out (the
   *  impact frame); `under`: its HP bar under its feet (the close-up). */
  drawRole(stage, g, r, ph, wall, solid = null, under = false) {
    const env = this.env;
    const b = r.b;
    const [fx, fy] = env.feet(b);
    const held = this.heldAt(r, ph, true);
    // the return goes to the cell it stands on now (a row back after a knock-back, with a hop)
    const pos = ph.hold ? held : [lerp(held[0], fx, ph.q), lerp(held[1], fy, ph.q) - (r.knock ? Math.sin(Math.PI * ph.q) * 16 : 0)];
    const animd = env.animated(b);
    const po = poseOf(r, ph, animd, this.cur.tone, env.keys?.(b) ?? null);
    let pic = po.anim ? env.pic(b, po.anim, po.ms, false) : null;
    if (pic && po.clean) pic = clean(pic);
    pic = pic ?? env.pic(b, animd ? "idle" : null, wall + b * 137, true);
    if (!pic) return;
    // The active silhouettes stay on their key frame. Idle breathing resumes on return.
    const sy = ph.hold ? 1 : breath(b, env.side(b), wall);
    this.drawFig(stage, g, r, pic, pos, po, sy, Math.min(1, 0.35 + ph.k), solid, under);
  }

  /** Picture `pic` of role `r` with its feet at `pos` in pose `po`: its contact shadow, its ink
   *  outline (or, `solid`, as a flat cut-out), its HP bar (over its head, or `under` its feet, its
   *  top 4 px below them). */
  drawFig(stage, g, r, pic, pos, po, sy, alpha, solid, under = false) {
    const env = this.env;
    const b = r.b;
    const [fx, fy] = env.feet(b);
    const flip = env.flip(b);
    const left = env.leftArt(b);
    // a contact shadow once the figure has left its cell
    const moved = Math.hypot(pos[0] - fx, pos[1] - fy);
    if (moved > 6) {
      g.save();
      g.globalAlpha = Math.min(0.32, moved / 60);
      g.fillStyle = "#05040c";
      g.beginPath();
      g.ellipse(pos[0], pos[1] + 1, r.large ? 46 : 24, r.large ? 15 : 8, 0, 0, Math.PI * 2);
      g.fill();
      g.restore();
    }
    if (solid) this.solid(g, pic, pos[0], pos[1], { flip, left, scale: po.scale, sy, lean: po.lean }, solid);
    else {
      this.ink(g, pic, pos[0], pos[1], { flip, left, scale: po.scale, sy, lean: po.lean, alpha });
      drawPicX(g, pic, pos[0], pos[1], { flip, left, scale: po.scale, sy, lean: po.lean, tint: po.tint, tintA: po.tintA, glow: po.glow });
    }
    const bar = env.bar(b);
    // Stage.bar puts the bar's top 108 px (124 large) above the feet
    if (bar) stage.bar({ x: pos[0], y: pos[1], dy: under ? (r.large ? 124 : 108) + 4 : 0, large: r.large, side: env.side(b), bar });
  }

  /** A figure as a flat cut-out: `fill` inside a 2 px `line` (drawPicX's transform). */
  solid(g, p, x, y, { flip, left = false, scale = 1, sy = 1, lean = 0 }, { fill, line }) {
    g.save();
    g.translate(Math.round(x), Math.round(y));
    if (lean) g.rotate(leanTurn(lean, flip, left));
    g.scale(flip ? -scale : scale, scale * sy);
    const out = silhouette(p, false, line);
    for (const [ox, oy] of [[-2, 0], [2, 0], [0, -2], [0, 2], [-2, -1], [2, 1], [-1, 2], [1, -2], [-1, -2], [1, 2], [-2, 1], [2, -1], [-1, -1], [1, 1], [-1, 1], [1, -1]]) g.drawImage(out, -p.ax + ox, -p.ay + oy);
    g.drawImage(silhouette(p, false, fill), -p.ax, -p.ay);
    g.restore();
  }

  /** A heavy ink line round a lifted figure, so the pair reads as one cut-out against the crowd
   *  (drawPicX's transform). */
  ink(g, p, x, y, { flip, left = false, scale = 1, sy = 1, lean = 0, alpha = 1 }) {
    const sil = silhouette(p, false, "#0b0816");
    g.save();
    g.translate(Math.round(x), Math.round(y));
    if (lean) g.rotate(leanTurn(lean, flip, left));
    g.scale(flip ? -scale : scale, scale * sy);
    g.globalAlpha = alpha * 0.92;
    for (const [ox, oy] of [[-2, 0], [2, 0], [0, -2], [0, 2], [-2, -1], [2, 1], [-1, 2], [1, -2], [-1, -2], [1, 2]]) g.drawImage(sil, -p.ax + ox, -p.ay + oy);
    g.restore();
  }

  /** Where role `r` stands in the hold at phase `ph` (its slide, `eased`: as far as an escape has
   *  got from the release, and its creep; its recoil from the release). */
  heldAt(r, ph, eased = false) {
    const sk = eased && r.ease ? ease.out(Math.min(1, ph.te / r.ease)) : 1;
    const kn = recoilOf(this.cur.P, r, ph);
    const [dx, dy] = this.cur.dir;
    return [r.home[0] + r.off[0] * sk + r.creep[0] * ph.c + dx * kn, r.home[1] + r.off[1] * sk + r.creep[1] * ph.c + dy * kn];
  }

  /** The blow's marks: speed lines behind a lunge, the shot's streak, the slash, flare or whiff on
   *  each target, the star on the contact, the sparks and the drifting motes. The hard-edged ones
   *  go on `g`, the soft light (the flares and a heal's glow) on `soft`. They run on the release's
   *  clock: they hold through the hit-stop. `sel`: only the pair's ("pair": the attacker's and the
   *  primary target's, the star, the motes) or only the splash's ("rest"), for a close-up. */
  drawMarks(g, ph, soft, sel = null) {
    const C = this.cur;
    const mine = sel !== "rest";
    const own = (primary) => (sel === "pair" ? primary : sel === "rest" ? !primary : true);
    const P = C.P;
    const t = ph.t;
    const tm = ph.te;
    const ts = tm / 1000;
    const [dx, dy] = C.dir;
    const fade = ph.hold ? 1 : ph.k;
    const ar = C.e.actor !== null && C.e.actor !== undefined ? C.roles.get(C.e.actor) : null;
    // speed lines behind a lunging attacker, along the way it came, for 190 ms from the release
    if (P.melee && ar && tm < 190 && mine) {
      const ax = ar.home[0] + ar.off[0];
      const ay = ar.home[1] + ar.off[1] - 50;
      const pl = Math.hypot(...C.path);
      const [lx, ly] = pl > 1 ? [C.path[0] / pl, C.path[1] / pl] : [dx, dy];
      const a = 1 - tm / 190;
      g.save();
      g.strokeStyle = "rgba(255, 248, 225, 0.8)";
      g.lineCap = "round";
      g.lineWidth = 2;
      for (let s = -2; s <= 2; s++) {
        const ox = -ly * s * 13;
        const oy = lx * s * 13;
        const len = 50 + 22 * (2 - Math.abs(s));
        g.globalAlpha = a * (0.8 - 0.12 * Math.abs(s));
        g.beginPath();
        g.moveTo(ax + ox - lx * 30, ay + oy - ly * 30);
        g.lineTo(ax + ox - lx * (30 + len), ay + oy - ly * (30 + len));
        g.stroke();
      }
      g.restore();
    }
    // the shot, already arriving as a streak (on the trajectory the flight had: arrows arc low,
    // stones high, spells flat)
    const card = impactOf(P);
    // a spell's: the caster's rune ring fading under it, then the element on each target
    if ((P.spell || P.charm) && mine && ar) ring(g, soft, ar.home[0], ar.home[1], 1, tm + P.pre, fxOf(C.e), 1 - ph.c * 0.7 - (ph.hold ? 0 : ph.q));
    if (P.spell || P.charm) {
      const st = fxOf(C.e);
      const top = this.sky();
      const icon = P.charm ? spellPic(P.fx, "icon", C.e.spell) : null;
      for (const r of C.roles.values()) {
        if (r.actor || !own(r.primary)) continue;
        const [px, py] = this.heldAt(r, ph);
        if (P.charm) charmMark(g, soft, st, px, py, tm, fade, P.hex, icon, C.seed + r.b * 31);
        else if (r.kind !== "miss" && r.kind !== "escape") impact(g, soft, st, px, py, tm, fade, r.primary, !!card, C.seed + r.b * 31, top);
      }
    }
    if (P.ranged && !card && mine && !P.spell) {
      const kind = P.kind;
      const arc = kind === "Bombard" ? 150 : kind === "Shoot" ? 60 : 30;
      const [x0, y0] = [C.A[0], C.A[1] - 64];
      const [x1, y1] = [C.T[0], C.T[1] - 46];
      const tr = (u) => [x0 + (x1 - x0) * u, y0 + (y1 - y0) * u - arc * 4 * u * (1 - u)];
      const head = P.miss ? 1.06 : 0.985;
      const tail = (kind === "Shoot" ? 0.3 : 0.5) + 0.08 * ph.c;
      const N = 14;
      g.save();
      g.lineCap = "round";
      for (let s = 0; s < N; s++) {
        const [ax0, ay0] = tr(tail + ((head - tail) * s) / N);
        const [ax1, ay1] = tr(tail + ((head - tail) * (s + 1)) / N);
        const k = (s + 1) / N;
        if (kind === "Shoot") {
          g.strokeStyle = `rgba(30, 18, 8, ${0.55 * k * fade})`;
          g.lineWidth = 4 + 2 * k;
          g.beginPath();
          g.moveTo(ax0, ay0);
          g.lineTo(ax1, ay1);
          g.stroke();
          g.strokeStyle = `rgba(255, 246, 220, ${(0.25 + 0.75 * k) * fade})`;
          g.lineWidth = 1.5 + 2 * k;
        } else if (kind === "Bombard") {
          g.strokeStyle = `rgba(120, 104, 88, ${0.6 * k * fade})`;
          g.lineWidth = 3 + 9 * k;
        } else {
          g.strokeStyle = `rgba(${C.tone.rgb}, ${0.75 * k * fade})`;
          g.lineWidth = 2 + 8 * k;
        }
        g.beginPath();
        g.moveTo(ax0, ay0);
        g.lineTo(ax1, ay1);
        g.stroke();
      }
      const [hx, hy] = tr(head);
      g.globalAlpha = fade;
      if (kind === "Spell") {
        g.fillStyle = "#ffffff";
        g.beginPath();
        g.arc(hx, hy, 4, 0, Math.PI * 2);
        g.fill();
      } else if (kind === "Bombard" && !P.miss) {
        g.fillStyle = "#3b3530";
        g.beginPath();
        g.arc(hx, hy, 8, 0, Math.PI * 2);
        g.fill();
        g.fillStyle = "#6d645a";
        g.beginPath();
        g.arc(hx - 2, hy - 2, 3, 0, Math.PI * 2);
        g.fill();
      }
      g.restore();
    }
    // on each target: a slash, a flare or a glow; a miss gets a faint whiff beside it
    for (const r of C.roles.values()) {
      if (r.actor || !own(r.primary)) continue;
      const [px, py] = this.heldAt(r, ph);
      const big = P.crit && r.primary;
      // the slash is gone 160 ms after the release, a flare 300 ms
      const aFade = Math.max(0, 1 - ph.te / (P.melee ? 160 : 300));
      if (r.kind === "healed") {
        soft.save();
        soft.globalAlpha = 0.5 * fade;
        const gr = soft.createRadialGradient(px, py - 40, 4, px, py - 40, 60 + 10 * ph.c);
        gr.addColorStop(0, "rgba(200, 255, 220, 0.9)");
        gr.addColorStop(1, "rgba(125, 255, 176, 0)");
        soft.fillStyle = gr;
        soft.fillRect(px - 80, py - 120, 160, 160);
        soft.restore();
        continue;
      }
      if (P.melee) {
        if (aFade <= 0) continue;
        const c = r.primary ? C.contact : [px, py - 46];
        const ang = Math.atan2(dy, dx) + C.tilt;
        const drift = 7 * ph.c;
        if (r.kind === "miss" || r.kind === "escape") {
          crescent(g, r.home[0] - dx * 18, r.home[1] - 54, ang, 38, 8, "#daffff", 0.84 * aFade);
        } else {
          const R0 = (big ? 48 : r.primary ? 38 : 28) * (1 + 0.06 * ph.c);
          // the cut opens as a thin line across the crescent's sweep
          if (t < 35) cutLine(g, c[0], c[1], ang, R0, big ? "#ffe9a8" : "#ffffff");
          else {
            crescent(g, c[0] + dx * drift, c[1] + dy * drift, ang, R0 + 4, big ? 14 : 11, big ? "rgba(255, 200, 70, 0.9)" : "rgba(170, 200, 255, 0.6)", aFade);
            crescent(g, c[0] + dx * drift, c[1] + dy * drift, ang, R0, big ? 10 : 8, "#ffffff", aFade);
          }
        }
      } else if (r.kind !== "miss" && !card && !P.spell && !P.charm) {
        // a flare that blooms on the cut and slowly opens
        const col = C.tone.rgb;
        const rr = (r.primary ? 26 : 18) + 18 * ph.c;
        if (aFade > 0) {
          soft.save();
          soft.globalAlpha = aFade;
          const gr = soft.createRadialGradient(px, py - 44, 2, px, py - 44, rr + 14);
          gr.addColorStop(0, "rgba(255,255,255,0.95)");
          gr.addColorStop(0.35, `rgba(${col}, 0.7)`);
          gr.addColorStop(1, `rgba(${col}, 0)`);
          soft.fillStyle = gr;
          soft.beginPath();
          soft.arc(px, py - 44, rr + 14, 0, Math.PI * 2);
          soft.fill();
          soft.restore();
          g.save();
          g.globalAlpha = aFade;
          g.lineWidth = 2;
          g.strokeStyle = `rgba(${col}, ${0.8 * aFade})`;
          g.beginPath();
          g.ellipse(px, py - 36, rr * 1.4, rr * 0.7, 0, 0, Math.PI * 2);
          g.stroke();
          g.restore();
        }
        if (P.kind === "Shoot" && r.primary) {
          // the arrow, stuck where it struck
          g.save();
          g.globalAlpha = fade;
          g.strokeStyle = "#3a2410";
          g.lineWidth = 2;
          g.beginPath();
          g.moveTo(px - dx * 4, py - 50 - dy * 2);
          g.lineTo(px - dx * 20, py - 56 - dy * 10);
          g.stroke();
          g.restore();
        }
      }
    }
    // the star on the contact through the hit-stop
    if (ph.stop && mine && !P.charm) star(g, C.contact[0], C.contact[1], Math.atan2(dy, dx), P.crit ? 30 : 14 + 10 * P.hurt);
    // sparks: out fast from the release, then coasting (drag), so the hold keeps moving
    if (C.sparks.length && !ph.stop) {
      const tau = 0.09;
      const at = (s, tt) => {
        const k = tau * (1 - Math.exp(-tt / tau));
        return [s.x + s.vx * (k + 0.04 * tt), s.y + s.vy * (k + 0.04 * tt) + 70 * tt * tt];
      };
      g.save();
      g.lineCap = "round";
      g.globalAlpha = fade * (1 - 0.6 * ph.c);
      for (const s of C.sparks) {
        if (!own(s.primary)) continue;
        const [x1, y1] = at(s, ts);
        const [x0, y0] = at(s, Math.max(0, ts - 0.035));
        g.strokeStyle = s.blood ? "#a3121c" : s.gold ? "#ffd36a" : "#ffffff";
        g.lineWidth = s.blood ? 3 : 2;
        g.beginPath();
        g.moveTo(x0, y0);
        g.lineTo(x1 + 0.01, y1);
        g.stroke();
      }
      g.restore();
    }
    // embers, dust or motes drifting through the held beat
    g.save();
    if (mine) for (const m of C.motes) {
      g.globalAlpha = Math.min(1, tm / 140) * fade * m.fade;
      g.fillStyle = m.col;
      g.fillRect(Math.round(m.x + m.vx * ts + Math.sin(ts * 2.2 + m.ph) * m.sw), Math.round(m.y + m.vy * ts), m.sz, m.sz);
    }
    g.restore();
  }

  /** A charm's words over the units it landed on: the spell's name, its effect under it. */
  drawCharmText(g, ph, alpha, pop) {
    const C = this.cur;
    const st = fxOf(C.e);
    const rs = [...C.roles.values()].filter((r) => !r.actor).map((r) => this.heldAt(r, ph));
    if (!rs.length) return;
    const x = rs.reduce((a, p) => a + p[0], 0) / rs.length;
    // over the highest head, kept under the top panels
    const y = Math.max(Math.min(...rs.map((p) => p[1])) - 176 - 8 * ph.c, (C.L?.NUM ?? ZOOM.NUM) + 28);
    g.save();
    g.globalAlpha = alpha;
    g.translate(Math.round(x), Math.round(y));
    g.scale(pop, pop);
    inked(g, spellName(C.e.spell), 0, 0, 24, st.light);
    inked(g, charmEffect(C.e.charm), 0, 18, 13, C.P.hex ? "#ffb4a8" : "#c8ffd8");
    g.restore();
  }

  /** The numbers over the targets: the damage (CRITICAL, SLAIN under it; a shield beside
   *  it when a bodyguard took the hit for an ally), miss, escapes, a heal;
   *  under close-up `Z`, the primary's at its usual size over its scaled head, kept under the top
   *  panels. */
  drawTexts(g, ph, Z = null, k = 1) {
    const C = this.cur;
    const P = C.P;
    // the pop holds through the hit-stop, from 1.45x (a larger one, held that long, covers a
    // neighbour)
    const t = ph.te;
    const alpha = ph.hold ? 1 : ph.k;
    const pop = t < 120 ? 1.45 - 0.45 * ease.outBack(t / 120) : 1;
    g.save();
    g.textAlign = "center";
    g.lineJoin = "round";
    if (P.charm) {
      this.drawCharmText(g, ph, alpha, pop * k);
      g.restore();
      return;
    }
    for (const r of C.roles.values()) {
      if (r.actor) continue;
      const [px, py] = this.heldAt(r, ph);
      const h = r.h;
      let text;
      let col;
      let size = r.primary ? 30 : 20;
      let tag = null;
      let tagCol = null;
      if (r.kind === "healed") [text, col] = [`+${dmgText(h.heal)}`, "#8dffb4"];
      else if (r.kind === "miss") [text, col, size] = ["Dodge", "#b9f6ff", r.primary ? 24 : 20];
      else if (r.kind === "escape") [text, col, size] = ["escapes", "#bfe3ff", 20];
      else {
        text = `−${dmgText(h.dmg)}`;
        col = h.crit ? "#ffe58c" : h.killed ? "#ff8a78" : "#ffffff";
        if (h.crit) [size, tag, tagCol] = [r.primary ? 40 : 30, "CRITICAL", "#f6c650"];
        else if (h.killed) [tag, tagCol] = ["SLAIN", "#ff9a88"];
        // the primary's grows with the blow
        if (r.primary && !h.crit) size = Math.round(24 + 16 * P.hurt);
      }
      // already the largest words on the field, the numbers grow less than the tags under them
      if (k > 1) size = Math.round(size * 1.35);
      // and drifts along it through the hold
      const dr = 6 * ph.c;
      // the usual gap over the head, which the close-up raises by one more figure's height
      const z = Z && r.primary;
      const [qx, qy] = z ? zmap(Z, [px, py]) : [px, py];
      const lift = (r.large ? 136 : 120) + (z ? (r.large ? ZOOM.HL : ZOOM.H) : 0);
      let ty = qy - lift - 10 * ph.c + C.dir[1] * dr;
      // The same panel limits apply to an ordinary dodge or hit and a close-up.
      const L = C.L ?? ZOOM;
      g.save();
      g.globalAlpha = alpha;
      g.font = `700 ${size}px ${FONT}`;
      const half = (g.measureText(text).width * pop) / 2;
      const tx = clamp(qx + C.dir[0] * dr, L.X0 + half, L.X1 - half);
      const between = tx - half > L.LX0 && tx + half < L.LX1;
      ty = Math.max(ty, (between ? L.MID ?? L.NUM : L.NUM) + size * pop);
      g.translate(Math.round(tx), Math.round(ty));
      g.scale(pop, pop);
      g.lineWidth = 6;
      g.strokeStyle = "rgba(8, 6, 18, 0.92)";
      g.strokeText(text, 0, 0);
      g.fillStyle = col;
      g.fillText(text, 0, 0);
      if (r.kind !== "healed" && h?.guarded != null) drawShield(g, -g.measureText(text).width / 2 - size * 0.55, -size * 0.34, size * 0.95);
      if (tag) {
        const s = tag.split("").join(" ");
        g.font = `700 ${10 * k}px ${FONT}`;
        g.lineWidth = 4 * k;
        g.strokeText(s, 0, 15 * k);
        g.fillStyle = tagCol;
        g.fillText(s, 0, 15 * k);
      }
      g.restore();
    }
    g.restore();
  }
}

/** Text `text` at (x, y) in `size` px, `col`, inked. */
function inked(g, text, x, y, size, col) {
  g.font = `700 ${size}px ${FONT}`;
  g.lineWidth = Math.max(3, Math.round(size / 4));
  g.strokeStyle = "rgba(8, 6, 18, 0.92)";
  g.strokeText(text, x, y);
  g.fillStyle = col;
  g.fillText(text, x, y);
}

/** The slash on its first frames: a thin bright line across where crescent `R` at
 *  (x, y) along `ang` sweeps, 1.5 R long. */
function cutLine(g, x, y, ang, R, col) {
  g.save();
  g.translate(x, y);
  g.scale(1, 0.78);
  g.rotate(ang);
  g.lineCap = "round";
  g.strokeStyle = col;
  g.lineWidth = 3;
  g.beginPath();
  g.moveTo(R * 0.85, -0.75 * R);
  g.lineTo(R * 0.85, 0.75 * R);
  g.stroke();
  g.restore();
}

/** The star on the contact: two thin diamonds crossed, one along `ang`, white with
 *  an ink edge (it lands on the struck's white flash), radius `R`. */
function star(g, x, y, ang, R) {
  const w = Math.max(2, R * 0.14);
  const diamond = (a, b) => {
    g.beginPath();
    g.moveTo(a, 0);
    g.lineTo(0, b);
    g.lineTo(-a, 0);
    g.lineTo(0, -b);
    g.closePath();
  };
  g.save();
  g.translate(x, y);
  g.rotate(ang);
  g.strokeStyle = "#0b0816";
  g.lineWidth = 2;
  g.lineJoin = "miter";
  for (const [a, b] of [[R, w], [w, R]]) (diamond(a, b), g.stroke());
  g.fillStyle = "#ffffff";
  for (const [a, b] of [[R, w], [w, R]]) (diamond(a, b), g.fill());
  g.restore();
}

/** The layer for the hard-edged marks: a canvas the frame's size at 1x, cleared, in
 *  frame coordinates offset by the shake (sx, sy); `blit` puts it on the stage unsmoothed, so its
 *  marks sit on the sprites' pixel grid however far the stage is supersampled. */
let PIX = null;
function pixLayer(sx, sy) {
  if (!PIX) {
    const c = document.createElement("canvas");
    c.width = FRAME_W;
    c.height = FRAME_H;
    PIX = c.getContext("2d");
  }
  PIX.setTransform(1, 0, 0, 1, 0, 0);
  PIX.globalAlpha = 1;
  PIX.clearRect(0, 0, FRAME_W, FRAME_H);
  PIX.setTransform(1, 0, 0, 1, sx, sy);
  return PIX;
}

/** Puts the marks' layer on the stage; under close-up `Z`, at 2x through its transform, offset by
 *  the shake (sx, sy) (the layer was drawn without it). */
function blit(stage, Z = null, sx = 0, sy = 0) {
  const g = stage.g;
  g.save();
  stage.base(sx, sy);
  if (Z) zoomT(g, Z);
  g.imageSmoothingEnabled = false;
  g.globalAlpha = 1;
  g.drawImage(PIX.canvas, 0, 0);
  g.restore();
}

/** A crescent (the slash) at (x, y) along `ang`, radius `R`, `w` thick, squashed to the ground's
 *  slant. */
function crescent(g, x, y, ang, R, w, fill, alpha) {
  const yi = Math.sqrt(Math.max(1, R * R - (w * w) / 4));
  const aOut = Math.atan2(yi, -w / 2);
  const aIn = Math.atan2(yi, w / 2);
  g.save();
  g.translate(x, y);
  g.scale(1, 0.78);
  g.rotate(ang);
  g.globalAlpha = clamp(alpha, 0, 1);
  g.beginPath();
  g.arc(0, 0, R, -aOut, aOut);
  g.arc(-w, 0, R, aIn, -aIn, true);
  g.closePath();
  g.fillStyle = fill;
  g.fill();
  g.restore();
}

/** Applies close-up `Z`'s 2x transform to `g` (over the stage's base): frame point p lands on
 *  zmap(Z, p). */
function zoomT(g, Z) {
  g.translate(Z.ax + Z.ox, Z.ay + Z.oy);
  g.scale(2, 2);
  g.translate(-Z.ax, -Z.ay);
}
