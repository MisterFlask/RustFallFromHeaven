// node --test: the civilizations' dyes on the shared unit figures (app/r3d/hd2d/civdye.js).
import test from "node:test";
import assert from "node:assert/strict";
import { CIV_DYES, DYED, dyeFor, civDye, toHsl, fromHsl, isCloth } from "../app/r3d/hd2d/civdye.js";
import { SPRITES } from "../app/iso/sprites.js";

const CIVS = Object.keys(CIV_DYES);

test("every dyed figure is a shared sprite, and every dye a civilization with figures of its own", () => {
  for (const k of DYED) {
    assert.ok(Object.hasOwn(SPRITES, k), `${k} is a sprite`);
    for (const c of CIVS) assert.ok(!k.startsWith(`unit_${c}_`), `${k} is ${c}'s own figure`);
  }
  for (const c of CIVS) {
    assert.ok(Object.keys(SPRITES).some((k) => k.startsWith(`unit_${c}_`)), `${c} has figures of its own`);
    for (const hex of CIV_DYES[c]) assert.match(hex, /^#[0-9a-f]{6}$/);
  }
});

test("dyeFor: a shared troop of a civilization with a dye; never a civilization's own figure, a monster or no civilization", () => {
  assert.equal(dyeFor("unit_swordsman", "bannor"), "bannor");
  assert.equal(dyeFor("unit_bannor_warrior", "bannor"), null);
  assert.equal(dyeFor("unit_balor", "sheaim"), null);
  assert.equal(dyeFor("unit_swordsman", null), null);
  assert.equal(dyeFor("unit_swordsman", "atlantis"), null);
});

/** Pixels from [r, g, b, a] tuples. */
const px = (...cs) => new Uint8ClampedArray(cs.flat());
const at = (p, n) => [p[4 * n], p[4 * n + 1], p[4 * n + 2], p[4 * n + 3]];
const BLUE = [40, 70, 200, 255];
const BLUE_LIT = [90, 120, 230, 255];
const SKIN = [222, 170, 130, 255];
const LEATHER = [120, 78, 40, 255];
const SHADE_PURPLE = [50, 25, 55, 255];
const RED = [200, 40, 40, 255];

test("civDye: the main cloth takes the main colour with its shading, another cloth the second; skin, leather and shading stay", () => {
  const p = px(BLUE, BLUE, BLUE_LIT, SKIN, LEATHER, SHADE_PURPLE, RED, [10, 200, 10, 0]);
  civDye(p, "bannor");
  const [mh] = toHsl(...CIV_DYES.bannor[0].match(/\w\w/g).map((h) => parseInt(h, 16)));
  for (const n of [0, 2]) {
    const [h, s] = toHsl(...at(p, n).slice(0, 3));
    assert.ok(Math.abs(((h - mh + 540) % 360) - 180) < 8, `pixel ${n}: hue ${h} is the main colour's ${mh}`);
    assert.ok(s > 0.4);
  }
  // (Its shading kept: the lit pixel stays lighter.)
  assert.ok(toHsl(...at(p, 2).slice(0, 3))[2] > toHsl(...at(p, 0).slice(0, 3))[2]);
  assert.deepEqual(at(p, 3), SKIN);
  assert.deepEqual(at(p, 4), LEATHER);
  assert.deepEqual(at(p, 5), SHADE_PURPLE);
  // The red, a second cloth, is Bannor's white.
  const l6 = toHsl(...at(p, 6).slice(0, 3))[2];
  assert.ok(l6 > 0.8, `the second cloth is pale: l ${l6}`);
  assert.deepEqual(at(p, 7), [10, 200, 10, 0]);
});

test("civDye: a figure without cloth is unchanged, and a dye is deterministic", () => {
  const plain = px(SKIN, LEATHER, SHADE_PURPLE);
  const p = plain.slice();
  civDye(p, "sheaim");
  assert.deepEqual(p, plain);
  const a = px(BLUE, BLUE_LIT, RED);
  const b = a.slice();
  civDye(a, "lanun");
  civDye(b, "lanun");
  assert.deepEqual(a, b);
});

test("HSL round trip and the cloth test", () => {
  for (const c of [BLUE, SKIN, RED, [12, 200, 90]]) {
    const back = fromHsl(...toHsl(...c.slice(0, 3)));
    back.forEach((v, i) => assert.ok(Math.abs(v - c[i]) <= 1, `${c} -> ${back}`));
  }
  assert.ok(isCloth(...toHsl(...BLUE.slice(0, 3))));
  assert.ok(!isCloth(...toHsl(...SKIN.slice(0, 3))));
  assert.ok(!isCloth(...toHsl(...LEATHER.slice(0, 3))));
  // The Champion's ink outline is a saturated navy: dyed, it broke up into the owner's colour.
  for (const ink of [[0, 0, 36], [0, 0, 53]]) assert.ok(!isCloth(...toHsl(...ink)));
});
