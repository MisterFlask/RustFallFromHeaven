// node --test: the battle screens' pure module (app/battle_log.js: formation battles, phase 6
// revision 4) over the dev fixture (app/battle_fixture.js, made by make_battle_fixtures.mjs from
// the owner's prototype): the log folded into states (the fold's fates are the outcome's counts,
// nobody acts or is hit off the field, no two units share a cell after a knock-back), the log's
// lines, the opening's events, a formation's cells (large units, the slots), a starving side's
// line, the ground's rules in words, damage in words, and the assault on a city (its line in the plan,
// when Press on is offered) (the replay's pace is battle_snap.test.mjs's).
import test from "node:test";
import assert from "node:assert/strict";
import * as L from "../app/battle_log.js";
import { setData } from "../app/state.js";

import { FIXTURES } from "../app/battle_fixture.js";
import { AMBUSH, crossing } from "../app/battle_ambush.js";

setData({
  kinds: ["UnitType", "SpellType", "FeatureType", "LeaderHeadType", "CivilizationType"],
  tables: {
    UnitType: [{ type: "UNIT_AXEMAN", name: "Axeman" }],
    SpellType: [{ type: "SPELL_MAELSTROM", name: "Maelstrom" }],
    FeatureType: [{ type: "FEATURE_FOREST", name: "Forest" }],
    LeaderHeadType: [
      { type: "LEADER_CARDITH", name: "Cardith Lorda" },
      { type: "LEADER_FLAUROS", name: "Flauros" },
      { type: "LEADER_BARBARIAN", name: "Barbarian" },
    ],
    CivilizationType: [
      { type: "CIVILIZATION_GRIGORI", name: "Grigori" },
      { type: "CIVILIZATION_CALABIM", name: "Calabim" },
      { type: "CIVILIZATION_BARBARIAN", name: "Barbarian State" },
    ],
  },
});

const logs = Object.entries(FIXTURES).flatMap(([name, fx]) => fx.logs.map((l, k) => ({ name: `${name}#${k}`, log: l.log, formation: l.formation })));
const field = FIXTURES.field.logs[0].log;

test("types resolve by index or by name; a fighter's rows in words", () => {
  assert.equal(L.tyName("UnitType", 0), "UNIT_AXEMAN");
  assert.equal(L.tyIdx("UnitType", "UNIT_AXEMAN"), 0);
  assert.equal(L.tyLabel("UnitType", "UNIT_WAR_ELEPHANT"), "War Elephant");
  assert.equal(L.rowsLine({ actions: [{ kind: "Strike", n: 2 }, { kind: "Strike", n: 1 }, { kind: "Strike", n: 1 }] }), "2 strikes / 1 strike / 1 strike");
  assert.equal(L.rowsLine({ actions: [{ kind: "None", n: 0 }, { kind: "BOMBARD", n: 1 }, { kind: "Bombard", n: 2 }] }), "— / 1 bombard / 2 bombards");
  assert.equal(L.rowsLine({ actions: [{ kind: "Shoot", n: 1 }, { kind: "Shoot", n: 2 }, { kind: "Shoot", n: 2 }] }), "1 shot / 2 shots / 2 shots");
  assert.equal(L.rowsLine({}), "-");
  assert.equal(L.kindKey("STRIKE"), "Strike");
  assert.equal(L.kindKey("bombard"), "Bombard");
  assert.equal(L.kindKey("whatever"), "None");
});

test("leaders react to the side hurt, or favor the dodger on a clean miss", () => {
  const fighters = [{ side: 1 }, { side: 0 }, { side: 1 }];
  const faces = (e) => L.leaderReactions(e, fighters);
  const dodge = { target: 0, miss: true, dmg: 0 };
  assert.deepEqual(faces({ hits: [dodge] }), ["dismay", "smug"]);
  assert.deepEqual(faces({ hits: [dodge, { target: 2, dmg: 420 }] }), ["smug", "dismay"]);
  assert.deepEqual(faces({ kind: "Building", hits: [{ target: 1, dmg: 100 }] }), ["dismay", "smug"]);
  assert.deepEqual(faces({ hits: [{ target: 0, withdrew: true }] }), ["smug", "dismay"]);
  assert.deepEqual(faces({ hits: [{ target: 1, crit: true, killed: true }] }), ["dismay", "smug"]);
  assert.deepEqual(faces({ kind: "Afraid", target: 0 }), ["smug", "dismay"]);
  assert.deepEqual(faces({ charm: { enemy: true }, charmed: [1] }), ["dismay", "smug"]);
  assert.deepEqual(faces({ heal: { target: 1, amount: 600 } }), ["smug", "neutral"]);
  assert.deepEqual(faces({ entered: [{ unit: 2 }] }), ["neutral", "smug"]);
  assert.deepEqual(faces({ hits: [{ target: 1, dmg: 0 }] }), ["neutral", "neutral"]);
  assert.deepEqual(faces({ kind: "Heal", note: "NoOneHurt" }), ["neutral", "neutral"]);
});

test("the verdict follows the losing side even when the tile holds, and a draw is neutral", () => {
  assert.deepEqual(L.verdictReactions({ loser: 1, plot_taken: false }), ["smug", "dismay"]);
  assert.deepEqual(L.verdictReactions({ loser: 0 }), ["dismay", "smug"]);
  assert.deepEqual(L.verdictReactions({ loser: null }), ["neutral", "neutral"]);
  assert.deepEqual(L.verdictReactions({ plot_taken: true }), ["smug", "dismay"]);
  assert.deepEqual(L.verdictReactions({ plot_taken: false }), ["dismay", "smug"]);
});

test("one pull exchanges both rows and reports Frostbite on the hit", () => {
  const fighters = field.fighters.slice(0, 3).map((f, i) => ({ ...f, b: i, lane: 0, row: i === 1 ? 2 : 0, side: i ? 1 : 0 }));
  const hit = { round: 1, pass: 1, actor: 0, kind: "Shoot", target: 1, hits: [{ target: 1, dmg: 100 }], note: "Frostbite", knocked: { unit: 1, swap: 2, from: 2, to: 0 } };
  const log = { ...field, fighters, events: [hit] };
  const end = L.stateAfter(log, 1);
  assert.deepEqual(end.pos.map((p) => p.row), [0, 0, 2]);
  const text = L.logLines(log).find((l) => !l.head).parts.map((p) => p.text).join("");
  assert.match(text, /pulled forward to the front row/);
  assert.match(text, /swaps into the rear row/);
  assert.match(text, /Frostbite.*−15 accuracy, −4 speed/);
  const pet = { summoner: 0, spell: 0, actions: [{ kind: "Spell", n: 4 }] };
  assert.equal(L.actionText(pet, 0), "Maelstrom on command");
  assert.equal(L.actionText({ ...pet, on_kill: true }, 0), "4 × maelstrom");
});

test("names: several of a name numbered in the fighters' order, sides", () => {
  const axes = field.fighters.filter((f) => f.side === 0 && f.name === "Axeman");
  assert.equal(axes.length, 2);
  assert.deepEqual(
    axes.map((f) => L.uname(field, f.b)),
    ["Axeman 1", "Axeman 2"],
  );
  assert.match(L.uname(field, axes[0].b, { side: true, cap: true }), /^Your Axeman 1$/);
  const giant = field.fighters.find((f) => f.name === "Hill Giant");
  assert.equal(L.uname(field, giant.b, { side: true }), "their Hill Giant");
  assert.equal(L.listNames(["a", "b", "c"]), "a, b and c");
  assert.equal(L.plural("Horseman"), "Horsemen");
});

test("actions and reach in words", () => {
  const mage = field.fighters.find((f) => f.name === "Mage");
  assert.equal(L.actionText(mage, 2), "2 × maelstrom");
  const adept = FIXTURES.field.preview.fighters.find((f) => f.name === "Adept");
  assert.equal(L.actionText(adept, 1), "1 × magic bolt");
  const cat = field.fighters.find((f) => f.name === "Catapult");
  assert.equal(L.actionText(cat, 0), "no action");
  assert.equal(L.actionText(cat, 2), "2 bombards");
  const champ = field.fighters.find((f) => f.name === "Champion" && f.side === 0);
  assert.equal(L.actionText(champ, 0), "2 strikes");
  assert.equal(L.actionText(champ, 1), "1 strike");
  // the charge's first-round damage is the ground's rule's, worded from its percent
  assert.match(L.reachText("Charge", field.ground), /anywhere; double damage in the first round$/);
  assert.match(L.reachText("Charge", { flanking: true, rules: [{ kind: "ChargeFirstRound", pct: 150, side: null, kinds: ["Charge"], first_round: true }] }), /anywhere; 150% damage in the first round$/);
  assert.match(L.reachText("Charge", { flanking: true, rules: [] }), /anywhere$/);
  assert.match(L.reachText("Charge", { flanking: false }), /no flanking here/);
  assert.match(L.reachText("Shoot"), /back unit/);
  // Nearby first: every damaging action but a flanking charge (docs/ENGAGEMENTS.md, Targeting).
  for (const k of ["Strike", "Stab", "Shoot", "Bombard", "Spell"]) assert.match(L.reachText(k), /its own and the next lanes first/, k);
  assert.match(L.reachText("Charge", { flanking: false }), /its own and the next lanes first/);
  assert.doesNotMatch(L.reachText("Charge", field.ground), /next lanes/);
  assert.doesNotMatch(L.reachText("Heal"), /next lanes/);
  // every special of a unit is worded from its own fields, the rule values from the params
  const elephant = field.fighters.find((f) => f.name === "War Elephant");
  const notes = L.specials(elephant, field.ground, field.params).join(" ");
  assert.match(notes, /Large/);
  assert.match(notes, /Evasion 10: physical attacks on it hit 10 points less often/);
  assert.match(notes, /Withdrawal 25%/);
  assert.match(notes, /first-round charges deal double damage/);
  assert.match(L.specials(elephant, { flanking: true, rules: [{ kind: "ChargeFirstRound", pct: 175, side: null, kinds: ["Charge"], first_round: true }] }, {}).join(" "), /Large: fills two cells.*first-round charges deal 175% damage/);
  const bare = L.specials(elephant, { flanking: true, rules: [] }).join(" ");
  assert.doesNotMatch(bare, /150%|double|first-round/, "no rule values without the params and the ground's rule");
  assert.match(bare, /Large: fills two cells/);
  const catNotes = L.specials(cat, field.ground, field.params).join(" ");
  assert.match(catNotes, /Never takes a target below 25% of its HP/);
  assert.match(catNotes, /splash .* for half damage/);
  assert.match(L.specials(cat, field.ground, { splash_pct: 40 }).join(" "), /splash .* for 40% of the damage/);
  assert.match(L.specials(adept, field.ground, field.params).join(" "), /magic bolt: 60% of a normal hit/);
  assert.match(L.specials(adept, field.ground, { bolt_pct: 70 }).join(" "), /magic bolt: 70% of a normal hit/);
  assert.match(L.specials(adept, field.ground).join(" "), /magic bolt, weaker than a spell/);
  const mageNotes = L.specials(mage, field.ground, field.params).join(" ");
  assert.match(mageNotes, /Casts Maelstrom: a full hit on its target and half damage on the target's neighbours/);
  assert.doesNotMatch(mageNotes, /Collateral damage/, "a caster's spell splashes, not its other hits");
  const quick = { ...champ, first_strikes: 2 };
  assert.match(L.specials(quick, field.ground, field.params).join(" "), /First strikes: \+4 speed/);
  assert.match(L.specials(quick, field.ground, { first_strike_speed: 3 }).join(" "), /First strikes: \+6 speed/);
  assert.match(L.specials(quick, field.ground).join(" "), /First strikes: it acts sooner/);
});

test("the ground's rules in words, and what they do to a unit's hits", () => {
  const g = (k) => FIXTURES[k].preview.ground;
  assert.deepEqual(L.groundRules(g("field"), null), ["Open ground: cavalry flanks, and its first-round charges deal double damage."]);
  assert.deepEqual(L.groundRules({ city: false, forest: false, hills: false, flanking: true, rules: [] }, null), ["Open ground: no damage changes; cavalry flanks."]);
  assert.deepEqual(L.groundRules(g("city"), FIXTURES.city.preview.plot), ["City: the attackers' arrows deal half damage; no flanking."]);
  assert.deepEqual(L.groundRules(g("forest"), FIXTURES.forest.preview.plot), ["Forest: arrows and stones deal half damage on both sides; no flanking."]);
  assert.deepEqual(L.groundRules(g("hills"), null), ["Hills: the attackers deal 25% less damage; the defenders' arrows and stones deal 25% more; cavalry flanks, and its first-round charges deal double damage."]);
  // the charge's rule: only where flanking works, and only in the first round
  for (const k of ["field", "hills"]) assert.ok(g(k).rules.some((r) => r.kind === "ChargeFirstRound" && r.pct === 200), `${k}: the charge's rule`);
  for (const k of ["city", "forest", "raid"]) assert.ok(!g(k).rules.some((r) => r.kind === "ChargeFirstRound"), `${k}: no charge's rule`);
  assert.equal(L.groundPct(g("field"), 0, "Charge"), 100);
  assert.equal(L.groundPct(g("field"), 1, "Charge", { firstRound: true }), 200);
  assert.equal(L.groundPct(g("field"), 0, "Strike", { firstRound: true }), 100);
  assert.equal(L.groundPct(g("hills"), 0, "Charge", { firstRound: true }), 150);
  const rider = { side: 0, actions: [{ kind: "Charge", n: 2 }, { kind: "Strike", n: 1 }, { kind: "Strike", n: 1 }] };
  assert.equal(L.groundNote(rider, g("field")), "");
  assert.equal(L.groundNote(rider, g("hills")), "Here its charges deal 75% (150% in the first round), strikes deal 75% of normal damage.");
  assert.equal(L.groundPct(g("city"), 0, "Shoot"), 50);
  assert.equal(L.groundPct(g("city"), 1, "Shoot"), 100);
  assert.equal(L.groundPct(g("forest"), 1, "Bombard"), 50);
  assert.equal(L.groundPct(g("hills"), 0, "Strike"), 75);
  assert.equal(L.groundPct(g("hills"), 0, "Shoot"), 75);
  assert.equal(L.groundPct(g("hills"), 1, "Shoot"), 125);
  assert.equal(L.groundPct(g("hills"), 1, "Strike"), 100);
  const archer = FIXTURES.hills.preview.fighters.find((f) => f.side === 1 && f.name === "Archer");
  assert.equal(L.groundNote(archer, g("hills")), "Here its shots deal 125% of normal damage.");
});

test("a one-round battle in words: passes for heads, its first round the whole battle", () => {
  const one = { ...field.params, rounds: 1 };
  assert.equal(L.oneRound(one), true);
  assert.equal(L.oneRound({ rounds: 2 }), false);
  assert.equal(L.oneRound(field.params), false, "no rounds served: more than one");
  assert.equal(L.oneRound(null), false);
  // heads: the opening as before, then passes; a round's end, should one come, the battle's
  assert.equal(L.headOf({ round: 0, pass: 0 }, one), "Before the battle");
  assert.equal(L.headOf({ round: 1, pass: 1 }, one), "Pass 1");
  assert.equal(L.headOf({ round: 1, pass: 2 }, one), "Pass 2");
  assert.equal(L.headOf({ round: 1, pass: 0 }, one), "End of the battle");
  assert.equal(L.headOf({ round: 1, pass: 2 }, { rounds: 2 }), "Round 1 · pass 2");
  assert.equal(L.headOf({ round: 2, pass: 0 }), "Round 2 · end");
  const log = { ...field, params: one, events: field.events.filter((e) => e.round <= 1) };
  const heads = L.logLines(log).filter((l) => l.head).map((l) => l.text);
  assert.ok(heads.length > 1 && heads.every((t) => t === "Before the battle" || /^Pass \d+$/.test(t)), heads.join(", "));
  // the charge's bonus, the Trench, the old Wading: no "first round", "round 1"
  assert.match(L.reachText("Charge", field.ground, one), /anywhere; double damage$/);
  assert.match(L.reachText("Charge", field.ground, { rounds: 2 }), /anywhere; double damage in the first round$/);
  const elephant = field.fighters.find((f) => f.name === "War Elephant");
  const notes = L.specials(elephant, field.ground, one).join(" ");
  assert.match(notes, /, and its charges deal double damage\./);
  assert.doesNotMatch(notes, /first-round/);
  assert.deepEqual(L.groundRules(FIXTURES.field.preview.ground, null, one), ["Open ground: cavalry flanks, and its charges deal double damage."]);
  assert.deepEqual(L.groundRules(FIXTURES.hills.preview.ground, null, one), ["Hills: the attackers deal 25% less damage; the defenders' arrows and stones deal 25% more; cavalry flanks, and its charges deal double damage."]);
  // a unit's hits: every hit of the battle is of the first round
  const rider = { side: 0, actions: [{ kind: "Charge", n: 2 }, { kind: "Strike", n: 1 }, { kind: "Strike", n: 1 }] };
  assert.equal(L.groundNote(rider, FIXTURES.hills.preview.ground, one), "Here its charges deal 150%, strikes deal 75% of normal damage.");
  // a card's Moat
  const held = { ...field, params: one, events: [{ round: 1, pass: 1, actor: elephant.b, kind: "Strike", target: null, hits: [], note: "Held" }] };
  const text = (l) => l.parts.map((p) => p.text).join("");
  assert.match(text(L.logLines(held)[1]), /is held back: no melee in this battle\.$/);
  assert.match(text(L.logLines({ ...held, params: field.params })[1]), /is held back: no melee this round\.$/);
});

test("Wading in words: a speed for the whole battle, or (a saved report's) first-round damage", () => {
  const rule = (kind, pct, side, kinds, first_round, units = "all", more = {}) => ({ kind, pct, side, kinds, first_round, units, ...more });
  const ground = (rules) => ({ city: false, forest: false, hills: false, open: true, marsh: false, crossing: true, flanking: true, rules });
  const now = ground([rule("Wading", null, 0, null, false, "not_river", { speed: -6 })]);
  const want = "Wading: the attackers' units without river crossing act at −6 speed.";
  for (const params of [{ rounds: 1 }, { rounds: 2 }, null]) assert.equal(L.groundRules(now, null, params).at(-1), want, JSON.stringify(params));
  assert.equal(L.groundRules(ground([rule("Wading", null, 0, null, false, "not_river", { speed: -4 })]), null, { rounds: 1 }).at(-1), "Wading: the attackers' units without river crossing act at −4 speed.");
  assert.deepEqual(L.groundTags(now, null, { rounds: 1 }).at(-1), { label: "Wading", text: want });
  // a speed changes no hit's damage
  for (const firstRound of [false, true]) assert.equal(L.groundPct(now, 0, "Strike", { firstRound }), 100);
  assert.equal(L.groundNote({ side: 0, actions: [{ kind: "Strike", n: 1 }, { kind: "None", n: 0 }, { kind: "None", n: 0 }] }, now, { rounds: 1 }), "");
  // the old shape
  const old = ground([rule("Wading", 50, 0, null, true, "not_river")]);
  assert.equal(L.groundRules(old, null).at(-1), "Wading: the attackers' units without river crossing deal 50% in round 1.");
  assert.equal(L.groundRules(old, null, { rounds: 1 }).at(-1), "Wading: the attackers' units without river crossing deal 50%.");
  assert.equal(L.groundPct(old, 0, "Strike", { firstRound: true }), 50);
});

test("slots: the sum in words and the cap", () => {
  // an old plan's changes still read (a squad's places no longer change with the ground)
  const s = { base: 6, changes: [{ src: "Terrain", terrain: "TERRAIN_PLAINS", delta: 2 }], total: 8, river_only: 0 };
  assert.equal(L.slotSum(s), "6 slots + 2 for plains = 8");
  assert.equal(L.slotSum(FIXTURES.city.preview.slots[0]), "5 slots = 5");
  assert.equal(L.slotCap({ total: 6, river_only: 2 }), 8);
});

test("every log folds: its fates are the outcome's, nobody acts or is hit off the field", () => {
  for (const { name, log } of logs) {
    const st = L.initialState(log);
    const F = log.fighters;
    log.events.forEach((e, i) => {
      if (e.round > 0) {
        assert.equal(st.status[e.actor], "on", `${name} event ${i}: its actor is on the field`);
        for (const h of e.hits ?? []) assert.equal(st.status[h.target], "on", `${name} event ${i}: its target is on the field`);
        if (e.heal) assert.equal(F[e.heal.target].side, F[e.actor].side, `${name} event ${i}: heals an ally`);
      }
      L.applyEvent(st, e, F);
      // no two units in one cell (a knock-back only moves a unit into free cells)
      for (const side of [0, 1]) {
        const seen = new Set();
        F.forEach((f, b) => {
          if (f.side !== side || !st.pos[b] || st.status[b] === "dead" || st.status[b] === "gone") return;
          for (const l of L.lanesAt(f, st.pos[b])) {
            const k = `${l}:${st.pos[b].row}`;
            assert.ok(!seen.has(k), `${name} event ${i}: two units in cell ${k}`);
            seen.add(k);
          }
        });
      }
    });
    const fs = L.fates(log, st);
    for (const side of [0, 1]) {
      const o = log.outcome.sides[side];
      assert.deepEqual([fs[side].fallen.length, fs[side].escaped.length, fs[side].standing.length], [o.fallen, o.escaped, o.standing], `${name}: side ${side}'s fates`);
      for (const b of fs[side].fallen) assert.equal(st.hp[b], 0);
      for (const b of fs[side].standing) assert.ok(st.hp[b] > 0 && st.hp[b] <= F[b].max_hp * 100);
    }
    assert.deepEqual(L.finalState(log), st);
    assert.equal(L.resultWords(log).kind, log.outcome.plot_taken ? "taken" : fs[0].standing.length ? "held" : "repulsed");
  }
});

test("the state after n events is the fold of the first n", () => {
  const n = Math.floor(field.events.length / 2);
  const st = L.stateAfter(field, n);
  const copy = L.cloneState(st);
  for (let i = n; i < field.events.length; i++) L.applyEvent(st, field.events[i], field.fighters);
  assert.deepEqual(st, L.finalState(field));
  assert.notDeepEqual(copy, st, "a copy is its own");
  assert.deepEqual(L.stateAfter(field, 0), L.initialState(field));
});

test("the log's lines: a head for each round and pass, a line an event, worded from its codes", () => {
  for (const { name, log } of logs) {
    const lines = L.logLines(log);
    const acts = lines.filter((l) => !l.head);
    assert.equal(acts.length, log.events.length, name);
    assert.deepEqual(
      acts.map((l) => l.i),
      log.events.map((_, i) => i),
    );
    const heads = lines.filter((l) => l.head).map((l) => l.text);
    assert.deepEqual(heads, [...new Set(log.events.map((e) => L.headOf(e, log.params)))], `${name}: one head per pass, in order`);
    const text = (l) => l.parts.map((p) => p.text).join("");
    log.events.forEach((e, i) => {
      const t = text(acts[i]);
      for (const p of acts[i].parts) if (p.b !== undefined) assert.equal(p.cls, log.fighters[p.b].side === 0 ? "you" : "them");
      if (e.hits?.some((h) => h.killed)) assert.match(t, /falls/, `${name} ${i}`);
      if (e.hits?.[0]?.crit) assert.match(t, / critical/, `${name} ${i}`);
      if (e.hits?.[0]?.miss) assert.match(t, /and misses/, `${name} ${i}`);
      if (e.hits?.some((h) => h.withdrew)) assert.match(t, /escape/, `${name} ${i}`);
      if (e.knocked) assert.match(t, /is knocked back to the (middle|rear) row/, `${name} ${i}`);
      if (e.heal) assert.match(t, /heals .* \+\d+/, `${name} ${i}`);
      if (e.note === "NoOneHurt") assert.match(t, /no one to heal/);
      if (e.note === "NoTarget") assert.match(t, /no one in reach/);
      if (L.kindKey(e.kind) === "Spell" && e.hits?.length && !e.hits[0].miss) assert.match(t, /casts (Maelstrom|Magic bolt) at/);
      if (e.hits?.length > 1) assert.match(t, / splash /, `${name} ${i}`);
      if (e.round > 0) assert.equal(acts[i].speed, log.fighters[e.actor].speed);
    });
  }
  // the fixtures between them show every kind of moment
  const all = logs.flatMap(({ log }) => log.events);
  for (const [what, pred] of [
    ["a kill", (e) => e.hits?.some((h) => h.killed)],
    ["a crit", (e) => e.hits?.some((h) => h.crit)],
    ["a miss", (e) => e.hits?.some((h) => h.miss)],
    ["a heal", (e) => e.heal],
    ["a knock-back", (e) => e.knocked],
    ["an escape", (e) => e.hits?.some((h) => h.withdrew)],
    ["a splash", (e) => e.hits?.length > 1],
    ["a charge", (e) => e.kind === "Charge"],
    ["a shot", (e) => e.kind === "Shoot"],
    ["a spell", (e) => e.kind === "Spell"],
    ["a bombard", (e) => e.kind === "Bombard"],
    ["a stab", (e) => e.kind === "Stab"],
    ["a defensive strike", (e) => e.kind === "DefStrike"],
  ])
    assert.ok(all.some(pred), `no fixture battle has ${what}`);
});

test("the opening: a defensive strike and a unit afraid", () => {
  const F = [
    { b: 0, unit: 1, name: "Axeman", side: 0, lane: 0, row: 0, max_hp: 120, hp_start: 12000, speed: 4, actions: [{ kind: "Strike", n: 2 }, { kind: "Strike", n: 1 }, { kind: "Strike", n: 1 }] },
    { b: 1, unit: 2, name: "Horseman", side: 0, lane: 1, row: 0, max_hp: 100, hp_start: 10000, speed: 6, actions: [{ kind: "Charge", n: 2 }, { kind: "Strike", n: 1 }, { kind: "Strike", n: 1 }] },
    { b: 2, unit: 3, name: "Longbowman", side: 1, lane: 0, row: 1, max_hp: 80, hp_start: 8000, speed: 6, actions: [{ kind: "Shoot", n: 1 }, { kind: "Shoot", n: 2 }, { kind: "Shoot", n: 2 }] },
    { b: 3, unit: 4, name: "Hill Giant", side: 1, lane: 0, row: 0, large: true, max_hp: 180, hp_start: 18000, speed: 4, actions: [{ kind: "Strike", n: 2 }, { kind: "Strike", n: 1 }, { kind: "Strike", n: 1 }] },
    { b: 4, unit: 5, name: "Archer", side: 1, lane: null, row: null, max_hp: 80, hp_start: 8000, speed: 6, actions: [] },
  ];
  const log = {
    viewer_side: 0,
    fighters: F,
    events: [
      { round: 0, pass: 0, kind: "Afraid", actor: 3, target: 1 },
      { round: 0, pass: 0, kind: "DefStrike", actor: 4, target: 0, hits: [{ target: 0, dmg: 1800 }] },
      { round: 1, pass: 1, actor: 2, kind: "Shoot", target: 0, hits: [{ target: 0, dmg: 2250, crit: true }] },
    ],
    outcome: { plot_taken: false, rounds: 1, defenders_left: 3, sides: [{ fallen: 0, escaped: 0, standing: 1 }, { fallen: 0, escaped: 0, standing: 2 }] },
  };
  const st = L.finalState(log);
  assert.equal(st.status[1], "afraid");
  assert.equal(st.status[4], "out");
  assert.equal(st.hp[0], 12000 - 1800 - 2250);
  const fs = L.fates(log, st);
  assert.deepEqual(fs[0].afraid, [1]);
  assert.deepEqual(fs[1].out, [4]);
  const lines = L.logLines(log);
  const text = (l) => l.parts.map((p) => p.text).join("");
  assert.equal(lines[0].text, "Before the battle");
  assert.equal(text(lines[1]), "Horseman is afraid of Hill Giant and sits out the battle.");
  assert.equal(text(lines[2]), "Archer strikes the arriving Axeman 18.");
  assert.equal(lines[3].text, "Round 1 · pass 1");
  assert.equal(text(lines[4]), "Longbowman shoots Axeman 23 critical.");
  // A strike that did no harm (the attacker too strong for it), as the engine sends it.
  const harmless = { ...log, events: [{ round: 0, pass: 0, kind: "DefStrike", actor: 4, target: 0, hits: [{ target: 0, dmg: 0, miss: true }], chance: 40, roll: 12, pct: 0 }] };
  assert.equal(text(L.logLines(harmless)[1]), "Archer strikes the arriving Axeman, to no effect.");
  // A unit that heals itself is named once.
  const healed = { ...log, events: [{ round: 1, pass: 1, kind: "Heal", actor: 2, heal: { target: 2, amount: 2200 } }] };
  assert.equal(text(L.logLines(healed)[1]), "Longbowman heals itself +22.");
  assert.equal(L.finalState(harmless).hp[0], 12000);
  // Phase 7's opening spells (none yet): a cast's hits fold as an action's.
  const cast = { ...log, events: [{ round: 0, pass: 0, kind: "Cast", actor: 2, spell: "SPELL_MAELSTROM", targets: [0], effect: { kind: "Damage", hits: [[0, 1500]] }, hits: [{ target: 0, dmg: 1500 }] }] };
  assert.equal(text(L.logLines(cast)[1]), "Longbowman casts Maelstrom on Axeman 15.");
  assert.equal(L.finalState(cast).hp[0], 12000 - 1500);
});

test("damage and HP in words: centi-HP rounded, never a hit of 0 shown for one that hurt", () => {
  assert.equal(L.dmgText(2250), "23");
  assert.equal(L.dmgText(1), "1");
  assert.equal(L.hpOf(30), 1);
});

test("a formation's cells: a large unit's two, the slots", () => {
  const pv = FIXTURES.field.preview;
  const F = pv.fighters;
  const place = L.placeOf(F, 0);
  assert.equal(L.slotsUsed(place, F), 5, "the auto formation fills the squad's 5 places");
  assert.equal(L.formationKey(L.formationOf(place, F)), L.formationKey(L.formationOf(place, F).reverse()));
  const grid = L.gridOf(place, F, pv.lanes[0]);
  // every cell of the grid holds at most one unit, a large one two side by side
  const elephant = F.find((f) => f.name === "War Elephant");
  const ep = place.get(elephant.b);
  assert.equal(grid[ep.row][ep.lane], elephant.b);
  assert.equal(grid[ep.row][ep.lane + 1], elephant.b);
});

test("an ambush: the two swap places, and its line says whose it is", () => {
  const att = field.fighters.find((f) => f.side === 0);
  const [x, y] = field.fighters.filter((f) => f.side === 1 && L.inLine(f) && !f.large);
  const ev = (by) => ({ round: 0, pass: 0, kind: "Ambush", actor: null, spell: null, building: null, units: [x.b, y.b], ...by });
  const log = { ...field, events: [ev({ actor: att.b })] };
  const [before, after] = [L.initialState(log), L.stateAfter(log, 1)];
  assert.deepEqual(before.pos[x.b], { lane: x.lane, row: x.row }, "as the plan showed them until then");
  assert.deepEqual([after.pos[x.b], after.pos[y.b]], [before.pos[y.b], before.pos[x.b]]);
  for (const f of field.fighters) if (f !== x && f !== y) assert.deepEqual(after.pos[f.b], before.pos[f.b]);
  assert.deepEqual([after.hp, after.status], [before.hp, before.status]);
  const text = (log) => L.logLines(log).find((l) => !l.head).parts.map((p) => p.text).join("");
  const typed = (b) => L.uname(log, b, { type: true });
  const swap = ` ambushes: ${typed(x.b)} and ${typed(y.b)} swap places.`;
  assert.equal(text(log), typed(att.b) + swap);
  assert.ok(L.logLines(log).find((l) => !l.head).parts.every((p) => typeof p.text === "string"));
  for (const by of [{ spell: 1 }, { building: 1 }]) assert.equal(text({ ...log, events: [ev(by)] }), L.ambushBy(log, ev(by)) + swap);
  assert.deepEqual(L.leaderReactions(ev({ actor: att.b }), field.fighters), ["smug", "dismay"]);
});

test("an ambush's two cross without meeting, each ending where the other stood", () => {
  const [a, b] = [[100, 200], [180, 240]];
  assert.deepEqual(crossing(a, b, 0, 1), a);
  assert.deepEqual(crossing(a, b, AMBUSH.cross, 1).map(Math.round), b);
  const [p, q] = [crossing(a, b, AMBUSH.cross / 2, 1), crossing(b, a, AMBUSH.cross / 2, 1)];
  assert.ok(Math.hypot(p[0] - q[0], p[1] - q[1]) > 40, "they pass each other");
  assert.ok(AMBUSH.mark < AMBUSH.swap && AMBUSH.swap + AMBUSH.cross < AMBUSH.end);
});

test("a starving side's line", () => {
  const att = field.fighters.find((f) => f.side === 0);
  const starving = { ...field, events: [{ round: 0, pass: 0, kind: "Starvation", units: [att.b], dealt_pct: -25 }] };
  const line = L.logLines(starving).find((l) => !l.head);
  assert.equal(line.parts.map((p) => p.text).join(""), `Starving: ${L.uname(starving, att.b)}: -25% damage dealt.`);
  assert.deepEqual(L.stateAfter(starving, 1).hp, L.initialState(starving).hp, "starving deals no damage of its own");
});

test("the fixtures hold together: formations fit their grids, forecasts and logs match them", () => {
  for (const [name, fx] of Object.entries(FIXTURES)) {
    const pv = fx.preview;
    for (const side of [0, 1]) {
      const place = L.placeOf(pv.fighters, side);
      assert.ok(L.slotsUsed(place, pv.fighters) <= L.slotCap(pv.slots[side]), `${name}: side ${side} within its slots`);
      const g = L.gridOf(place, pv.fighters, pv.lanes[side]);
      const cells = g.flat().filter((b) => b !== null).length;
      assert.equal(cells, L.slotsUsed(place, pv.fighters), `${name}: side ${side}: no unit overlaps another`);
    }
    assert.ok(fx.forecasts[L.formationKey(pv.auto_formation)], `${name}: the auto formation's forecast`);
    assert.deepEqual(pv.formation, pv.auto_formation);
    for (const l of fx.logs) {
      assert.deepEqual(
        l.log.fighters.map((f) => f.unit),
        pv.fighters.map((f) => f.unit),
        `${name}: the log's fighters are the preview's`,
      );
      assert.equal(L.formationKey(L.formationOf(L.placeOf(l.log.fighters, 0), l.log.fighters)), L.formationKey(l.formation));
    }
  }
  assert.ok(Object.values(FIXTURES).some((fx) => fx.logs.some((l) => l.log.outcome.plot_taken)), "a fixture battle takes its plot");
  assert.equal(L.resultWords(FIXTURES.raid.logs[0].log).ribbon, "VICTORY");
  assert.match(L.resultWords(FIXTURES.city.logs[0].log).line, /^Strages holds \(\d+ remaining\)\./);
});

test("the report shows the defenders on the tile only when the log accounts for all of them", () => {
  const field = FIXTURES.field.logs[0].log;
  const defenders = L.fates(field, L.finalState(field))[1];
  assert.deepEqual(L.defendersOnTile(field, defenders), { standing: [7], waiting: [11, 12] });
  const claim = (outcome, after = []) => L.defendersOnTile({ ...field, outcome, after }, defenders);
  assert.equal(claim({ plot_taken: true, defenders_left: 3 }), null);
  assert.equal(claim({}), null);
  assert.equal(claim({ defenders_left: 4 }), null);
  assert.equal(claim({ defenders_left: 2 }), null);
  assert.equal(claim({ defenders_left: 3, pushed: 1 }), null);
  assert.deepEqual(claim({ defenders_left: 1, pushed: 2 }, [{ kind: "PushBack", units: [7, 11] }]), { standing: [], waiting: [12] });
  const city = FIXTURES.city.logs[0].log;
  assert.deepEqual(L.defendersOnTile(city, L.fates(city, L.finalState(city))[1]), { standing: [7, 12], waiting: [10] });
  const raid = FIXTURES.raid.logs[0].log;
  assert.equal(L.defendersOnTile(raid, L.fates(raid, L.finalState(raid))[1]), null);
});

test("the result and the names are the viewer's: a battle seen by its defender", () => {
  const raid = { ...FIXTURES.raid.logs[0].log, viewer_side: 1 };
  assert.deepEqual([L.resultWords(raid).ribbon, L.resultWords(raid).good], ["DEFEAT", false]);
  const held = { ...field, viewer_side: 1 };
  assert.deepEqual([L.resultWords(held).ribbon, L.resultWords(held).good], ["HELD", true]);
  const giant = held.fighters.find((f) => f.name === "Hill Giant");
  assert.equal(L.uname(held, giant.b, { side: true }), "your Hill Giant");
  const line = L.logLines(held).find((l) => !l.head && l.parts.some((p) => p.b === giant.b));
  assert.equal(line.parts.find((p) => p.b === giant.b).cls, "you");
});

test("the result when no attacker is left: worded from the fates (fallen, escaped, afraid)", () => {
  const fighter = (b, side, name, lane) => ({ b, unit: 900 + b, unit_type: "UNIT_AXEMAN", name, owner: side, side, large: false, lane, row: 0, max_hp: 100, hp_start: 10000, speed: 6, actions: [] });
  const fighters = [fighter(0, 0, "Horseman", 0), fighter(1, 0, "Horseman", 1), fighter(2, 0, "Axeman", 2), fighter(3, 1, "Axeman", 0)];
  const kill = (t) => ({ round: 1, pass: 1, actor: 3, kind: "Strike", target: t, hits: [{ target: t, dmg: 10000, killed: true }] });
  const flee = (t) => ({ round: 1, pass: 2, actor: 3, kind: "Strike", target: t, hits: [{ target: t, dmg: 0, withdrew: true }] });
  const afraid = (t) => ({ round: 0, pass: 0, kind: "Afraid", actor: null, target: t });
  const log = (events, extraOutcome = {}) => ({ viewer_side: 0, plot: { x: 1, y: 1, city: null }, fighters, events, outcome: { plot_taken: false, rounds: 1, defenders_left: 1, ...extraOutcome } });
  // the last attacker withdraws: escaped, not wiped out
  const w = L.resultWords(log([kill(0), kill(2), flee(1)]));
  assert.equal(w.kind, "repulsed");
  assert.equal(w.line, "No attackers left on the field (2 fell, 1 escaped). Defenders hold.");
  assert.doesNotMatch(w.line, /wiped out/i);
  const fs = L.fates(log([kill(0), kill(2), flee(1)]), L.finalState(log([kill(0), kill(2), flee(1)])));
  assert.deepEqual([fs[0].fallen.length, fs[0].escaped.length], [2, 1]);
  // everyone fell: wiped out (unjudged and judged: never repeats itself or says dead attackers stay put)
  assert.equal(L.resultWords(log([kill(0), kill(1), kill(2)])).line, "Attackers wiped out. Defenders hold.");
  assert.equal(L.resultWords(log([kill(0), kill(1), kill(2)], { loser: 0, decided_by: "Wiped" })).line, "Attackers wiped out. Defenders hold.");
  // one sat out afraid, the others fled
  assert.equal(L.resultWords(log([afraid(2), flee(0), flee(1)])).line, "No attackers left on the field (2 escaped, 1 sat out (afraid)). Defenders hold.");
  // seen by the defender: the same words, its ribbon
  const d = L.resultWords({ ...log([kill(0), kill(2), flee(1)]), viewer_side: 1 });
  assert.deepEqual([d.ribbon, d.good, d.line], ["HELD", true, w.line]);
});

test("the result follows the verdict (outcome.loser, decided_by): all fell, more fell, more HP, even", () => {
  const fighter = (b, side, lane) => ({ b, unit: 900 + b, unit_type: "UNIT_AXEMAN", name: "Axeman", owner: side, side, large: false, lane, row: 0, max_hp: 100, hp_start: 10000, speed: 6, actions: [] });
  const fighters = [fighter(0, 0, 0), fighter(1, 0, 1), fighter(2, 1, 0)];
  const kill = { round: 1, pass: 1, actor: 0, kind: "Strike", target: 2, hits: [{ target: 2, dmg: 10000, killed: true }] };
  const sides = (fa, fd) => [{ committed: 2, sat_out: 0, fallen: fa, escaped: 0, standing: 2 - fa }, { committed: 1, sat_out: 0, fallen: fd, escaped: 0, standing: 1 - fd }];
  const log = (outcome, viewer_side = 0) => ({ viewer_side, plot: { x: 1, y: 1, city: null }, fighters, events: [kill], outcome: { rounds: 1, calc: ["1. ..."], sides: sides(0, 1), ...outcome } });
  // the defenders' line all fell: won by rule 1, the reserve pushed back, the tile taken
  const won = L.resultWords(log({ plot_taken: true, defenders_left: 0, pushed: 2, hp_lost: [12500, 1000], loser: 1, decided_by: "Wiped" }));
  assert.deepEqual([won.kind, won.ribbon, won.good], ["taken", "VICTORY", true]);
  assert.equal(won.line, "Tile captured. All defenders eliminated. 2 defenders pushed back.");
  assert.deepEqual(won.calc, ["1. ..."]);
  // more attackers fell: lost by rule 2, however the HP stood
  const lost = L.resultWords(log({ plot_taken: false, defenders_left: 1, pushed: 0, hp_lost: [15000, 30000], loser: 0, decided_by: "Deaths", sides: [{ committed: 2, sat_out: 0, fallen: 1, escaped: 0, standing: 1 }, { committed: 3, sat_out: 0, fallen: 0, escaped: 0, standing: 3 }] }));
  assert.deepEqual([lost.kind, lost.ribbon, lost.good], ["held", "DEFEAT", false]);
  assert.equal(lost.line, "Defenders hold the tile (1 remaining). Attackers lost more units (1 to 0) and fail to advance.");
  const seen = L.resultWords(log({ plot_taken: false, defenders_left: 1, pushed: 0, hp_lost: [15000, 30000], loser: 0, decided_by: "Deaths" }, 1));
  assert.deepEqual([seen.ribbon, seen.good], ["VICTORY", true]);
  // the defenders lost more HP in a city: nobody is pushed back, the city holds
  const city = L.resultWords({ ...log({ plot_taken: false, defenders_left: 3, pushed: 0, hp_lost: [1000, 10000], loser: 1, decided_by: "Damage", sides: sides(0, 0) }), plot: { x: 1, y: 1, city: { name: "Strages" } } });
  assert.deepEqual([city.ribbon, city.good], ["VICTORY", true]);
  assert.equal(city.line, "Defenders lost more HP (100.0 to 10.0), but Strages holds (3 remaining; city defenders cannot be pushed back).");
  // even
  const draw = L.resultWords(log({ plot_taken: false, defenders_left: 1, pushed: 0, hp_lost: [500, 500], loser: null, decided_by: "Even", sides: sides(0, 0) }));
  assert.equal(draw.ribbon, "DRAW");
  assert.equal(draw.line, "Defenders hold the tile (1 remaining). Stalemate — neither side lost more units or HP.");
});

test("the assault on a city: the plan's line, its rule, and Press on only after a plan's attack that may go on", () => {
  assert.deepEqual(L.assaultLine({ battle: 1, of: 3 }), {
    text: "Assault: battle 1 of 3.",
    title: "A squad attacking a city can attack it again this turn at no movement cost while it has surviving units (up to 3 battles per turn).",
  });
  assert.equal(L.assaultLine({ battle: 2, of: 3 }).text, "Assault: battle 2 of 3.");
  assert.match(L.assaultLine({ battle: 1, of: 1 }).title, /\(up to 1 battle per turn\)\.$/);
  // the engine's own sentence, when the preview carries it
  assert.equal(L.assaultLine({ battle: 2, of: 3, text: "The rule as the engine words it." }).title, "The rule as the engine words it.");
  assert.equal(L.assaultLine(null), null);
  assert.equal(L.assaultLine(undefined), null);
  assert.equal(L.assaultLine({}), null);
  assert.equal(L.PRESS_ON.label, "Press on");
  assert.equal(L.PRESS_ON.title, "Attack the city again this turn with the same squad (opens the battle plan). [P]");
  const log = structuredClone(field);
  assert.equal(L.pressOnOffered({ log, press_on: true }, log), true);
  // the reply said no, or said nothing (an older engine)
  assert.equal(L.pressOnOffered({ log, press_on: false }, log), false);
  assert.equal(L.pressOnOffered({ log }, log), false);
  // a battle not fought from the plan just now: opened from a report, a marker, the turn's queue
  assert.equal(L.pressOnOffered(null, log), false);
  assert.equal(L.pressOnOffered({ log: structuredClone(field), press_on: true }, log), false);
});

test("sideIdentity: role, leader, civilization, viewer side, barbarians, and crusade hosts", () => {
  // Dev fixture (attacking Strages): resolves Cardith Lorda and Flauros from LeaderHeadType names
  const cityPv = FIXTURES.city.preview;
  const att = L.sideIdentity(cityPv, 0);
  const def = L.sideIdentity(cityPv, 1);
  assert.equal(att.role, "Attacker");
  assert.equal(att.action, "Attacking");
  assert.equal(att.isYou, true);
  assert.equal(att.tone, "you");
  assert.equal(att.leader, "Cardith Lorda");
  assert.equal(att.civ, "Grigori");
  assert.equal(att.force, "1st Army");
  assert.equal(def.role, "Defender");
  assert.equal(def.action, "Defending");
  assert.equal(def.isYou, false);
  assert.equal(def.tone, "them");
  assert.equal(def.leader, "Flauros");
  assert.equal(def.civ, "Calabim");
  assert.equal(def.force, "Strages");

  // Defending view (viewer_side: 1): Attacker (0) is enemy, Defender (1) is you
  const defending = {
    viewer_side: 1,
    sides: [
      { player: 1, civ: 1, leader: 1, leader_name: "Flauros", label: "Calabim force" },
      { player: 0, civ: 0, leader: 0, leader_name: "Cardith Lorda", label: "Prespur" },
    ],
  };
  const dAtt = L.sideIdentity(defending, 0);
  const dDef = L.sideIdentity(defending, 1);
  assert.deepEqual([dAtt.role, dAtt.isYou, dAtt.tone, dAtt.leader, dAtt.civ, dAtt.force], ["Attacker", false, "them", "Flauros", "Calabim", null]);
  assert.deepEqual([dDef.role, dDef.isYou, dDef.tone, dDef.leader, dDef.civ, dDef.force], ["Defender", true, "you", "Cardith Lorda", "Grigori", "Prespur"]);

  // Observer / debug reveal (viewer_side: null): neither side is you, tone stays neutral
  const obs = { ...defending, viewer_side: null };
  assert.equal(L.isViewerSide(obs, 0), false);
  assert.equal(L.isViewerSide(obs, 1), false);
  assert.equal(L.sideIdentity(obs, 0).tone, "");
  assert.equal(L.sideIdentity(obs, 1).tone, "");

  // Barbarians: shown as "Barbarians" with no duplicated civ or generic "Barbarian force" label
  const barb = {
    viewer_side: 0,
    sides: [
      { player: 0, civ: 0, leader: 0, leader_name: "Cardith Lorda", label: "Your force" },
      { player: 18, civ: 2, leader: 2, leader_name: null, label: "Barbarian force" },
    ],
  };
  const bAtt = L.sideIdentity(barb, 0);
  const bDef = L.sideIdentity(barb, 1);
  assert.equal(bAtt.force, null);
  assert.deepEqual([bDef.leader, bDef.civ, bDef.force, bDef.barbarian], ["Barbarians", null, null, true]);

  // Barbarian city keeps the city name as force
  const barbCity = { ...barb, sides: [barb.sides[0], { ...barb.sides[1], label: "Braduk the Burning" }] };
  assert.equal(L.sideIdentity(barbCity, 1).force, "Braduk the Burning");

  // Crusade Host: LEADER_BARBARIAN with its own leader_name suppresses the target's civ
  const crusade = {
    viewer_side: 1,
    sides: [
      { player: 9, civ: 1, leader: 2, leader_name: "Crusade against Flauros", label: "Calabim force" },
      { player: 1, civ: 1, leader: 1, leader_name: "Flauros", label: "Strages" },
    ],
  };
  const cAtt = L.sideIdentity(crusade, 0);
  assert.deepEqual([cAtt.leader, cAtt.civ, cAtt.barbarian], ["Crusade against Flauros", null, false]);
});

test("replays keep given names short and include the unit type in details", () => {
  const f = { name: "Thea", side: 0, unit_type: "UNIT_AXEMAN", look: { sex: "female" } };
  const log = { fighters: [f, { ...f, name: "Axeman" }] };
  assert.equal(L.uname(log, 0), "Thea");
  assert.equal(L.uname(log, 0, { type: true }), "Thea · Axeman");
  assert.equal(L.uname(log, 1, { type: true }), "Axeman");
});

test("a bodyguard: the hit is its own, and the line says whom it was for", () => {
  const fighter = (b, side, name, lane) => ({ b, unit: 900 + b, unit_type: "UNIT_AXEMAN", name, owner: side, side, large: false, lane, row: 0, max_hp: 60, hp_start: 6000, speed: 6, actions: [] });
  const event = { round: 1, pass: 1, actor: 0, kind: "Strike", target: 1, hits: [{ target: 2, dmg: 2000, guarded: 1 }] };
  const log = { viewer_side: 1, plot: { x: 1, y: 1, city: null }, fighters: [fighter(0, 0, "Warrior", 0), fighter(1, 1, "Adept", 0), fighter(2, 1, "Axeman", 1)], events: [event], outcome: { plot_taken: false, rounds: 1, defenders_left: 2 } };
  assert.deepEqual(L.finalState(log).hp, [6000, 6000, 4000]);
  const line = L.logLines(log).find((l) => !l.head).parts.map((p) => p.t ?? p.text ?? L.uname(log, p.b)).join("");
  assert.match(line, /Axeman takes the killing blow for .*Adept/);
});
