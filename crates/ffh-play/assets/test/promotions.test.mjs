import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { S, setData, setView } from "../app/state.js";
import { promoIcon } from "../app/isoui.js";
import { SPRITES } from "../app/iso/sprites.js";
import { afterRefresh, choiceEffects, promotionOffers, promotionPeers, readyToPromote } from "../app/promotions.js";

const first = { id: 0, owner: 0, squad: { id: 0, cell: 1 }, group: 3, promo_ready: true };
const second = { ...first, id: 7, squad: { id: 0, cell: 0 } };
const view = (version) => ({
  view_version: version, me: { player: 0 }, units: [first, second], players: [], groups: [], cities: [],
});

test("readiness requires a manual offer on the player's own turn", () => {
  setView(view(1));
  S.status = { phase: "human" };
  assert.equal(readyToPromote(first), true);
  assert.equal(readyToPromote({ ...first, owner: 1 }), false);
  assert.equal(readyToPromote({ ...first, promo_ready: false }), false);
  assert.equal(readyToPromote(undefined), false);
  S.status = { phase: "human", observe: true };
  assert.equal(readyToPromote(first), false);
  S.status = { phase: "ai" };
  assert.equal(readyToPromote(first), false);
});

test("a portrait follows its squad, even among identical units sharing a movement group", () => {
  const other = { ...second, id: 8, squad: { id: 1, cell: 0 } };
  const enemy = { ...second, id: 9, owner: 1 };
  assert.deepEqual(promotionPeers(first, [first, second, other, enemy]), [0, 7]);
});

test("a dealt formation follows its army and excludes the hero squad", () => {
  const reserve = { ...first, squad: { dealt: true }, army: 0 };
  const hero = { ...second, army: 0, squad: { id: 3, hero: 0 } };
  const other = { ...reserve, id: 9, army: 1 };
  assert.deepEqual(promotionPeers(reserve, [reserve, hero, other, { ...reserve, id: 8 }]), [0, 8]);
});

test("a promotion choice only sends a matching, enabled, single-unit command", () => {
  setData({ tables: { CommandType: [{ type: "COMMAND_PROMOTION" }, { type: "COMMAND_UPGRADE" }] } });
  const cmd = { c: "do_command", command: 0, units: [0], data1: 25, alt: false };
  const offer = { kind: "promotion", enabled: true, promotion: 25, cmd };
  const changes = [{ units: [0, 7] }, { units: [7] }, { alt: true }, { data1: 37 }, { command: 1 }, { c: "mission" }];
  const actions = [offer, { ...offer, enabled: false }, { ...offer, kind: "spell" },
    ...changes.map((change) => ({ ...offer, cmd: { ...cmd, ...change } }))];
  assert.deepEqual(promotionOffers(actions, 0), [offer]);
});

test("after a pick the chooser refreshes once from the new view, whichever reply arrives first", () => {
  setView(view(1));
  const seen = [];
  const record = () => seen.push([S.view.view_version, S.units.get(0).promo_ready]);
  afterRefresh(3, record);
  setView(view(2));
  assert.deepEqual(seen, []);
  setView({ ...view(3), units: [{ ...first, promo_ready: false }, second] });
  setView(view(4));
  afterRefresh(4, record);
  assert.deepEqual(seen, [[3, false], [4, true]]);
});

test("every promotion's seal has an icon, and a unit's own perks have different ones", () => {
  const data = readFileSync(new URL("../../../../data/json/promotions.jsonc", import.meta.url), "utf8");
  const families = new Set([...data.matchAll(/"type"\s*:\s*"PROMOTION_(\w+?)\d?"/g)].map((m) => m[1]));
  assert.ok(families.size > 200, `${families.size} families read`);
  const missing = [...families].filter((f) => !SPRITES[`ui_promo_${promoIcon(f).icon}_s`]);
  assert.deepEqual(missing, []);
  const icons = [...families].filter((f) => /^(ARCHETYPE|SPECIALTY)_/.test(f)).map((f) => promoIcon(f).icon);
  assert.equal(new Set(icons).size, icons.length);
});

test("a choice's effects leave the kind of training to the heading and keep a number with its stat", () => {
  const text = "Primary archetype[NEWLINE]Intercepts flankers.[NEWLINE]Each level after 1  ·  +8% HP, +1 ACC";
  assert.equal(choiceEffects(text, "archetype"), "Intercepts flankers.[NEWLINE]Each level after 1  ·  +8%\u00a0HP, +1\u00a0ACC");
  assert.equal(choiceEffects("+1 attack", null), "+1 attack");
});
