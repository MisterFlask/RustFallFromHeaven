// Formation battles as the battle screens read them (docs/HUMAN.md, "The battle screens";
// docs/ENGAGEMENTS.md; the formation-battle prototype, phase 6 revision 4): the protocol's shapes,
// the names and the words of the rules, a formation's cells, and the pure reading of a battle log: the state after any number of its events, the lines of the log, each side's fates.
// No DOM here: assets/test/battle.test.mjs tests it in node.
//
// The screens never re-derive a rule: who stands where, every action, target, roll, hit, heal,
// knock-back and death come from the engine. The client only folds, times and words them (the
// words of a rule are keyed by the codes the engine sends: action kinds, ground rules, notes).
//
// ---------------------------------------------------------------------------------------------
// The protocol fields the screens read (JSON; the server writes them in crates/ffh-play/src/view/
// battles.rs, and crates/ffh-play/tests/engagements.rs checks every member it sends; members the
// screens do not read are left out here. Type-valued fields are indices as everywhere in the
// protocol, or type names as in the dev fixture: `tyName`/`tyIdx` take either; HP in centi-HP
// unless named `max_hp`; A and Dv x100; percents as integers; `b` is a fighter's index in the
// reply's `fighters`; a side is 0 (the attacker) or 1 (the defender); rows are 0 Front, 1 Middle,
// 2 Rear, counted from each side's contact line; lanes from 0).
//
// BattleLog (`battle_log {report}`: `report` is the battle report's id, as `id` is the envelope's
// request id; the `engage` command's reply carries `report` and the report's summary, `battle`):
//   v, id, turn, viewer_side (0 attacker, 1 defender, null: neither)
//   plot, from: PlotSnap {x, y, terrain, feature, hills, river_crossing, city: {id, name, owner, size, defense_pct} | null}
//     (`plot` as it was at the battle, `from` as the viewer sees it now)
//   ground: {city, forest, hills, flanking (bool each: flanking is false in a city, a forest or a jungle),
//     rules: [{kind, pct, speed?, side, kinds, first_round}]} (each rule's reach from the engine: side 0 or 1, null both; the action kinds, null all; first round only: in a one-round battle, the whole battle; `pct` null for a rule that changes speed, not damage) with kind "CityShots" (the attacker's Shoot deals pct), "ForestRanged" (Shoot and
//     Bombard deal pct on both sides), "HillsAttacker" (every attacker hit deals pct), "HillsDefenderRanged" (the
//     defender's Shoot and Bombard deal pct), "ChargeFirstRound" (where flanking works: a Charge in the first round
//     deals pct on both sides, 100 + ENGAGEMENT_CHARGE_BONUS; absent when that is 100), "Uphill" (hills where flanking
//     works: only the defender's first-round charges deal pct), "ForestStab" (Stab deals pct on both sides),
//     "LargeDealt" (a large unit's hits deal pct: open ground more, a forest, jungle or marsh less), "Wading" (across a
//     river: the attacker's units that do not cross rivers freely act at `speed` more speed, a negative number, the
//     whole battle: {speed, pct: null, side: 0, units: "not_river", first_round: false}; saved reports of earlier
//     battles carry its old shape, {pct, first_round: true}: in round 1 those units deal pct), "Trench" (in round 1
//     the attacker's hits deal pct); each rule's `units` says whose hits it changes: "all", "large" or "not_river";
//     the ground's `open`, `marsh` and `crossing` flags too; empty: open ground, no bonus
//   params: {bolt_pct (the magic bolt's power, ENGAGEMENT_BOLT_PERCENT), splash_pct (a splash on each neighbour, in
//     percent of the hit on the target, ENGAGEMENT_SPLASH_PERCENT), first_strike_speed (speed a first strike adds,
//     ENGAGEMENT_FIRST_STRIKE_SPEED), extra_action_tier and extra_actions (a type of that tier or above, and a hero,
//     act extra_actions more times in its best row: ENGAGEMENT_EXTRA_ACTION_TIER, ENGAGEMENT_EXTRA_ACTIONS), rounds (the
//     rules' number of rounds a battle: 1; absent: more than one, as in the dev
//     fixture)}: the rule values the screens word (absent: the words leave the numbers out; a one-round battle is
//     worded in passes, without rounds: `oneRound`)
//   slots: [SideSlots, SideSlots] (attacker, defender): {base, changes: [SlotChange], total, river_only}
//     SlotChange {src: "Terrain" (terrain) | "Feature" (feature) | "Hills" | "River" | "Minimum" | "Summons" (n) |
//                 "Improvement" (improvement: the
//                 attacker, on a plot whose improvement narrows it: a card's Trench), delta}
//   lanes: [attacker's lanes, defender's lanes]
//   sides: [SideSnap, SideSnap]: {player, civ, leader (its leader, for the side panels' portrait), leader_name (resolved leader name, null for barbarians), label, lanes, ordered (its formation was given by
//     the rules' caller (the lab, tests), not the auto formation's)}
//   fighters: [Fighter]: both lines, and the units of both sides on the two plots that stayed out of them (the
//     attacker's pool, the defenders' reserve the viewer sees: `lane` null):
//     {b, unit, illusion (an
//      illusory soldier of the battle: no unit, out of the line until an event's `entered` brings it in; it holds no
//      field, so the fates leave it out; docs/CARDS.md), summoner (b of the fighter that called it into the battle: a
//      summon's caster, or the unit whose kill may create it; null: none), on_kill (a unit a kill may create: out of
//      the line until an event's `entered` brings it in; one none brought never fought, so the fates leave it out;
//      docs/ENGAGEMENTS.md, "Summons"), unit_type, name, owner, side, level, hero, promotions, large (fills two
//      cells of a row, lanes `lane` and `lane + 1`), lane, row (null: not in the line), max_hp (HP), hp_start,
//      a_x100, dv_x100 (its attack and defence in this battle, before the terms of a pair), ma_x100, md_x100
//      (its magic and magic defence; a stat of the unit's sheet is x10 of it: docs/UNIT_STATS.md), speed,
//      actions: [{kind, n}, {kind, n}, {kind, n}] (in its Front, Middle and Rear rows; kind an ActionKind),
//      bonus_action (tier 4 or a hero: the +1 in its best row is in `actions`), spell (SpellType: the damage spell
//      its Spell casts; null: the magic bolt), accuracy (its chance to hit, before the target's evasion),
//      calc (squad bonuses at deployment, already included in accuracy, speed, a_x100 and md_x100), evasion
//      (taken off a physical hitter's chance to hit it), crit (its crit chance),
//      anti_flank, withdraw_pct, combat_limit (100: none), splash (collateral damage: its damaging hits splash
//      the target's neighbours; a known spell's splash is the spell's, `spell` says it), first_strikes}
//   ActionKind: "Strike" | "Charge" | "Stab" | "Shoot" | "Spell" | "Bombard" | "Heal" | "None"
//   events, in order:
//     the opening (round 0, pass 0):
//       {round: 0, pass: 0, kind: "Afraid", actor (the Fear unit, or null), target}: the target sits out the battle
//       {round: 0, pass: 0, kind: "DefStrike", actor (a defender, in the line or not), target, hits: [{target, dmg,
//        miss (true: the strike did no harm)}]}
//       {round: 0, pass: 0, kind: "Cast", actor, spell (SpellType), hits: [{target, dmg}]}: a charm or a hex cast as
//        the battle opens
//       {round: 0, pass: 0, kind: "Building", building (BuildingType), hits: [{target, dmg}]}: the defended city's
//        building strikes before the battle (a card's Thunderhead Tower); no actor
//       {round: 0, pass: 0, kind: "ShoreFire", unit_type (UnitType), owner, side ("attacker" | "defender"),
//        hits: [{target, dmg}]}: a warship's shot from the coast before the battle (docs/NAVAL.md 4.7); no
//        actor (ships are not fighters)
//       {round: 0, pass: 0, kind: "Starvation", units: [b], dealt_pct}: the units starving in an invested city deal dealt_pct
//        damage (docs/SIEGES.md); no actor
//       {round: 0, pass: 0, kind: "Ambush", actor (the ambusher), spell (SpellType), building (BuildingType): what the
//        ambush is by, the other two null; units: [b, b]}: the two defenders that swap places (docs/ENGAGEMENTS.md,
//        "Ambush"); the fighters' lane and row are those before it. The first event of its battle
//     then the actions, one unit at a time (round 1.., pass 1..):
//       {round, pass, actor, kind (ActionKind), spell? (SpellType; null: the magic bolt), target (null: none),
//        hits: [{target, dmg, crit?, miss?, killed?, withdrew?, guarded?}] (the first on `target`, the rest its splash;
//        `dmg` what the target lost; `guarded`: the ally a bodyguard took the hit for, the hit's target the bodyguard), heal?: {target, amount}, knocked?: {unit, from, to} (rows), note?: "NoTarget" |
//        "NoOneHurt" | "Held" (a melee action spent: a card's Moat) | "Skipped" (the actor skips the action: a hex's
//        skip), entered?: [{unit, lane, row, hp}] (the fighters that enter the field with it: illusions cast, which are
//        fighters with no cell before, or a fighter brought back by a heal; docs/CARDS.md), fx? (a spell's look:
//        battle_spellfx.js `FX`), charm? ({enemy, damage, taken, accuracy, evasion, crit, speed, skip}: a charm's or
//        hex's numbers; a spell with no hit), charmed? ([b]: the fighters it landed on)}; a card's Templar heals after a
//        round's first pass (pass 1); an event at a round's end (pass 0 in a round from 1) may still come in
//        a battle of more rounds (the dev fixture)
//   outcome: {plot_taken, city_captured (the city as the attacker's: its id changes with its owner; null), rounds
//     (fought), defenders_left (on the plot after the battle, in the line or not), pushed (the defender's units a
//     lost battle pushed back), hp_lost: [attacker, defender] (centi-HP), loser (the side index that lost; null:
//     neither), decided_by ("Wiped" | "Deaths" | "Damage" | "Even": the rule that found it), calc (how the loser was found, a line each), sides: [{committed, sat_out,
//     fallen, escaped, standing} (counts of the units in the line), ...]}
//   after: [{kind: "Xp", unit, amount} | {kind: "MoveIn", units, city} | {kind: "Flee", unit, to: {x, y}} |
//          {kind: "PushBack", units, to: {x, y}} (a lost battle outside a city pushed them back) |
//     {kind: "Heal", unit, amount} | {kind: "KillEffect", killer, victim, effect}] (what the battle did after it:
//     optional, newer kinds are ignored)
//   summary: the report's summary (below)
//
// Battle summary (`battle_reports` -> {reports: [summary], newest first}; the view's `battles`, this game turn's
//   and the last; the turn report's `engagements`; the `engage` reply's `battle`): {id, turn, x, y, from: {x, y}, place
//   (the city's name, or null), city, viewer_side, plot_taken, city_captured, rounds, defenders_left, has_log (false:
//   only the summary is kept), sides: [{player, civ, leader, label, slots, lanes, used (the slots its line filled),
//   committed, lost (fell), lost_types: [[unit_type, n]], escaped, sat_out, standing}]}. A game-log message about a
//   battle carries `kind: "engagement"` and `report` (its id).
//
// EngagePreview (`engage_preview {army | units | from, to}`): plot, from, ground, params, slots, lanes, sides,
//   fighters (the attacker's pool in the auto formation; the defenders it sees in their formation as it
//   knows it), formation and auto_formation ([{unit, lane, row}]: the attacker's in `fighters`, the one the
//   forecast is for), starving: [{b, pct}] (fighters
//   starving in an invested city and the percent change of the damage they deal; docs/SIEGES.md),
//   summons: [{caster (b), unit_type, spell (null: on_kill), on_kill (a unit a kill may create), side, lane, row, hp,
//   max_hp, a_x100, fall_pct}] (the units the battle calls, made for it: no fighter of the plan, not in `per`;
//   docs/ENGAGEMENTS.md, "Summons"),
//   forecast: Forecast | null (run before the reply: there is no later one; null whenever `errors` is not empty),
//   declare_war (the team the attack declares war on, or null), errors (why the formation or the attack is
//   refused: a refused formation's reply is the auto formation's, with no forecast; a plot the attackers do not see
//   or are not next to, or an attack the rules refuse, has `declare_war` and `errors` alone). The plan drops a
//   forecast whose `formation` is not the one it asked for. Forecast {runs, lost_x100: [attacker, defender] (units
//   expected to fall, x100),
//   line_wiped_permille (the defenders' line wiped out), plot_falls_permille, attackers_wiped_permille?,
//   per: [{b, fall_pct, escape_pct}]}; assault: {battle, of, text} | null (on a city: which battle of the assault
//   this attack is for the squad, 1 for a first attack, the most a turn, ENGAGEMENT_ASSAULT_BATTLES, and the
//   rule in the engine's words; null: not a city; absent in older replies and the dev fixture: `assaultLine`).
// The `engage` command: {army | units | from, to, declare_war?} (a `formation` is refused: an army fights in the
//   auto formation); its reply's `r.report` is the battle's, `r.press_on` (true: units of the attacking squad
//   may attack that city again this turn, at no movement; absent: false) offers Press on after the battle when
//   it was fought from the plan (`pressOnOffered`).
// Static data (`/api/data`): the names of UnitType, PromotionType, TerrainType, FeatureType,
//   SpellType, CivilizationType.
// ---------------------------------------------------------------------------------------------

import { charmEffect } from "./battle_spellfx.js";
import { S, me, info, tname, tidx, dname } from "./state.js";
import { humanize } from "./tiles.js";

// ---------------------------------------------------------------------------------------------
// Types by index or by name

/** The type name of `v` in `kind` (an index from the protocol, or already a name), or null. */
export function tyName(kind, v) {
  if (v === null || v === undefined || v === -1) return null;
  return typeof v === "string" ? v : tname(kind, v);
}

/** The index of `v` in `kind` (an index, or a type name), or -1. */
export function tyIdx(kind, v) {
  if (v === null || v === undefined) return -1;
  return typeof v === "number" ? v : tidx(kind, v);
}

/** The display name of `v` in `kind` ("Maelstrom"); from the type name when the data lacks it. */
export function tyLabel(kind, v) {
  const i = tyIdx(kind, v);
  if (i >= 0 && info(kind, i)) return dname(kind, i);
  const n = tyName(kind, v);
  return n ? humanize(n) : "-";
}

// ---------------------------------------------------------------------------------------------
// Rows, actions

export const ROWS = ["Front", "Middle", "Rear"];

/** What fighter `f` does from its Front, Middle and Rear rows, short: "2 strikes / 1 strike /
 *  1 strike" ("—" for a row without an action). Each unit has its own rows (no roles). */
export function rowsLine(f) {
  if (!Array.isArray(f?.actions) || f.actions.length !== 3) return "-";
  return f.actions
    .map((a) => {
      const k = KINDS[kindKey(a?.kind)];
      return a?.n && k ? `${a.n} ${a.n > 1 ? k.nouns : k.noun}` : "—";
    })
    .join(" / ");
}

/** The action kinds: their words, their reach and how they look (`melee`: the unit goes in;
 *  `ranged`: something flies; `phys`: it can miss and, `crit`, be critical). */
export const KINDS = {
  Strike: { verb: "strikes", noun: "strike", nouns: "strikes", reach: "front", melee: true, phys: true, crit: true, knock: true },
  Charge: { verb: "charges", noun: "charge", nouns: "charges", reach: "flank", melee: true, phys: true, crit: true, knock: true },
  Stab: { verb: "stabs", noun: "stab", nouns: "stabs", reach: "any", melee: true, phys: true, crit: true },
  Shoot: { verb: "shoots", noun: "shot", nouns: "shots", reach: "rear", ranged: true, phys: true, crit: true },
  Spell: { verb: "casts at", noun: "spell", nouns: "spells", reach: "rear", ranged: true, magic: true },
  Bombard: { verb: "bombards", noun: "bombard", nouns: "bombards", reach: "rear", ranged: true, phys: true },
  Heal: { verb: "heals", noun: "heal", nouns: "heals", reach: "ally" },
  None: { verb: "waits", noun: "", nouns: "", reach: "none" },
};

/** A kind code as the table's key, whatever its case ("STRIKE", "strike" -> "Strike"). */
export function kindKey(k) {
  if (typeof k !== "string" || !k) return "None";
  const n = k[0].toUpperCase() + k.slice(1).toLowerCase();
  return KINDS[n] ? n : "None";
}

/** A kind's entry of `KINDS`. */
export const kindOf = (k) => KINDS[kindKey(k)];

/** Fighter `f`'s action in row `row`: `{kind, n}` (kind a `KINDS` key). */
export function actionAt(f, row) {
  const a = f?.actions?.[row];
  if (!a || !a.n) return { kind: "None", n: 0 };
  return { kind: kindKey(a.kind), n: a.n };
}

/** The name of the spell fighter `f` (or event `e`) casts: its damage spell's, or the magic bolt. */
export function spellName(spell) {
  return spell === null || spell === undefined ? "Magic bolt" : tyLabel("SpellType", spell);
}

/** "2 strikes", "1 shot", "2 × maelstrom", "no action": `f`'s actions in `row`. */
export function actionText(f, row) {
  const { kind, n } = actionAt(f, row);
  if (!n || kind === "None") return "no action";
  if (f.summoner != null && !f.on_kill && !f.illusion) {
    return `${kind === "Spell" ? spellName(f.spell) : KINDS[kind].noun} on command`;
  }
  if (kind === "Spell") return `${n} × ${spellName(f.spell).toLowerCase()}`;
  const K = KINDS[kind];
  return `${n} ${n > 1 ? K.nouns : K.noun}`;
}

/** The engine's nearby first in words (docs/ENGAGEMENTS.md, Targeting). */
const NEAR = "(its own and the next lanes first)";

/** Whom an action of `kind` can hit, in words (`ground`: the battle's, for the charge and its
 *  first-round damage; `params`: the battle's rule values, its rounds). Every damaging action but a flanking charge looks first at the enemies
 *  within one lane of its own (`NEAR`: the engine's nearby first, docs/ENGAGEMENTS.md). */
export function reachText(kind, ground, params = null) {
  switch (kindKey(kind)) {
    case "Strike":
      return `the front unit of any enemy lane ${NEAR}`;
    case "Charge": {
      if (ground?.flanking === false) return `the front unit of any lane ${NEAR}; no flanking here`;
      const c = chargeRule(ground);
      return `the most dangerous enemy for its HP left, anywhere${c ? `; ${damageText(c.pct)}${oneRound(params) ? "" : " in the first round"}` : ""}`;
    }
    case "Stab":
      return `any enemy ${NEAR}`;
    case "Shoot":
    case "Bombard":
      return `the back unit of any enemy lane ${NEAR}`;
    case "Spell":
      return `the back unit of any enemy lane ${NEAR} without an accuracy roll`;
    case "Heal":
      return "the most injured ally";
    default:
      return "";
  }
}

// ---------------------------------------------------------------------------------------------
// Fighters and names

/** Whether fighter `f` stands in the line (has a cell). */
export const inLine = (f) => f?.lane !== null && f?.lane !== undefined && f?.row !== null && f?.row !== undefined;
/** The slots fighter `f` takes. */
export const sizeOf = (f) => (f?.large ? 2 : 1);
/** The lanes fighter `f` at `pos` ({lane}) fills. */
export const lanesAt = (f, pos) => (f?.large ? [pos.lane, pos.lane + 1] : [pos.lane]);

/** HP from centi-HP, rounded up (a unit at 0.3 HP still stands). */
export const hpOf = (centi) => Math.max(0, Math.ceil(centi / 100));
/** A hit's or a heal's HP as the numbers show it: at least 1 when anything happened. */
export const dmgText = (centi) => (centi > 0 ? String(Math.max(1, Math.round(centi / 100))) : "0");
/** A x100 value as a short decimal: 1500 -> "15", 440 -> "4.4". */
export const x100 = (v) => (v % 100 === 0 ? String(v / 100) : (v / 100).toFixed(1));

/** A battle stat from its x100 value, on its sheet's scale (docs/UNIT_STATS.md): 440 -> "44". */
export const stat = (v) => String(Math.round((v ?? 0) / 10));

/** Whether a battle's rules have one round (`params`: the log's or the preview's; no `rounds`:
 *  more than one). A one-round battle is worded in passes: its first round is the whole battle. */
export const oneRound = (params) => params?.rounds === 1;

/** The side the viewer is on (0 when the log says nothing: an attack of the viewer's). */
export function viewerSide(log) {
  return log?.viewer_side ?? 0;
}

/** Whether side `side` (0 attacker, 1 defender) is the viewer's own side: true only when the
 *  battle involves the viewer on that side (false for both sides when `viewer_side` is null, as
 *  in observer or debug-reveal views). A preview without `viewer_side` is the viewer's attack (0). */
export function isViewerSide(model, side) {
  const v = model?.viewer_side === undefined ? 0 : model.viewer_side;
  return v === side;
}

/** Side `side` (0 attacker, 1 defender)'s role, leader, civilization, and force label for the
 *  battle screens: `{side, role ("Attacker" | "Defender"), action ("Attacking" | "Defending"),
 *  isYou, observer, tone ("you" | "them" | ""), leader, civ, force, title, portraitTitle,
 *  barbarian}`. Pure: reads `S.players`, `S.owners`, and `me()` as fallbacks when `leader_name`
 *  or `leader` is absent (dev fixtures, older logs). */
export function sideIdentity(model, side, { players = S.players, owners = S.owners, self = me() } = {}) {
  const s = model?.sides?.[side] ?? null;
  const role = side === 0 ? "Attacker" : "Defender";
  const action = side === 0 ? "Attacking" : "Defending";
  const observer = model?.viewer_side === null;
  const isYou = isViewerSide(model, side);
  const tone = isYou ? "you" : observer ? "" : "them";
  const p = s?.player;
  const pl = p === null || p === undefined ? null : self?.player === p ? self : (players?.get?.(p) ?? null);
  const own = p === null || p === undefined ? null : (owners?.get?.(p) ?? null);
  const l = s?.leader !== null && s?.leader !== undefined ? s.leader : (pl?.leader ?? null);
  const lType = tyName("LeaderHeadType", l);
  const c = s?.shown_civ ?? s?.civ ?? (pl && l !== null && pl.leader !== null && tyIdx("LeaderHeadType", pl.leader) === tyIdx("LeaderHeadType", l) ? pl.civ : null);
  const cType = tyName("CivilizationType", c);

  let leader = null;
  let barbarian = false;
  if (typeof s?.leader_name === "string" && s.leader_name.trim()) {
    leader = s.leader_name.trim();
    barbarian = !!pl?.barbarian;
  } else if (s?.leader_name === null) {
    leader = "Barbarians";
    barbarian = true;
  } else if (lType === "LEADER_BARBARIAN") {
    if (pl && !pl.barbarian && pl.name) leader = pl.name;
    else {
      leader = "Barbarians";
      barbarian = true;
    }
  } else if (l !== null && l !== undefined) {
    if (pl?.name && pl.leader !== null && pl.leader !== undefined && tyIdx("LeaderHeadType", pl.leader) === tyIdx("LeaderHeadType", l)) leader = pl.name;
    else leader = tyLabel("LeaderHeadType", l);
  } else if (cType === "CIVILIZATION_BARBARIAN") {
    leader = "Barbarians";
    barbarian = true;
  } else if (own?.leader) {
    leader = own.leader;
  } else if (pl?.name) {
    leader = pl.name;
    barbarian = !!pl.barbarian;
  }

  // A crusade Host carries LEADER_BARBARIAN with its target's civ for city-capture rules: hide the
  // target civ beside the Host's own name so it never reads like the target's own army.
  const crusadeHost = !barbarian && lType === "LEADER_BARBARIAN";
  let civ = null;
  if (!barbarian && !crusadeHost) {
    if (c !== null && c !== undefined && cType !== "CIVILIZATION_BARBARIAN") civ = tyLabel("CivilizationType", c);
    else if (own?.civ) civ = own.civ;
    if (civ && leader && civ.toLowerCase() === leader.toLowerCase()) civ = null;
  }

  const raw = typeof s?.label === "string" && s.label.trim() ? s.label.trim() : null;
  const genericForce =
    !raw ||
    (isYou && /^your force$/i.test(raw)) ||
    (barbarian && /^barbarians?( force)?$/i.test(raw)) ||
    (civ && raw.toLowerCase() === `${civ.toLowerCase()} force`);
  const force = genericForce ? null : raw;
  const title = leader ?? raw ?? role;
  const portraitTitle = leader ? (civ ? `${leader} (${civ})` : leader) : title;
  return { side, role, action, isYou, observer, tone, leader, civ, force, title, portraitTitle, barbarian };
}

/** Fighter `b`'s name: "Axeman 2" when its side has more than one of that name (numbered in the
 *  fighters' order), else "Axeman". Detail views include a named recruit's unit type. */
export function uname(log, b, { side = false, cap = false, type = false } = {}) {
  const F = log.fighters;
  const f = F[b];
  if (!f) return "?";
  const same = F.filter((g) => g.side === f.side && g.name === f.name);
  let s = f.name;
  if (same.length > 1) s += ` ${same.indexOf(f) + 1}`;
  if (type && f.look?.sex) {
    const label = tyLabel("UnitType", f.unit_type);
    if (label !== f.name) s += ` · ${label}`;
  }
  if (side) s = (f.side === viewerSide(log) ? "your " : "their ") + s;
  if (cap) s = s[0].toUpperCase() + s.slice(1);
  return s;
}

/** "a, b and c". */
export function listNames(names) {
  return names.length <= 1 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

/** "Horseman" -> "Horsemen", "Archer" -> "Archers". */
export function plural(n) {
  return n.endsWith("man") ? `${n.slice(0, -3)}men` : n.endsWith("s") ? n : `${n}s`;
}

/** What makes fighter `f` special, in sentences (the tooltip's notes). `ground`: the battle's (its
 *  flanking, its charge's rule); `params`: the rule values the engine sends (the preview's and the
 *  log's `params`; absent, the sentences leave the numbers out). Nothing here is computed: each
 *  line words one of its fields or one of the engine's values. */
export function specials(f, ground, params = null) {
  const notes = [];
  const num = (k) => (typeof params?.[k] === "number" ? params[k] : null);
  const splash = num("splash_pct");
  if (f.large) notes.push("Large: fills two cells side by side and counts two slots; it is the front or back unit of both its lanes.");
  if (f.anti_flank) notes.push("Anti-flanking: enemy flankers attack it first whenever it is in their reach.");
  if (f.actions?.some((a) => kindKey(a?.kind) === "Charge")) {
    const c = chargeRule(ground, f.side);
    const how =
      ground?.flanking === false
        ? "No flanking in a city, forest or jungle: its charges hit the front unit of a lane."
        : `Flanks: its charges ride round the line to the enemy with the highest threat for its HP left, wherever it stands${c ? `, and its ${oneRound(params) ? "" : "first-round "}charges deal ${damageText(c.pct)}` : ""}.`;
    notes.push(`${how} Anti-flanking units in its reach come first.`);
  }
  const g = groundNote(f, ground, params);
  if (g) notes.push(g);
  if (f.actions?.some((a) => kindKey(a?.kind) === "Spell")) {
    const bolt = num("bolt_pct");
    notes.push(
      f.spell !== null && f.spell !== undefined
        ? `Casts ${spellName(f.spell)}: a full hit on its target and ${splash !== null ? splashText(splash) : "part of it"} on the target's neighbours. Spells bypass accuracy and use Magic against Magic Defense. Resistance to the damage type reduces the hit.`
        : `Has no damage spell, so it casts a magic bolt${bolt !== null ? `: ${bolt}% of a normal hit` : ", weaker than a spell"}. Spells bypass accuracy and use Magic against Magic Defense.`,
    );
  }
  if (typeof f.accuracy === "number" && f.accuracy !== 90 && !f.calc?.length) notes.push(`Accuracy ${f.accuracy}: its chance to hit, before the target's evasion.`);
  if (f.evasion) notes.push(`Evasion ${f.evasion}: physical attacks on it hit ${f.evasion} points less often.`);
  if (typeof f.crit === "number" && f.crit !== 10) notes.push(`Crit ${f.crit}%.`);
  if (f.withdraw_pct) notes.push(`Withdrawal ${f.withdraw_pct}%: a blow that would kill it is instead escaped ${f.withdraw_pct}% of the time, and it leaves the battle.`);
  if (f.combat_limit !== undefined && f.combat_limit !== null && f.combat_limit < 100) notes.push(`Never takes a target below ${100 - f.combat_limit}% of its HP.`);
  if (f.splash) notes.push(`Collateral damage: its hits splash the units beside, in front of and behind the target for ${splash !== null ? splashText(splash) : "part of the damage"}.`);
  if (f.first_strikes) {
    const fs = num("first_strike_speed");
    notes.push(`First strike${f.first_strikes > 1 ? "s" : ""}: ${fs !== null ? `+${fs * f.first_strikes} speed` : `it acts sooner (its speed counts ${f.first_strikes > 1 ? "them" : "it"})`}.`);
  }
  if (f.bonus_action) {
    const tier = num("extra_action_tier");
    const more = num("extra_actions");
    const extra = more === null ? "more actions" : more === 1 ? "one more action" : `${more} more actions`;
    notes.push(`${tier !== null ? `Tier ${tier}` : "Its tier"} or a hero: ${extra} in its best row.`);
  }
  return notes;
}

// ---------------------------------------------------------------------------------------------
// The ground

/** What the ground's rules make of a hit of `kind` by side `side`, in percent (the rules' own
 *  percents multiplied); `firstRound`: a hit of the first round (the charge's rule counts; every
 *  hit of a one-round battle). Each rule carries its reach from the engine: `side` (null: both),
 *  `kinds` (null: all) and `first_round`; a rule without a percent (Wading's speed) is not one of
 *  damage. */
export function groundPct(ground, side, kind, { firstRound = false, large = false, river = false } = {}) {
  let pct = 100;
  const k = kindKey(kind);
  for (const r of ground?.rules ?? []) {
    if (typeof r.pct !== "number" || (r.first_round && !firstRound) || (r.side !== null && r.side !== undefined && r.side !== side) || (Array.isArray(r.kinds) && !r.kinds.includes(k))) continue;
    // Whose hits (`units`): every unit's, a large unit's, those of units that do not cross rivers.
    if ((r.units === "large" && !large) || (r.units === "not_river" && river)) continue;
    pct = (pct * r.pct) / 100;
  }
  return Math.round(pct);
}

/** The ground's charge rule where flanking works and it changes anything, or null:
 *  `ChargeFirstRound` (both sides), or on hills `Uphill` (the defender's charges only: pass
 *  `side`). */
export function chargeRule(ground, side = null) {
  if (ground?.flanking === false) return null;
  const rules = ground?.rules ?? [];
  return rules.find((r) => r.kind === "ChargeFirstRound" && r.pct !== 100) ?? (side === 1 ? rules.find((r) => r.kind === "Uphill" && r.pct !== 100) : null) ?? null;
}

/** A hit's damage in percent, in words: "double damage", "150% damage". */
const damageText = (p) => (p === 200 ? "double damage" : `${p}% damage`);
/** A part of a hit in percent, in words: "half damage", "40% of the damage". */
const splashText = (p) => (p === 50 ? "half damage" : `${p}% of the damage`);

/** What the ground does to fighter `f`'s damage, in a sentence, or "" (a charge's first round
 *  is told apart only where the ground also changes its other rounds: the flanking note says the
 *  rest; in a one-round battle (`params`) every hit is of the first round). */
export function groundNote(f, ground, params = null) {
  const one = oneRound(params);
  const kinds = [...new Set([0, 1, 2].map((r) => actionAt(f, r).kind))].filter((k) => k !== "None" && k !== "Heal");
  const parts = [];
  for (const k of kinds) {
    const p = groundPct(ground, f.side, k, { firstRound: one, large: !!f.large });
    if (p === 100) continue;
    const first = k === "Charge" && !one ? groundPct(ground, f.side, k, { firstRound: true, large: !!f.large }) : p;
    parts.push(`${KINDS[k].nouns} deal ${p}%${first !== p ? ` (${first}% in the first round)` : ""}`);
  }
  return parts.length ? `Here its ${parts.join(", ")} of normal damage.` : "";
}

const half = (p) => (p === 50 ? "half damage" : `${p}%`);
const less = (p) => (p < 100 ? `${100 - p}% less` : `${p - 100}% more`);
/** Flanking where it works, in words, with the charge's first-round damage (on hills: the
 *  defender's only, `Uphill`; a one-round battle's, `params`, is the whole battle's). */
function flankText(ground, params = null) {
  const first = oneRound(params) ? "" : "first-round ";
  const c = chargeRule(ground);
  if (c) return `cavalry flanks, and its ${first}charges deal ${damageText(c.pct)}`;
  const up = (ground?.rules ?? []).find((r) => r.kind === "Uphill");
  if (up) return `cavalry flanks; no charge bonus for the attacker${up.pct !== 100 ? `; the defenders' ${first}charges deal ${damageText(up.pct)}` : ""}`;
  return "cavalry flanks";
}

/** A speed change in words: -6 -> "−6", 2 -> "+2". */
const signed = (v) => `${v < 0 ? "−" : "+"}${Math.abs(v)}`;

/** The ground's rules in words: a sentence each (the plan and the report show them). `plot`:
 *  the defended plot (its feature's name); `params`: the battle's rule values (a one-round
 *  battle's first-round rules are the whole battle's). */
export function groundRules(ground, plot, params = null) {
  const one = oneRound(params);
  const rule = (k) => (ground?.rules ?? []).find((r) => r.kind === k);
  const out = [];
  // A large unit's damage: said once, with the ground it comes from.
  const lg = rule("LargeDealt");
  const largeText = lg ? `large units deal ${lg.pct}%` : null;
  let largeSaid = false;
  const c = rule("CityShots");
  if (ground?.city || c) out.push(`City: ${c ? `the attackers' arrows deal ${half(c.pct)}` : "no change to damage"}; no flanking.`);
  const f = rule("ForestRanged");
  const fs = rule("ForestStab");
  if (ground?.forest || f || fs) {
    const name = plot?.feature !== null && plot?.feature !== undefined ? tyLabel("FeatureType", plot.feature) : "Forest";
    const parts = [];
    if (f) parts.push(`arrows and stones deal ${half(f.pct)} on both sides`);
    if (fs) parts.push(`stabs deal ${fs.pct}%`);
    if (largeText) parts.push(largeText);
    largeSaid = !!largeText;
    out.push(`${name}: ${parts.length ? parts.join("; ") : "no change to damage"}; no flanking.`);
  }
  if (ground?.marsh && !largeSaid) {
    out.push(`Marsh: ${largeText ?? "no change to damage"}; no flanking.`);
    largeSaid = !!largeText;
  }
  const ha = rule("HillsAttacker");
  const hd = rule("HillsDefenderRanged");
  if (ground?.hills || ha || hd) {
    const parts = [];
    if (ha) parts.push(`the attackers deal ${less(ha.pct)} damage`);
    if (hd) parts.push(`the defenders' arrows and stones deal ${less(hd.pct)}`);
    if (!parts.length) parts.push("no change to damage");
    // (a city's or a forest's sentence says already that there is no flanking)
    if (ground?.flanking !== false) parts.push(flankText(ground, params));
    out.push(`Hills: ${parts.join("; ")}.`);
  }
  if (!out.length) {
    const lead = largeText ? `${largeText}; ` : "";
    largeSaid = !!largeText;
    if (ground?.flanking === false) out.push(`Open ground: ${lead || "no damage changes; "}no flanking.`);
    else out.push(chargeRule(ground) ? `Open ground: ${lead}${flankText(ground, params)}.` : `Open ground: ${lead || "no damage changes; "}cavalry flanks.`);
  }
  if (largeText && !largeSaid) out.push(`Large units: ${largeText.slice("large units ".length)}.`);
  const w = rule("Wading");
  // Wading: a speed change for the whole battle, or (a report saved before) a first-round damage.
  if (w && typeof w.pct !== "number") {
    if (typeof w.speed === "number") out.push(`Wading: the attackers' units without river crossing act at ${signed(w.speed)} speed.`);
  } else if (w) out.push(`Wading: the attackers' units without river crossing deal ${w.pct}%${one ? "" : " in round 1"}.`);
  const t = rule("Trench");
  if (t) out.push(`Trench: the attackers deal ${t.pct}%${one ? "" : " in round 1"}.`);
  return out;
}

/** The ground as short names for a screen ("Hills", "Open ground"), each with its rules
 *  (`groundRules`' sentence) for the name's tooltip: `{label, text}`. */
export function groundTags(ground, plot, params = null) {
  return groundRules(ground, plot, params).map((text) => ({ label: text.slice(0, Math.max(0, text.indexOf(":"))) || text, text }));
}

// ---------------------------------------------------------------------------------------------
// Slots

/** What a slot change is called in a side's sum ("for the hill"). */
export function slotChangeText(c) {
  switch (c.src) {
    case "Hills":
      return "for the hill";
    case "Terrain":
      return `for ${tyLabel("TerrainType", c.terrain).toLowerCase()}`;
    case "Feature":
      return `for the ${tyLabel("FeatureType", c.feature).toLowerCase()}`;
    case "River":
      return "across the river";
    case "Minimum":
      return "the minimum";
    case "Summons":
      return "for summons";
    case "Improvement":
      return `for the ${tyLabel("ImprovementType", c.improvement).toLowerCase()}`;
    default:
      return humanize(String(c.src));
  }
}

/** "8 slots − 2 for the hill = 6" (the changes that moved the count). */
export function slotSum(s) {
  const parts = [`${s.base} slots`];
  for (const c of s.changes ?? []) {
    if (!c.delta) continue;
    parts.push(`${c.delta > 0 ? "+" : "−"} ${Math.abs(c.delta)} ${slotChangeText(c)}`);
  }
  return `${parts.join(" ")} = ${s.total}`;
}

/** The slots side `s` may fill: its total, and the river's for the units that cross rivers (the
 *  engine checks which unit fills them). */
export const slotCap = (s) => (s?.total ?? 0) + (s?.river_only ?? 0);

// ---------------------------------------------------------------------------------------------
// The assault on a city: a squad that attacked it may attack it again the same turn (Press on)

/** The plan's line for the preview's `assault` (`{battle, of, text}`): `{text, title}`, or null
 *  (none: not a city, or an older reply). The rule in the tooltip is the engine's sentence when it
 *  sends one (the dev fixture does not). */
export function assaultLine(assault) {
  if (!assault || !Number.isFinite(assault.battle) || !Number.isFinite(assault.of)) return null;
  return {
    text: `Assault: battle ${assault.battle} of ${assault.of}.`,
    title: assault.text || `A squad attacking a city can attack it again this turn at no movement cost while it has surviving units (up to ${assault.of} battle${assault.of === 1 ? "" : "s"} per turn).`,
  };
}

/** Press on: the button after a battle that may be followed by another on the same city. */
export const PRESS_ON = { label: "Press on", key: "P", title: "Attack the city again this turn with the same squad (opens the battle plan). [P]" };

/** Whether the screens of battle log `log` offer Press on: `fought` is the attack made from the plan
 *  in this overlay (`{log, press_on}`, or null), and its reply said `press_on`. */
export const pressOnOffered = (fought, log) => !!fought && !!log && fought.log === log && fought.press_on === true;

// ---------------------------------------------------------------------------------------------
// A formation: where each unit of a side stands (`Map b -> {lane, row}`). The engine arranges it
// (the auto formation): the board shows it, nobody edits it.

/** The formation of side `side` in `fighters` (their `lane` and `row`). */
export function placeOf(fighters, side) {
  const m = new Map();
  for (const f of fighters) if (f.side === side && inLine(f)) m.set(f.b, { lane: f.lane, row: f.row });
  return m;
}

/** A formation as the protocol sends it: `[{unit, lane, row}]`, in the fighters' order. */
export function formationOf(place, fighters) {
  return [...place.entries()].sort((a, b) => a[0] - b[0]).map(([b, p]) => ({ unit: fighters[b].unit, lane: p.lane, row: p.row }));
}

/** A key for a formation (the same units in the same cells, in any order). */
export function formationKey(list) {
  return list
    .map((p) => `${p.unit}:${p.lane}:${p.row}`)
    .sort()
    .join(",");
}

/** `grid[row][lane]`: the `b` standing there (a large unit fills two lanes), or null. */
export function gridOf(place, fighters, lanes) {
  const g = Array.from({ length: 3 }, () => Array(lanes).fill(null));
  for (const [b, p] of place) {
    if (p.row < 0 || p.row > 2) continue;
    for (const l of lanesAt(fighters[b], p)) if (l >= 0 && l < lanes) g[p.row][l] = b;
  }
  return g;
}

/** The slots formation `place` uses. */
export function slotsUsed(place, fighters) {
  let n = 0;
  for (const b of place.keys()) n += sizeOf(fighters[b]);
  return n;
}

// ---------------------------------------------------------------------------------------------
// Leader portraits in the replay. Side order is always attacker, defender, even for a spectator.

const setbackFor = (side) => side === 0 ? ["dismay", "smug"] : side === 1 ? ["smug", "dismay"] : ["neutral", "neutral"];

/** The whole action lands at once. A hit takes precedence over a dodge in the same volley.
 *  Use the target's side so opening fire without a fighter as its actor works too. */
export function leaderReactions(e, fighters) {
  const side = (b) => fighters[b]?.side;
  const hits = e.hits ?? [];
  const hurt = hits.find((h) => !h.miss && (h.dmg > 0 || h.killed || h.withdrew));
  if (hurt) return setbackFor(side(hurt.target));
  if (hits.length && hits.every((h) => h.miss)) return setbackFor(1 - side(hits[0].target));
  if (e.kind === "Afraid") return setbackFor(side(e.target));
  if (e.kind === "Starvation" || e.kind === "Ambush") return setbackFor(side(e.units?.[0]));
  if (e.note === "Held" || e.note === "Skipped") return setbackFor(side(e.actor));
  if (e.charm?.enemy && e.charmed?.length) return setbackFor(side(e.charmed[0]));

  // A successful heal, revival or friendly charm is good news for just that leader.
  const ally = e.heal?.amount > 0 ? e.heal.target : e.entered?.[0]?.unit ?? e.charmed?.[0];
  return [0, 1].map((s) => s === side(ally) ? "smug" : "neutral");
}

/** Match the verdict ribbon, including older logs where only taking the tile won the battle. */
export function verdictReactions(outcome) {
  if (outcome?.loser !== undefined) return setbackFor(outcome.loser);
  return setbackFor(outcome?.plot_taken === undefined ? null : outcome.plot_taken ? 1 : 0);
}

// ---------------------------------------------------------------------------------------------
// The log folded: the state after any number of events

/** The state before the first event: each fighter's HP, status ("on": in the line; "out": not in
 *  it; "afraid": sat out; "dead"; "gone": escaped) and cell. */
export function initialState(log) {
  return {
    hp: log.fighters.map((f) => f.hp_start),
    status: log.fighters.map((f) => (inLine(f) ? "on" : "out")),
    pos: log.fighters.map((f) => (inLine(f) ? { lane: f.lane, row: f.row } : null)),
    // the charms and hexes on each unit: [{fx, hex}]
    charms: log.fighters.map(() => []),
  };
}

/** A copy of state `st`. */
export function cloneState(st) {
  return { hp: st.hp.slice(), status: st.status.slice(), pos: st.pos.map((p) => (p ? { ...p } : null)), charms: (st.charms ?? st.hp.map(() => [])).map((c) => c.map((x) => ({ ...x }))) };
}

/** Folds event `e` into state `st` (in place); `F`: the fighters (for their max HP). */
export function applyEvent(st, e, F) {
  if (e.kind === "Afraid") {
    if (st.status[e.target] === "on") st.status[e.target] = "afraid";
    return st;
  }
  if (e.kind === "Ambush") {
    const [a, b] = e.units;
    [st.pos[a], st.pos[b]] = [st.pos[b], st.pos[a]];
    return st;
  }
  for (const h of e.hits ?? []) {
    if (h.miss) continue;
    if (h.withdrew) {
      st.status[h.target] = "gone";
      continue;
    }
    st.hp[h.target] = Math.max(0, st.hp[h.target] - (h.dmg ?? 0));
    if (h.killed) {
      st.hp[h.target] = 0;
      st.status[h.target] = "dead";
    }
  }
  if (e.heal) st.hp[e.heal.target] = Math.min(F[e.heal.target].max_hp * 100, st.hp[e.heal.target] + e.heal.amount);
  // a charm lasts the battle; one that only makes its units skip actions wears off with their last skip
  if (e.charm && st.charms) {
    const c = e.charm;
    const only = !(c.damage || c.taken || c.accuracy || c.evasion || c.crit || c.speed);
    for (const b of e.charmed ?? []) st.charms[b]?.push({ fx: e.fx ?? "arcane", hex: !!c.enemy, skips: only ? c.skip || 0 : null });
  }
  if (e.note === "Skipped" && st.charms?.[e.actor]) {
    const cs = st.charms[e.actor];
    const k = cs.findIndex((c) => c.skips > 0);
    if (k >= 0 && --cs[k].skips <= 0) cs.splice(k, 1);
  }
  if (e.knocked) {
    const { unit, swap, from, to } = e.knocked;
    if (st.pos[unit]) st.pos[unit] = { ...st.pos[unit], row: to };
    if (swap != null && st.pos[swap]) st.pos[swap] = { ...st.pos[swap], row: from };
  }
  for (const x of e.entered ?? []) {
    st.status[x.unit] = "on";
    st.hp[x.unit] = x.hp;
    st.pos[x.unit] = { lane: x.lane, row: x.row };
  }
  return st;
}

/** The state after the first `n` events. */
export function stateAfter(log, n) {
  const st = initialState(log);
  for (let i = 0; i < Math.min(n, log.events.length); i++) applyEvent(st, log.events[i], log.fighters);
  return st;
}

/** The state after the whole battle. */
export const finalState = (log) => stateAfter(log, log.events.length);

/** Each side's units of the line by fate after state `st`: `[{fallen, escaped, standing, afraid}]`
 *  (fighter indices), and those that stayed out (`out`). */
export function fates(log, st) {
  const out = [0, 1].map(() => ({ fallen: [], escaped: [], standing: [], afraid: [], out: [] }));
  log.fighters.forEach((f, b) => {
    const s = out[f.side];
    if (!s || f.illusion) return;
    const k = st.status[b];
    // A unit a kill could have created that none did was never in the battle.
    if (f.on_kill && k === "out") return;
    if (k === "dead") s.fallen.push(b);
    else if (k === "gone") s.escaped.push(b);
    else if (k === "afraid") s.afraid.push(b);
    else if (k === "out") s.out.push(b);
    else s.standing.push(b);
  });
  return out;
}

/** The defenders the log can account for on the tile. A standing fighter can have
 *  been pushed off it. If other survivors or an older log make the split uncertain,
 *  the report keeps the outcome's count alone. Never query the current map. */
export function defendersOnTile(log, side) {
  const o = log.outcome;
  if (o?.plot_taken || !(o?.defenders_left > 0) || !side.out.length) return null;
  const pushed = new Set((log.after ?? []).filter((e) => e.kind === "PushBack").flatMap((e) => e.units ?? []));
  if (o.pushed > pushed.size) return null;
  const standing = side.standing.filter((b) => !pushed.has(b));
  const waiting = side.out.filter((b) => !pushed.has(b));
  if (!waiting.length || standing.length + waiting.length !== o.defenders_left) return null;
  return { standing, waiting };
}

/** The battle's result for the viewer: `{kind, ribbon, line, good, calc}`: kind "taken" (the tile
 *  fell), "repulsed" (no attacker stands: worded from their fates, as all fallen are not all
 *  escaped), "held" (the tile holds). The outcome's `loser` and the rule that found it,
 *  `decided_by` (docs/ENGAGEMENTS.md, "The result": "Wiped" all of a side's units fell, "Deaths"
 *  more of them fell, "Damage" more HP lost, "Even" none): the ribbon and `good` follow it, the
 *  line names the rule's numbers, `calc` is how the loser was found (its tooltip). A log without a
 *  `loser` (saved before the rule) is worded from the tile alone. */
export function resultWords(log) {
  const me = viewerSide(log);
  const o = log.outcome ?? {};
  const fs = fates(log, finalState(log));
  const city = log.plot?.city?.name;
  const where = city ?? "the tile";
  const judged = o.loser !== undefined;
  const hp = (c) => (c / 100).toFixed(1);
  const [ha, hd] = (o.hp_lost ?? [0, 0]).map(hp);
  const calc = judged ? (o.calc ?? null) : null;
  const pushedLine = o.pushed ? ` ${o.pushed} defender${o.pushed === 1 ? "" : "s"} pushed back.` : "";
  // Why side `l` lost, by the rule that found it.
  const fell = (l) => o.sides?.[l]?.fallen ?? fs[l].fallen.length;
  const who = (l) => (l === 1 ? "defenders" : "attackers");
  const why = (l) => {
    const by = o.decided_by ?? "Damage";
    if (by === "Wiped") return `all ${who(l)} in the line fell`;
    if (by === "Deaths") return `${who(l)} lost more units (${fell(l)} to ${fell(1 - l)})`;
    return `${who(l)} lost more HP (${l === 1 ? hd : ha} to ${l === 1 ? ha : hd})`;
  };
  const cap = (t) => t.charAt(0).toUpperCase() + t.slice(1);
  if (o.plot_taken) {
    const head = city ? `${city} captured` : "Tile captured";
    const line = !judged
      ? `${head}. No defenders remain.`
      : o.decided_by === "Wiped"
        ? `${head}. All defenders eliminated.${pushedLine}`
        : `${head}. ${cap(why(1))}, and no defenders remain.${pushedLine}`;
    return { kind: "taken", good: me === 0, ribbon: me === 0 ? "VICTORY" : "DEFEAT", line, calc };
  }
  // Not taken: the ribbon is the battle's winner (the defenders when the old rule judged).
  const winner = judged ? (o.loser === null ? null : 1 - o.loser) : 1;
  const ribbonOf = (heldWord) => (!judged ? (me === 0 ? heldWord[0] : heldWord[1]) : winner === null ? "DRAW" : winner === me ? "VICTORY" : "DEFEAT");
  const goodOf = () => (winner === null ? me === 1 : winner === me);
  const left = o.defenders_left ?? fs[1].standing.length;
  const rem = `${left} remaining`;
  const holdsWhere = city ? `${city} holds` : "Defenders hold the tile";
  const holdsShort = city ? `${city} holds.` : "Defenders hold.";
  if (!fs[0].standing.length) {
    // Withdrawn attackers stay with their army, afraid ones sat out: only all fallen is wiped out.
    const a = fs[0];
    const counts = [
      a.fallen.length ? `${a.fallen.length} fell` : null,
      a.escaped.length ? `${a.escaped.length} escaped` : null,
      a.afraid.length ? `${a.afraid.length} sat out (afraid)` : null,
    ].filter(Boolean);
    const allFell = !a.escaped.length && !a.afraid.length;
    const what = allFell ? "Attackers wiped out." : `No attackers left on the field (${counts.join(", ")}).`;
    let tail = ` ${holdsShort}`;
    if (judged) {
      if (o.loser === 0) {
        const detail = o.decided_by === "Wiped" && allFell ? "" : ` ${cap(why(0))}.`;
        tail = `${detail} ${holdsShort}`;
      } else if (o.loser === 1) {
        tail = ` ${cap(why(1))}, but ${city ? `${city} holds` : "the tile holds"} (${rem}${city ? "; city defenders cannot be pushed back" : ""}).${pushedLine}`;
      } else {
        tail = ` Stalemate — neither side lost more units or HP. ${holdsShort}`;
      }
    }
    return { kind: "repulsed", good: goodOf(), ribbon: ribbonOf(["REPULSED", "HELD"]), line: `${what}${tail}`, calc };
  }
  if (judged) {
    const lostAttack = o.decided_by === "Wiped" ? "All attackers in the line fell." : `${cap(why(0))} and fail to advance.`;
    // A won battle with no defender left that nobody moved in after (the launcher could not).
    if (left === 0) {
      const line =
        o.loser === 1
          ? `No defenders remain on ${where} — ${why(1)}.${pushedLine}`
          : o.loser === 0
            ? `No defenders remain on ${where}. ${lostAttack}`
            : `No defenders remain on ${where}. Stalemate — neither side lost more units or HP.`;
      return { kind: "held", good: goodOf(), ribbon: ribbonOf(["THEY HOLD", "HELD"]), line, calc };
    }
    const line =
      o.loser === 1
        ? `${cap(why(1))}, but ${city ? `${city} holds` : "the tile holds"} (${rem}${city ? "; city defenders cannot be pushed back" : ""}).${pushedLine}`
        : o.loser === 0
          ? `${holdsWhere} (${rem}). ${lostAttack}`
          : `${holdsWhere} (${rem}). Stalemate — neither side lost more units or HP.`;
    return { kind: "held", good: goodOf(), ribbon: ribbonOf(["THEY HOLD", "HELD"]), line, calc };
  }
  return {
    kind: "held",
    good: me === 1,
    ribbon: me === 0 ? "THEY HOLD" : "HELD",
    line: `${holdsWhere} (${rem}).`,
    calc,
  };
}

// ---------------------------------------------------------------------------------------------
// The log in lines

/** Each side's shots from the coast in a log (docs/NAVAL.md 4.7; its `ShoreFire` events):
 *  `[[{unit_type, dmg}], [...]]` by side index (0 the attacker), in firing order. */
export function shoreShots(log) {
  const out = [[], []];
  for (const e of log?.events ?? []) {
    if (e.kind !== "ShoreFire") continue;
    const dmg = (e.hits ?? []).reduce((a, x) => a + (x.dmg ?? 0), 0);
    out[e.side === "attacker" ? 0 : 1].push({ unit_type: e.unit_type, dmg });
  }
  return out;
}

/** The words of one side's shots from the coast (shoreShots): "Trireme 12, Galley 8", or null for
 *  none. */
export function shoreText(shots) {
  if (!shots?.length) return null;
  return shots.map((s) => `${tyLabel("UnitType", s.unit_type)} ${dmgText(s.dmg)}`).join(", ");
}

/** "Round 2 · pass 1" (the opening: "Before the battle"); in a one-round battle (`params`: the
 *  log's), "Pass 1". */
export function headOf(e, params = null) {
  if (!e.round) return "Before the battle";
  if (oneRound(params)) return e.pass ? `Pass ${e.pass}` : "End of the battle";
  return e.pass ? `Round ${e.round} · pass ${e.pass}` : `Round ${e.round} · end`;
}

/** What the ambush `e` is by: the ambusher's name and type, the spell's or the building's. */
export function ambushBy(log, e) {
  if (e.actor !== null && e.actor !== undefined) return uname(log, e.actor, { type: true });
  return e.building !== null && e.building !== undefined ? tyLabel("BuildingType", e.building) : spellName(e.spell);
}

/** The result banner's class for `resultWords`' `rw`: gold for a win, slate for a draw, else the
 *  title ribbon's blood; and its word's tone. */
export const bannerTone = (rw) => (rw.ribbon === "DRAW" ? { banner: ".draw", word: "" } : rw.good ? { banner: ".win", word: ".goldlt" } : { banner: "", word: ".bad" });

/** Each event's line, with a head line before an event that starts a new round or pass:
 *  `[{i (the event's index), head: true, text} | {i, parts: [{text, cls?, b?}], speed}]`. A part
 *  with `b` names fighter `b` (its `cls` "you" or "them", the viewer's side or not). */
export function logLines(log) {
  const me = viewerSide(log);
  const F = log.fighters;
  const who = (b) => ({ text: uname(log, b), b, cls: F[b]?.side === me ? "you" : "them" });
  const t = (text, cls) => (cls ? { text, cls } : { text });
  const out = [];
  let last = null;
  log.events.forEach((e, i) => {
    const head = headOf(e, log.params);
    if (head !== last) {
      out.push({ i, head: true, text: head });
      last = head;
    }
    const parts = [];
    if (e.kind === "Afraid") {
      parts.push(who(e.target), t(" is afraid"));
      if (e.actor !== null && e.actor !== undefined) parts.push(t(" of "), who(e.actor));
      parts.push(t(" and sits out the battle."));
      out.push({ i, parts, speed: null });
      return;
    }
    if (e.kind === "DefStrike") {
      const h = e.hits?.[0];
      parts.push(who(e.actor), t(" strikes the arriving "), who(e.target));
      parts.push(...(h?.miss || !h?.dmg ? [t(", to no effect", "dim")] : [t(" "), t(dmgText(h.dmg), "bt-n")]), t("."));
      out.push({ i, parts, speed: null });
      return;
    }
    if (e.kind === "Building") {
      parts.push(t(`The ${tyLabel("BuildingType", e.building)} strikes`));
      (e.hits ?? []).forEach((h, k) => parts.push(t(k ? ", " : " "), who(h.target), t(" "), t(dmgText(h.dmg), "bt-n")));
      parts.push(t("."));
      out.push({ i, parts, speed: null });
      return;
    }
    if (e.kind === "ShoreFire") {
      const ours = (e.side === "attacker" ? 0 : 1) === me;
      parts.push(t(`${ours ? "Your" : "Their"} ${tyLabel("UnitType", e.unit_type)} fires from the coast`, ours ? "you" : "them"));
      if (!e.hits?.length) parts.push(t(": no target.", "dim"));
      else (e.hits ?? []).forEach((h, k) => parts.push(t(k ? ", " : ": "), who(h.target), t(" "), t(dmgText(h.dmg), "bt-n")));
      parts.push(t(e.hits?.length ? "." : ""));
      out.push({ i, parts, speed: null });
      return;
    }
    if (e.kind === "Ambush") {
      const [a, b] = e.units;
      // (With their types: which unit is an ambusher, and what now stands where.)
      const typed = (b) => ({ ...who(b), text: uname(log, b, { type: true }) });
      parts.push(e.actor !== null && e.actor !== undefined ? typed(e.actor) : t(ambushBy(log, e)), t(" ambushes: "), typed(a), t(" and "), typed(b), t(" swap places."));
      out.push({ i, parts, speed: null });
      return;
    }
    if (e.kind === "Starvation") {
      parts.push(t("Starving: "));
      (e.units ?? []).forEach((b, k) => parts.push(...(k ? [t(", ")] : []), who(b)));
      parts.push(t(`: ${e.dealt_pct > 0 ? "+" : ""}${e.dealt_pct}% damage dealt.`));
      out.push({ i, parts, speed: null });
      return;
    }
    if (e.note === "Held") {
      parts.push(who(e.actor), t(` is held back: no melee ${oneRound(log.params) ? "in this battle" : "this round"}.`, "dim"));
      out.push({ i, parts, speed: F[e.actor]?.speed ?? null });
      return;
    }
    if (e.kind === "Cast") {
      parts.push(who(e.actor), t(` casts ${spellName(e.spell)}`));
      (e.hits ?? []).forEach((h, k) => parts.push(t(k ? ", " : " on "), who(h.target), t(" "), t(dmgText(h.dmg), "bt-n")));
      parts.push(t("."));
      out.push({ i, parts, speed: null });
      return;
    }
    const K = kindOf(e.kind);
    const speed = F[e.actor]?.speed ?? null;
    if (e.note === "Skipped") {
      parts.push(who(e.actor), t(" skips its action.", "dim"));
      out.push({ i, parts, speed });
      return;
    }
    // Units a kill creates enter with the killing action (`on_kill` fighters): its hits first.
    const created = (e.entered ?? []).filter((x) => F[x.unit]?.on_kill);
    if (e.entered?.length && created.length < e.entered.length) {
      const brought = kindKey(e.kind) === "Heal";
      parts.push(who(e.actor), t(brought ? " brings back " : ` casts ${spellName(e.spell)}: `));
      e.entered.forEach((x, k) => {
        if (k) parts.push(t(", "));
        parts.push(who(x.unit));
      });
      parts.push(t(brought ? ` with ${dmgText(e.entered[0].hp)} HP.` : " enter the field."));
      out.push({ i, parts, speed });
      return;
    }
    if (e.charm && !e.hits?.length && !e.heal) {
      // a charm or hex: whom it landed on and what it adds
      parts.push(who(e.actor), t(` casts ${spellName(e.spell)}`));
      if (e.charmed?.length) {
        e.charmed.forEach((b, k) => parts.push(t(k ? ", " : " on "), who(b)));
        parts.push(t(": "), t(charmEffect(e.charm), e.charm.enemy ? "bt-n" : "bt-n heal"), t("."));
      } else parts.push(t(": no unit affected.", "dim"));
    } else if (e.heal) {
      const healed = e.heal.target === e.actor ? [t(" heals itself ")] : [t(" heals "), who(e.heal.target), t(" ")];
      parts.push(who(e.actor), ...healed, t(`+${dmgText(e.heal.amount)}`, "bt-n heal"), t("."));
    } else if (e.hits?.length && e.hits[0].miss) {
      parts.push(who(e.actor), t(` ${K.verb} `), who(e.hits[0].target), t(" and misses", "dim"));
      if (e.note === "Wild") parts.push(t(" · Crazed: aims at its own squad", "dim"));
      parts.push(t("."));
    } else if (e.hits?.length) {
      const [first, ...rest] = e.hits;
      const effect = { Ignition: "burns", Bramblehide: "returns poison damage to", Mutation: "uses its mutation against", Burst: "explodes, burning" }[e.note];
      const what = effect ?? (kindKey(e.kind) === "Spell" ? `casts ${spellName(e.spell)} at` : K.verb);
      parts.push(who(e.actor), t(` ${what} `), who(first.target), t(" "));
      parts.push(first.withdrew ? t("a killing blow", "dim") : t(dmgText(first.dmg), "bt-n"));
      if (first.crit) parts.push(t(" critical", "crit"));
      if (rest.length) {
        parts.push(t(" splash ", "dim"));
        rest.forEach((h, k) => {
          if (k) parts.push(t(", ", "dim"));
          parts.push(who(h.target), t(` ${h.withdrew ? "escapes" : dmgText(h.dmg)}`, "dim"));
        });
      }
      const fatesText = [];
      for (const h of e.hits) {
        if (h.guarded != null) fatesText.push([who(h.target), t(" takes the killing blow for "), who(h.guarded)]);
        if (h.withdrew) fatesText.push([who(h.target), t(" escapes the blow and leaves the field")]);
        else if (h.killed) fatesText.push([who(h.target), t(" falls")]);
      }
      const lasting = {
        Frostbite: "Frostbite (−15 accuracy, −4 speed)", Harassed: "Harassed (−35 accuracy)",
        Exposed: "Exposed (+10% damage taken)", Seized: "Seized (skips its next action)",
        Wild: "Crazed: hits its own squad",
      }[e.note];
      if (lasting) parts.push(t(` · ${lasting}`, "dim"));
      if (e.knocked) fatesText.push([who(e.knocked.unit), t(` is ${e.knocked.to < e.knocked.from ? "pulled forward" : "knocked back"} to the ${ROWS[e.knocked.to].toLowerCase()} row`)]);
      if (e.knocked?.swap != null) fatesText.push([who(e.knocked.swap), t(` swaps into the ${ROWS[e.knocked.from].toLowerCase()} row`)]);
      if (fatesText.length) {
        parts.push(t(". "));
        fatesText.forEach((p, k) => {
          if (k) parts.push(t("; "));
          parts.push(...p);
        });
      }
      parts.push(t("."));
    } else {
      parts.push(who(e.actor), t(` has ${e.note === "NoOneHurt" || kindKey(e.kind) === "Heal" ? "no one to heal" : "no one in reach"}.`, "dim"));
    }
    if (created.length) {
      created.forEach((x, k) => parts.push(t(k ? ", " : " "), who(x.unit)));
      parts.push(t(created.length > 1 ? " enter the field." : " enters the field."));
    }
    out.push({ i, parts, speed });
  });
  return out;
}

/** The fighter an event acts on first (its target, or the healed), or null. */
export function eventTarget(e) {
  if (e.heal) return e.heal.target;
  if (e.hits?.length) return e.hits[0].target;
  return e.target ?? null;
}

// ---------------------------------------------------------------------------------------------
// After the battle

/** XP gained by each fighter after the battle (`after`'s `Xp`). */
export function xpBy(log) {
  const xp = {};
  for (const a of log.after ?? []) if (a.kind === "Xp") xp[a.unit] = (xp[a.unit] ?? 0) + a.amount;
  return xp;
}
